use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use knight_client::boss::{self, KetQuaDoBoss, VaiTro, DongLichBoss, DOUBAR_BOSSES, HUNT_ENABLED};
use knight_client::managed::CauHinhFarm;

use crate::clib::m_system::current_time_millis;
use crate::clib::session_me::GoiTin;
use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::game_objects::main_object::{distance, AC_DIE, CAT_MONSTER};
use crate::map::load_map::{BanDo, T_MAP_NORMAL, T_MAP_SLOW, W_TILE};
use crate::net::phase3_service::GoiLenhGame;
use crate::net::phase4_service::GoiLenhPhu;
use crate::net::server_events::SuKienMayChu;
use crate::screen::game_screen::MucTieuNhiemVu;

use super::npc_request::{find_oda, select_oda_training, unique_option, YeuCauMenu, ViTriGame, MENU_WAIT, ROLE_SETTLE};
use super::{
    boat_destination, farm_portal_destinations, folded, static_farm_map_id, walk_farm_hop,
    world_controls_available, DocLichBoss, ClientTuDong,
};

const DAY_MS: i64 = 86_400_000;
const VN_OFFSET_MS: i64 = 7 * 3_600_000;
const ARRIVAL_GRACE_MS: i64 = 120_000;
const SPAWN_GRACE_MS: i64 = 300_000;
const TRAVEL_LIMIT: Duration = Duration::from_secs(180);
const ROLE_WAIT: Duration = Duration::from_secs(30);
const BOSS_HOLD_DISTANCE: i32 = 60;
const BOSS_RESUME_DISTANCE: i32 = BOSS_HOLD_DISTANCE + W_TILE / 2;
const BOSS_APPROACH_RADIUS: i32 = 48;
const MISSING_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
const MISSING_SAMPLE_MAX: Duration = Duration::from_secs(1);
const MISSING_CONFIRM_TIME: Duration = Duration::from_secs(15);
const MANUAL_CONTROL_WAIT: Duration = Duration::from_secs(8);
const WITCH: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
struct LuotBoss {
    boss: usize,
    area: u8,
    map: Option<i16>,
    spawn_at: i64,
    probe: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThanhToan {
    Ticket,
    Gems,
}

#[derive(Clone, Copy)]
enum Buoc {
    Role,
    Oda {
        npc: i16,
        request: YeuCauMenu,
    },
    RoleAck {
        revision: u64,
        until: Instant,
    },
    RoleSettle(Instant),
    Map,
    Candy {
        source: i16,
        until: Instant,
    },
    Zone,
    ZoneList(YeuCauMenu),
    ZoneWalk(ViTriGame),
    ZoneAck {
        request: YeuCauMenu,
        payment: Option<ThanhToan>,
        sent_choice: bool,
        confirmed: bool,
    },
    Find,
    Loot {
        until: Instant,
        site: ViTriGame,
        center: (i32, i32),
    },
    ReturnWitch {
        source: i16,
        scroll_wait: Option<Instant>,
        result: &'static str,
    },
}

struct MucTieu {
    id: i32,
    site: ViTriGame,
    cursor: u64,
    center: (i32, i32),
    holding: bool,
}

#[derive(Default)]
struct VangBoss {
    last_sample: Option<Instant>,
    observed: Duration,
}

impl VangBoss {
    fn sample(&mut self, now: Instant) -> bool {
        let last = self.last_sample.get_or_insert(now);
        let elapsed = now.saturating_duration_since(*last);
        if elapsed >= MISSING_SAMPLE_INTERVAL {
            *last = now;
            self.observed += elapsed.min(MISSING_SAMPLE_MAX);
        }
        self.observed >= MISSING_CONFIRM_TIME
    }
}

struct ViecSanBoss {
    event: LuotBoss,
    role: VaiTro,
    step: Buoc,
    until: Instant,
    wait_point_until: Option<Instant>,
    known_map: Option<i16>,
    target: Option<MucTieu>,
    absence: VangBoss,
    arrived: bool,
    entered_area: bool,
    village_confirmed: bool,
    temple_confirmed: bool,
    probe_points: Vec<(i32, i32)>,
}

enum KetQuaTacVu {
    Active(&'static str),
    Finished(&'static str),
    Reassign,
}

#[derive(Default)]
pub(super) struct SanBoss {
    job: Option<ViecSanBoss>,
    finished: Vec<(LuotBoss, bool)>,
    next_role: VaiTro,
    known_levels: [Option<i16>; 2],
    next_check: Option<Instant>,
    next_walk: Option<Instant>,
    next_town_trip: Option<Instant>,
    town_until: Option<Instant>,
    town_scroll: Option<(i16, Instant)>,
    movement: Option<(u64, (i32, i32))>,
    manual_revision: u64,
    manual_resume_at: Option<Instant>,
    npc_revision: u64,
    stone: bool,
    stone_leg: Option<(i16, i16, Instant)>,
    ran: bool,
    return_main: bool,
    return_wait: Option<(u64, Instant)>,
    pending_paid_map: Option<i16>,
}

impl SanBoss {
    pub(super) fn begin_tick(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
    ) {
        self.ran = false;
        if let Some(map) = self.pending_paid_map {
            if canvas.session.is_connected()
                && (canvas.paid_area_until_ms > current_time_millis()
                    || (canvas.load_map.id_map == map && canvas.load_map.area == 1))
            {
                self.pending_paid_map = None;
            }
        }
        if let Some(role) = canvas.local_role {
            let level = canvas.game.player.main.lv;
            self.known_levels[role_index(role)] = (level > 0).then_some(level);
        }
        let manual = canvas.game.manual_movement_revision;
        let npc = canvas.game.npc_interaction_revision;
        let manual_move = std::mem::replace(&mut self.manual_revision, manual) != manual;
        let manual_npc = std::mem::replace(&mut self.npc_revision, npc) != npc;
        let manual_area = canvas.manual_area_open(now);
        if !profile.enabled(HUNT_ENABLED) {
            if self.busy() {
                self.cancel(canvas);
            }
            self.return_main = false;
        } else if manual_move || manual_npc || manual_area {
            if self.job.as_ref().is_some_and(|job| matches!(job.step, Buoc::Find)) {
                // Keep the encounter while the user moves or checks the area
                // list. Farm must wait for the active hunt to release control.
                if manual_move {
                    self.movement = None;
                    self.manual_resume_at = Some(now + MANUAL_CONTROL_WAIT);
                } else {
                    self.stop_walk(canvas);
                }
                return;
            }
            if let Some(job) = &self.job {
                crate::clib::diagnostics::record(format_args!(
                    "boss yield boss={} zone={} spawn={} manual_move={} manual_npc={} manual_zone={}",
                    job.event.boss, job.event.area, job.event.spawn_at,
                    manual_move, manual_npc, manual_area,
                ));
            }
            // Keep ownership of sent requests until their outcome, but give the player control of movement.
            self.movement = None;
            self.cancel(canvas);
            self.next_check = Some(now + MANUAL_CONTROL_WAIT);
            self.town_until = None;
            self.next_town_trip = self.next_check;
        }
    }

    pub(super) fn end_tick(&mut self, canvas: &mut KhungGame) {
        if !self.ran && canvas.current_screen == LoaiManHinh::Game {
            self.stop_walk(canvas);
            if matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { .. })) {
                canvas.game.managed_quest_target = None;
            }
            if let Some(job) = &mut self.job {
                canvas.game.managed_boss_reading = true;
                job.absence = VangBoss::default();
                if matches!(job.step, Buoc::ZoneList(_) | Buoc::ZoneWalk(_)) {
                    canvas.discard_boss_area_request();
                    job.step = Buoc::Zone;
                }
            }
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some() || self.town_until.is_some()
    }

    pub(super) fn has_job(&self) -> bool {
        self.job.is_some()
    }

    pub(super) fn resume_after_death(&mut self, paused: Duration) {
        if let Some(job) = &mut self.job {
            super::shift_instant(&mut job.until, paused);
            super::extend_deadline(&mut job.wait_point_until, paused);
        }
    }

    pub(super) fn owns_stone(&self) -> bool {
        self.stone
    }

    pub(super) fn preserve_schedule(&self) -> bool {
        self.return_wait.is_some()
            || self
                .job
                .as_ref()
                .is_some_and(|job| matches!(job.step, Buoc::RoleAck { .. }))
    }

    pub(super) fn cancel(&mut self, canvas: &mut KhungGame) {
        if let Some(job) = self.job.take() {
            if let Buoc::Oda { npc, request } = job.step {
                if !canvas.captcha_active() {
                    request.close_owned_menu(canvas, npc);
                }
            }
            if matches!(
                job.step,
                Buoc::Oda { .. } | Buoc::RoleAck { .. } | Buoc::RoleSettle(_) | Buoc::Candy { .. } | Buoc::ZoneAck { .. }
            ) {
                self.finished.push((job.event, false));
            }
            canvas.discard_boss_area_request();
        }
        self.town_until = None;
        self.town_scroll = None;
        self.manual_resume_at = None;
        self.stop_walk(canvas);
        if std::mem::take(&mut self.stone) {
            canvas.farm_stone = Default::default();
        }
        self.stone_leg = None;
    }

    pub(super) fn update(
        &mut self,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
        clock: i64,
    ) -> bool {
        let profile = &client.launch.farm;
        if !profile.enabled(HUNT_ENABLED) || canvas.game.is_selling() {
            return false;
        }
        if canvas.local_role.is_none() {
            if self.has_job() {
                canvas.game.managed_boss_reading = true;
                client.farm_notice = "Săn Boss · chờ xác nhận nhân vật".into();
                return true;
            }
            return false;
        }
        if let Some((revision, until)) = self.return_wait {
            if canvas.local_role == Some(VaiTro::Main) && canvas.local_info_revision != revision {
                self.return_wait = None;
            } else if now < until {
                self.ran = true;
                canvas.game.managed_boss_reading = true;
                client.farm_notice = "Săn Boss · chờ Sư phụ đăng nhập lại".into();
                return true;
            } else {
                self.return_wait = None;
                client.move_notice = Some((
                    "Săn Boss · chưa xác nhận về Sư phụ".into(),
                    now + Duration::from_secs(10),
                ));
            }
        }
        if let Some(mut job) = self.job.take() {
            self.ran = true;
            if !job.role.accepts(profile, job.event.boss, job.event.area) {
                self.job = Some(job);
                self.cancel(canvas);
                client.invalidate_farm_route(canvas, now);
                return false;
            }
            canvas.game.managed_boss_reading = true;
            let result = self.run_job(client, canvas, &mut job, now, clock);
            let prefix = format!(
                "Săn Boss · {} · {} K{}",
                job.role.label(),
                DOUBAR_BOSSES[job.event.boss],
                job.event.area
            );
            return match result {
                KetQuaTacVu::Active(status) => {
                    client.farm_notice = format!("{prefix} · {status}");
                    self.job = Some(job);
                    true
                }
                KetQuaTacVu::Finished(status) => {
                    if job.event.boss == WITCH
                        && job.entered_area
                        && canvas.local_role == Some(job.role)
                        && job.known_map == Some(canvas.load_map.id_map)
                        && !matches!(job.step, Buoc::ReturnWitch { .. })
                    {
                        job.step = Buoc::ReturnWitch {
                            source: canvas.load_map.id_map,
                            scroll_wait: None,
                            result: status,
                        };
                        job.until = now + TRAVEL_LIMIT;
                        self.job = Some(job);
                        client.farm_notice = format!("{prefix} · về làng sau lượt Phù thủy");
                        return true;
                    }
                    if job.entered_area {
                        self.next_role = other_role(job.role);
                    }
                    self.return_main |=
                        job.role == VaiTro::Disciple && canvas.local_role == Some(VaiTro::Disciple);
                    self.finished.push((job.event, job.entered_area));
                    crate::clib::diagnostics::record(format_args!(
                        "boss finished boss={} zone={} spawn={} reason={status}",
                        job.event.boss, job.event.area, job.event.spawn_at,
                    ));
                    self.finish_job(client, canvas, now, format!("{prefix} · {status}"));
                    false
                }
                KetQuaTacVu::Reassign => {
                    self.finish_job(
                        client,
                        canvas,
                        now,
                        format!("{prefix} · khu không phù hợp cấp Đệ tử/Sư phụ"),
                    );
                    false
                }
            };
        }
        if canvas.boss_schedule.wants_reply() {
            return false;
        }
        if self.next_check.is_none_or(|check| now >= check) && world_controls_available(canvas) {
            self.next_check = Some(now + Duration::from_secs(1));
            self.finished
                .retain(|(occurrence, _)| clock - occurrence.spawn_at <= DAY_MS);
            if let Some((event, role)) = self.next_event(client, canvas, clock) {
                self.stop_walk(canvas);
                client.invalidate_farm_route(canvas, now);
                canvas.game.managed_farm_anchor = None;
                canvas.game.cancel_managed_walk();
                canvas.farm_stone = Default::default();
                self.stone = false;
                self.stone_leg = None;
                crate::clib::diagnostics::record(format_args!(
                    "boss depart boss={} zone={} spawn={} from={} to={:?}",
                    event.boss, event.area, event.spawn_at, canvas.load_map.id_map, event.map,
                ));
                self.town_until = None;
                self.town_scroll = None;
                self.job = Some(ViecSanBoss {
                    event,
                    role,
                    step: Buoc::Role,
                    until: now + TRAVEL_LIMIT,
                    wait_point_until: None,
                    known_map: event.map,
                    target: None,
                    absence: VangBoss::default(),
                    arrived: false,
                    entered_area: false,
                    village_confirmed: false,
                    temple_confirmed: false,
                    probe_points: Vec::new(),
                });
                return self.update(client, canvas, now, clock);
            }
            self.queue_exhausted_schedule(client, canvas, now, clock);
            if std::mem::take(&mut self.return_main) && canvas.local_role == Some(VaiTro::Disciple)
                && !profile.farms_as_disciple()
            {
                let revision = canvas.local_info_revision;
                if canvas.relog_to_boss_main() {
                    self.return_wait = Some((revision, now + ROLE_WAIT));
                    self.ran = true;
                    client.farm_notice = "Săn Boss · về Sư phụ sau lượt Đệ tử".into();
                    return true;
                }
                client.move_notice = Some((
                    "Săn Boss · chưa đăng nhập lại được cùng slot".into(),
                    now + Duration::from_secs(10),
                ));
            }
        }
        self.go_read_schedule(client, canvas, now, clock)
    }

    fn finish_job(
        &mut self,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
        status: String,
    ) {
        self.cancel(canvas);
        canvas.discard_boss_area_request();
        canvas.game.managed_boss_reading = false;
        client.invalidate_farm_route(canvas, now);
        client.move_notice = Some((status, now + Duration::from_secs(10)));
    }

    fn next_event(
        &self,
        client: &ClientTuDong,
        canvas: &KhungGame,
        clock: i64,
    ) -> Option<(LuotBoss, VaiTro)> {
        let profile = &client.launch.farm;
        let live = canvas.local_role?;
        let priority = profile
            .number("boss_priority", 0)
            .checked_sub(1)
            .and_then(|i| usize::try_from(i).ok());
        let role_order = self.preferred_role(profile);
        canvas
            .boss_schedule
            .report()?
            .rows
            .iter()
            .filter_map(|row| {
                let (event, role) = self.eligible_event(client, canvas, row, role_order, clock)?;
                if (!event.probe && clock > event.spawn_at + ARRIVAL_GRACE_MS)
                    || self.finished.iter().any(|(finished, _)| *finished == event)
                {
                    return None;
                }
                let lead = route_lead(canvas, event) + if role != live { 70_000 } else { 0 };
                (clock >= event.spawn_at - lead.min(300_000)).then_some((event, role))
            })
            .min_by_key(|(event, role)| {
                (
                    priority != Some(event.boss),
                    profile.number("boss_role_priority", 0) != 0 && *role != role_order,
                    event.probe,
                    event.spawn_at,
                    event.area,
                    event.boss,
                )
            })
    }

    fn queue_exhausted_schedule(&self, client: &ClientTuDong, canvas: &mut KhungGame, now: Instant, clock: i64) {
        let Some(schedule) = canvas.boss_schedule.report() else { return };
        let role_order = self.preferred_role(&client.launch.farm);
        let mut exhausted = [None; DOUBAR_BOSSES.len()];
        for row in &schedule.rows {
            if let Some((event, _)) = self.eligible_event(client, canvas, row, role_order, clock) {
                let complete = !event.probe && clock > event.spawn_at + ARRIVAL_GRACE_MS
                    || self.finished.iter().any(|&(finished, checked)| checked && finished == event);
                let boss = &mut exhausted[event.boss];
                *boss = Some(boss.unwrap_or(true) && complete);
            }
        }
        for (boss, state) in exhausted.into_iter().enumerate() {
            if state == Some(true) && canvas.boss_schedule.refresh_exhausted(boss, now) {
                break;
            }
        }
    }

    fn preferred_role(&self, profile: &CauHinhFarm) -> VaiTro {
        match profile.number("boss_role_priority", 0) {
            1 => VaiTro::Main,
            2 => VaiTro::Disciple,
            _ => self.next_role,
        }
    }

    fn eligible_event(&self, client: &ClientTuDong, canvas: &KhungGame, row: &DongLichBoss,
        role_order: VaiTro, clock: i64) -> Option<(LuotBoss, VaiTro)>
    {
        let read_at = canvas.boss_schedule.read_clock(row).unwrap_or(clock);
        let probe = row.time.is_empty();
        let event = LuotBoss {
            boss: row.boss,
            area: row.zone,
            map: event_map(client, canvas, row),
            spawn_at: if probe { read_at } else { spawn_date(row, read_at)? },
            probe,
        };
        if event.map.is_none() && event.boss != WITCH {
            return None;
        }
        [role_order, other_role(role_order)].into_iter().find(|&role| {
            role.accepts(&client.launch.farm, event.boss, event.area) && self.level_allows(role, event)
        }).map(|role| (event, role))
    }

    fn level_allows(&self, role: VaiTro, event: LuotBoss) -> bool {
        event.boss != WITCH
            || self.known_levels[role_index(role)]
                .is_none_or(|level| witch_zone(level) == event.area)
    }

    fn run_job(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        job: &mut ViecSanBoss,
        now: Instant,
        clock: i64,
    ) -> KetQuaTacVu {
        if !matches!(
            job.step,
            Buoc::Role | Buoc::Oda { .. } | Buoc::RoleAck { .. }
        ) && canvas.local_role != Some(job.role)
        {
            return KetQuaTacVu::Finished("vai nhân vật đã thay đổi");
        }
        match job.step {
            Buoc::Role | Buoc::Oda { .. } | Buoc::RoleAck { .. } | Buoc::RoleSettle(_) => {
                self.prepare_role(client, canvas, job, now)
            }
            Buoc::Map | Buoc::Candy { .. } => self.go_to_map(client, canvas, job, now),
            Buoc::Zone | Buoc::ZoneList(_) | Buoc::ZoneWalk(_) | Buoc::ZoneAck { .. } => {
                self.enter_area(client, canvas, job, now)
            }
            Buoc::Find => self.find_and_fight(canvas, job, now, clock),
            Buoc::Loot {
                until,
                site,
                center,
            } => {
                if now >= until || ViTriGame::current(canvas) != site {
                    return KetQuaTacVu::Finished("đã xác nhận boss chết");
                }
                canvas.game.managed_boss_loot = Some(center);
                KetQuaTacVu::Active("nhặt đồ sau khi boss chết")
            }
            Buoc::ReturnWitch {
                source,
                scroll_wait,
                result,
            } => {
                if canvas.load_map.id_map != source
                    && (town_anchor(canvas.load_map.id_map).is_some() || canvas.game.is_map_lang)
                {
                    return KetQuaTacVu::Finished(result);
                }
                if now >= job.until {
                    return KetQuaTacVu::Finished("đã xong lượt Phù thủy, chưa về được làng");
                }
                if clear_to_act(canvas, now) && idle(canvas) {
                    if scroll_wait.is_none() && use_bag_item(canvas, |item| item.id == 142) {
                        job.step = Buoc::ReturnWitch {
                            source,
                            scroll_wait: Some(now + MENU_WAIT),
                            result,
                        };
                    } else if scroll_wait.is_none_or(|until| now >= until) {
                        self.walk_map(client, canvas, 1, true, now);
                    }
                }
                KetQuaTacVu::Active("về làng sau lượt Phù thủy")
            }
        }
    }

    fn prepare_role(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        job: &mut ViecSanBoss,
        now: Instant,
    ) -> KetQuaTacVu {
        let ready = canvas.local_role == Some(job.role);
        match job.step {
            Buoc::RoleAck { revision, until }
                if !ready || revision == canvas.local_info_revision =>
            {
                return if now >= until {
                    KetQuaTacVu::Finished("chưa có xác nhận đổi vai")
                } else {
                    KetQuaTacVu::Active("chờ máy chủ xác nhận đổi vai")
                };
            }
            Buoc::RoleAck { .. } if job.role == VaiTro::Disciple => {
                job.step = Buoc::RoleSettle(now + ROLE_SETTLE);
                return KetQuaTacVu::Active("đã đổi vai, chờ nhân vật ổn định");
            }
            Buoc::RoleSettle(until) if now < until => {
                return KetQuaTacVu::Active("đã đổi vai, chờ nhân vật ổn định");
            }
            _ if ready => {
                self.return_main |= job.role == VaiTro::Disciple;
                if !self.level_allows(job.role, job.event) {
                    return KetQuaTacVu::Reassign;
                }
                job.step = Buoc::Map;
                job.until = now + TRAVEL_LIMIT;
                return self.go_to_map(client, canvas, job, now);
            }
            _ => {}
        }
        if now >= job.until {
            return KetQuaTacVu::Finished("quá thời gian chuẩn bị vai");
        }
        if let Buoc::Oda { npc, request } = job.step {
            if request.site != ViTriGame::current(canvas) || now >= request.until {
                request.close_owned_menu(canvas, npc);
                return KetQuaTacVu::Finished("chưa nhận được menu Mrs Oda");
            }
            match select_oda_training(canvas, request, npc) {
                None => return KetQuaTacVu::Active("chờ menu Mrs Oda"),
                Some(Err(reason)) => return KetQuaTacVu::Finished(reason),
                Some(Ok(())) => {}
            }
            job.step = Buoc::RoleAck {
                revision: canvas.local_info_revision,
                until: now + ROLE_WAIT,
            };
            return KetQuaTacVu::Active("đã chọn Luyện đệ tử, chờ máy chủ cập nhật vai");
        }
        if !clear_to_act(canvas, now) {
            return KetQuaTacVu::Active("chờ cửa sổ game");
        }
        if job.role == VaiTro::Main {
            let revision = canvas.local_info_revision;
            if !canvas.relog_to_boss_main() {
                return KetQuaTacVu::Finished("chưa đăng nhập lại được cùng slot");
            }
            self.stop_walk(canvas);
            job.step = Buoc::RoleAck {
                revision,
                until: now + ROLE_WAIT,
            };
            return KetQuaTacVu::Active("đăng nhập lại Sư phụ");
        }
        if canvas.load_map.id_map != 1 {
            self.walk_map(client, canvas, 1, true, now);
            return KetQuaTacVu::Active("về Làng Sói Trắng gặp Mrs Oda");
        }
        let oda = find_oda(canvas);
        let point = oda.map_or((756, 202), |(_, point)| point);
        if gap(canvas, point) > 36 {
            self.walk_point(canvas, point, 32, now);
        } else if let Some((npc, _)) = oda.filter(|_| idle(canvas)) {
            let request = YeuCauMenu::new(canvas, now);
            if canvas
                .session
                .try_send_message(GoiLenhGame::build_getlist_from_npc(npc))
            {
                job.step = Buoc::Oda {
                    npc: i16::from(npc),
                    request,
                };
            }
        }
        KetQuaTacVu::Active("tới Mrs Oda để chuyển Đệ tử")
    }

    fn go_to_map(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        job: &mut ViecSanBoss,
        now: Instant,
    ) -> KetQuaTacVu {
        let here = canvas.load_map.id_map;
        if job.known_map == Some(here) {
            self.stop_walk(canvas);
            self.stone = false;
            job.step = Buoc::Zone;
            job.until = now + Duration::from_secs(90);
            return KetQuaTacVu::Active("đã tới map boss");
        }
        if now >= job.until {
            return KetQuaTacVu::Finished("không tới được map boss");
        }
        if let Buoc::Candy { source, until } = job.step {
            if here != source {
                if job.known_map.is_none() && !canvas.game.is_map_lang {
                    job.known_map = Some(here);
                    job.step = Buoc::Map;
                } else {
                    return KetQuaTacVu::Finished("map sau Kẹo ma khác lịch");
                }
            } else if now >= until {
                return KetQuaTacVu::Finished("chưa xác nhận Kẹo ma chuyển map");
            }
            return KetQuaTacVu::Active("chờ Kẹo ma chuyển map");
        }
        if !clear_to_act(canvas, now) {
            return KetQuaTacVu::Active("chờ cửa sổ game");
        }
        if job.event.boss == WITCH {
            if job.known_map.is_none() && visible_boss(canvas, WITCH, None).is_some() {
                job.known_map = Some(here);
                return KetQuaTacVu::Active("đã thấy Phù thủy bóng đêm");
            }
            if !idle(canvas) {
                return KetQuaTacVu::Active("chờ dừng di chuyển trước khi dùng Kẹo ma");
            }
            return match use_bag_item(canvas, |item| {
                folded(&item.item_name).trim_end_matches(" [khoa]") == "keo ma"
            }) {
                true => {
                    job.step = Buoc::Candy {
                        source: here,
                        until: now + ROLE_WAIT,
                    };
                    KetQuaTacVu::Active("đã dùng Kẹo ma")
                }
                false => KetQuaTacVu::Finished("chưa dùng được Kẹo ma vào map Phù thủy"),
            };
        }
        if let Some(destination) = job.known_map {
            // Finish the walk from the Ancient Temple instead of taking a stone from there.
            let (next, use_stone) = if job.event.boss == 9 {
                job.village_confirmed |= here == 1;
                job.temple_confirmed |= here == 16;
                if job.temple_confirmed {
                    (destination, false)
                } else if job.village_confirmed {
                    (16, true)
                } else {
                    (1, true)
                }
            } else {
                (destination, true)
            };
            if let Some(status) = self.walk_map(client, canvas, next, use_stone, now) {
                return KetQuaTacVu::Active(status);
            }
        }
        KetQuaTacVu::Active("đang đi tới map boss")
    }

    fn enter_area(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        job: &mut ViecSanBoss,
        now: Instant,
    ) -> KetQuaTacVu {
        let site = ViTriGame::current(canvas);
        let area = (job.event.area - 1) as i8;
        if job.known_map != Some(site.map) {
            if matches!(job.step, Buoc::ZoneAck { .. }) {
                return KetQuaTacVu::Finished("đã rời map khi chờ đổi khu");
            }
            canvas.discard_boss_area_request();
            job.step = Buoc::Map;
            job.until = now + TRAVEL_LIMIT;
            return KetQuaTacVu::Active("đang quay lại map boss");
        }
        if site.area == area {
            canvas.discard_boss_area_request();
            self.stop_walk(canvas);
            job.step = Buoc::Find;
            job.until = now + Duration::from_secs(120);
            job.wait_point_until = Some(now + Duration::from_secs(60));
            job.absence = VangBoss::default();
            job.entered_area = true;
            if job.event.probe {
                job.probe_points = probe_points(&canvas.load_map);
            }
            return KetQuaTacVu::Active("đã vào đúng khu");
        }
        if now >= job.until {
            return KetQuaTacVu::Finished("chưa vào được khu theo lịch");
        }
        match job.step {
            Buoc::Zone => {
                if clear_to_act(canvas, now) && canvas.request_boss_area_list(now) {
                    job.step = Buoc::ZoneList(YeuCauMenu::new(canvas, now));
                }
                KetQuaTacVu::Active("lấy danh sách khu")
            }
            Buoc::ZoneList(request) => {
                if request.site != site || now >= request.until {
                    return KetQuaTacVu::Finished("chưa nhận danh sách khu");
                }
                if let Some(list) = canvas.boss_area_reply.take() {
                    if !list
                        .get(area as usize)
                        .is_some_and(|&status| status >= 0 || area == 1)
                    {
                        return KetQuaTacVu::Finished("khu đã chọn chưa khả dụng");
                    }
                    job.step = Buoc::ZoneWalk(site);
                }
                KetQuaTacVu::Active("chờ danh sách khu")
            }
            Buoc::ZoneWalk(previous) => {
                if previous != site {
                    return KetQuaTacVu::Finished("đã đổi khu trong lúc chờ");
                }
                if !clear_to_act(canvas, now) {
                    return KetQuaTacVu::Active("chờ đóng menu trước khi đổi khu");
                }
                let sign = if job.event.boss == WITCH {
                    Some((1110, 288))
                } else {
                    canvas.game.nearest_area_sign()
                };
                if let Some(point) = sign.filter(|&point| gap(canvas, point) > 48) {
                    self.walk_point(canvas, point, 40, now);
                    return KetQuaTacVu::Active("đi tới bảng Khu");
                }
                if !idle(canvas) {
                    return KetQuaTacVu::Active("chờ dừng di chuyển trước khi đổi khu");
                }
                let needs_payment = area == 1
                    && job.event.boss != WITCH
                    && canvas.paid_area_until_ms <= current_time_millis();
                let payment = if needs_payment {
                    if self.pending_paid_map.is_some() {
                        return KetQuaTacVu::Finished("lượt vào Khu 2 trước chưa được xác nhận");
                    }
                    let available =
                        choose_payment(canvas, client.launch.farm.number("boss_zone2_payment", 0));
                    let Some(available) = available else {
                        return KetQuaTacVu::Finished("thiếu vé Tyche hoặc 5 ngọc theo cài đặt");
                    };
                    Some(available)
                } else {
                    None
                };
                let request = YeuCauMenu::new(canvas, now);
                if canvas
                    .session
                    .try_send_message(GoiLenhPhu::build_change_area(area))
                {
                    if needs_payment {
                        self.pending_paid_map = Some(site.map);
                    }
                    job.step = Buoc::ZoneAck {
                        request,
                        payment,
                        sent_choice: false,
                        confirmed: false,
                    };
                }
                KetQuaTacVu::Active("đã gửi đổi khu, chờ xác nhận")
            }
            Buoc::ZoneAck {
                request,
                payment,
                sent_choice,
                confirmed,
            } => {
                if request.site != site || now >= request.until {
                    return KetQuaTacVu::Finished("chưa xác nhận đổi khu");
                }
                let Some(payment) = payment else {
                    return KetQuaTacVu::Active("chờ máy chủ xác nhận khu");
                };
                if canvas.game.tab_screen.is_show || canvas.game.msg_chat.is_show {
                    return KetQuaTacVu::Active("chờ đóng cửa sổ game");
                }
                if !sent_choice {
                    let menu = canvas.game.pending_dynamic_menu.as_ref().filter(|menu| {
                        request.menu_is_fresh(canvas, menu.npc_id, menu.menu_id)
                            && (khu_two(&folded(&menu.title)) || paired_payment_menu(&menu.options))
                    });
                    if let Some(menu) = menu {
                        let Some(choice) = unique_option(&menu.options, |label| {
                            payment_text(label) == Some(payment)
                        }) else {
                            return KetQuaTacVu::Finished("menu Khu 2 thiếu cách vào đã chọn");
                        };
                        if !can_pay(canvas, payment) {
                            return KetQuaTacVu::Finished("thiếu vé hoặc ngọc khi vào Khu 2");
                        }
                        let next = YeuCauMenu::new(canvas, now);
                        if canvas
                            .session
                            .try_send_message(GoiLenhGame::build_dynamic_menu(
                                menu.npc_id,
                                menu.menu_id,
                                choice,
                            ))
                        {
                            canvas.menu2.do_close_menu();
                            canvas.game.pending_dynamic_menu = None;
                            job.step = Buoc::ZoneAck {
                                request: next,
                                payment: Some(payment),
                                sent_choice: true,
                                confirmed: false,
                            };
                        }
                        return KetQuaTacVu::Active("đã chọn cách vào Khu 2");
                    }
                }
                if !confirmed {
                    if let Some((id, kind)) = owned_confirmation(canvas, request, payment) {
                        if !can_pay(canvas, payment) {
                            return KetQuaTacVu::Finished("thiếu vé hoặc ngọc trước xác nhận Khu 2");
                        }
                        let mut packet = GoiTin::new_out(-32);
                        packet.write_short(id);
                        packet.write_byte(kind);
                        packet.write_byte(1);
                        if canvas.session.try_send_message(packet) {
                            canvas.current_dialog = None;
                            job.step = Buoc::ZoneAck {
                                request: YeuCauMenu::new(canvas, now),
                                payment: Some(payment),
                                sent_choice: true,
                                confirmed: true,
                            };
                        }
                    }
                }
                KetQuaTacVu::Active("chờ xác nhận Khu 2")
            }
            _ => unreachable!(),
        }
    }

    fn find_and_fight(
        &mut self,
        canvas: &mut KhungGame,
        job: &mut ViecSanBoss,
        now: Instant,
        clock: i64,
    ) -> KetQuaTacVu {
        let site = ViTriGame::current(canvas);
        if job.known_map != Some(site.map) || site.area + 1 != job.event.area as i8 {
            crate::clib::diagnostics::record(format_args!(
                "boss world changed expected_map={:?} expected_zone={} map={} zone={} target={:?} route_end={:?}",
                job.known_map, job.event.area, site.map, site.area + 1,
                job.target.as_ref().map(|target| target.id), self.movement.map(|(_, end)| end),
            ));
            self.stop_walk(canvas);
            self.next_walk = None;
            self.manual_resume_at = None;
            job.target = None;
            job.arrived = false;
            job.absence = VangBoss::default();
            job.step = Buoc::Map;
            job.until = now + TRAVEL_LIMIT;
            return KetQuaTacVu::Active("rời map hoặc khu, kiểm tra lại đường đi");
        }
        if let Some(target) = job.target.as_ref().filter(|target| target.site.same_world(site)) {
            let died = canvas
                .server_events
                .since(target.cursor)
                .any(|event| matches!(event, SuKienMayChu::MonsterDied(id) if *id == target.id))
                || canvas.game.vec_players.iter().any(|actor| {
                    actor.type_object == CAT_MONSTER
                        && actor.id == target.id
                        && boss::name_index(&actor.name) == Some(job.event.boss)
                        && (actor.action == AC_DIE || actor.is_die)
                });
            if died {
                canvas.boss_schedule.record_check(job.event.boss, job.event.area, KetQuaDoBoss::Defeated);
                self.stop_walk(canvas);
                job.step = Buoc::Loot {
                    until: now + Duration::from_secs(3),
                    site,
                    center: target.center,
                };
                canvas.game.managed_boss_loot = Some(target.center);
                return KetQuaTacVu::Active("đã xác nhận boss chết, nhặt đồ");
            }
        }
        if self.manual_resume_at.is_some_and(|at| now < at || !idle(canvas)) {
            job.absence = VangBoss::default();
            return KetQuaTacVu::Active("chờ di chuyển thủ công");
        }
        self.manual_resume_at = None;
        if !clear_to_act(canvas, now) {
            job.absence = VangBoss::default();
            self.stop_walk(canvas);
            return KetQuaTacVu::Active("tạm chờ cửa sổ game");
        }
        if let Some((id, center)) = visible_boss(
            canvas,
            job.event.boss,
            job.target.as_ref().map(|target| target.id),
        ) {
            canvas.boss_schedule.record_check(job.event.boss, job.event.area, KetQuaDoBoss::Alive);
            let distance = gap(canvas, center);
            let same_target = job.target.as_ref().is_some_and(|target| target.id == id && target.site.same_world(site));
            if !same_target {
                self.stop_walk(canvas);
                self.next_walk = None;
                job.target = Some(MucTieu {
                    id, site, cursor: canvas.server_events.cursor(), center, holding: false,
                });
                canvas.game.last_boss_attack_logged = None;
                canvas.game.last_boss_reply_logged = None;
                crate::clib::diagnostics::record(format_args!(
                    "boss target lock id={id} distance={distance} hold={BOSS_HOLD_DISTANCE}"
                ));
            }
            job.arrived = true;
            job.absence = VangBoss::default();
            let target = job.target.as_mut().unwrap();
            target.center = center;
            // A small movement by the boss at the edge of the hold range should not restart pursuit.
            target.holding = distance <= BOSS_HOLD_DISTANCE
                || (target.holding && distance <= BOSS_RESUME_DISTANCE);
            if target.holding {
                self.stop_walk(canvas);
            } else {
                if self.movement.is_some_and(|(epoch, end)| {
                    epoch == site.epoch && !idle(canvas)
                        && gap_from(end, center) >= distance + W_TILE
                }) {
                    crate::clib::diagnostics::record(format_args!(
                        "boss approach discarded target={id} at={center:?} gap={distance} route_end={:?}",
                        self.movement.map(|(_, end)| end),
                    ));
                    self.stop_walk(canvas);
                }
                if self.walk_encounter_point(canvas, center, BOSS_APPROACH_RADIUS, now) {
                    crate::clib::diagnostics::record(format_args!(
                        "boss approach target={id} at={center:?} gap={distance} route_end={:?}",
                        self.movement.map(|(_, end)| end),
                    ));
                }
            }
            canvas.game.managed_quest_target = Some(MucTieuNhiemVu::Boss { index: job.event.boss, id });
            canvas.game.obj_focus = Some((id, CAT_MONSTER));
            canvas.game.try_boss_attack(&canvas.session);
            return KetQuaTacVu::Active(if target.holding { "đang săn mục tiêu" } else { "tiếp cận boss" });
        }
        if job.arrived {
            // Count observations in the current room. A paused client can miss seconds of updates.
            if job.absence.sample(now) {
                canvas.boss_schedule.record_check(job.event.boss, job.event.area, KetQuaDoBoss::NotSeen);
                return KetQuaTacVu::Finished("mất dấu, chưa xác nhận boss chết");
            }
        } else if job.event.probe {
            if now >= job.until {
                canvas.boss_schedule.record_check(job.event.boss, job.event.area, KetQuaDoBoss::NotSeen);
                return KetQuaTacVu::Finished("đã kiểm tra khu · chưa thấy boss");
            }
            self.advance_probe(canvas, job, now);
            return KetQuaTacVu::Active("đang kiểm tra boss trong khu");
        } else if now >= job.until && clock >= job.event.spawn_at + SPAWN_GRACE_MS {
            canvas.boss_schedule.record_check(job.event.boss, job.event.area, KetQuaDoBoss::NotSeen);
            return KetQuaTacVu::Finished("quá giờ, chưa thấy boss");
        }
        let point = match job.event.boss {
            3 => Some((192, 1032)),
            WITCH => Some((668, 372)),
            _ => None,
        };
        if let Some(point) = point.filter(|&point| {
            !job.arrived
                && job.wait_point_until.is_some_and(|until| now < until)
                && gap(canvas, point) > 12
        }) {
            self.walk_encounter_point(canvas, point, 12, now);
            return KetQuaTacVu::Active("đi tới điểm chờ boss");
        }
        self.stop_walk(canvas);
        KetQuaTacVu::Active(if job.arrived {
            "mất dấu, đang chờ thấy lại boss"
        } else {
            "đứng chờ boss xuất hiện"
        })
    }

    fn advance_probe(&mut self, canvas: &mut KhungGame, job: &mut ViecSanBoss, now: Instant) {
        if job.probe_points.is_empty() || !self.can_walk(canvas, now) {
            return;
        }
        let next = job.probe_points.iter().enumerate()
            .min_by_key(|(_, point)| gap(canvas, **point))
            .map(|(index, _)| index).unwrap();
        let point = job.probe_points.swap_remove(next);
        if gap(canvas, point) > W_TILE
            && canvas.game.walk_to_managed_boss_position(&canvas.load_map, point, W_TILE).is_ok()
        {
            self.remember_walk(canvas);
        }
    }

    fn go_read_schedule(
        &mut self,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
        clock: i64,
    ) -> bool {
        if !canvas.boss_schedule.needs_travel(now, clock) || self.next_town_trip.is_some_and(|at| now < at) {
            self.town_until = None;
            return false;
        }
        let profile = &client.launch.farm;
        let enabled = VaiTro::ALL.into_iter().any(|role| {
            (0..DOUBAR_BOSSES.len()).any(|index| {
                boss::ZONES
                    .into_iter()
                    .any(|area| role.accepts(profile, index, area))
            })
        });
        if !enabled {
            self.town_until = None;
            return false;
        }
        if !clear_to_act(canvas, now) {
            return false;
        }
        let map = canvas.load_map.id_map;
        let anchor = town_anchor(map);
        let position = DocLichBoss::board_position(canvas);
        if position.is_some_and(|point| gap(canvas, point) <= 48) {
            self.stop_walk(canvas);
            self.town_until = None;
            self.town_scroll = None;
            self.stone = false;
            return false;
        }
        let until = *self.town_until.get_or_insert(now + TRAVEL_LIMIT);
        if now >= until {
            self.cancel(canvas);
            self.next_town_trip = Some(now + Duration::from_secs(60));
            client.move_notice = Some((
                "Săn Boss · chưa tới được NPC đọc lịch".into(),
                now + Duration::from_secs(10),
            ));
            return false;
        }
        self.ran = true;
        canvas.game.managed_boss_reading = true;
        client.farm_notice = "Săn Boss · đang tới Doubar hoặc Alisama để đọc lịch".into();
        if let Some(point) = position.or(anchor) {
            self.walk_point(canvas, point, 32, now);
        } else {
            if self.town_scroll.is_none()
                && idle(canvas)
                && use_bag_item(canvas, |item| item.id == 142)
            {
                self.town_scroll = Some((map, now + MENU_WAIT));
            }
            if !self
                .town_scroll
                .is_some_and(|(from, until)| from == map && now < until)
            {
                self.walk_map(client, canvas, 1, true, now);
            }
        }
        true
    }

    fn walk_point(
        &mut self,
        canvas: &mut KhungGame,
        point: (i32, i32),
        radius: i32,
        now: Instant,
    ) -> bool {
        if !self.can_walk(canvas, now) {
            return false;
        }
        if canvas
            .game
            .walk_to_managed_farm_position(&canvas.load_map, point, radius)
            .is_ok()
        {
            self.remember_walk(canvas);
            return true;
        }
        false
    }

    fn walk_encounter_point(
        &mut self,
        canvas: &mut KhungGame,
        point: (i32, i32),
        radius: i32,
        now: Instant,
    ) -> bool {
        if !self.can_walk(canvas, now)
            || canvas.game.walk_to_managed_boss_position(&canvas.load_map, point, radius).is_err()
        {
            return false;
        }
        self.remember_walk(canvas);
        true
    }

    fn walk_map(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        destination: i16,
        use_stone: bool,
        now: Instant,
    ) -> Option<&'static str> {
        if self.stone {
            if let Some(status) = canvas.farm_stone.waiting(now) {
                return status.strip_prefix("Farm · ");
            }
        }
        if !self.can_walk(canvas, now) {
            return None;
        }
        let name = client.farm_map_name(canvas, destination)?;
        let source = canvas.load_map.id_map;
        if self.stone_leg.is_none_or(|(from, to, _)| (from, to) != (source, destination)) {
            self.stone_leg = Some((source, destination, now));
        }
        if use_stone && canvas.farm_stone.can_attempt(&canvas.game) {
            let mut destinations = client.farm_stone_destinations(canvas, Some(destination), &name);
            if let Some(hub) = preferred_boss_stone_hub(source, destination)
                .and_then(|hub| client.farm_map_name(canvas, hub))
            {
                let label = super::farm_stone::destination_label(&hub);
                if let Some(index) = destinations.iter().position(|other| *other == label).filter(|&idx| idx > 1) {
                    destinations[1..=index].rotate_right(1);
                }
            }
            // Kho Báu has separate stones for the western and eastern travel networks.
            let preferred = (source == 33)
                .then_some(if boss_travel_region(destination) == 1 { 10 } else { 33 });
            if let Some(status) = canvas
                .farm_stone
                .approach_preferred(
                    &mut canvas.game,
                    &canvas.load_map,
                    &canvas.session,
                    destinations,
                    preferred,
                    now,
                )
            {
                self.stone = true;
                self.remember_walk(canvas);
                return status.strip_prefix("Farm · ");
            }
        }
        if use_stone && super::farm_stone::stone_hub(source)
            && !canvas.farm_stone.attempted_any()
            && !farm_portal_destinations(source).chain(boat_destination(source)).any(|map| map == destination)
            && self.stone_leg.is_some_and(|(_, _, since)| now.duration_since(since) < Duration::from_secs(2))
        {
            return Some("chờ Đá dịch chuyển xuất hiện");
        }
        let from = canvas.load_map.name_map.trim().to_lowercase();
        if let Some(hop) = client.farm_exit_to(canvas, &from, Some(destination), &name) {
            if walk_farm_hop(canvas, &hop, now) {
                self.remember_walk(canvas);
            }
        }
        None
    }

    fn can_walk(&mut self, canvas: &KhungGame, now: Instant) -> bool {
        if !idle(canvas) || self.next_walk.is_some_and(|at| now < at) {
            return false;
        }
        self.next_walk = Some(now + Duration::from_millis(650));
        true
    }

    fn remember_walk(&mut self, canvas: &KhungGame) {
        let player = &canvas.game.player;
        if !player.pos_trans_road.is_empty() {
            self.movement = Some((
                canvas.server_events.epoch(),
                (player.x_stop_move, player.y_stop_move),
            ));
        }
    }

    fn stop_walk(&mut self, canvas: &mut KhungGame) {
        let player = &canvas.game.player;
        if self.movement.take()
            == Some((
                canvas.server_events.epoch(),
                (player.x_stop_move, player.y_stop_move),
            ))
            && (!player.pos_trans_road.is_empty() || player.main.vx != 0 || player.main.vy != 0
                || (player.main.to_x, player.main.to_y) != (player.main.x, player.main.y))
        {
            let route_pending = canvas.game.managed_route_pending;
            canvas.game.cancel_managed_walk();
            canvas.game.managed_route_pending = route_pending;
        }
    }
}

fn boss_travel_region(map: i16) -> i16 {
    match map {
        0..=18 | 50 => 1,
        19..=62 => 2,
        _ => 3,
    }
}

fn preferred_boss_stone_hub(source: i16, destination: i16) -> Option<i16> {
    match (boss_travel_region(source), boss_travel_region(destination), source) {
        (3, 1 | 2, 67) => Some(19),
        (3, 1 | 2, _) => Some(67),
        (1 | 2, 3, 19) => Some(67),
        (1 | 2, 3, 24) => Some(19),
        (1, 2 | 3, _) | (2, 1, 24) => Some(33),
        (2, 3, _) => Some(24),
        (2, 1, 19) => Some(24),
        _ => None,
    }
}

fn event_map(client: &ClientTuDong, canvas: &KhungGame, row: &DongLichBoss) -> Option<i16> {
    if let Some(map) = boss::fixed_map(row.boss) {
        return Some(map);
    }
    let wanted = folded(&row.map);
    if folded(&canvas.load_map.name_map) == wanted {
        return Some(canvas.load_map.id_map);
    }
    static_farm_map_id(&row.map).or_else(|| {
        let mut matches = client.observed_maps.iter().filter(|(_, name)| folded(name) == wanted);
        let (&id, _) = matches.next()?;
        matches.next().is_none().then_some(id)
    })
}

fn probe_points(map: &BanDo) -> Vec<(i32, i32)> {
    let position = |x, y| (x * W_TILE + W_TILE / 2, y * W_TILE + W_TILE / 2);
    let mut points = Vec::new();
    for top in (1..map.map_h - 1).step_by(6) {
        for left in (1..map.map_w - 1).step_by(6) {
            let center = position(left + 2, top + 2);
            let closest = (top..(top + 6).min(map.map_h - 1))
                .flat_map(|y| (left..(left + 6).min(map.map_w - 1)).map(move |x| position(x, y)))
                .filter(|&(x, y)| matches!(map.get_tile(x, y), T_MAP_NORMAL | T_MAP_SLOW))
                .min_by_key(|&(x, y)| (x - center.0).abs() + (y - center.1).abs());
            points.extend(closest);
        }
    }
    points
}

fn spawn_date(row: &DongLichBoss, now: i64) -> Option<i64> {
    let (hh, rest) = row.time.split_once(':')?;
    let (mm, ss) = rest.split_once(':')?;
    let (hour, minute, second) = (
        hh.parse::<i64>().ok()?,
        mm.parse::<i64>().ok()?,
        ss.parse::<i64>().ok()?,
    );
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) {
        return None;
    }
    let recent = now + VN_OFFSET_MS - ARRIVAL_GRACE_MS;
    let today = recent - recent.rem_euclid(DAY_MS);
    let candidate = today - VN_OFFSET_MS + (hour * 3600 + minute * 60 + second) * 1000;
    Some(if now - candidate > ARRIVAL_GRACE_MS {
        candidate + DAY_MS
    } else {
        candidate
    })
}

fn route_lead(canvas: &KhungGame, event: LuotBoss) -> i64 {
    let current = canvas.load_map.id_map;
    if event.map == Some(current) {
        return if canvas.load_map.area + 1 == event.area as i8 {
            10_000
        } else {
            45_000
        };
    }
    if let Some(target) = event.map {
        let mut seen = BTreeSet::from([current]);
        let mut queue = VecDeque::from([(current, 0)]);
        while let Some((map, cost)) = queue.pop_front() {
            if map == target {
                return (cost + 35_000_i64).clamp(90_000, 300_000);
            }
            for exit in farm_portal_destinations(map).chain(boat_destination(map)) {
                if seen.insert(exit) {
                    queue.push_back((
                        exit,
                        cost + if boat_destination(map) == Some(exit) {
                            37_000
                        } else {
                            12_000
                        },
                    ));
                }
            }
        }
    }
    140_000
}

fn other_role(role: VaiTro) -> VaiTro {
    match role {
        VaiTro::Main => VaiTro::Disciple,
        VaiTro::Disciple => VaiTro::Main,
    }
}

fn town_anchor(map: i16) -> Option<(i32, i32)> {
    match map {
        1 => Some((213, 528)),
        33 => Some((280, 576)),
        67 => Some((672, 256)),
        93 => Some((738, 198)),
        _ => None,
    }
}

fn role_index(role: VaiTro) -> usize {
    usize::from(role == VaiTro::Disciple)
}

fn witch_zone(level: i16) -> u8 {
    match level {
        ..=89 => 1,
        90..=109 => 2,
        110..=129 => 3,
        _ => 6,
    }
}

fn visible_boss(
    canvas: &KhungGame,
    index: usize,
    tracked: Option<i32>,
) -> Option<(i32, (i32, i32))> {
    canvas
        .game
        .vec_players
        .iter()
        .filter(|actor| {
            actor.type_object == CAT_MONSTER
                && !actor.is_remove
                && !actor.is_stop
                && !actor.is_die
                && actor.action != AC_DIE
                && actor.hp > 0
                && actor.max_hp > 0
                && actor.type_boss != 2
                && boss::name_index(&actor.name) == Some(index)
        })
        .min_by_key(|actor| (tracked != Some(actor.id), gap(canvas, (actor.x, actor.y))))
        .map(|actor| (actor.id, (actor.x, actor.y)))
}

fn idle(canvas: &KhungGame) -> bool {
    let p = &canvas.game.player;
    p.pos_trans_road.is_empty()
        && p.main.vx == 0
        && p.main.vy == 0
        && canvas.game.pending_npc_walk.is_none()
}

fn gap(canvas: &KhungGame, point: (i32, i32)) -> i32 {
    let p = &canvas.game.player.main;
    gap_from((p.x, p.y), point)
}

fn gap_from(from: (i32, i32), to: (i32, i32)) -> i32 {
    distance(from.0, from.1, to.0, to.1)
}

fn clear_to_act(canvas: &KhungGame, now: Instant) -> bool {
    world_controls_available(canvas) && !canvas.manual_area_open(now) && !canvas.captcha_active()
}

fn use_bag_item(
    canvas: &KhungGame,
    matches: impl Fn(&crate::model::item::VatPham) -> bool,
) -> bool {
    canvas
        .game
        .inven
        .inventory
        .iter()
        .find(|item| item.num_potion > 0 && matches!(item.item_category, 4 | 7) && matches(item))
        .and_then(|item| {
            let id = i16::try_from(item.id).ok()?;
            Some(if item.item_category == 4 {
                GoiLenhGame::build_use_potion(id)
            } else {
                GoiLenhPhu::build_use_material(id)
            })
        })
        .is_some_and(|packet| canvas.session.try_send_message(packet))
}

fn khu_two(text: &str) -> bool {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|words| matches!(words, ["khu", "2" | "hai"]))
}

fn paired_payment_menu(options: &[String]) -> bool {
    options.iter().all(|label| {
        payment_text(label).is_some()
            || matches!(folded(label).as_str(), "dong" | "huy" | "quay lai")
    }) && [ThanhToan::Ticket, ThanhToan::Gems].into_iter().all(|payment| {
        options
            .iter()
            .filter(|label| payment_text(label) == Some(payment))
            .count()
            == 1
    })
}

fn choose_payment(canvas: &KhungGame, mode: u64) -> Option<ThanhToan> {
    match mode {
        0 => can_pay(canvas, ThanhToan::Gems).then_some(ThanhToan::Gems),
        1 => can_pay(canvas, ThanhToan::Ticket).then_some(ThanhToan::Ticket),
        2 => [ThanhToan::Ticket, ThanhToan::Gems]
            .into_iter()
            .find(|&payment| can_pay(canvas, payment)),
        _ => None,
    }
}

fn can_pay(canvas: &KhungGame, payment: ThanhToan) -> bool {
    match payment {
        ThanhToan::Gems => canvas.wallet_ready && canvas.game.player.gold >= 5,
        ThanhToan::Ticket => canvas.game.inven.inventory.iter().any(|item| {
            item.num_potion > 0
                && matches!(item.item_category, 4 | 7)
                && matches!(
                    folded(&item.item_name).trim_end_matches(" [khoa]"),
                    "ve tyche" | "ve vao khu 2" | "dong bac tyche" | "dong tyche"
                )
        }),
    }
}

fn payment_text(text: &str) -> Option<ThanhToan> {
    let text = folded(text);
    let label = text.strip_prefix("su ").unwrap_or(&text);
    if matches!(
        label,
        "dung ve tyche"
            | "vao bang ve tyche"
            | "dung ve vao khu 2"
            | "dung ve"
            | "dung dong bac tyche"
            | "dung dong tyche"
    ) {
        return Some(ThanhToan::Ticket);
    }
    matches!(
        label,
        "dung luot" | "dung ngoc" | "dung 5 ngoc" | "dung luot (5 ngoc)" | "vao bang ngoc"
    )
    .then_some(ThanhToan::Gems)
}

fn owned_confirmation(
    canvas: &KhungGame,
    request: YeuCauMenu,
    payment: ThanhToan,
) -> Option<(i16, i8)> {
    let dialog = canvas.current_dialog.as_ref()?;
    let (id, kind) = dialog.server_dialog_meta?;
    let text = folded(dialog.message()).replace([',', '.', ':', '(', ')', '?', '!'], " ");
    let terms: Vec<_> = text.split_whitespace().collect();
    if !khu_two(&text) || !canvas.server_events.since(request.cursor).any(|event| {
        matches!(event, SuKienMayChu::Confirm(seen_id, seen_kind) if (*seen_id, *seen_kind) == (id, kind))
    }) {
        return None;
    }
    let price = terms
        .windows(2)
        .filter(|words| words[1] == "ngoc" && words[0].parse::<u32>().is_ok())
        .map(|words| words[0])
        .collect::<Vec<_>>();
    match payment {
        ThanhToan::Gems if price == ["5"] => Some((id, kind)),
        ThanhToan::Ticket
            if price.is_empty() && !terms.contains(&"ngoc") && terms.contains(&"tyche") =>
        {
            Some((id, kind))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        apply_profile,
        farm_start_tests::{confirm_farm_area, doubar_menu, local_player, place_doubar, reply_with_area_statuses, scene},
    };
    use super::*;
    use crate::game_objects::main_object::{DoiTuongGame, CAT_NPC};
    use crate::map::load_map::CongDoiMap;

    const CLOCK: i64 = (10 - 7) * 3_600_000;

    fn configure(
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        index: usize,
        roles: &[VaiTro],
        zone: u8,
        map: &str,
        now: Instant,
    ) {
        let farm = &mut client.launch.farm;
        farm.attack = false;
        farm.options.insert(HUNT_ENABLED.into(), true.into());
        for role in roles {
            farm.options.insert(role.key().into(), true.into());
            farm.options
                .insert(format!("{}_doubar_{index}", role.key()), true.into());
        }
        apply_profile(canvas, &client.launch.farm);
        canvas.boss_schedule.seed(
            vec![DongLichBoss {
                boss: index,
                time: "10:00:00".into(),
                zone,
                map: map.into(),
            }],
            now,
            CLOCK,
        );
    }

    fn tick(
        hunt: &mut SanBoss,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
    ) -> bool {
        canvas.game.managed_boss_reading = false;
        canvas.game.managed_boss_loot = None;
        canvas.game.managed_quest_target = None;
        hunt.begin_tick(canvas, &client.launch.farm, now);
        let active = hunt.update(client, canvas, now, CLOCK);
        hunt.end_tick(canvas);
        active
    }

    #[test]
    fn boss_role_waits_for_a_fresh_main_character_packet_and_never_resends_oda_choice() {
        for confirms in [true, false] {
            let (mut canvas, mut client, sent, _commands, now) = scene();
            local_player(&mut canvas, "fixture", 88);
            canvas.game.vec_players.push(DoiTuongGame {
                id: -14,
                name: "Mrs. Oda".into(),
                type_object: CAT_NPC,
                x: 105,
                y: 120,
                ..Default::default()
            });
            configure(
                &mut client,
                &mut canvas,
                2,
                &[VaiTro::Disciple],
                1,
                "Làng Sói Trắng",
                now,
            );
            let mut hunt = SanBoss::default();
            assert!(tick(&mut hunt, &mut client, &mut canvas, now));
            let request = sent.try_recv().unwrap();
            assert_eq!((request.command, request.data), (23, vec![242]));

            canvas.handle_server_message(doubar_menu(-15, 9, "NPC khác", &["Luyện đệ tử"]));
            assert!(tick(&mut hunt, &mut client, &mut canvas, now));
            assert!(canvas.menu2.is_show_menu);
            assert!(sent.try_recv().is_err());
            canvas.menu2.do_close_menu();
            canvas.handle_server_message(doubar_menu(
                -14,
                9,
                "Mrs Oda",
                &["Vật phẩm", "Luyện đệ tử"],
            ));
            assert!(tick(&mut hunt, &mut client, &mut canvas, now));
            let choice = sent.try_recv().unwrap();
            assert_eq!((choice.command, choice.data), (-30, vec![255, 242, 9, 1]));
            local_player(&mut canvas, "fixture", 88);
            assert!(tick(
                &mut hunt,
                &mut client,
                &mut canvas,
                now + Duration::from_secs(5)
            ));
            assert!(matches!(
                hunt.job.as_ref().unwrap().step,
                Buoc::RoleAck { .. }
            ));
            assert!(sent.try_recv().is_err());
            if confirms {
                local_player(&mut canvas, "fixture_ĐT", 75);
                assert_eq!(canvas.local_role, Some(VaiTro::Disciple));
                assert!(tick(
                    &mut hunt,
                    &mut client,
                    &mut canvas,
                    now + Duration::from_secs(8)
                ));
                assert!(matches!(hunt.job.as_ref().unwrap().step, Buoc::RoleSettle(_)));
                assert!(tick(
                    &mut hunt,
                    &mut client,
                    &mut canvas,
                    now + Duration::from_secs(9)
                ));
                assert!(matches!(hunt.job.as_ref().unwrap().step, Buoc::Zone));
            } else {
                assert!(!tick(&mut hunt, &mut client, &mut canvas, now + ROLE_WAIT));
                assert!(!tick(
                    &mut hunt,
                    &mut client,
                    &mut canvas,
                    now + ROLE_WAIT + Duration::from_secs(1)
                ));
                assert!(hunt.job.is_none());
                assert!(sent.try_recv().is_err());
            }
        }
    }

    #[test]
    fn boss_hunt_walks_to_the_map_waits_for_zone_and_attacks_only_the_named_boss() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.game.skills.cur_lv_skill[0] = 1;
        configure(
            &mut client,
            &mut canvas,
            8,
            &[VaiTro::Main, VaiTro::Disciple],
            3,
            "Cánh Đồng Sói",
            now,
        );
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        canvas.load_map.vec_point_change.push(CongDoiMap {
            x: 168,
            y: 120,
            x2: 168,
            y2: 120,
            dis: 0,
            f: 0,
            vx: 0,
            vy: 0,
            name: "Cánh Đồng Sói".into(),
        });
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(
            !canvas.game.player.pos_trans_road.is_empty(),
            "boss uses the normal portal route"
        );
        canvas.game.cancel_managed_walk();
        canvas.load_map.id_map = 7;
        canvas.load_map.name_map = "Cánh Đồng Sói".into();
        let area_step = now + Duration::from_secs(2);
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[0, 0, 0]);
        assert!(canvas.farm_area_reply.is_none());
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        let area_packet = sent.try_recv().unwrap();
        assert_eq!((area_packet.command, area_packet.data), (51, vec![2]));
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert!(canvas.game.auto_combat_target(96, 120).is_none());
        assert!(sent.try_recv().is_err());
        confirm_farm_area(&mut canvas, 2);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.main.x = 96;
        canvas.game.player.main.y = 120;
        canvas.game.player.main.to_x = 96;
        canvas.game.player.main.to_y = 120;
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        canvas.game.vec_players = vec![
            DoiTuongGame::new_monster(50, 0, 0, "Bọ cạp".into(), 98, 120, 100, 30),
            DoiTuongGame::new_monster(51, 1, 0, "Bọ cạp chúa".into(), 120, 120, 100, 40),
        ];
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 51, .. })));
        for _ in 0..24 {
            canvas.update();
        }
        let attacks: Vec<_> = sent
            .try_iter()
            .filter(|packet| packet.command == 9)
            .collect();
        assert!(!attacks.is_empty(), "native learned skill sends an attack");
        assert!(attacks
            .iter()
            .all(|packet| packet.data.windows(2).any(|id| id == [0, 51])));
        let mut death = GoiTin::new_out(17);
        death.write_short(1);
        death.write_short(51);
        canvas.handle_server_message(death);
        assert!(tick(&mut hunt, &mut client, &mut canvas, area_step));
        assert_eq!(canvas.game.managed_boss_loot, Some((120, 120)));
        assert!(!tick(
            &mut hunt,
            &mut client,
            &mut canvas,
            area_step + Duration::from_secs(3)
        ));
        assert!(canvas.game.managed_boss_loot.is_none());
        assert_eq!(hunt.next_role, VaiTro::Disciple);
        assert!(
            hunt.next_event(&client, &canvas, CLOCK).is_none(),
            "both roles share one occurrence"
        );
    }

    #[test]
    fn boss_delayed_spawn_cancels_the_farm_exit_and_attacks_after_approach() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 99);
        canvas.game.skills.cur_lv_skill[0] = 1;
        configure(&mut client, &mut canvas, 0, &[VaiTro::Main], 1, "Hầm Đá", now);
        client.launch.farm.attack = true;
        canvas.load_map.id_map = 51;
        canvas.load_map.vec_point_change.push(CongDoiMap {
            x: 240, y: 120, x2: 240, y2: 120, dis: 0, f: 0, vx: 0, vy: 0,
            name: "Lối lên Thượng Giới".into(),
        });
        canvas.game.walk_to_managed_position(&canvas.load_map, 240, 120);
        assert!(!canvas.game.player.pos_trans_road.is_empty());

        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let job = hunt.job.as_mut().unwrap();
        assert!(matches!(job.step, Buoc::Find));
        job.event.spawn_at = current_time_millis() - 140_000;
        client.boss_hunt = hunt;
        let late = now + Duration::from_secs(135);
        client.update_farm_actions(&mut canvas, false, late);
        assert!(client.farm_notice.contains("đứng chờ boss"));
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(sent.try_recv().is_err());

        canvas.game.vec_players.push(DoiTuongGame::new_monster(
            42, 0, 0, "Dê Bạc".into(), 370, 120, 100, 30,
        ));
        client.update_farm_actions(&mut canvas, false, late);
        assert!(client.farm_notice.contains("tiếp cận boss"));
        let road = &canvas.game.player.pos_trans_road;
        assert!(!road.is_empty());
        assert!(road.iter().all(|&(x, y)| (x * 24 + 12 - 240).abs() + (y * 24 + 12 - 120).abs() > 60));

        // Simulate reaching the end of the native path without contacting a server.
        let player = &mut canvas.game.player;
        (player.main.x, player.main.y) = (player.x_stop_move, player.y_stop_move);
        (player.main.to_x, player.main.to_y) = (player.main.x, player.main.y);
        player.pos_trans_road.clear();
        client.update_farm_actions(&mut canvas, false, late + Duration::from_secs(3));
        for _ in 0..24 { canvas.update(); }
        assert!(sent.try_iter().any(|packet| packet.command == 9 && packet.data.windows(2).any(|id| id == [0, 42])));
    }

    #[test]
    fn boss_disciple_uses_stone_after_an_in_place_role_change() {
        let (mut canvas, mut client, sent, _, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        for (id, name) in [(-14, "Mrs. Oda"), (-10, "Đá dịch chuyển")] {
            canvas.game.vec_players.push(DoiTuongGame {
                id, type_object: CAT_NPC, name: name.into(), x: 105, y: 120, ..Default::default()
            });
        }
        configure(&mut client, &mut canvas, 2, &[VaiTro::Disciple], 1, "Rừng Chết", now);
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (23, vec![242]));
        canvas.handle_server_message(doubar_menu(-14, 9, "Mrs Oda", &["Luyện đệ tử"]));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let train = sent.try_recv().unwrap();
        assert_eq!((train.command, train.data), (-30, vec![255, 242, 9, 0]));

        assert!(canvas.farm_stone.approach(
            &mut canvas.game, &canvas.load_map, &canvas.session, vec!["no longer relevant".into()], now,
        ).is_some());
        assert_eq!(sent.try_recv().unwrap().command, 23);
        canvas.handle_server_message(doubar_menu(-10, 5, "Đá dịch chuyển", &["Rừng Chết"]));
        assert!(canvas.farm_stone.attempted_any());
        assert!(sent.try_recv().is_err());
        local_player(&mut canvas, "fixture_dt", 43);
        assert!(tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_secs(1)));
        assert!(sent.try_recv().is_err());
        assert!(tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_secs(2)));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (23, vec![246]));
        canvas.handle_server_message(doubar_menu(-10, 5, "Đá dịch chuyển", &["Rừng Chết"]));
        let select = sent.try_recv().unwrap();
        assert_eq!((select.command, select.data), (-30, vec![255, 246, 5, 0]));

        let event = hunt.job.as_ref().unwrap().event;
        hunt.cancel(&mut canvas);
        hunt.finished.push((event, true));
        client.launch.farm.attack = true;
        client.launch.farm.options.insert(knight_client::managed::FARM_DISCIPLE.into(), true.into());
        tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_secs(3));
        assert!(hunt.return_wait.is_none());
        assert!(client.move_notice.is_none());
        assert_eq!(canvas.local_role, Some(VaiTro::Disciple));
    }

    #[test]
    fn boss_waits_for_native_stone_and_uses_only_the_temple_leg_for_one_eye() {
        let (mut canvas, mut client, sent, _, now) = scene();
        local_player(&mut canvas, "fixture", 99);
        configure(&mut client, &mut canvas, 9, &[VaiTro::Main], 1, "Đầm Lầy", now);
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(client.farm_notice.contains("chờ Đá dịch chuyển"));
        assert!(sent.try_recv().is_err());
        canvas.game.vec_players.push(DoiTuongGame {
            id: -10, type_object: CAT_NPC, name: "Đá dịch chuyển".into(), x: 120, y: 120,
            ..Default::default()
        });
        let later = now + Duration::from_millis(700);
        assert!(tick(&mut hunt, &mut client, &mut canvas, later));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (23, vec![246]));
        canvas.handle_server_message(doubar_menu(-10, 5, "Đá dịch chuyển", &["Đầm Lầy", "Đền Cổ"]));
        let choice = sent.try_recv().unwrap();
        assert_eq!((choice.command, choice.data), (-30, vec![255, 246, 5, 1]));
        assert!(canvas.current_dialog.is_none());
        let mut confirmation = GoiTin::new_out(-32);
        confirmation.write_short(7);
        confirmation.write_byte(1);
        confirmation.write_utf("Bạn có muốn dịch chuyển đến Đền Cổ?");
        canvas.handle_server_message(confirmation);
        let answer = sent.try_recv().unwrap();
        assert_eq!((answer.command, answer.data), (-32, vec![0, 7, 1, 1]));

        canvas.load_map.id_map = 16;
        canvas.load_map.name_map = "Đền Cổ".into();
        canvas.farm_stone = Default::default();
        canvas.load_map.vec_point_change.push(CongDoiMap {
            x: 168, y: 120, x2: 168, y2: 120, dis: 0, f: 0, vx: 0, vy: 0, name: "Đầm Lầy".into(),
        });
        assert!(tick(&mut hunt, &mut client, &mut canvas, later + Duration::from_secs(1)));
        assert!(!canvas.game.player.pos_trans_road.is_empty());
        assert!(sent.try_recv().is_err(), "the temple leg uses the portal");
    }

    #[test]
    fn boss_tries_the_other_kho_bau_stone_if_its_preferred_family_has_no_route() {
        let (mut canvas, client, sent, _, now) = scene();
        canvas.load_map.id_map = 33;
        canvas.load_map.name_map = "Thành Phố Kho Báu".into();
        for (id, x) in [(-33, 104), (-10, 124)] {
            canvas.game.vec_players.push(DoiTuongGame {
                id, type_object: CAT_NPC, name: "Đá dịch chuyển".into(), x, y: 120,
                ..Default::default()
            });
        }
        let mut hunt = SanBoss::default();
        assert!(hunt.walk_map(&client, &mut canvas, 16, true, now).is_some());
        let first = sent.try_recv().unwrap();
        assert_eq!((first.command, first.data), (23, vec![246]));
        canvas.handle_server_message(doubar_menu(-10, 5, "Đá dịch chuyển", &["Không có đường"]));
        assert!(!canvas.menu2.is_show_menu);
        assert!(hunt.walk_map(&client, &mut canvas, 16, true, now + Duration::from_millis(700)).is_some());
        let second = sent.try_recv().unwrap();
        assert_eq!((second.command, second.data), (23, vec![223]));
        canvas.handle_server_message(doubar_menu(-33, 6, "Đá dịch chuyển", &["Làng Sói Trắng", "Đền Cổ"]));
        let select = sent.try_recv().unwrap();
        assert_eq!((select.command, select.data), (-30, vec![255, 223, 6, 1]));
    }

    #[test]
    fn boss_keeps_hud_focus_during_cooldown_and_approach() {
        let (mut canvas, mut client, sent, _, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.load_map.id_map = 15;
        canvas.load_map.area = 4;
        canvas.load_map.name_map = "Đầm Lầy".into();
        configure(&mut client, &mut canvas, 9, &[VaiTro::Main], 5, "Đầm Lầy", now);
        canvas.game.hud.is_auto_fire = true;
        canvas.game.auto_combat_engaged = true;
        canvas.game.skills.global_cooldown = 5_000;
        canvas.game.skills.last_time_ms = current_time_millis();
        canvas.game.vec_players.extend([
            DoiTuongGame::new_monster(44, 0, 0, "Quái thường".into(), 100, 120, 50, 30),
            DoiTuongGame::new_monster(42, 0, 0, "Quỷ một mắt".into(), 128, 120, 100, 40),
        ]);
        let mut hunt = SanBoss::default();
        for _ in 0..3 {
            assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        }
        assert_eq!(canvas.game.obj_focus, Some((42, CAT_MONSTER)));
        canvas.update();
        assert_eq!(canvas.game.obj_focus, Some((42, CAT_MONSTER)));

        canvas.game.hud.is_auto_fire = false;
        let boss = canvas.game.find_object_mut(42, CAT_MONSTER).unwrap();
        boss.x = 350;
        boss.to_x = 350;
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(!canvas.game.player.pos_trans_road.is_empty());
        canvas.update();
        assert_eq!(canvas.game.obj_focus, Some((42, CAT_MONSTER)));
        assert!(!sent.try_iter().any(|packet| packet.command == 9));

        let mut death = GoiTin::new_out(17);
        death.write_short(canvas.game.player.main.id as i16);
        death.write_short(42);
        canvas.handle_server_message(death);
        assert!(canvas.game.obj_focus.is_none());
    }

    #[test]
    fn boss_casts_unbound_skills_during_approach_and_holds_at_60_px() {
        use crate::skill::{CapKyNang, KyNang, HOTKEY_SKILL, SKILL_ACTIVE};

        let (mut canvas, mut client, sent, _, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.load_map.id_map = 15;
        canvas.load_map.area = 4;
        canvas.load_map.name_map = "Đầm Lầy".into();
        configure(&mut client, &mut canvas, 9, &[VaiTro::Main], 5, "Đầm Lầy", now);
        canvas.game.skills.skills = [(0, 1), (1, 2)].into_iter().map(|(id, n_target)| KyNang {
            id, type_skill: SKILL_ACTIVE,
            levels: vec![CapKyNang { n_target, range_lan: 30, mp_lost: 20, delay: 3_000, ..Default::default() }],
            ..Default::default()
        }).collect();
        canvas.game.skills.cur_lv_skill[0..2].fill(1);
        canvas.game.skills.hotkeys = Default::default();
        canvas.game.skills.hotkeys[0][0].set_hotkey(0, HOTKEY_SKILL, 0);
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        canvas.game.vec_players.push(DoiTuongGame::new_monster(
            42, 0, 0, "Quỷ một mắt".into(), 350, 120, 100, 40,
        ));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let road = canvas.game.player.pos_trans_road.clone();
        assert!(!road.is_empty());
        assert!(sent.try_recv().is_err(), "boss is beyond 220 px");

        canvas.game.player.main.x = 130;
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let attack = GoiLenhGame::build_fire_monster(&[42], 1);
        let packet = sent.try_recv().unwrap();
        assert_eq!((packet.command, packet.data), (attack.command, attack.data));
        assert_eq!(canvas.game.player.pos_trans_road, road);
        assert_eq!(canvas.game.player.main.mp, 80);
        assert!(canvas.game.skills.delay_skill[1].value > 0);

        canvas.game.skills.global_cooldown = 5_000;
        let end = canvas.game.player.x_stop_move;
        canvas.game.vec_players[0].x = (end + 130) / 2 - 1;
        assert!(tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_millis(700)));
        assert_eq!(canvas.game.player.pos_trans_road, road, "keep the road when a new boss position makes its endpoint only slightly worse");
        canvas.game.vec_players[0].x = 350;

        let player = &mut canvas.game.player;
        player.main.x = 290;
        player.main.to_x = 298;
        player.main.vx = 4;
        canvas.game.vec_players[0].hp = 25;
        let hold_at = now + Duration::from_secs(1);
        assert!(tick(&mut hunt, &mut client, &mut canvas, hold_at));
        assert_eq!(canvas.game.player.main.vx, 0, "cancel the last segment of the approach");
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(sent.try_recv().is_err(), "shared cast pacing still applies");

        let mut held_until = hold_at;
        for boss_x in [351, 362, 349, 352] {
            held_until += Duration::from_millis(700);
            canvas.game.vec_players[0].x = boss_x;
            assert!(tick(&mut hunt, &mut client, &mut canvas, held_until));
            assert!(client.farm_notice.contains("đang săn mục tiêu"));
            assert!(canvas.game.player.pos_trans_road.is_empty(), "hold when the boss crosses 60 px briefly");
            assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (290, 120));
        }

        canvas.game.skills.global_cooldown = 0;
        canvas.game.skills.last_time_ms = 0;
        canvas.game.player.main.mp = 19;
        assert!(tick(&mut hunt, &mut client, &mut canvas, held_until));
        assert!(sent.try_recv().is_err(), "no ready affordable skill");
        canvas.game.player.main.mp = 80;
        assert!(tick(&mut hunt, &mut client, &mut canvas, held_until));
        let attack = GoiLenhGame::build_fire_monster(&[42], 0);
        let packet = sent.try_recv().unwrap();
        assert_eq!((packet.command, packet.data), (attack.command, attack.data));
        assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (290, 120));

        let mut hit = GoiTin::new_out(9);
        hit.write_short(canvas.game.player.main.id as i16);
        hit.write_byte(0);
        hit.write_byte(1);
        hit.write_short(42);
        hit.write_int(5);
        hit.write_int(20);
        hit.write_int(100);
        hit.write_int(60);
        hit.write_byte(0);
        hit.write_int(0);
        canvas.handle_server_message(hit);
        assert_eq!(canvas.game.last_boss_reply_logged, Some(42));
        assert_eq!(canvas.game.vec_players[0].hp, 20);
        assert_eq!((canvas.game.player.main.hp, canvas.game.player.main.mp), (100, 60));

        let boss = &mut canvas.game.vec_players[0];
        boss.x += 60;
        boss.to_x = boss.x;
        let later = held_until + Duration::from_secs(2);
        assert!(tick(&mut hunt, &mut client, &mut canvas, later));
        assert!(!canvas.game.player.pos_trans_road.is_empty(), "approach the boss's new position");
        assert!(sent.try_recv().is_err(), "both skills are on cooldown");
        canvas.game.vec_players.clear();
        assert!(tick(&mut hunt, &mut client, &mut canvas, later));
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(canvas.game.managed_quest_target.is_none());
        assert!(sent.try_recv().is_err());

        let after_pause = later + Duration::from_secs(30);
        assert!(tick(&mut hunt, &mut client, &mut canvas, after_pause));
        assert!(client.farm_notice.contains("mất dấu, đang chờ"));
        for seconds in 1..14 {
            assert!(tick(&mut hunt, &mut client, &mut canvas, after_pause + Duration::from_secs(seconds)));
        }
        assert!(!tick(&mut hunt, &mut client, &mut canvas, after_pause + Duration::from_secs(14)));
        assert!(!hunt.has_job());
    }

    #[test]
    fn boss_keeps_farm_off_the_route_during_manual_area_check_and_movement() {
        use super::super::farm_positions;

        let (mut canvas, mut client, sent, _, now) = scene();
        local_player(&mut canvas, "fixture_dt", 34);
        canvas.load_map.id_map = 15;
        canvas.load_map.name_map = "Đầm Lầy".into();
        canvas.load_map.area = 4;
        canvas.game.skills.skills.clear();
        configure(&mut client, &mut canvas, 9, &[VaiTro::Disciple], 5, "Đầm Lầy", now);
        client.launch.farm.attack = true;
        client.launch.farm.options.insert("saved_position".into(), "Đầm Lầy|1|264:384".into());
        client.farm_positions = farm_positions(&client.launch.farm);
        apply_profile(&mut canvas, &client.launch.farm);
        client.update_farm_route(&mut canvas, now);
        assert_eq!(canvas.game.managed_farm_anchor, Some((264, 384)));
        assert!(!canvas.game.player.pos_trans_road.is_empty());

        client.launch.farm.options.insert("zone".into(), true.into());
        client.launch.farm.options.insert("zone_choice".into(), 1.into());
        let mut hunt = SanBoss::default();
        let start = now + Duration::from_millis(100);
        assert!(tick(&mut hunt, &mut client, &mut canvas, start));
        assert!(canvas.game.managed_farm_anchor.is_none());
        assert!(client.farm_route_target.is_none());
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(tick(&mut hunt, &mut client, &mut canvas, start));
        canvas.game.vec_players.push(DoiTuongGame::new_monster(
            46, 10, 0, "Quỷ một mắt".into(), 128, 120, 100, 40,
        ));
        assert!(tick(&mut hunt, &mut client, &mut canvas, start));
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 46, .. })));
        client.boss_hunt = hunt;

        let managed_tick = |client: &mut ClientTuDong, canvas: &mut KhungGame, time| {
            client.boss_hunt.begin_tick(canvas, &client.launch.farm, time);
            client.update_farm_actions(canvas, false, time);
            client.boss_hunt.end_tick(canvas);
        };
        let open = start + Duration::from_millis(100);
        canvas.game.npc_interaction_revision += 1;
        assert!(canvas.request_area_list(true, open));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        managed_tick(&mut client, &mut canvas, open);
        assert!(client.boss_hunt.has_job());
        assert!(canvas.game.managed_boss_reading);
        assert!(canvas.game.managed_quest_target.is_none());
        reply_with_area_statuses(&mut canvas, &[0; 5]);
        assert!(canvas.menu2.is_show_menu);
        managed_tick(&mut client, &mut canvas, open + Duration::from_secs(2));
        assert!(client.boss_hunt.has_job());
        assert!(canvas.game.managed_farm_anchor.is_none());
        assert!(canvas.game.player.pos_trans_road.is_empty());
        assert!(sent.try_recv().is_err());

        canvas.menu2.do_close_menu();
        let closed = open + Duration::from_secs(3);
        managed_tick(&mut client, &mut canvas, closed);
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 46, .. })));
        assert!(sent.try_recv().is_err());

        canvas.game.request_manual_movement();
        assert!(canvas.game.walk_to_managed_position(&canvas.load_map, 144, 120));
        let manual_road = canvas.game.player.pos_trans_road.clone();
        managed_tick(&mut client, &mut canvas, closed);
        assert_eq!(canvas.game.player.pos_trans_road, manual_road);
        assert!(client.boss_hunt.has_job());
        assert!(canvas.game.managed_farm_anchor.is_none());
        canvas.game.player.pos_trans_road.clear();
        let resume = closed + MANUAL_CONTROL_WAIT;
        managed_tick(&mut client, &mut canvas, resume);
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 46, .. })));
        assert!(sent.try_recv().is_err());

        let event = client.boss_hunt.job.as_ref().unwrap().event;
        let left_area = resume + Duration::from_secs(1);
        canvas.game.npc_interaction_revision += 1;
        confirm_farm_area(&mut canvas, 2);
        managed_tick(&mut client, &mut canvas, left_area);
        assert!(client.boss_hunt.job.as_ref().is_some_and(|job| job.event == event && matches!(job.step, Buoc::Map)));
        assert!(canvas.game.managed_farm_anchor.is_none());
        assert!(canvas.game.managed_quest_target.is_none());
        managed_tick(&mut client, &mut canvas, left_area);
        managed_tick(&mut client, &mut canvas, left_area);
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[0; 5]);
        managed_tick(&mut client, &mut canvas, left_area);
        managed_tick(&mut client, &mut canvas, left_area);
        let change = sent.try_recv().unwrap();
        assert_eq!((change.command, change.data), (51, vec![4]));
        confirm_farm_area(&mut canvas, 4);
        managed_tick(&mut client, &mut canvas, left_area);
        assert!(client.boss_hunt.job.as_ref().is_some_and(|job| job.event == event && matches!(job.step, Buoc::Find)));

        client.launch.farm.options.insert(HUNT_ENABLED.into(), false.into());
        managed_tick(&mut client, &mut canvas, left_area);
        assert!(!client.boss_hunt.has_job());
        assert_eq!(sent.try_recv().unwrap().command, 54, "Farm can check its configured area after hunting ends");
    }

    #[test]
    fn boss_refresh_reads_only_the_boss_whose_eligible_rows_are_finished() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        configure(&mut client, &mut canvas, 2, &[VaiTro::Main], 1, "Làng Sói Trắng", now);
        client.launch.farm.options.insert("boss_main_doubar_0".into(), true.into());
        place_doubar(&mut canvas);
        let rows = vec![
            DongLichBoss { boss: 2, time: "10:00:00".into(), zone: 1, map: "Làng Sói Trắng".into() },
            DongLichBoss { boss: 2, time: "10:10:00".into(), zone: 3, map: "Làng Sói Trắng".into() },
            DongLichBoss { boss: 0, time: "11:00:00".into(), zone: 1, map: "Làng Sói Trắng".into() },
        ];
        canvas.boss_schedule.seed(rows.clone(), now, CLOCK);
        let mut hunt = SanBoss::default();
        for (index, expected) in [(0, false), (1, true)] {
            let (event, _) = hunt.eligible_event(&client, &canvas, &rows[index], VaiTro::Main, CLOCK).unwrap();
            hunt.finished.push((event, true));
            hunt.queue_exhausted_schedule(&client, &mut canvas, now, CLOCK);
            assert_eq!(canvas.boss_schedule.needs_travel(now + Duration::from_secs(1), CLOCK), expected);
        }

        let tick = |canvas: &mut KhungGame| {
            let mut reader = std::mem::take(&mut canvas.boss_schedule);
            let reading = reader.update(canvas, now + Duration::from_secs(1));
            canvas.boss_schedule = reader;
            reading
        };
        assert!(tick(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().command, 23);
        canvas.handle_server_message(doubar_menu(-22, 5, "Doubar", &["Thông tin boss"]));
        assert!(tick(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().command, -30);
        canvas.handle_server_message(doubar_menu(259, 6, "Boss", &["Dê Bạc", "Xà nữ"]));
        assert!(tick(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().data, [1, 3, 6, 1]);
        canvas.handle_server_message(doubar_menu(260, 7, "Lịch", &["Xà nữ: 12:30:00. Làng Sói Trắng K 3"]));
        assert!(!tick(&mut canvas));
        assert!(sent.try_recv().is_err());
        let schedule = canvas.boss_schedule.report().unwrap();
        assert_eq!(schedule.rows.len(), 6);
        assert!(schedule.rows.contains(&rows[2]));
        assert!(schedule.rows.iter().any(|row| row.boss == 2 && row.time == "12:30:00"));
        assert!(!canvas.boss_schedule.refresh_exhausted(2, now + Duration::from_secs(2)));
    }

    #[test]
    fn doubar_missing_one_eye_rows_queue_each_selected_zone_and_keep_timed_rows() {
        for full_absence in [false, true] {
            let (mut canvas, mut client, sent, _commands, now) = scene();
            local_player(&mut canvas, "fixture", 88);
            configure(&mut client, &mut canvas, 9, &[VaiTro::Main], 4, "Đầm Lầy", now);
            place_doubar(&mut canvas);
            assert!(canvas.boss_schedule.refresh_exhausted(9, now));
            let reader_tick = |canvas: &mut KhungGame| {
                let mut reader = std::mem::take(&mut canvas.boss_schedule);
                let handled = reader.update(canvas, now + Duration::from_secs(1));
                canvas.boss_schedule = reader;
                handled
            };
            assert!(reader_tick(&mut canvas));
            assert_eq!(sent.try_recv().unwrap().command, 23);
            canvas.handle_server_message(doubar_menu(-22, 5, "Doubar", &["Thông tin boss"]));
            assert!(reader_tick(&mut canvas));
            assert_eq!(sent.try_recv().unwrap().command, -30);
            let names: &[&str] = if full_absence { &["Dê Bạc"] } else { &["Quỷ một mắt"] };
            canvas.handle_server_message(doubar_menu(259, 6, "Boss", names));
            if !full_absence {
                assert!(reader_tick(&mut canvas));
                assert_eq!(sent.try_recv().unwrap().command, -30);
                canvas.handle_server_message(doubar_menu(260, 7, "Lịch", &["Quỷ một mắt: 18:34:57. Đầm Lầy K 4"]));
            }
            assert!(!reader_tick(&mut canvas));
            assert!(!canvas.menu2.is_show_menu);
            let schedule = canvas.boss_schedule.report().unwrap();
            assert_eq!(schedule.rows.iter().map(|row| row.zone).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
            assert!(schedule.rows.iter().all(|row| row.map == "Đầm Lầy"));
            assert_eq!(schedule.rows[3].time, if full_absence { "" } else { "18:34:57" });
            assert!(schedule.rows[4].time.is_empty());
            let hunt = SanBoss::default();
            let epoch = canvas.boss_schedule.read_clock(&schedule.rows[4]).unwrap();
            for zone in 1..=4 {
                client.launch.farm.options.insert(format!("boss_main_zone_{zone}"), false.into());
            }
            let event = hunt.next_event(&client, &canvas, epoch + 180_000).unwrap().0;
            assert!(event.probe);
            assert_eq!(event.area, 5);
        }
    }

    #[test]
    fn boss_probe_reports_live_actor_then_confirmed_death() {
        let (mut canvas, mut client, _sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.load_map.id_map = 15;
        canvas.load_map.area = 4;
        canvas.load_map.name_map = "Đầm Lầy".into();
        configure(&mut client, &mut canvas, 9, &[VaiTro::Main], 5, "Đầm Lầy", now);
        canvas.boss_schedule.seed(vec![
            DongLichBoss { boss: 9, zone: 5, map: "Đầm Lầy".into(), time: String::new() }
        ], now, CLOCK - 180_000);
        let mut hunt = SanBoss::default();
        for step in 0..4 {
            tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_millis(step * 100));
        }
        assert!(matches!(hunt.job.as_ref().unwrap().step, Buoc::Find));
        assert!(canvas.boss_schedule.report().unwrap().zone_checks.is_empty());
        let p = &canvas.game.player.main;
        canvas.game.vec_players.push(DoiTuongGame::new_monster(65, 10, 0, "Quỷ một mắt".into(), p.x, p.y, 100, 40));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_secs(1)));
        assert_eq!(canvas.boss_schedule.report().unwrap().zone_checks[0].result, KetQuaDoBoss::Alive);
        canvas.server_events.push(SuKienMayChu::MonsterDied(65));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now + Duration::from_secs(2)));
        assert_eq!(canvas.boss_schedule.report().unwrap().zone_checks[0].result, KetQuaDoBoss::Defeated);
    }

    #[test]
    fn boss_revives_with_gold_after_pk_and_resumes_the_same_job() {
        use crate::game_objects::main_object::{AC_STAND, CAT_PLAYER};

        let (mut canvas, mut client, sent, _commands, now) = scene();
        let hunting_since = now - Duration::from_secs(12);
        local_player(&mut canvas, "fixture", 88);
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        configure(&mut client, &mut canvas, 2, &[VaiTro::Main], 1, "Làng Sói Trắng", hunting_since);
        canvas.game.skills.skills.clear();
        client.launch.farm.options.insert("revive_mode".into(), 2.into());
        canvas.game.vec_players.push(DoiTuongGame::new_monster(70, 10, 0, "Xà nữ".into(), 120, 120, 120, 40));

        let mut hunt = SanBoss::default();
        for _ in 0..3 {
            assert!(tick(&mut hunt, &mut client, &mut canvas, hunting_since));
        }
        let event = hunt.job.as_ref().unwrap().event;
        client.boss_hunt = hunt;
        let mut killer = DoiTuongGame::new_player(818, CAT_PLAYER, "Đồ sát", 96, 120);
        killer.type_pk = 0;
        canvas.game.vec_players.push(killer);
        let mut death = GoiTin::new_out(41);
        death.write_short(1);
        death.write_short(818);
        death.write_short(19);
        death.write_byte(CAT_PLAYER);
        canvas.handle_server_message(death);
        assert!(canvas.local_death_by_pk);
        client.update_farm_actions(&mut canvas, true, hunting_since);
        client.update_farm_actions(&mut canvas, true, hunting_since + Duration::from_secs(9));
        assert!(sent.try_recv().is_err());
        assert!(client.farm_notice.contains("Săn Boss · Hồi sinh · chờ 10 giây"));
        client.update_farm_actions(&mut canvas, true, hunting_since + Duration::from_secs(10));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (31, vec![1]));
        client.update_farm_actions(&mut canvas, true, hunting_since + Duration::from_secs(11));
        assert!(sent.try_recv().is_err());

        canvas.game.player.main.hp = 100;
        canvas.game.player.main.action = AC_STAND;
        assert!(client.update(&mut canvas));
        assert!(client.boss_hunt.job.as_ref().is_some_and(|job| job.event == event));
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 70, .. })));
    }

    #[test]
    fn boss_zone_two_only_confirms_the_configured_price_once() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.wallet_ready = true;
        canvas.game.player.gold = 10;
        configure(
            &mut client,
            &mut canvas,
            2,
            &[VaiTro::Main],
            2,
            "Làng Sói Trắng",
            now,
        );
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[0, 0]);
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (51, vec![1]));

        canvas.handle_server_message(doubar_menu(
            -10,
            5,
            "Khu 2",
            &["Dùng vé Tyche", "Dùng lượt"],
        ));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let choice = sent.try_recv().unwrap();
        assert_eq!((choice.command, choice.data), (-30, vec![255, 246, 5, 1]));
        for price in [7, 5] {
            let mut prompt = GoiTin::new_out(-32);
            prompt.write_short(601);
            prompt.write_byte(0);
            prompt.write_utf(&format!("Dùng {price} ngọc để vào Khu 2?"));
            canvas.handle_server_message(prompt);
            assert!(tick(&mut hunt, &mut client, &mut canvas, now));
            if price == 7 {
                assert!(canvas.current_dialog.is_some());
                assert!(sent.try_recv().is_err());
            } else {
                let confirmation = sent.try_recv().unwrap();
                assert_eq!(
                    (confirmation.command, confirmation.data),
                    (-32, vec![2, 89, 0, 1])
                );
            }
        }
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(sent.try_recv().is_err());
        confirm_farm_area(&mut canvas, 1);
        canvas.current_screen = LoaiManHinh::Game;
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(matches!(hunt.job.as_ref().unwrap().step, Buoc::Find));
    }

    #[test]
    fn boss_clock_wrap_and_per_role_area_selection() {
        let (mut canvas, mut client, _, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        configure(
            &mut client,
            &mut canvas,
            2,
            &[VaiTro::Main, VaiTro::Disciple],
            3,
            "Làng Sói Trắng",
            now,
        );
        let mut hunt = SanBoss::default();
        assert_eq!(
            hunt.next_event(&client, &canvas, CLOCK).unwrap().1,
            VaiTro::Main
        );
        hunt.next_role = VaiTro::Disciple;
        assert_eq!(
            hunt.next_event(&client, &canvas, CLOCK).unwrap().1,
            VaiTro::Disciple
        );
        client
            .launch
            .farm
            .options
            .insert("boss_disciple_zone_3".into(), false.into());
        assert_eq!(
            hunt.next_event(&client, &canvas, CLOCK).unwrap().1,
            VaiTro::Main
        );

        let row = DongLichBoss {
            boss: 2,
            time: "23:59:40".into(),
            zone: 3,
            map: "Làng Sói Trắng".into(),
        };
        let midnight = DAY_MS - VN_OFFSET_MS;
        assert_eq!(spawn_date(&row, midnight + 20_000), Some(midnight - 20_000));
        assert_eq!(
            spawn_date(&row, midnight + 200_000),
            Some(midnight + DAY_MS - 20_000)
        );
    }

    #[test]
    fn managed_updates_start_boss_hunting_with_farm_attack_disabled() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        canvas.game.skills.cur_lv_skill[0] = 1;
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        configure(
            &mut client,
            &mut canvas,
            2,
            &[VaiTro::Main],
            1,
            "Làng Sói Trắng",
            now,
        );
        let seconds = (current_time_millis() + VN_OFFSET_MS).rem_euclid(DAY_MS) / 1000;
        let time = format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        );
        canvas.boss_schedule.seed(
            vec![DongLichBoss {
                boss: 2,
                time,
                zone: 1,
                map: "Làng Sói Trắng".into(),
            }],
            now,
            current_time_millis(),
        );
        canvas.game.vec_players.push(DoiTuongGame::new_monster(
            70,
            10,
            0,
            "Xà nữ".into(),
            120,
            120,
            120,
            40,
        ));
        for _ in 0..3 {
            assert!(client.update(&mut canvas));
        }
        assert!(!canvas.game.hud.is_auto_fire);
        assert!(matches!(canvas.game.managed_quest_target, Some(MucTieuNhiemVu::Boss { id: 70, .. })));
        assert!(sent.try_iter().any(|packet| packet.command == 9));
        assert!(client.farm_notice.contains("Săn Boss · Sư phụ · Xà nữ K1"));
        assert_eq!(client.last_report.as_ref().unwrap().activity, Some(knight_client::managed::TacVuDangChay::BossHunt));
    }

    #[test]
    fn managed_activity_follows_farm_and_boss_control() {
        use knight_client::managed::TacVuDangChay;

        let (mut canvas, mut client, _sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        let map = "Làng Sói Trắng";
        canvas.load_map.name_map = map.into();
        configure(&mut client, &mut canvas, 2, &[VaiTro::Main], 1, map, now);
        client.launch.farm.attack = true;
        let clock = current_time_millis();
        let seconds = (clock + VN_OFFSET_MS).rem_euclid(DAY_MS) / 1000;
        let time = format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60);
        canvas.boss_schedule.seed(vec![DongLichBoss { boss: 2, time, zone: 1, map: map.into() }], now, clock);

        client.boss_hunt.next_check = Some(now + Duration::from_secs(60));
        assert!(client.update(&mut canvas));
        assert_eq!(client.last_report.as_ref().unwrap().activity, Some(TacVuDangChay::Farm));

        client.boss_hunt.next_check = None;
        assert!(client.update(&mut canvas));
        assert_eq!(client.last_report.as_ref().unwrap().activity, Some(TacVuDangChay::BossHunt));

        canvas.current_screen = LoaiManHinh::LoadMap;
        assert!(client.update(&mut canvas));
        assert_eq!(client.last_report.as_ref().unwrap().activity, Some(TacVuDangChay::BossHunt));
        canvas.current_screen = LoaiManHinh::Game;

        client.boss_hunt.job.as_mut().unwrap().step = Buoc::Loot {
            until: now,
            site: ViTriGame::current(&canvas),
            center: (96, 120),
        };
        assert!(client.update(&mut canvas));
        let report = client.last_report.as_ref().unwrap();
        assert!(report.detail.starts_with("Săn Boss · "));
        assert_eq!(report.activity, Some(TacVuDangChay::Farm));
    }

    #[test]
    fn boss_payment_recognizes_native_tyche_coins_and_can_reenter_an_active_pass() {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        local_player(&mut canvas, "fixture", 88);
        configure(
            &mut client,
            &mut canvas,
            2,
            &[VaiTro::Main],
            2,
            "Làng Sói Trắng",
            now,
        );
        canvas
            .game
            .inven
            .inventory
            .push(crate::model::item::VatPham {
                id: 300,
                item_name: "Đồng bạc Tyche".into(),
                item_category: 4,
                num_potion: 1,
                ..Default::default()
            });
        assert!(choose_payment(&canvas, 1) == Some(ThanhToan::Ticket));
        assert!(payment_text("Sử dụng Đồng bạc Tyche") == Some(ThanhToan::Ticket));
        canvas.paid_area_until_ms = current_time_millis() + 60_000;
        canvas.game.player.gold = 0;
        let mut hunt = SanBoss::default();
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[0, 0]);
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (51, vec![1]));
        canvas.handle_server_message(doubar_menu(
            -10,
            5,
            "Khu 2",
            &["Dùng vé Tyche", "Dùng lượt"],
        ));
        assert!(tick(&mut hunt, &mut client, &mut canvas, now));
        assert!(canvas.menu2.is_show_menu);
        assert!(sent.try_recv().is_err(), "reentry never buys a new pass");
    }
}
