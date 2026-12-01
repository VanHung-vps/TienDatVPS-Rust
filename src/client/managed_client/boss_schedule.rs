use std::time::{Duration, Instant};

use knight_client::boss::{self, KetQuaDoBoss, VaiTro, LichBoss, DongLichBoss, KiemTraKhuBoss, DOUBAR_BOSSES};
use knight_client::managed::CauHinhFarm;
use knight_client::map_catalog::map_name;

use crate::clib::{diagnostics, m_system::current_time_millis};
use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::game_objects::main_object::{distance, AC_DIE};
use crate::net::phase3_decoder::MenuDongNhan;
use crate::net::phase3_service::GoiLenhGame;

use super::{folded, world_controls_available};

const MENU_TIMEOUT: Duration = Duration::from_secs(8);
const REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const RETRY_INTERVAL: Duration = Duration::from_secs(15);
const READ_DELAY: Duration = Duration::from_millis(500);

pub(super) fn vietnam_day(clock: i64) -> i64 {
    (clock + 7 * 3_600_000).div_euclid(86_400_000)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BangLich {
    npc: i8,
    actor: i32,
    map: i16,
    area: i8,
    epoch: u64,
    interaction: u64,
    movement: u64,
}

impl BangLich {
    fn nearby(canvas: &KhungGame) -> Option<Self> {
        let game = &canvas.game;
        let player = &game.player.main;
        if canvas.current_screen != LoaiManHinh::Game
            || !canvas.session.is_connected()
            || game.is_selling()
            || player.action == AC_DIE
            || canvas.captcha_active()
        {
            return None;
        }
        let map = canvas.load_map.id_map;
        let name = match map {
            1 | 93 => "doubar",
            33 | 67 => "alisama",
            _ => return None,
        };
        let npc = game
            .vec_players
            .iter()
            .filter(|actor| {
                actor.is_npc_actor()
                    && !actor.is_remove
                    && !actor.is_object_npc
                    && (folded(&actor.name) == name || folded(&actor.name_giaotiep) == name)
            })
            .filter_map(|actor| {
                let reach = distance(player.x, player.y, actor.x, actor.y);
                (reach <= 48).then_some((reach, actor.get_npc_wire_id()))
            })
            .min_by_key(|&(reach, _)| reach)?
            .1;
        Some(Self {
            npc,
            actor: player.id,
            map,
            area: canvas.load_map.area,
            epoch: canvas.server_events.epoch(),
            interaction: game.npc_interaction_revision,
            movement: game.manual_movement_revision,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GiaiDoan {
    Root,
    Bosses,
    Rows,
}

struct YeuCau {
    board: BangLich,
    stage: GiaiDoan,
    boss: usize,
    reply_npc: i16,
    expires: Instant,
    reply: Option<MenuDongNhan>,
}

#[derive(Default)]
pub(crate) struct DocLichBoss {
    selected: Vec<usize>,
    schedule: LichBoss,
    boss_index: usize,
    request: Option<YeuCau>,
    next_read: Option<Instant>,
    cached_day: Option<i64>,
    row_clocks: Vec<(boss::DongLichBoss, i64)>,
    exhausted_boss: Option<usize>,
    exhausted_retry: [Option<Instant>; DOUBAR_BOSSES.len()],
}

impl DocLichBoss {
    pub(crate) fn configure(&mut self, profile: &CauHinhFarm, now: Instant) {
        let selected: Vec<_> = (0..DOUBAR_BOSSES.len())
            .filter(|&boss| VaiTro::ALL.into_iter().any(|role| role.selects_boss(profile, boss)))
            .collect();
        if self.selected == selected {
            return;
        }
        self.schedule
            .rows
            .retain(|row| selected.contains(&row.boss));
        self.schedule
            .zone_checks
            .retain(|check| selected.contains(&check.boss));
        for &boss in &self.selected {
            if !selected.contains(&boss) {
                self.exhausted_retry[boss] = None;
            }
        }
        self.row_clocks
            .retain(|(row, _)| selected.contains(&row.boss));
        if self.schedule.rows.is_empty()
            || selected.iter().any(|boss| !self.selected.contains(boss))
        {
            self.cached_day = None;
        }
        self.selected = selected;
        self.request = None;
        self.exhausted_boss = None;
        self.boss_index = 0;
        self.next_read = Some(now + READ_DELAY);
        self.schedule.status = "Chờ đọc lịch Doubar".into();
    }

    pub(crate) fn report(&self) -> Option<&LichBoss> {
        (!self.selected.is_empty()).then_some(&self.schedule)
    }

    pub(crate) fn wants_reply(&self) -> bool {
        self.request.is_some()
    }

    pub(super) fn needs_travel(&self, now: Instant, clock: i64) -> bool {
        !self.selected.is_empty()
            && self.next_read.is_none_or(|at| now >= at)
            && (self.exhausted_boss.is_some() || self.cached_day != Some(vietnam_day(clock)))
    }

    pub(super) fn read_clock(&self, row: &boss::DongLichBoss) -> Option<i64> {
        self.row_clocks
            .iter()
            .find(|(cached, _)| cached == row)
            .map(|(_, clock)| *clock)
    }

    pub(super) fn record_check(&mut self, boss: usize, zone: u8, result: KetQuaDoBoss) {
        if let Some(check) = self
            .schedule
            .zone_checks
            .iter_mut()
            .find(|check| check.boss == boss && check.zone == zone)
        {
            check.result = result;
        } else {
            self.schedule
                .zone_checks
                .push(KiemTraKhuBoss { boss, zone, result });
        }
    }

    pub(super) fn refresh_exhausted(&mut self, boss: usize, now: Instant) -> bool {
        if self.request.is_some()
            || self.exhausted_boss.is_some()
            || !self.selected.contains(&boss)
            || self.exhausted_retry[boss].is_some_and(|at| now < at)
        {
            return false;
        }
        self.exhausted_boss = Some(boss);
        self.next_read = Some(now + READ_DELAY);
        self.schedule.status = format!("Đã hết lượt {} · chờ đọc lịch mới", DOUBAR_BOSSES[boss]);
        diagnostics::record(format_args!("boss schedule exhausted boss={boss}"));
        true
    }

    #[cfg(test)]
    pub(super) fn seed(&mut self, rows: Vec<boss::DongLichBoss>, now: Instant, clock: i64) {
        self.selected = (0..DOUBAR_BOSSES.len())
            .filter(|&boss| rows.iter().any(|row| row.boss == boss))
            .collect();
        self.row_clocks = rows.iter().cloned().map(|row| (row, clock)).collect();
        self.schedule.rows = rows;
        self.cached_day = (!self.schedule.rows.is_empty()).then(|| vietnam_day(clock));
        self.next_read = Some(now + REFRESH_INTERVAL);
    }

    pub(super) fn board_position(canvas: &KhungGame) -> Option<(i32, i32)> {
        let name = match canvas.load_map.id_map {
            1 | 93 => "doubar",
            33 | 67 => "alisama",
            _ => return None,
        };
        let player = &canvas.game.player.main;
        canvas
            .game
            .vec_players
            .iter()
            .filter(|actor| {
                actor.is_npc_actor()
                    && !actor.is_remove
                    && !actor.is_object_npc
                    && (folded(&actor.name) == name || folded(&actor.name_giaotiep) == name)
            })
            .min_by_key(|actor| distance(player.x, player.y, actor.x, actor.y))
            .map(|actor| (actor.x, actor.y))
    }

    pub(crate) fn capture(
        &mut self,
        canvas: &KhungGame,
        menu: &MenuDongNhan,
        now: Instant,
    ) -> bool {
        let Some(request) = self.request.as_mut() else {
            return false;
        };
        if request.reply.is_some()
            || now >= request.expires
            || BangLich::nearby(canvas) != Some(request.board)
            || !can_read(canvas, now)
        {
            return false;
        }
        let empty_reply = menu.options.is_empty()
            && (boss::name_index(&menu.title) == Some(request.boss)
                || (menu.npc_id == request.reply_npc
                    || menu.npc_id == i16::from(request.board.npc))
                    && (menu.title.trim().is_empty()
                        || matches!(
                            folded(&menu.title).as_str(),
                            "menu" | "boss" | "lich" | "lich boss" | "thong tin boss"
                        )));
        let missing = missing_schedule(menu, request.boss) || empty_reply;
        let belongs = match request.stage {
            GiaiDoan::Root => {
                menu.npc_id == i16::from(request.board.npc) && root_option(menu).is_some()
            }
            GiaiDoan::Bosses => known_bosses(menu) || missing,
            GiaiDoan::Rows => {
                menu.options
                    .iter()
                    .any(|label| boss::parse_row(label).is_some_and(|row| row.boss == request.boss))
                    || missing
            }
        };
        if belongs {
            request.reply = Some(menu.clone());
        }
        belongs
    }

    pub(super) fn update(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        let board = BangLich::nearby(canvas);
        if let Some(request) = self.request.take() {
            if board != Some(request.board) || !can_read(canvas, now) {
                self.finish(now, READ_DELAY, "Đang chờ đọc lại lịch boss");
                return false;
            }
            if let Some(menu) = request.reply {
                return self.handle_reply(
                    canvas,
                    request.board,
                    request.stage,
                    request.boss,
                    menu,
                    now,
                );
            }
            if now >= request.expires {
                self.finish(now, RETRY_INTERVAL, "Chưa nhận được lịch boss · sẽ thử lại");
                return false;
            }
            self.request = Some(request);
            return true;
        }
        if self.next_read.is_some_and(|at| now < at) {
            return false;
        }
        let Some(board) = board else {
            if self.needs_travel(now, current_time_millis()) {
                self.schedule.status = "Đến gần Doubar hoặc Alisama để đọc lịch".into();
            }
            return false;
        };
        if !can_read(canvas, now) {
            return false;
        }
        self.request_root(canvas, board, now)
    }

    fn request_root(&mut self, canvas: &mut KhungGame, board: BangLich, now: Instant) -> bool {
        let boss = self
            .exhausted_boss
            .unwrap_or(self.selected[self.boss_index]);
        let packet = GoiLenhGame::build_getlist_from_npc(board.npc);
        if !canvas.session.try_send_message(packet) {
            self.finish(
                now,
                RETRY_INTERVAL,
                "Chưa gửi được yêu cầu đọc lịch boss · sẽ thử lại",
            );
            return false;
        }
        self.schedule.status = format!("Đang đọc lịch {}", DOUBAR_BOSSES[boss]);
        self.request = Some(YeuCau {
            board,
            stage: GiaiDoan::Root,
            boss,
            reply_npc: i16::from(board.npc),
            expires: now + MENU_TIMEOUT,
            reply: None,
        });
        true
    }

    fn handle_reply(
        &mut self,
        canvas: &mut KhungGame,
        board: BangLich,
        stage: GiaiDoan,
        boss: usize,
        menu: MenuDongNhan,
        now: Instant,
    ) -> bool {
        let next = match stage {
            GiaiDoan::Root => root_option(&menu).map(|option| (option, GiaiDoan::Bosses)),
            GiaiDoan::Bosses => unique_option(&menu, |label| boss::name_index(label) == Some(boss))
                .map(|option| (option, GiaiDoan::Rows)),
            GiaiDoan::Rows => None,
        };
        if let Some((option, stage)) = next {
            let packet = GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, option);
            if canvas.session.try_send_message(packet) {
                self.request = Some(YeuCau {
                    board,
                    stage,
                    boss,
                    reply_npc: menu.npc_id,
                    expires: now + MENU_TIMEOUT,
                    reply: None,
                });
                return true;
            }
            self.finish(
                now,
                RETRY_INTERVAL,
                "Chưa gửi được yêu cầu đọc lịch boss · sẽ thử lại",
            );
            return false;
        }
        if matches!(stage, GiaiDoan::Bosses | GiaiDoan::Rows) {
            self.update_rows(boss, &menu, current_time_millis());
        }
        if self.exhausted_boss == Some(boss) {
            self.exhausted_boss = None;
            self.exhausted_retry[boss] = Some(now + REFRESH_INTERVAL);
            let name = DOUBAR_BOSSES[boss];
            let status = if self
                .schedule
                .rows
                .iter()
                .any(|row| row.boss == boss && row.time.is_empty())
            {
                format!("Đã đọc lại {name} · dò các khu thiếu giờ")
            } else if self.schedule.rows.iter().any(|row| row.boss == boss) {
                format!("Đã đọc lại lịch {name}")
            } else {
                format!("NPC chưa có lịch mới cho {name}")
            };
            self.finish(now, REFRESH_INTERVAL, &status);
            return false;
        }
        self.boss_index += 1;
        if self.boss_index < self.selected.len() {
            self.request_root(canvas, board, now)
        } else {
            self.cached_day =
                (!self.schedule.rows.is_empty()).then(|| vietnam_day(current_time_millis()));
            let status = if self.schedule.rows.is_empty() {
                "NPC chưa có lịch cho boss đã chọn"
            } else if self.schedule.rows.iter().any(|row| row.time.is_empty()) {
                "Đã đọc lịch boss · dò các khu thiếu giờ"
            } else {
                "Đã đọc lịch boss từ NPC"
            };
            diagnostics::record(format_args!(
                "boss schedule read rows={} selected={}",
                self.schedule.rows.len(),
                self.selected.len()
            ));
            self.finish(now, REFRESH_INTERVAL, status);
            false
        }
    }

    fn update_rows(&mut self, index: usize, menu: &MenuDongNhan, clock: i64) {
        let mut rows: Vec<_> = menu
            .options
            .iter()
            .filter_map(|label| boss::parse_row(label))
            .filter(|row| row.boss == index && boss::ZONES.contains(&row.zone))
            .collect();
        let known_map = boss::fixed_map(index).and_then(map_name);
        let from_reply = uniform_map(rows.iter().map(|row| row.map.as_str()));
        let previous = rows
            .is_empty()
            .then(|| {
                uniform_map(
                    self.schedule
                        .rows
                        .iter()
                        .filter(|row| row.boss == index)
                        .map(|row| row.map.as_str()),
                )
            })
            .flatten();
        // Keep the fixed-map schedules from Java. Bọ cạp and Quỷ một mắt
        // also patrol missing zones when other zones have a recorded time.
        let probe_missing =
            index != 10 && (rows.is_empty() || known_map.is_none() || matches!(index, 8 | 9));
        if let Some(map) = probe_missing
            .then(|| known_map.or(from_reply).or(previous))
            .flatten()
            .map(str::to_owned)
        {
            let probes: Vec<_> = boss::ZONES
                .filter(|zone| !rows.iter().any(|row| row.zone == *zone))
                .map(|zone| DongLichBoss {
                    boss: index,
                    time: String::new(),
                    zone,
                    map: map.clone(),
                })
                .collect();
            rows.extend(probes);
        }
        if rows.is_empty() {
            return;
        }
        rows.sort_by(|a, b| (a.zone, &a.time, &a.map).cmp(&(b.zone, &b.time, &b.map)));
        rows.dedup();
        let clocks: Vec<_> = rows
            .iter()
            .map(|row| {
                let old = self.read_clock(row).filter(|&old| {
                    vietnam_day(old) == vietnam_day(clock)
                        && (!row.time.is_empty()
                            || clock - old < REFRESH_INTERVAL.as_millis() as i64)
                });
                (row.clone(), old.unwrap_or(clock))
            })
            .collect();
        self.schedule.zone_checks.retain(|check| {
            check.boss != index
                || clocks.iter().any(|(row, time)| {
                    row.zone == check.zone
                        && self
                            .row_clocks
                            .iter()
                            .any(|(old, old_time)| old == row && old_time == time)
                })
        });
        self.row_clocks.retain(|(row, _)| row.boss != index);
        self.row_clocks.extend(clocks);
        self.schedule.rows.retain(|row| row.boss != index);
        self.schedule.rows.extend(rows);
        self.schedule
            .rows
            .sort_by(|a, b| (a.boss, a.zone, &a.time).cmp(&(b.boss, b.zone, &b.time)));
    }

    pub(super) fn interrupt(&mut self, now: Instant) {
        if self.request.is_some() {
            self.finish(now, READ_DELAY, "Đang chờ đọc lại lịch boss");
        }
    }

    pub(super) fn disconnected(&mut self, now: Instant) {
        if self.schedule.rows.is_empty() && self.request.is_none() && self.next_read.is_none() {
            return;
        }
        self.schedule.rows.clear();
        self.schedule.zone_checks.clear();
        self.cached_day = None;
        self.row_clocks.clear();
        self.exhausted_boss = None;
        self.exhausted_retry.fill(None);
        self.finish(now, READ_DELAY, "Chờ đọc lịch Doubar");
        self.next_read = None;
    }

    fn finish(&mut self, now: Instant, delay: Duration, status: &str) {
        self.request = None;
        self.boss_index = 0;
        self.next_read = Some(now + delay);
        self.schedule.status = status.into();
    }
}

fn can_read(canvas: &KhungGame, now: Instant) -> bool {
    let game = &canvas.game;
    let player = &game.player;
    world_controls_available(canvas)
        && !canvas.manual_area_open(now)
        && game.pending_npc_walk.is_none()
        && player.pos_trans_road.is_empty()
        && player.main.vx == 0
        && player.main.vy == 0
}

fn root_option(menu: &MenuDongNhan) -> Option<i8> {
    unique_option(menu, |label| folded(label) == "thong tin boss")
}

fn unique_option(menu: &MenuDongNhan, matches: impl Fn(&str) -> bool) -> Option<i8> {
    let mut options = menu
        .options
        .iter()
        .enumerate()
        .filter(|(_, option)| matches(option));
    let (index, _) = options.next()?;
    options
        .next()
        .is_none()
        .then(|| i8::try_from(index).ok())
        .flatten()
}

fn known_bosses(menu: &MenuDongNhan) -> bool {
    menu.options
        .iter()
        .any(|label| boss::name_index(label).is_some())
        && !menu
            .options
            .iter()
            .any(|label| boss::parse_row(label).is_some() || folded(label) == "thong tin boss")
}

fn uniform_map<'a>(mut names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let first = names.next()?;
    let expected = folded(first);
    names.all(|name| folded(name) == expected).then_some(first)
}

fn missing_schedule(menu: &MenuDongNhan, boss: usize) -> bool {
    let missing = |text: &str| {
        let normalized = folded(text);
        let text = normalized
            .trim_end_matches(|ch: char| ch.is_whitespace() || matches!(ch, '.' | '!' | '…'));
        matches!(
            text,
            "khong co thong tin boss"
                | "chua co thong tin boss"
                | "khong co lich boss"
                | "chua co lich boss"
                | "khong co boss"
                | "chua co boss"
                | "boss da xuat hien"
        ) || [" da xuat hien", " dang xuat hien", " con song"]
            .iter()
            .any(|suffix| {
                text.strip_suffix(suffix)
                    .is_some_and(|name| boss::name_index(name) == Some(boss))
            })
    };
    let close = |text: &str| matches!(folded(text).as_str(), "dong" | "quay lai" | "tro lai");
    (missing(&menu.title) || menu.options.iter().any(|text| missing(text)))
        && menu.options.iter().all(|text| missing(text) || close(text))
}
