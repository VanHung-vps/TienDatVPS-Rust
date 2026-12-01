use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;

use crate::clib::diagnostics::record;
use crate::clib::session_me::GoiTin;
use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::game_objects::main_object::AC_DIE;
use crate::net::{phase3_service::GoiLenhGame, phase4_service::GoiLenhPhu};

use super::zone_access::folded;

const WAIT: Duration = Duration::from_secs(8);
const NATIVE_MENU: (i16, i8) = (-125, -125);
type DongNguyenLieu = [(i8, bool); 2];

#[derive(Clone, Copy, PartialEq, Eq)]
struct NguCanh {
    epoch: u64,
    player: i32,
    map: i16,
    area: i8,
}

enum GiaiDoan {
    Root,
    RootReady(i16, i8, i8),
    Materials,
    Menu(i16, i8, DongNguyenLieu),
    Toggle { npc: i16, menu: i8, kind: usize },
}

#[derive(Default)]
pub(crate) struct DongBoRotNguyenLieu {
    context: Option<NguCanh>,
    desired: [Option<bool>; 2],
    closed: [Option<bool>; 2],
    stage: Option<GiaiDoan>,
    until: Option<Instant>,
    retry_at: Option<Instant>,
    next_at: Option<Instant>,
    toggles: [u8; 2],
}

fn normalized(text: &str) -> String {
    folded(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn subject(text: &str) -> Option<usize> {
    if text.contains("nguyen lieu me day trang") {
        Some(0)
    } else if text.contains("nguyen lieu tinh tu") && !text.contains("lua tinh tu") {
        Some(1)
    } else {
        None
    }
}

// The menu describes the action, so "Đóng ..." means the current state is OPEN.
fn menu_row(text: &str) -> Option<(usize, bool)> {
    let text = normalized(text);
    let text = text.trim_end_matches(|ch: char| !ch.is_alphanumeric());
    let kind = subject(&text)?;
    let closed = match text.split_whitespace().next()? {
        "dong" | "tat" => false,
        "mo" | "bat" => true,
        _ => return None,
    };
    let ending = if kind == 0 {
        "nguyen lieu me day trang"
    } else {
        "nguyen lieu tinh tu"
    };
    text.ends_with(ending).then_some((kind, closed))
}

fn material_menu(options: &[String]) -> Option<DongNguyenLieu> {
    if options.len() > 16 || options.iter().any(|text| text.len() > 300) {
        return None;
    }
    let mut rows = [None, None];
    let mut green = false;
    for (index, text) in options.iter().enumerate() {
        let folded = normalized(text);
        let folded = folded.trim_end_matches(|ch: char| !ch.is_alphanumeric());
        if folded.ends_with("nguyen lieu me day xanh")
            && matches!(
                folded.split_whitespace().next(),
                Some("dong" | "mo" | "bat" | "tat")
            )
        {
            if green {
                return None;
            }
            green = true;
        }
        if let Some((kind, closed)) = menu_row(text) {
            if rows[kind].is_some() {
                return None;
            }
            rows[kind] = Some((i8::try_from(index).ok()?, closed));
        }
    }
    if !green {
        return None;
    }
    Some([rows[0]?, rows[1]?])
}

fn root_index(options: &[String]) -> Option<i8> {
    let labels: Vec<_> = options.iter().map(|text| normalized(text)).collect();
    let candidates: Vec<_> = labels
        .iter()
        .enumerate()
        .filter(|(_, text)| text.as_str() == "nguyen lieu")
        .collect();
    let known = labels
        .iter()
        .filter(|text| {
            matches!(
                text.as_str(),
                "thao thu cuoi"
                    | "thao canh thoi trang"
                    | "dang ki di buon bang hoi"
                    | "dang ky di buon bang hoi"
                    | "diem di buon bang hoi"
                    | "thue bao ho"
            )
        })
        .count();
    (candidates.len() == 1 && known >= 2)
        .then(|| i8::try_from(candidates[0].0).ok())
        .flatten()
}

impl DongBoRotNguyenLieu {
    fn live(&self, context: NguCanh, now: Instant) -> bool {
        self.context == Some(context) && self.until.is_some_and(|until| now < until)
    }

    fn capture_menu(
        &mut self,
        context: NguCanh,
        npc: i16,
        menu: i8,
        options: &[String],
        now: Instant,
    ) -> bool {
        if !self.live(context, now) {
            return false;
        }
        match self.stage.as_ref() {
            Some(GiaiDoan::Root) => {
                let Some(index) = root_index(options) else {
                    return false;
                };
                record(format_args!("material root npc={npc} menu={menu} index={index}"));
                self.stage = Some(GiaiDoan::RootReady(npc, menu, index));
            }
            Some(GiaiDoan::Materials) => {
                let Some(rows) = material_menu(options) else {
                    if (npc, menu) == NATIVE_MENU {
                        record(format_args!("material menu unrecognized rows={}", options.len()));
                    }
                    return false;
                };
                self.stage = Some(GiaiDoan::Menu(npc, menu, rows));
            }
            Some(GiaiDoan::Toggle {
                npc: expected_npc,
                menu: expected_menu,
                ..
            }) if (*expected_npc, *expected_menu) == (npc, menu) =>
            {
                let Some(rows) = material_menu(options) else { return false };
                self.stage = Some(GiaiDoan::Menu(npc, menu, rows));
            }
            _ => return false,
        }
        true
    }

    fn capture_notice(&mut self, context: NguCanh, text: &str, now: Instant) -> bool {
        if !self.live(context, now) {
            return false;
        }
        let Some(GiaiDoan::Toggle { kind, .. }) = self.stage.as_ref() else {
            return false;
        };
        let text = normalized(text);
        let text = text.trim_end_matches(|ch: char| !ch.is_alphanumeric());
        let words: Vec<_> = text
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        if subject(text) != Some(*kind)
            || !["chuc nang rot nguyen lieu ", "rot nguyen lieu ", "nguyen lieu "]
                .iter().any(|prefix| text.starts_with(prefix))
            || words.iter().any(|word| matches!(*word, "khong" | "chua"))
            || words.windows(2).any(|pair| pair == ["that", "bai"])
        {
            return false;
        }
        let closed = if ["da duoc dong", "da dong", "dong thanh cong"].iter().any(|end| text.ends_with(end)) {
            true
        } else if ["da duoc mo", "da mo", "mo thanh cong"].iter().any(|end| text.ends_with(end)) {
            false
        } else {
            return false;
        };
        record(format_args!("material confirmed kind={} closed={closed}", kind));
        // Fresh readback is required before another toggle. An index may move.
        self.stage = None;
        self.closed = [None; 2];
        self.until = None;
        true
    }

    fn update(
        &mut self,
        context: NguCanh,
        desired: [Option<bool>; 2],
        clear: bool,
        visible: Option<DongNguyenLieu>,
        now: Instant,
    ) -> Option<GoiTin> {
        if self.context != Some(context) {
            *self = Self {
                context: Some(context),
                ..Self::default()
            };
        }
        if self.desired != desired {
            self.desired = desired;
            self.closed = [None; 2];
            self.toggles = [0; 2];
            self.retry_at = None;
        }
        if self.until.is_some_and(|until| now >= until) {
            record(format_args!("material sync timeout map={} area={}", context.map, context.area + 1));
            self.stage = None;
            self.until = None;
            self.closed = [None; 2];
            self.retry_at = Some(now + Duration::from_secs(60));
        }
        if !clear || self.next_at.is_some_and(|at| now < at) {
            return None;
        }
        if let Some(rows) = visible {
            if matches!(self.stage, Some(GiaiDoan::Toggle { .. })) {
                return None;
            }
            self.closed = rows.map(|(_, closed)| Some(closed));
            if !(0..2).any(|kind| desired[kind].is_some()
                && desired[kind] != self.closed[kind] && self.toggles[kind] < 3)
            {
                return None;
            }
            self.stage = Some(GiaiDoan::Menu(NATIVE_MENU.0, NATIVE_MENU.1, rows));
        }
        let needs_sync = (0..2).any(|kind| {
            self.desired[kind].is_some()
                && self.desired[kind] != self.closed[kind]
                && self.toggles[kind] < 3
        });
        let message = match self.stage.take() {
            Some(GiaiDoan::RootReady(npc, menu, index)) => {
                self.stage = Some(GiaiDoan::Materials);
                GoiLenhGame::build_dynamic_menu(npc, menu, index)
            }
            Some(GiaiDoan::Menu(npc, menu, rows)) => {
                for kind in 0..2 {
                    self.closed[kind] = Some(rows[kind].1);
                }
                let Some(kind) = (0..2).find(|&kind| {
                    self.desired[kind].is_some()
                        && self.desired[kind] != self.closed[kind]
                        && self.toggles[kind] < 3
                }) else {
                    self.until = None;
                    return None;
                };
                self.toggles[kind] += 1;
                self.closed = [None; 2];
                self.stage = Some(GiaiDoan::Toggle { npc, menu, kind });
                record(format_args!(
                    "material toggle kind={kind} desired={:?} npc={npc} menu={menu} index={}",
                    self.desired[kind], rows[kind].0,
                ));
                GoiLenhGame::build_dynamic_menu(npc, menu, rows[kind].0)
            }
            Some(stage) => {
                self.stage = Some(stage);
                return None;
            }
            None if needs_sync && self.retry_at.is_none_or(|at| now >= at) => {
                self.stage = Some(GiaiDoan::Root);
                record(format_args!("material query actor={} map={} area={}", context.player, context.map, context.area + 1));
                GoiLenhPhu::build_lottery_action(5, 0)
            }
            None => return None,
        };
        self.until = Some(now + WAIT);
        self.next_at = Some(now + Duration::from_millis(300));
        Some(message)
    }
}

impl KhungGame {
    fn material_context(&self) -> Option<NguCanh> {
        let actor = &self.game.player.main;
        let name = actor.name.trim();
        // The world packet uses a signed 16-bit actor ID, including for valid characters.
        (self.current_screen == LoaiManHinh::Game
            && self.session.is_connected()
            && actor.lv > 0
            && !name.is_empty()
            && !name.eq_ignore_ascii_case("unname")
            && actor.action != AC_DIE)
            .then_some(NguCanh {
                epoch: self.server_events.epoch(),
                player: actor.id,
                map: self.load_map.id_map,
                area: self.load_map.area,
            })
    }

    pub(crate) fn capture_farm_material_menu(
        &mut self,
        npc: i16,
        menu: i8,
        options: &[String],
        now: Instant,
    ) -> bool {
        self.material_context().is_some_and(|context| {
            self.farm_materials
                .capture_menu(context, npc, menu, options, now)
        })
    }

    pub(crate) fn capture_farm_material_notice(&mut self, text: &str) -> bool {
        self.material_context().is_some_and(|context| {
            self.farm_materials
                .capture_notice(context, text, Instant::now())
        })
    }

    pub(crate) fn update_farm_materials(&mut self, profile: &CauHinhFarm, now: Instant) -> bool {
        let Some(context) = self.material_context() else {
            self.farm_materials = DongBoRotNguyenLieu::default();
            return false;
        };
        let desired = ["medal", "stars"]
            .map(|key| profile.options.get(key).and_then(|value| value.as_bool()));
        let visible = self.game.pending_dynamic_menu.as_ref().filter(|menu| {
            self.menu2.is_show_menu && self.menu2.is_sv && (menu.npc_id, menu.menu_id) == NATIVE_MENU
        }).and_then(|menu| material_menu(&menu.options));
        let clear = self.current_dialog.is_none()
            && (!self.menu2.is_show_menu || visible.is_some())
            && !self.game.tab_screen.is_show
            && !self.game.msg_chat.is_show
            && !self.game.any_phase4_overlay_open()
            && !self.captcha_active()
            && !self.game.is_selling()
            && !self.farm_boat.as_ref().is_some_and(|(until, _)| now < *until)
            && !self.awaiting_farm_shop(now);
        if let Some(message) = self.farm_materials.update(context, desired, clear, visible, now) {
            if self.session.try_send_message(message) {
                if visible.is_some() {
                    self.menu2.do_close_menu();
                    self.game.pending_dynamic_menu = None;
                }
            } else {
                self.farm_materials.stage = None;
                self.farm_materials.until = None;
            }
        }
        self.farm_materials.stage.is_some()
    }
}
