use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;

use crate::clib::session_me::GoiTin;
use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::{AC_DIE, CAT_MONSTER};
use crate::net::phase3_service::GoiLenhGame;

use super::{
    apply_profile,
    attendance::{local_day_and_minute, minute_of_day},
    within_farm_radius, world_controls_available,
    zone_access::folded,
};

pub(super) enum KetQuaTacVu {
    Travel,
    Active(&'static str),
}

#[derive(Default)]
pub(super) struct PhoBan {
    pub(super) entered: u16,
    step: Option<Buoc>,
    window_open: bool,
    enabled: bool,
    retry_at: Option<Instant>,
    revive_at: Option<Instant>,
    revive_sent: bool,
}

enum Buoc {
    Entry {
        npc: i8,
        choices: u8,
        confirmed: bool,
        until: Instant,
    },
    Arena {
        until: Instant,
    },
}

impl PhoBan {
    pub(super) fn active(&self) -> bool { self.step.is_some() }

    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        match &mut self.step {
            Some(Buoc::Entry { until, .. }) | Some(Buoc::Arena { until }) => {
                super::shift_instant(until, paused);
            }
            None => {}
        }
        super::extend_deadline(&mut self.revive_at, paused);
        super::extend_deadline(&mut self.retry_at, paused);
    }
    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        died: bool,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        let enabled = profile.enabled("dungeon");
        if self.enabled != enabled {
            self.enabled = enabled;
            self.entered = 0;
            self.retry_at = None;
        }
        if !enabled {
            if matches!(self.step.take(), Some(Buoc::Arena { .. })) {
                apply_profile(canvas, profile);
            }
            return None;
        }
        let mode = profile.number("dungeon_mode", 0).min(2);
        let open = mode != 0
            || local_day_and_minute().is_some_and(|(_, _, minute)| in_window(profile, minute));
        if open && !self.window_open && mode == 0 {
            self.entered = 0;
        }
        self.window_open = open;
        let map = canvas.load_map.id_map;
        let in_arena = folded(&canvas.load_map.name_map).contains("nga tu tu than")
            || self.step.is_some() && canvas.load_map.type_map == 2;
        if in_arena && (self.step.is_some() || open) {
            if !matches!(self.step, Some(Buoc::Arena { .. })) {
                self.entered = self.entered.saturating_add(1);
                self.step = Some(Buoc::Arena {
                    until: now + Duration::from_secs(25 * 60),
                });
            }
            let Some(Buoc::Arena { until }) = self.step else {
                unreachable!()
            };
            if now >= until {
                canvas.game.managed_route_pending = true;
                return Some(KetQuaTacVu::Active(
                    "Phó bản · đã hết thời gian chờ, kiểm tra tab game",
                ));
            }
            if died {
                let at = self.revive_at.get_or_insert(now + Duration::from_secs(1));
                if !self.revive_sent && now >= *at && world_controls_available(canvas) {
                    send(canvas, GoiLenhGame::build_gohome(1));
                    self.revive_sent = true;
                }
                return Some(KetQuaTacVu::Active("Phó bản · chờ hồi sinh"));
            }
            self.revive_at = None;
            self.revive_sent = false;
            let game = &mut canvas.game;
            if !game.hud.is_auto_fire {
                game.toggle_auto_fire();
            }
            game.auto_combat_engaged = true;
            game.managed_route_pending = false;
            game.managed_farm_paused = false;
            game.managed_farm_anchor = None;
            if !game
                .managed_ignored_monsters
                .iter()
                .any(|name| name == "thiên thạch")
            {
                game.managed_ignored_monsters.push("thiên thạch".into());
            }
            let here = (game.player.main.x, game.player.main.y);
            let nearest = game
                .vec_players
                .iter()
                .filter(|actor| {
                    actor.type_object == CAT_MONSTER
                        && !actor.is_remove
                        && !actor.is_die
                        && actor.action != AC_DIE
                        && !folded(&actor.name).contains("thien thach")
                })
                .min_by_key(|actor| {
                    crate::game_objects::main_object::distance(here.0, here.1, actor.x, actor.y)
                })
                .map(|actor| (actor.x, actor.y));
            if let Some(target) = nearest.filter(|&target| {
                !within_farm_radius(here, target, i32::from(profile.attack_range))
            }) {
                game.walk_to_managed_position(&canvas.load_map, target.0, target.1);
            }
            return Some(KetQuaTacVu::Active("Phó bản · đang đánh"));
        }
        if matches!(self.step, Some(Buoc::Arena { .. })) {
            apply_profile(canvas, profile);
            self.step = None;
            self.retry_at = Some(now + Duration::from_secs(5));
        }
        if let Some(Buoc::Entry {
            npc,
            choices,
            confirmed,
            until,
        }) = &mut self.step
        {
            if now >= *until || map != 1 || died {
                self.step = None;
                self.retry_at = Some(now + Duration::from_secs(60));
                return None;
            }
            if !*confirmed && *choices > 0 {
                if let Some((id, kind)) = canvas
                    .current_dialog
                    .as_ref()
                    .filter(|dialog| {
                        folded(dialog.message()).trim_end_matches(['?', '.', ' '])
                            == "ban co muon vao nga tu tu than mot minh"
                    })
                    .and_then(|dialog| dialog.server_dialog_meta)
                {
                    let mut reply = GoiTin::new_out(-32);
                    reply.write_short(id);
                    reply.write_byte(kind);
                    reply.write_byte(1);
                    canvas.current_dialog = None;
                    send(canvas, reply);
                    *confirmed = true;
                    *until = now + Duration::from_secs(10);
                }
            }
            if !*confirmed && *choices < 3 && canvas.menu2.is_show_menu {
                if let Some(menu) = canvas
                    .game
                    .pending_dynamic_menu
                    .as_ref()
                    .filter(|menu| menu.npc_id == i16::from(*npc))
                {
                    if let Some(index) = entry_index(&menu.options) {
                        let msg =
                            GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, index);
                        canvas.menu2.do_close_menu();
                        canvas.game.pending_dynamic_menu = None;
                        send(canvas, msg);
                        *choices += 1;
                        *until = now + Duration::from_secs(10);
                    }
                }
            }
            canvas.game.managed_route_pending = true;
            return Some(KetQuaTacVu::Active("Phó bản · chờ xác nhận cửa vào"));
        }
        let limit = profile.number("dungeon_runs", 1).clamp(1, 999) as u16;
        if !open
            || mode != 2 && self.entered >= limit
            || died
            || !world_controls_available(canvas)
            || self.retry_at.is_some_and(|until| now < until)
            || canvas.game.is_selling()
        {
            return None;
        }
        canvas.game.managed_route_pending = true;
        if map != 1 {
            return Some(KetQuaTacVu::Travel);
        }
        let actor = &canvas.game.player.main;
        let candidate = canvas.game.vec_players.iter().find(|npc| {
            !npc.is_remove && npc.is_npc_actor() && folded(&npc.name).contains("pho chi huy")
        });
        let target = candidate.map_or((552, 504), |npc| (npc.x, npc.y));
        if !within_farm_radius((actor.x, actor.y), target, 60) {
            canvas
                .game
                .walk_to_managed_position(&canvas.load_map, target.0, target.1);
            return Some(KetQuaTacVu::Active("Phó bản · đang tới Phó chỉ huy"));
        }
        let Some(npc) = candidate.and_then(|npc| i8::try_from(npc.id).ok()) else {
            self.retry_at = Some(now + Duration::from_secs(10));
            return None;
        };
        canvas.game.prepare_managed_travel();
        send(canvas, GoiLenhGame::build_getlist_from_npc(npc));
        self.step = Some(Buoc::Entry {
            npc,
            choices: 0,
            confirmed: false,
            until: now + Duration::from_secs(10),
        });
        Some(KetQuaTacVu::Active("Phó bản · đang mở cửa vào"))
    }
}

fn send(canvas: &KhungGame, msg: GoiTin) {
    GoiLenhGame::send(&canvas.session, msg);
}

fn in_window(profile: &CauHinhFarm, minute: u16) -> bool {
    let Some(start) = profile.text("dungeon_start").and_then(minute_of_day) else {
        return false;
    };
    let Some(end) = profile.text("dungeon_end").and_then(minute_of_day) else {
        return false;
    };
    if start <= end {
        (start..end).contains(&minute)
    } else {
        minute >= start || minute < end
    }
}

fn entry_index(options: &[String]) -> Option<i8> {
    options
        .iter()
        .enumerate()
        .filter_map(|(index, label)| {
            let label = folded(label);
            let priority = match label.as_str() {
                "vao nga tu tu than" | "nga tu tu than" => 0,
                "pho ban thuong" | "vao pho ban thuong" => 1,
                "pho ban" | "thuong" => 2,
                "vao pho ban" | "vao cua" | "tham gia" => 3,
                _ => return None,
            };
            Some((priority, i8::try_from(index).ok()?))
        })
        .min()
        .map(|(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hourly_dungeon_accepts_midnight_crossing_and_selects_only_normal_entry() {
        let mut profile = CauHinhFarm::default();
        profile
            .options
            .insert("dungeon_start".into(), "23:00".into());
        profile.options.insert("dungeon_end".into(), "01:00".into());
        assert!(in_window(&profile, 1380));
        assert!(in_window(&profile, 59));
        assert!(!in_window(&profile, 60));
        assert!(!in_window(&profile, 720));
        let labels = [
            "Phó bản khó".into(),
            "Vào cửa".into(),
            "Vào Ngã Tư Tử Thần".into(),
        ];
        assert_eq!(entry_index(&labels), Some(2));
        assert_eq!(entry_index(&labels[..1]), None);
    }
}
