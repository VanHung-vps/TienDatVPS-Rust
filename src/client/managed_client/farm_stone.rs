use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::clib::{diagnostics::record, session_me::{GoiTin, PhienMang}};
use crate::game_objects::main_object::{distance, DoiTuongGame, AC_FIRE};
use crate::map::load_map::BanDo;
use crate::net::{phase3_decoder::MenuDongNhan, phase3_service::GoiLenhGame};
use crate::screen::game_screen::ManChoi;

use super::zone_access::folded;

const MENU_TIMEOUT: Duration = Duration::from_secs(5);
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(12);
const INTERACTION_RANGE: i32 = 70;

pub(super) fn stone_hub(map: i16) -> bool {
    matches!(map, 1 | 24 | 33 | 67 | 93)
}

#[derive(Default)]
pub(crate) struct DaDichChuyen {
    attempted: BTreeSet<i32>,
    approaching: Option<i32>,
    pending: Option<DangCho>,
}

struct DangCho {
    npc: i16,
    actor_id: i32,
    until: Instant,
    step: Buoc,
}

enum Buoc {
    Menu { destinations: Vec<String>, opened_submenu: bool },
    Transfer { destination: String, confirmed: bool },
}

impl DaDichChuyen {
    pub(super) fn attempted_any(&self) -> bool { !self.attempted.is_empty() }

    pub(super) fn can_attempt(&self, game: &ManChoi) -> bool {
        self.pending.is_none() && game.vec_players.iter().any(|npc| self.is_available(npc))
    }

    fn is_available(&self, npc: &DoiTuongGame) -> bool {
        npc.is_npc_actor() && !npc.is_remove && !npc.is_stop && !npc.is_object_npc
            && npc.is_person == 0 && !self.attempted.contains(&npc.id)
            && [&npc.name, &npc.name_giaotiep].iter().any(|name| {
                let name = folded(name);
                ["da dich chuyen", "da di chuyen", "teleport stone"].into_iter().any(|prefix| {
                    name.strip_prefix(prefix).is_some_and(|tail| {
                        tail.is_empty() || tail.starts_with(|ch: char| !ch.is_alphanumeric())
                    })
                })
            })
    }

    pub(crate) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(pending) = &mut self.pending {
            super::shift_instant(&mut pending.until, paused);
        }
    }

    pub(crate) fn waiting(&mut self, now: Instant) -> Option<&'static str> {
        let pending = self.pending.as_ref()?;
        if now >= pending.until {
            record(format_args!("farm stone timeout npc={}", pending.npc));
            self.pending = None;
            return None;
        }
        Some(match pending.step {
            Buoc::Menu { .. } => "Farm · đang hỏi Đá dịch chuyển",
            Buoc::Transfer { .. } => "Farm · đang dịch chuyển bằng đá",
        })
    }

    pub(super) fn approach(
        &mut self, game: &mut ManChoi, map: &BanDo, session: &PhienMang,
        destinations: Vec<String>, now: Instant,
    ) -> Option<&'static str> {
        self.approach_preferred(game, map, session, destinations, None, now)
    }

    pub(super) fn approach_preferred(
        &mut self, game: &mut ManChoi, map: &BanDo, session: &PhienMang,
        destinations: Vec<String>, preferred: Option<i8>, now: Instant,
    ) -> Option<&'static str> {
        if self.pending.is_some() || destinations.is_empty() || game.is_selling() {
            return None;
        }

        loop {
            let player = &game.player.main;
            let (actor_id, npc, point, range) = game.vec_players.iter()
                .filter(|npc| self.is_available(npc))
                .map(|npc| (npc.id, npc.get_npc_wire_id(), (npc.x, npc.y),
                    distance(player.x, player.y, npc.x, npc.y)))
                .min_by_key(|(id, npc, _, range)| (
                    self.approaching != Some(*id),
                    preferred.is_some_and(|preferred| npc.unsigned_abs() != preferred as u8),
                    *range,
                ))?;

            if range > INTERACTION_RANGE {
                match game.walk_to_managed_farm_position(map, point, INTERACTION_RANGE) {
                    Ok(()) => self.approaching = Some(actor_id),
                    Err("no_walkable_route") => {
                        self.attempted.insert(actor_id);
                        self.approaching = None;
                        continue;
                    }
                    Err(_) => {}
                }
                return (self.approaching == Some(actor_id) && !game.player.pos_trans_road.is_empty())
                    .then_some("Farm · đang tới Đá dịch chuyển");
            }
            if game.pending_attack.is_some() || game.player.main.action == AC_FIRE
                || !session.try_send_message(GoiLenhGame::build_getlist_from_npc(npc))
            {
                return None;
            }
            game.prepare_managed_travel();
            game.player.main.reset_action();
            self.approaching = None;
            self.attempted.insert(actor_id);
            self.pending = Some(DangCho {
                npc: i16::from(npc),
                actor_id,
                until: now + MENU_TIMEOUT,
                step: Buoc::Menu { destinations, opened_submenu: false },
            });
            record(format_args!("farm stone menu requested map={} npc={npc} actor={actor_id}", map.id_map));
            return self.waiting(now);
        }
    }

    pub(crate) fn capture_menu(&mut self, menu: &MenuDongNhan, session: &PhienMang, now: Instant) -> bool {
        let Some(pending) = self.pending.as_mut().filter(|pending| {
            now < pending.until && (pending.npc == menu.npc_id || pending.actor_id == i32::from(menu.npc_id))
        }) else {
            return false;
        };
        let Buoc::Menu { destinations, opened_submenu } = &mut pending.step else { return false };
        let options: Vec<_> = menu.options.iter().map(|option| destination_label(option)).collect();
        if let Some((index, destination)) = destinations.iter().find_map(|destination| {
            unique_index(&options, destination).map(|index| (index, destination))
        }) {
            if session.try_send_message(GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, index)) {
                record(format_args!("farm stone destination npc={} menu={} index={index} map={destination}",
                    menu.npc_id, menu.menu_id));
                pending.step = Buoc::Transfer { destination: destination.clone(), confirmed: false };
                pending.until = now + TRANSFER_TIMEOUT;
                return true;
            }
        } else if !*opened_submenu {
            let index = ["dich chuyen", "di chuyen", "chon ban do", "danh sach ban do", "dich chuyen ban do", "ban do"]
                .into_iter().find_map(|label| unique_index(&options, label));
            if let Some(index) = index {
                if session.try_send_message(GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, index)) {
                    *opened_submenu = true;
                    pending.until = now + MENU_TIMEOUT;
                    return true;
                }
            }
        }
        record(format_args!("farm stone fallback npc={} menu={} options={}", menu.npc_id, menu.menu_id, options.len()));
        self.pending = None;
        true
    }

    pub(crate) fn capture_confirm(
        &mut self, dialog_id: i16, kind: i8, text: &str, session: &PhienMang, now: Instant,
    ) -> bool {
        let Some(pending) = self.pending.as_mut().filter(|p| now < p.until) else { return false };
        let Buoc::Transfer { destination, confirmed } = &mut pending.step else { return false };
        let text = folded(text).replace(|ch: char| !ch.is_alphanumeric(), " ");
        let text = format!(" {} ", text.split_whitespace().collect::<Vec<_>>().join(" "));
        if *confirmed || !text.contains(&format!(" {destination} "))
            || ![" dich chuyen ", " di chuyen "].iter().any(|action| text.contains(action))
        {
            return false;
        }
        let mut reply = GoiTin::new_out(-32);
        reply.write_short(dialog_id);
        reply.write_byte(kind);
        reply.write_byte(1);
        if !session.try_send_message(reply) { return false; }
        *confirmed = true;
        pending.until = now + TRANSFER_TIMEOUT;
        true
    }
}

pub(super) fn destination_label(label: &str) -> String {
    let label = folded(label);
    let name = label.split(['(', '\n']).next().unwrap_or_default();
    let name = name.split_once(" - ").map_or(name, |(name, _)| name).trim();
    ["dich chuyen den ", "dich chuyen toi ", "di chuyen den ", "den ", "toi ", "ve "]
        .into_iter().find_map(|prefix| name.strip_prefix(prefix)).unwrap_or(name).to_owned()
}

fn unique_index(options: &[String], label: &str) -> Option<i8> {
    let mut matches = options.iter().enumerate().filter(|(_, option)| option.as_str() == label);
    let (index, _) = matches.next()?;
    (matches.next().is_none()).then(|| i8::try_from(index).ok()).flatten()
}
