use std::time::{Duration, Instant};

use knight_client::boss::VaiTro;

use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::distance;
use crate::net::phase3_service::GoiLenhGame;
use crate::net::server_events::SuKienMayChu;

use super::folded;

pub(super) const MENU_WAIT: Duration = Duration::from_secs(8);
pub(super) const ODA_RANGE: i32 = 48;
pub(super) const ROLE_SETTLE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ViTriGame {
    pub(super) epoch: u64,
    actor: i32,
    role: Option<VaiTro>,
    pub(super) map: i16,
    pub(super) area: i8,
    interaction: u64,
}

impl ViTriGame {
    pub(super) fn current(canvas: &KhungGame) -> Self {
        Self {
            epoch: canvas.server_events.epoch(),
            actor: canvas.game.player.main.id,
            role: canvas.local_role,
            map: canvas.load_map.id_map,
            area: canvas.load_map.area,
            interaction: canvas.game.npc_interaction_revision,
        }
    }

    pub(super) fn same_world(self, other: Self) -> bool {
        self.epoch == other.epoch && self.actor == other.actor && self.role == other.role
            && self.map == other.map && self.area == other.area
    }
}

#[derive(Clone, Copy)]
pub(super) struct YeuCauMenu {
    pub(super) site: ViTriGame,
    pub(super) cursor: u64,
    pub(super) until: Instant,
}

impl YeuCauMenu {
    pub(super) fn new(canvas: &KhungGame, now: Instant) -> Self {
        Self {
            site: ViTriGame::current(canvas),
            cursor: canvas.server_events.cursor(),
            until: now + MENU_WAIT,
        }
    }

    pub(super) fn menu_is_fresh(self, canvas: &KhungGame, npc: i16, menu: i8) -> bool {
        canvas.menu2.is_show_menu
            && canvas.menu2.is_sv
            && self.site == ViTriGame::current(canvas)
            && canvas.server_events.since(self.cursor).any(
                |event| matches!(event, SuKienMayChu::Menu(id, key) if *id == npc && *key == menu),
            )
    }

    pub(super) fn owns_menu(self, canvas: &KhungGame, npc: i16) -> bool {
        canvas
            .game
            .pending_dynamic_menu
            .as_ref()
            .is_some_and(|menu| menu.npc_id == npc && self.menu_is_fresh(canvas, npc, menu.menu_id))
    }

    pub(super) fn close_owned_menu(self, canvas: &mut KhungGame, npc: i16) {
        if self.owns_menu(canvas, npc) {
            canvas.menu2.do_close_menu();
            canvas.game.pending_dynamic_menu = None;
        }
    }
}

pub(super) fn find_oda(canvas: &KhungGame) -> Option<(i8, (i32, i32))> {
    let mut npcs = canvas.game.vec_players.iter().filter(|actor| {
        actor.is_npc_actor()
            && !actor.is_remove
            && !actor.is_object_npc
            && (0..canvas.load_map.max_w_map).contains(&actor.x)
            && (0..canvas.load_map.max_h_map).contains(&actor.y)
            && [&actor.name, &actor.name_giaotiep]
                .into_iter()
                .any(|name| matches!(folded(name).as_str(), "mrs oda" | "mrs. oda"))
    });
    let actor = npcs.next()?;
    npcs.next()
        .is_none()
        .then(|| (actor.get_npc_wire_id(), (actor.x, actor.y)))
}

pub(super) fn oda_in_range(canvas: &KhungGame, npc: i16) -> bool {
    let player = &canvas.game.player.main;
    canvas.load_map.id_map == 1
        && find_oda(canvas).is_some_and(|(oda, (x, y))| {
            i16::from(oda) == npc && distance(player.x, player.y, x, y) <= ODA_RANGE
        })
}

pub(super) fn select_oda_training(
    canvas: &mut KhungGame,
    request: YeuCauMenu,
    npc: i16,
) -> Option<Result<(), &'static str>> {
    if !request.owns_menu(canvas, npc)
        || !oda_in_range(canvas, npc)
        || canvas.current_dialog.is_some()
        || canvas.game.tab_screen.is_show
        || canvas.game.msg_chat.is_show
        || canvas.game.any_phase4_overlay_open()
    {
        return None;
    }
    let menu = canvas.game.pending_dynamic_menu.as_ref()?;
    let Some(choice) = unique_option(&menu.options, |label| folded(label) == "luyen de tu") else {
        request.close_owned_menu(canvas, npc);
        return Some(Err("menu Mrs Oda thiếu mục Luyện đệ tử"));
    };
    let packet = GoiLenhGame::build_dynamic_menu(npc, menu.menu_id, choice);
    if !canvas.session.try_send_message(packet) {
        return Some(Err("chưa gửi được yêu cầu Luyện đệ tử"));
    }
    request.close_owned_menu(canvas, npc);
    Some(Ok(()))
}

pub(super) fn unique_option(options: &[String], matches: impl Fn(&str) -> bool) -> Option<i8> {
    let mut choices = options
        .iter()
        .enumerate()
        .filter(|(_, option)| matches(option));
    let (index, _) = choices.next()?;
    choices
        .next()
        .is_none()
        .then(|| i8::try_from(index).ok())
        .flatten()
}
