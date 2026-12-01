use std::time::{Duration, Instant};

use knight_client::managed::AUTO_CREATE_CHARACTER;

use crate::clib::rms::{load_rms, save_rms};
use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::{AC_DIE, CAT_MONSTER};
use crate::model::item::{HanhTrang, DuLieuNhiemVu};
use crate::net::global_service::DichVuMang;
use crate::net::phase3_service::GoiLenhGame;
use crate::screen::game_screen::MucTieuNhiemVu;

use super::{folded, walk_farm_hop, within_farm_radius, world_controls_available, ClientTuDong};

const LAST_QUEST: i16 = 11;
const STARTER_SPOT: (i32, i32) = (120, 288);
const RESPONSE_TIME: Duration = Duration::from_secs(10);
const MOVEMENT_INTERVAL: Duration = Duration::from_millis(650);
const HUNT_SPOTS: &[(i16, i16, (i32, i32), &str)] = &[
    (1, 0, (792, 504), "slime"),
    (2, 6, (336, 408), "cay quai vat"),
    (3, 10, (456, 312), "ong khong lo"),
    (5, 14, (408, 432), "thuy quai"),
    (7, 15, (120, 96), "qua bi ma"),
    (8, 16, (624, 648), "qua bi ma"),
    (9, 17, (552, 192), "doi hang dong"),
    (11, 18, (456, 312), "soi bat tu"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThaoTac {
    Accept,
    Return,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NhiemVu {
    id: i16,
    action: ThaoTac,
    npc: i16,
    source: usize,
}

struct DangCho {
    task: NhiemVu,
    snapshots: [u64; 3],
    deadline: Instant,
    absent_since: Option<Instant>,
}

struct MoMenuNpc {
    task: NhiemVu,
    ready: Instant,
}

struct PhanHoiNpc {
    npc: i16,
    quest: String,
    requested_menu: bool,
    cursor: u64,
    epoch: u64,
    manual_revision: u64,
    expires: Instant,
}

#[derive(Default)]
pub(super) struct LamChinhTuyen {
    owner: Option<i32>,
    checkpoint: u8,
    done: bool,
    pending: Option<DangCho>,
    opening_npc: Option<MoMenuNpc>,
    npc_reply: Option<PhanHoiNpc>,
    retries: Option<(NhiemVu, u8)>,
    next_action: Option<Instant>,
    next_move: Option<Instant>,
    route_owned: bool,
    step: Option<(i16, Option<ThaoTac>)>,
}

enum KetQuaTacVu {
    Farm,
    Done,
    Wait(String),
    Starter,
    Talk(NhiemVu, String),
    Hunt(DuLieuNhiemVu),
}

fn find(quests: &[DuLieuNhiemVu], id: i16) -> bool {
    quests.iter().any(|quest| quest.is_main && quest.id == id)
}

fn remaining_objectives(quest: &DuLieuNhiemVu) -> Vec<i16> {
    quest
        .id_targets
        .iter()
        .zip(&quest.got)
        .zip(&quest.totals)
        .filter_map(|((&id, &got), &total)| (got < total).then_some(id))
        .collect()
}

impl DangCho {
    fn confirmed(&mut self, inventory: &HanhTrang, now: Instant) -> bool {
        let id = self.task.id;
        let fresh = |index: usize| inventory.quest_snapshots[index] > self.snapshots[index];
        let active = find(&inventory.quests_doing_main, id);
        let ready = find(&inventory.quests_finish, id);
        if self.task.action == ThaoTac::Accept {
            return fresh(2) && active || fresh(1) && ready;
        }
        let offered_again = fresh(0) && find(&inventory.quests_available, id);
        if !fresh(self.task.source) || active || ready || offered_again {
            self.absent_since = None;
            return false;
        }
        let since = *self.absent_since.get_or_insert(now);
        now.duration_since(since) >= Duration::from_millis(500)
    }
}

impl LamChinhTuyen {
    pub(super) fn disconnected(&mut self) {
        *self = Self::default();
    }

    fn plan(&mut self, canvas: &KhungGame, now: Instant) -> KetQuaTacVu {
        let player = &canvas.game.player.main;
        if self.owner != Some(player.id) {
            *self = Self {
                owner: Some(player.id),
                ..Self::default()
            };
            self.checkpoint = canvas
                .main_quest_record_key()
                .and_then(|key| load_rms(&key))
                .and_then(|bytes| bytes.first().copied())
                .unwrap_or(0);
        }
        if self.done {
            return KetQuaTacVu::Farm;
        }
        let inventory = &canvas.game.inven;
        if inventory.quest_snapshots.contains(&0) || canvas.level_progress.is_none() {
            return KetQuaTacVu::Wait("chờ danh sách nhiệm vụ từ máy chủ".into());
        }
        let mut lists = inventory
            .quests_available
            .iter()
            .chain(&inventory.quests_doing_main)
            .chain(&inventory.quests_finish)
            .filter(|quest| quest.is_main);
        let has_later = lists.clone().any(|quest| quest.id > LAST_QUEST);
        let has_early = lists.any(|quest| (0..=LAST_QUEST).contains(&quest.id));
        if has_later
            || !has_early
                && (self.checkpoint == 1
                    || player.lv >= 40 && self.checkpoint == 2 && self.pending.is_none())
        {
            return self.complete(canvas);
        }
        if self.checkpoint == 2 && self.pending.is_none() {
            self.save_checkpoint(canvas, 0);
        }

        if let Some(pending) = &mut self.pending {
            let task = pending.task;
            if pending.confirmed(inventory, now) {
                self.pending = None;
                self.retries = None;
                self.opening_npc = None;
                self.next_action = Some(now + Duration::from_millis(750));
                if task.id == LAST_QUEST && task.action == ThaoTac::Return {
                    return self.complete(canvas);
                }
                return KetQuaTacVu::Wait(format!("máy chủ đã xác nhận NV {}", task.id));
            }
            if now < pending.deadline || pending.absent_since.is_some() {
                return KetQuaTacVu::Wait(format!("chờ máy chủ xác nhận NV {}", task.id));
            }
            self.pending = None;
            self.opening_npc = None;
            if self.checkpoint == 2 {
                self.save_checkpoint(canvas, 0);
            }
            self.next_action = Some(now + Duration::from_secs(1));
        }

        let limit = if player.lv < 40 { 2 } else { LAST_QUEST };
        // On an equal ID a ready-to-return row takes priority over an old in-progress row.
        let next = [
            (0, &inventory.quests_available),
            (2, &inventory.quests_doing_main),
            (1, &inventory.quests_finish),
        ]
        .into_iter()
        .flat_map(|(source, quests)| quests.iter().map(move |quest| (source, quest)))
        .filter(|(_, quest)| quest.is_main && (0..=limit).contains(&quest.id))
        .max_by_key(|(_, quest)| quest.id);
        let Some((source, quest)) = next else {
            return if player.lv <= 1 && !has_early {
                KetQuaTacVu::Starter
            } else {
                KetQuaTacVu::Farm
            };
        };
        if source == 2 && quest.id == 2 && player.lv < 13 {
            return KetQuaTacVu::Farm;
        }

        let objectives_complete = !quest.id_targets.is_empty()
            && quest.id_targets.len() == quest.got.len()
            && quest.got.len() == quest.totals.len()
            && remaining_objectives(quest).is_empty();
        if source == 2
            && quest.type_quest < 2
            && !matches!(quest.id, 0 | 4 | 6 | 10)
            && !objectives_complete
        {
            return KetQuaTacVu::Hunt(quest.clone());
        }
        let action = if source == 0 {
            ThaoTac::Accept
        } else {
            ThaoTac::Return
        };
        let npc = if action == ThaoTac::Accept {
            quest.id_npc_from
        } else {
            quest.id_npc_to
        };
        KetQuaTacVu::Talk(
            NhiemVu {
                id: quest.id,
                action,
                npc,
                source,
            },
            quest.name.clone(),
        )
    }

    fn complete(&mut self, canvas: &KhungGame) -> KetQuaTacVu {
        self.save_checkpoint(canvas, 1);
        self.done = true;
        self.pending = None;
        self.opening_npc = None;
        KetQuaTacVu::Done
    }

    fn save_checkpoint(&mut self, canvas: &KhungGame, value: u8) {
        if self.checkpoint != value {
            if let Some(key) = canvas.main_quest_record_key() {
                save_rms(&key, &[value]);
            }
            self.checkpoint = value;
        }
    }

    fn begin_step(&mut self, canvas: &mut KhungGame, step: (i16, Option<ThaoTac>)) {
        if self.step != Some(step) || !self.route_owned {
            canvas.game.cancel_managed_walk();
            canvas.game.managed_farm_anchor = None;
            canvas.game.managed_farm_paused = false;
            self.next_move = None;
            self.step = Some(step);
        }
        self.route_owned = true;
    }

    fn release(&mut self, canvas: &mut KhungGame) {
        if self.route_owned {
            canvas.game.cancel_managed_walk();
            canvas.game.managed_route_pending = false;
            canvas.game.managed_farm_anchor = None;
            self.route_owned = false;
        }
    }

    fn may_move(&mut self, now: Instant) -> bool {
        if self.next_move.is_some_and(|next| now < next) {
            return false;
        }
        self.next_move = Some(now + MOVEMENT_INTERVAL);
        true
    }

    fn expect_npc_reply(
        &mut self,
        canvas: &KhungGame,
        npc: i8,
        quest: &str,
        requested_menu: bool,
        now: Instant,
    ) {
        self.npc_reply = Some(PhanHoiNpc {
            npc: i16::from(npc),
            quest: folded(quest),
            requested_menu,
            cursor: canvas.server_events.cursor(),
            epoch: canvas.server_events.epoch(),
            manual_revision: canvas.game.npc_interaction_revision,
            expires: now + RESPONSE_TIME,
        });
    }

    fn close_npc_reply(&mut self, canvas: &mut KhungGame, now: Instant) {
        let Some(reply) = &self.npc_reply else { return };
        if now >= reply.expires
            || canvas.server_events.epoch() != reply.epoch
            || canvas.game.npc_interaction_revision != reply.manual_revision
        {
            self.npc_reply = None;
            return;
        }
        let owned = canvas.menu2.is_show_menu
            && canvas.menu2.is_sv
            && canvas
                .game
                .pending_dynamic_menu
                .as_ref()
                .is_some_and(|menu| {
                    menu.npc_id == reply.npc
                        && canvas.server_events.since(reply.cursor).any(|event| {
                            matches!(
                                event, crate::net::server_events::SuKienMayChu::Menu(npc, menu_id)
                                    if *npc == menu.npc_id && *menu_id == menu.menu_id
                            )
                        })
                        && (reply.requested_menu
                            || menu.options.iter().any(|label| {
                                let label = folded(label);
                                label == "nhiem vu"
                                    || !reply.quest.is_empty() && label.contains(&reply.quest)
                            }))
                });
        if owned {
            canvas.menu2.do_close_menu();
            canvas.game.pending_dynamic_menu = None;
            self.npc_reply = None;
        }
    }

    fn talk(&mut self, canvas: &mut KhungGame, task: NhiemVu, name: &str, now: Instant) -> String {
        self.begin_step(canvas, (task.id, Some(task.action)));
        canvas.game.managed_route_pending = true;
        self.close_npc_reply(canvas, now);
        let verb = if task.action == ThaoTac::Accept {
            "nhận"
        } else {
            "trả"
        };
        let description = format!("{verb} NV {} · {name}", task.id);
        let attempts = self
            .retries
            .filter(|(last, _)| *last == task)
            .map_or(0, |(_, attempts)| attempts);
        if attempts >= 3 {
            return format!(
                "máy chủ chưa xác nhận NV {} sau 3 lần. Mở lại nick để tiếp tục.",
                task.id
            );
        }
        if !world_controls_available(canvas) || self.next_action.is_some_and(|next| now < next) {
            return description;
        }
        let here = (canvas.game.player.main.x, canvas.game.player.main.y);
        let visible = canvas
            .game
            .vec_players
            .iter()
            .find(|actor| {
                !actor.is_remove
                    && actor.is_npc_actor()
                    && (actor.id == i32::from(task.npc)
                        || i16::from(actor.get_npc_wire_id()) == task.npc)
            })
            .or_else(|| {
                (task.id == 6 && task.action == ThaoTac::Return)
                    .then(|| {
                        canvas.game.vec_players.iter().find(|actor| {
                            !actor.is_remove
                                && actor.is_npc_actor()
                                && folded(&actor.name) == "zoro"
                        })
                    })
                    .flatten()
            });
        let Some(npc) = visible
            .map(|actor| actor.get_npc_wire_id())
            .or_else(|| i8::try_from(task.npc).ok())
        else {
            return format!("chưa xác định NPC của NV {}", task.id);
        };
        if let Some(npc) = visible {
            let target = (npc.x, npc.y);
            if !within_farm_radius(here, target, 55) {
                if self.may_move(now) {
                    let _ = canvas
                        .game
                        .walk_to_managed_farm_position(&canvas.load_map, target, 45);
                }
                return format!("đang đến NPC để {description}");
            }
        } else if !self
            .opening_npc
            .as_ref()
            .is_some_and(|open| open.task == task && now >= open.ready)
        {
            if !self
                .opening_npc
                .as_ref()
                .is_some_and(|open| open.task == task)
                && canvas
                    .session
                    .try_send_message(GoiLenhGame::build_getlist_from_npc(npc))
            {
                self.opening_npc = Some(MoMenuNpc {
                    task,
                    ready: now + Duration::from_millis(600),
                });
                self.expect_npc_reply(canvas, npc, name, true, now);
            }
            return format!("đang mở NPC để {description}");
        }
        canvas.game.cancel_managed_walk();
        let action = i8::from(task.action == ThaoTac::Return);
        if canvas
            .session
            .try_send_message(GoiLenhGame::build_quest(task.id, 0, action))
        {
            if self.npc_reply.is_none() {
                self.expect_npc_reply(canvas, npc, name, false, now);
            }
            self.retries = Some((task, attempts + 1));
            self.pending = Some(DangCho {
                task,
                snapshots: canvas.game.inven.quest_snapshots,
                deadline: now + RESPONSE_TIME,
                absent_since: None,
            });
            if task.id == LAST_QUEST && task.action == ThaoTac::Return {
                self.save_checkpoint(canvas, 2);
            }
            if task.id == 0 && task.action == ThaoTac::Accept {
                DichVuMang::save_rms_server(&canvas.session, 0, 1, Some(&[255, 0]));
            }
        }
        description
    }
}

impl ClientTuDong {
    pub(super) fn update_main_quest(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let enabled = self.launch.farm.enabled(AUTO_CREATE_CHARACTER)
            && canvas.entered_selected_character();
        let story = &mut self.main_quest;
        if !enabled || canvas.game.is_selling() || canvas.game.player.main.action == AC_DIE {
            story.npc_reply = None;
            story.release(canvas);
            return false;
        }
        story.close_npc_reply(canvas, now);
        if !story.done && canvas.game.player.main.lv <= 1 {
            close_intro_notice(canvas);
        }
        let work = story.plan(canvas, now);
        let notice = match work {
            KetQuaTacVu::Farm | KetQuaTacVu::Done => {
                story.release(canvas);
                if matches!(work, KetQuaTacVu::Done) {
                    self.move_notice = Some((
                        "Chính tuyến · đã xong, tiếp tục theo cấu hình Farm".into(),
                        now + Duration::from_secs(8),
                    ));
                }
                return false;
            }
            KetQuaTacVu::Wait(notice) => {
                if !story.route_owned {
                    canvas.game.cancel_managed_walk();
                    story.route_owned = true;
                }
                canvas.game.managed_route_pending = true;
                notice
            }
            KetQuaTacVu::Starter => self.start_main_quest(canvas, now),
            KetQuaTacVu::Talk(task, name) => story.talk(canvas, task, &name, now),
            KetQuaTacVu::Hunt(quest) => self.hunt_main_quest(canvas, &quest, now),
        };
        self.farm_notice = format!("Chính tuyến · {notice}");
        true
    }

    fn start_main_quest(&mut self, canvas: &mut KhungGame, now: Instant) -> String {
        self.main_quest
            .begin_step(canvas, (0, Some(ThaoTac::Accept)));
        if canvas.load_map.id_map != 0 {
            return self.travel_for_main_quest(canvas, 0, now);
        }
        if !canvas.game.vec_players.iter().any(|actor| {
            actor.is_npc_actor()
                && !actor.is_remove
                && (actor.id == 0 || actor.get_npc_wire_id() == 0)
        }) {
            canvas.game.managed_route_pending = true;
            if world_controls_available(canvas) && self.main_quest.may_move(now) {
                let _ =
                    canvas
                        .game
                        .walk_to_managed_farm_position(&canvas.load_map, STARTER_SPOT, 40);
            }
            return "đang tìm NPC mở đầu".into();
        }
        self.main_quest.talk(
            canvas,
            NhiemVu {
                id: 0,
                action: ThaoTac::Accept,
                npc: 0,
                source: 0,
            },
            "Mở đầu",
            now,
        )
    }

    fn travel_for_main_quest(&mut self, canvas: &mut KhungGame, id: i16, now: Instant) -> String {
        canvas.game.managed_route_pending = true;
        let Some(name) = self.farm_map_name(canvas, id) else {
            return format!("chưa có tên map {id}");
        };
        if !world_controls_available(canvas) || !self.main_quest.may_move(now) {
            return format!("đang đến {name}");
        }
        let current = canvas.load_map.name_map.trim().to_lowercase();
        if let Some(hop) = self.farm_exit_to(canvas, &current, Some(id), &name) {
            walk_farm_hop(canvas, &hop, now);
        } else if canvas.farm_stone.can_attempt(&canvas.game) {
            let destinations = self.farm_stone_destinations(canvas, Some(id), &name);
            canvas.farm_stone.approach(
                &mut canvas.game,
                &canvas.load_map,
                &canvas.session,
                destinations,
                now,
            );
        } else {
            return format!("chưa tìm được đường đến {name}");
        }
        format!("đang đến {name}")
    }

    fn hunt_main_quest(
        &mut self,
        canvas: &mut KhungGame,
        quest: &DuLieuNhiemVu,
        now: Instant,
    ) -> String {
        self.main_quest.begin_step(canvas, (quest.id, None));
        let description = format!("NV {} · {}", quest.id, quest.name);
        let Some(&(_, map, anchor, name)) = HUNT_SPOTS.iter().find(|(id, ..)| *id == quest.id)
        else {
            canvas.game.managed_route_pending = true;
            return format!("chưa có bãi cho {description}");
        };
        if canvas.load_map.id_map != map {
            return self.travel_for_main_quest(canvas, map, now);
        }
        if !world_controls_available(canvas) {
            canvas.game.managed_route_pending = true;
            return description;
        }
        let game = &mut canvas.game;
        let here = (game.player.main.x, game.player.main.y);
        let remaining = remaining_objectives(quest);
        let (catalog_ids, items) = if quest.type_quest == 0 {
            (Vec::new(), remaining)
        } else {
            (remaining, Vec::new())
        };
        let target = MucTieuNhiemVu::Main { catalog_ids, name };
        let nearest_drop = game
            .inven
            .active_drops
            .iter()
            .filter(|drop| {
                drop.type_object == 5
                    && items.contains(&drop.image_id)
                    && drop.can_request_pickup()
                    && drop
                        .owner_id
                        .is_none_or(|owner| owner == game.player.main.id)
            })
            .filter_map(|drop| drop.ground_position())
            .filter(|&pos| within_farm_radius(pos, anchor, 400))
            .min_by_key(|&pos| {
                crate::game_objects::main_object::distance(here.0, here.1, pos.0, pos.1)
            });
        let approach_drop = nearest_drop.filter(|&pos| !within_farm_radius(here, pos, 85));
        game.managed_farm_anchor = Some(anchor);
        game.managed_quest_target = Some(target);
        game.managed_quest_items = items;
        game.managed_route_pending = approach_drop.is_some();
        let can_attack = game.auto_combat_target(here.0, here.1).is_some();
        let approach = approach_drop.or_else(|| {
            if can_attack || nearest_drop.is_some() {
                return None;
            }
            let target = game.managed_quest_target.as_ref().unwrap();
            game.vec_players
                .iter()
                .filter(|actor| {
                    actor.type_object == CAT_MONSTER
                        && actor.hp > 0
                        && !actor.is_die
                        && !actor.is_remove
                        && target.matches(actor)
                        && within_farm_radius((actor.x, actor.y), anchor, 400)
                })
                .map(|actor| (actor.x, actor.y))
                .min_by_key(|&(x, y)| {
                    crate::game_objects::main_object::distance(here.0, here.1, x, y)
                })
                .or_else(|| (!within_farm_radius(here, anchor, 45)).then_some(anchor))
        });
        if let Some(destination) = approach {
            game.managed_route_pending = true;
            if self.main_quest.may_move(now) {
                let _ = game.walk_to_managed_farm_position(&canvas.load_map, destination, 36);
            }
        }
        self.farm_automation
            .update(canvas, &self.launch.farm, true, now);
        description
    }
}

fn close_intro_notice(canvas: &mut KhungGame) {
    if canvas.current_dialog.as_ref().is_some_and(|dialog| {
        !dialog.is_waiting
            && dialog.server_dialog_meta.is_none()
            && dialog.cmd_list.len() == 1
            && dialog
                .message()
                .starts_with("Hành trình của bạn bắt đầu ở đây.")
    }) {
        canvas.current_dialog = None;
    }
}
