use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;

use crate::game_canvas::KhungGame;
use crate::model::item::DuLieuNhiemVu;
use crate::net::phase3_service::GoiLenhGame;

use super::zone_access::folded;

pub(super) const ENABLED: &str = "pro_Nhiệm vụ bang";
pub(super) const QUEST_MAP: i16 = 34;
pub(super) const QUEST_NPC: (i32, i32) = (432, 144);

const SPOTS: [(&str, i16, i32, i32); 17] = [
    ("cay an thit", 26, 1008, 384),
    ("ruoi hut mau", 25, 120, 792),
    ("ma cay", 25, 1032, 504),
    ("nuoc doc", 25, 360, 240),
    ("doi hang dong", 17, 528, 648),
    ("giun quai thu", 16, 576, 648),
    ("bo cap mau", 16, 240, 984),
    ("chuot ba mat", 8, 768, 336),
    ("bo sat thu", 9, 216, 840),
    ("sen xanh", 9, 792, 336),
    ("meo vang", 11, 648, 792),
    ("bach tuoc gai", 11, 888, 384),
    ("cao xanh", 12, 264, 312),
    ("cua da", 13, 624, 1008),
    ("tom quy", 13, 672, 528),
    ("nhen dam lay", 15, 408, 984),
    ("qua bi ma", 15, 216, 384),
];

#[derive(Default)]
pub(super) struct NhiemVuBang {
    pending: Option<YeuCau>,
    completed: u64,
    timed_out: bool,
    next_walk: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ThaoTac {
    Accept,
    Submit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PhanThuong {
    Gems,
    Gold,
}

#[derive(Clone, Copy)]
struct YeuCau {
    action: ThaoTac,
    reward: PhanThuong,
    snapshots: [u64; 3],
    deadline: Instant,
}

pub(super) enum KetQuaTacVu {
    Talk(PhanThuong, ThaoTac),
    Hunt {
        name: &'static str,
        map: i16,
        position: (i32, i32),
        quest_items: Vec<i16>,
    },
    Waiting,
    Status(&'static str),
}

impl NhiemVuBang {
    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.pending {
            super::shift_instant(&mut request.deadline, paused);
        }
    }

    pub(super) fn settings_changed(&mut self, before: &CauHinhFarm, after: &CauHinhFarm) {
        if !before.enabled(ENABLED) && after.enabled(ENABLED) && self.pending.is_none() {
            *self = Self::default();
        }
    }

    pub(super) fn disconnected(&mut self) {
        self.timed_out |= self.pending.take().is_some();
        self.next_walk = None;
    }

    pub(super) fn can_walk(&mut self, now: Instant) -> bool {
        if self.next_walk.is_some_and(|at| now < at) {
            return false;
        }
        self.next_walk = Some(now + Duration::from_millis(650));
        true
    }

    pub(super) fn update(
        &mut self,
        canvas: &KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        let enabled = profile.enabled(ENABLED);
        if !enabled && self.pending.is_none() {
            return None;
        }
        let inventory = &canvas.game.inven;
        let finished = inventory
            .quests_finish
            .iter()
            .find(|quest| reward_for(quest).is_some());
        let active = inventory
            .quests_doing_sub
            .iter()
            .chain(&inventory.quests_doing_main)
            .find(|quest| reward_for(quest).is_some());
        let snapshots = inventory.quest_snapshots;
        if let Some(request) = self.pending {
            let has_reward = |quest: &DuLieuNhiemVu| reward_for(quest) == Some(request.reward);
            let confirmed = match request.action {
                ThaoTac::Accept => {
                    (snapshots[1] > request.snapshots[1] && finished.is_some_and(has_reward))
                        || (snapshots[2] > request.snapshots[2] && active.is_some_and(has_reward))
                }
                ThaoTac::Submit => {
                    snapshots[1] > request.snapshots[1]
                        && !finished.is_some_and(has_reward)
                        && !active.is_some_and(has_reward)
                }
            };
            if confirmed {
                self.pending = None;
                self.completed += u64::from(request.action == ThaoTac::Submit);
            } else if now >= request.deadline {
                self.pending = None;
                self.timed_out = true;
            } else {
                return enabled.then_some(KetQuaTacVu::Waiting);
            }
        }
        if !enabled {
            return None;
        }
        if self.timed_out {
            return Some(KetQuaTacVu::Status("Nhiệm vụ bang · chưa có xác nhận từ máy chủ"));
        }
        if canvas.game.player.main.my_clan.is_none() {
            return Some(KetQuaTacVu::Status("Nhiệm vụ bang · nhân vật chưa vào bang"));
        }
        if snapshots.contains(&0) {
            return Some(KetQuaTacVu::Status(
                "Nhiệm vụ bang · đang chờ danh sách từ máy chủ",
            ));
        }
        if self.completed >= profile.number("guild_runs", 1).clamp(1, 99) {
            return Some(KetQuaTacVu::Status("Nhiệm vụ bang · đã hoàn thành số lượt đã đặt"));
        }
        if let Some(reward) = finished.and_then(reward_for) {
            return Some(KetQuaTacVu::Talk(reward, ThaoTac::Submit));
        }
        if let Some(quest) = active {
            let detail = folded(&format!(
                "{} {}",
                quest.str_short_detail, quest.str_detail_help
            ));
            if let Some(&(name, map, x, y)) = SPOTS
                .iter()
                .filter(|&&(name, ..)| detail.contains(name))
                .max_by_key(|&&(name, ..)| name.len())
                .filter(|_| matches!(quest.type_quest, 0 | 1))
            {
                let quest_items = if quest.type_quest == 0 {
                    quest
                        .id_targets
                        .iter()
                        .zip(&quest.got)
                        .zip(&quest.totals)
                        .filter_map(|((&id, &got), &total)| (got < total).then_some(id))
                        .collect()
                } else {
                    Vec::new()
                };
                return Some(KetQuaTacVu::Hunt {
                    name,
                    map,
                    position: (x, y),
                    quest_items,
                });
            }
            return Some(KetQuaTacVu::Status(
                "Nhiệm vụ bang · cần xử lý nhiệm vụ đang làm trong game",
            ));
        }
        let reward = if profile.number("guild_reward", 0) == 1 {
            PhanThuong::Gold
        } else {
            PhanThuong::Gems
        };
        if inventory
            .quests_available
            .iter()
            .any(|quest| reward_for(quest) == Some(reward))
        {
            Some(KetQuaTacVu::Talk(reward, ThaoTac::Accept))
        } else {
            Some(KetQuaTacVu::Status(
                "Nhiệm vụ bang · không có nhiệm vụ đã chọn trong danh sách",
            ))
        }
    }

    pub(super) fn send(
        &mut self,
        canvas: &KhungGame,
        reward: PhanThuong,
        action: ThaoTac,
        now: Instant,
    ) {
        let id = match reward {
            PhanThuong::Gems => 1001,
            PhanThuong::Gold => 1000,
        };
        let verb = match action {
            ThaoTac::Accept => 0,
            ThaoTac::Submit => 1,
        };
        if canvas
            .session
            .try_send_message(GoiLenhGame::build_quest(id, 1, verb))
        {
            self.pending = Some(YeuCau {
                reward,
                action,
                snapshots: canvas.game.inven.quest_snapshots,
                deadline: now + Duration::from_secs(8),
            });
        }
    }
}

fn reward_for(quest: &DuLieuNhiemVu) -> Option<PhanThuong> {
    match quest.id {
        -23 => return Some(PhanThuong::Gems),
        -24 => return Some(PhanThuong::Gold),
        1001 if !quest.is_main => return Some(PhanThuong::Gems),
        1000 if !quest.is_main => return Some(PhanThuong::Gold),
        _ => {}
    }
    let name = folded(&quest.name);
    if quest.is_main || !name.contains("bang") {
        return None;
    }
    let details = folded(&format!(
        "{} {} {}",
        quest.name, quest.str_short_detail, quest.str_detail_help
    ));
    if details.contains("ngoc") {
        Some(PhanThuong::Gems)
    } else if details.contains("vang") {
        Some(PhanThuong::Gold)
    } else {
        None
    }
}
