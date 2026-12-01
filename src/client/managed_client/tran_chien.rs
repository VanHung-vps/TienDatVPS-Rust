use std::time::{Duration, Instant};

use knight_client::managed::{
    CauHinhFarm, BATTLE_HOUSE, BATTLE_RANGE, BATTLE_XA_NU, BATTLE_ZONE, BATTLE_ZONE_MODE,
};
use knight_client::map_catalog::map_name;

use crate::game_canvas::{YeuCauKhu, KhungGame};
use crate::game_objects::main_object::{distance, DoiTuongGame, AC_DIE, CAT_MONSTER, CAT_PLAYER};
use crate::net::phase4_service::GoiLenhPhu;

use super::super::{choose_area, world_controls_available};
use super::{entry::inside_battle, folded, GioVietNam};

const ARENA: i16 = 61;
const FORTS: [i16; 4] = [54, 56, 58, 60];
const WITCH_TIMES: [u16; 2] = [21 * 60 + 35, 21 * 60 + 40];
const WITCH_POINT: (i32, i32) = (523, 551);
const ZONE_RETRY: Duration = Duration::from_secs(12);
const TROOPS: [&str; 11] = [
    "rong bung bu",
    "than chet",
    "ran lung gu",
    "soi do",
    "hiep sy xuong trang",
    "hiep si xuong trang",
    "than lan map",
    "truy xich ho ve",
    "thiet kich ho ve",
    "chuy xich ho ve",
    "truy kich ho ve",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheDoKhu {
    ChiDinh(i8),
    ItNguoi,
}

struct DoiKhu {
    map: i16,
    policy: CheDoKhu,
    next: Instant,
    target: Option<i8>,
    sent_until: Option<Instant>,
    settled: bool,
}

struct DuongDi {
    epoch: u64,
    end: (i32, i32),
    goal: (i32, i32),
}

#[derive(Clone, Copy)]
struct XaNu {
    epoch: u64,
    id: i32,
    seen: Instant,
}

#[derive(Default)]
pub(super) struct TranChien {
    player: Option<i32>,
    home: Option<i16>,
    walk: Option<DuongDi>,
    next_walk: Option<Instant>,
    target: Option<(i32, i8)>,
    zone: Option<DoiKhu>,
    witch_slot_done: Option<(u64, u16)>,
    witch: Option<XaNu>,
    witch_slot_fighting: Option<(u64, u16)>,
}

fn fort_names(map: i16) -> [&'static str; 2] {
    match map {
        54 => ["nha anh sang", "lang anh sang"],
        56 => ["nha gio", "lang gio"],
        58 => ["nha set", "lang set"],
        60 => ["nha lua", "lang lua"],
        _ => ["nha chinh", "nha chinh"],
    }
}

fn next_map(map: i16, destination: i16) -> i16 {
    if map == ARENA {
        destination
    } else if map % 2 != 0 {
        map + 1
    } else {
        ARENA
    }
}

fn eligible(actor: &DoiTuongGame, player: &DoiTuongGame) -> bool {
    let pve = actor.type_object == CAT_MONSTER
        || actor.type_object == CAT_PLAYER && matches!(actor.is_bot, 126 | -126);
    pve && (actor.id, actor.type_object) != (player.id, CAT_PLAYER)
        && actor.hp > 0
        && actor.max_hp > 0
        && !actor.is_stop
        && !actor.is_remove
        && !actor.is_die
        && !actor.is_npc_actor()
        && actor.action != AC_DIE
        && (actor.type_pk < 0 || player.type_pk < 0 || actor.type_pk != player.type_pk)
}

fn zone_policy(profile: &CauHinhFarm) -> Option<CheDoKhu> {
    match profile.number(BATTLE_ZONE_MODE, 0) {
        1 => Some(CheDoKhu::ChiDinh(
            profile.number(BATTLE_ZONE, 1).clamp(1, 64) as i8 - 1,
        )),
        2 => Some(CheDoKhu::ItNguoi),
        _ => None,
    }
}

fn player_gap(canvas: &KhungGame, point: (i32, i32)) -> i32 {
    let player = &canvas.game.player.main;
    distance(player.x, player.y, point.0, point.1)
}

impl TranChien {
    pub(super) fn suspend(&mut self, canvas: &mut KhungGame) {
        self.stop_walk(canvas);
        if self.zone.take().is_some() {
            canvas.discard_battlefield_area_request();
        }
        if self.target.is_some() && self.target == canvas.game.obj_focus {
            canvas.game.obj_focus = None;
        }
        self.target = None;
        self.witch = None;
        self.witch_slot_fighting = None;
    }

    pub(super) fn clear(&mut self, canvas: &mut KhungGame) {
        if self.player.is_some() {
            self.suspend(canvas);
            canvas.game.managed_route_pending = false;
            *self = Self::default();
        }
    }

    fn stop_walk(&mut self, canvas: &mut KhungGame) {
        let player = &canvas.game.player;
        // Chỉ hủy đường đi do Chiến Trường đặt trong đúng lượt tải bản đồ.
        if self.walk.take().is_some_and(|route| {
            route.epoch == canvas.server_events.epoch()
                && route.end == (player.x_stop_move, player.y_stop_move)
        }) {
            canvas.game.cancel_managed_walk();
            self.next_walk = None;
        }
    }

    fn walk_to(&mut self, canvas: &mut KhungGame, point: (i32, i32), radius: i32, now: Instant) {
        let epoch = canvas.server_events.epoch();
        if self.walk.as_ref().is_some_and(|route| {
            route.epoch != epoch || distance(route.goal.0, route.goal.1, point.0, point.1) > 24
        }) {
            self.stop_walk(canvas);
        }
        if !canvas.game.player.pos_trans_road.is_empty()
            || self.next_walk.is_some_and(|due| now < due)
        {
            return;
        }
        self.next_walk = Some(now + Duration::from_millis(650));
        let walked = if radius == 0 {
            canvas
                .game
                .walk_to_managed_position(&canvas.load_map, point.0, point.1)
        } else {
            canvas
                .game
                .walk_to_managed_boss_position(&canvas.load_map, point, radius)
                .is_ok()
        };
        if walked {
            let player = &canvas.game.player;
            self.walk = Some(DuongDi {
                epoch,
                end: (player.x_stop_move, player.y_stop_move),
                goal: point,
            });
        }
    }

    fn route(&mut self, canvas: &mut KhungGame, destination: i16, now: Instant) -> &'static str {
        let hop = next_map(canvas.load_map.id_map, destination);
        let name = map_name(hop).map(folded);
        let exits = &canvas.load_map.vec_point_change;
        let exit = name.as_ref().and_then(|name| {
            exits
                .iter()
                .find(|exit| folded(&exit.name).trim() == name)
                .or_else(|| {
                    let mut matches = exits
                        .iter()
                        .filter(|exit| folded(&exit.name).contains(name));
                    let only = matches.next()?;
                    matches.next().is_none().then_some(only)
                })
        });
        if let Some(exit) = exit {
            let point = (exit.x, if exit.dis == 2 { exit.y2 } else { exit.y });
            self.walk_to(canvas, point, 0, now);
            if destination == ARENA {
                "CT · đang đi vào trận"
            } else {
                "CT · đang đến nhà chính đối phương"
            }
        } else {
            self.stop_walk(canvas);
            "CT · chờ cổng sang bản đồ kế tiếp"
        }
    }

    fn update_zone(
        &mut self,
        canvas: &mut KhungGame,
        policy: Option<CheDoKhu>,
        now: Instant,
    ) -> Option<&'static str> {
        let map = canvas.load_map.id_map;
        let area = canvas.load_map.area;
        if self
            .zone
            .as_ref()
            .is_some_and(|zone| zone.map != map || Some(zone.policy) != policy)
        {
            self.zone = None;
            canvas.discard_battlefield_area_request();
        }
        let policy = policy?;
        if policy == CheDoKhu::ChiDinh(area) {
            if self.zone.take().is_some() {
                canvas.discard_battlefield_area_request();
            }
            return None;
        }
        let mut zone = self.zone.take().unwrap_or(DoiKhu {
            map,
            policy,
            next: now,
            target: None,
            sent_until: None,
            settled: false,
        });
        if let Some(target) = zone.target {
            if area == target {
                zone.target = None;
                zone.sent_until = None;
                zone.settled = true;
            } else if zone.sent_until.is_some_and(|until| now >= until) {
                zone.target = None;
                zone.sent_until = None;
                zone.next = now + ZONE_RETRY;
            }
        }
        let notice = self.advance_zone(canvas, &mut zone, now);
        self.zone = Some(zone);
        notice
    }

    fn advance_zone(
        &mut self,
        canvas: &mut KhungGame,
        zone: &mut DoiKhu,
        now: Instant,
    ) -> Option<&'static str> {
        if zone.settled {
            return None;
        }
        if zone.sent_until.is_some() {
            return Some("CT · chờ máy chủ xác nhận chuyển khu");
        }
        if let Some(statuses) = canvas.battlefield_area_reply.take() {
            let fixed = match zone.policy {
                CheDoKhu::ChiDinh(area) => Some(area),
                CheDoKhu::ItNguoi => None,
            };
            zone.target = choose_area(
                zone.map,
                &statuses,
                canvas.load_map.area,
                fixed,
                &Default::default(),
            );
            if zone.target.is_none() {
                zone.settled = zone.policy == CheDoKhu::ItNguoi
                    && usize::try_from(canvas.load_map.area)
                        .ok()
                        .and_then(|area| statuses.get(area))
                        .is_some_and(|&status| status >= 0);
                return None;
            }
        }
        if let Some(target) = zone.target {
            if let Some(sign) = canvas
                .game
                .nearest_area_sign()
                .filter(|&point| player_gap(canvas, point) > 48)
            {
                self.walk_to(canvas, sign, 48, now);
                return Some("CT · đang tới bảng Khu");
            }
            self.stop_walk(canvas);
            if canvas
                .session
                .try_send_message(GoiLenhPhu::build_change_area(target))
            {
                zone.sent_until = Some(now + Duration::from_secs(6));
                crate::clib::diagnostics::record(format_args!(
                    "CT đổi khu cmd=51 map={} từ {} sang {}",
                    zone.map,
                    i16::from(canvas.load_map.area) + 1,
                    i16::from(target) + 1,
                ));
            } else {
                zone.target = None;
                zone.next = now + ZONE_RETRY;
            }
            return Some("CT · đang đổi khu");
        }
        if canvas
            .area_request
            .is_some_and(|(until, owner)| owner == YeuCauKhu::Battlefield && now < until)
        {
            return Some("CT · đang đọc danh sách khu");
        }
        if now >= zone.next && canvas.request_battlefield_area_list(now) {
            zone.next = now + ZONE_RETRY;
            return Some("CT · đang đọc danh sách khu");
        }
        None
    }

    fn fight(
        &mut self,
        canvas: &mut KhungGame,
        target: (i32, i8, i32, i32),
        range: i32,
        now: Instant,
    ) {
        let (id, kind, x, y) = target;
        if self.target != Some((id, kind)) {
            self.stop_walk(canvas);
        }
        self.target = Some((id, kind));
        canvas.game.obj_focus = self.target;
        let reach = canvas.game.battlefield_skill_range().min(range);
        if player_gap(canvas, (x, y)) <= reach {
            self.stop_walk(canvas);
            canvas
                .game
                .try_battlefield_attack(&canvas.session, (id, kind), range);
        } else if reach > 0 {
            self.walk_to(canvas, (x, y), (reach - 8).max(16), now);
        }
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
        clock: Option<GioVietNam>,
    ) -> &'static str {
        debug_assert!(inside_battle(canvas));
        let player = &canvas.game.player.main;
        let map = canvas.load_map.id_map;
        if self.player != Some(player.id) {
            self.clear(canvas);
            canvas.game.prepare_managed_travel();
            self.player = Some(canvas.game.player.main.id);
        }
        canvas.game.managed_route_pending = true;
        if (53..60).contains(&map) && map % 2 != 0 {
            self.home = Some(map + 1);
        } else if self.home.is_none() && FORTS.contains(&map) {
            self.home = Some(map);
        }
        let player = &canvas.game.player.main;
        if canvas.captcha_active()
            || canvas.battlefield_verification_open()
            || canvas.manual_area_open(now)
            || !world_controls_available(canvas)
            || canvas.game.is_selling()
        {
            self.stop_walk(canvas);
            return "CT · chờ đóng hộp thoại";
        }
        if player.action == AC_DIE || player.hp <= 0 {
            self.suspend(canvas);
            return "CT · chờ hồi sinh";
        }

        let range = profile.number(BATTLE_RANGE, 120).clamp(30, 500) as i32;
        let slot = clock
            .filter(|clock| {
                WITCH_TIMES.contains(&clock.minute) && profile.battle_day_allowed(clock.weekday)
            })
            .map(|clock| (clock.day, clock.minute))
            .filter(|&slot| self.witch_slot_done != Some(slot));
        if profile.enabled(BATTLE_XA_NU) {
            if map == ARENA {
                let epoch = canvas.server_events.epoch();
                let witch = canvas
                    .game
                    .vec_players
                    .iter()
                    .filter(|actor| folded(&actor.name) == "xa nu" && eligible(actor, player))
                    .min_by_key(|actor| {
                        (
                            self.target != Some((actor.id, actor.type_object)),
                            player_gap(canvas, (actor.x, actor.y)),
                        )
                    });
                if let Some(actor) = witch {
                    let target = (actor.id, actor.type_object, actor.x, actor.y);
                    self.witch = Some(XaNu {
                        epoch,
                        id: actor.id,
                        seen: now,
                    });
                    self.witch_slot_fighting = self.witch_slot_fighting.or(slot);
                    self.fight(canvas, target, range, now);
                    return "CT · đang ưu tiên Xà nữ";
                }
                if let Some(witch) = self.witch.filter(|witch| witch.epoch == epoch) {
                    let dead = canvas.game.vec_players.iter().any(|actor| {
                        actor.id == witch.id
                            && folded(&actor.name) == "xa nu"
                            && (actor.is_die || actor.hp <= 0 || actor.action == AC_DIE)
                    });
                    if !dead && now.duration_since(witch.seen) < Duration::from_secs(15) {
                        self.stop_walk(canvas);
                        return "CT · chờ thấy lại Xà nữ";
                    }
                    self.witch_slot_done = self.witch_slot_fighting.take().or(slot);
                    self.witch = None;
                }
                if slot.is_some() && slot != self.witch_slot_done {
                    self.walk_to(canvas, WITCH_POINT, 8, now);
                    return "CT · đến điểm chờ Xà nữ";
                }
            } else if slot.is_some() {
                return self.route(canvas, ARENA, now);
            }
        } else {
            self.witch = None;
            self.witch_slot_fighting = None;
        }

        let house_mode = profile.enabled(BATTLE_HOUSE);
        let destination = if house_mode {
            let Some(home) = self.home else {
                self.stop_walk(canvas);
                return "CT · chờ xác định phe";
            };
            let rank = player.name.encode_utf16().fold(0u32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(u32::from(unit))
            }) & i32::MAX as u32;
            FORTS
                .into_iter()
                .filter(|&fort| fort != home)
                .nth((rank % 3) as usize)
                .unwrap_or(ARENA)
        } else {
            ARENA
        };
        if map != destination {
            self.zone = None;
            canvas.discard_battlefield_area_request();
            return self.route(canvas, destination, now);
        }
        if let Some(notice) = self.update_zone(canvas, zone_policy(profile), now) {
            return notice;
        }
        let player = &canvas.game.player.main;
        let target = canvas
            .game
            .vec_players
            .iter()
            .filter(|actor| {
                if !eligible(actor, player) {
                    return false;
                }
                let name = folded(&actor.name);
                if house_mode {
                    !name.contains("linh canh")
                        && !self.home.is_some_and(|home| {
                            fort_names(home).iter().any(|alias| name.contains(alias))
                        })
                        && (name.contains("nha chinh")
                            || fort_names(map).iter().any(|alias| name.contains(alias)))
                } else {
                    actor.type_boss != 2 && TROOPS.iter().any(|alias| name.contains(alias))
                }
            })
            .min_by_key(|actor| {
                (
                    self.target != Some((actor.id, actor.type_object)),
                    player_gap(canvas, (actor.x, actor.y)),
                )
            })
            .map(|actor| (actor.id, actor.type_object, actor.x, actor.y));
        if let Some(target) = target {
            self.fight(canvas, target, range, now);
            if house_mode {
                "CT · đang đánh nhà chính"
            } else {
                "CT · đang đánh quái"
            }
        } else {
            self.stop_walk(canvas);
            if self.target.is_some() && self.target == canvas.game.obj_focus {
                canvas.game.obj_focus = None;
            }
            self.target = None;
            "CT · chờ mục tiêu"
        }
    }
}
