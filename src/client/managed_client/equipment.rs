use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;

use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::DoiTuongGame;
use crate::model::item::{HanhTrang, CachDungMon, VatPham};
use crate::net::phase3_service::GoiLenhGame;

use super::item_popup::{ThaoTacVatPham, HopThoaiVatPham, ThongBaoVatPham};
use super::zone_access::folded;

#[derive(Default)]
pub(super) struct TuMacDo {
    pending: Option<YeuCauMacDo>,
    retry_after: BTreeMap<i32, Instant>,
    next_check: Option<Instant>,
}

struct YeuCauMacDo {
    item: VatPham,
    slot: u8,
    deadline: Instant,
    popup: HopThoaiVatPham,
}

impl TuMacDo {
    pub(super) fn active(&self) -> bool { self.pending.is_some() }

    pub(super) fn resume_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.pending {
            super::shift_instant(&mut request.deadline, paused);
        }
    }

    pub(super) fn advance(
        &mut self,
        canvas: &mut KhungGame,
        policy: &QuyTacMacDo,
        now: Instant,
    ) -> bool {
        let Some(request) = &mut self.pending else { return false };
        if !policy.selected(&request.item) || !request.popup.current(canvas) {
            self.pending = None;
            return false;
        }
        let inventory = &canvas.game.inven;
        let original = inventory.inventory.iter().find(|item| item.item_category == 3 && item.id == request.item.id);
        let unchanged = original.is_some_and(|item| same_gear(item, &request.item)
            && item.is_lock == request.item.is_lock);
        let equipped = original.is_none() && inventory.equip_player.get(&request.slot)
            .is_some_and(|item| same_gear(item, &request.item));
        if now < request.deadline {
            match request.popup.handle(canvas, &request.item, ThaoTacVatPham::Equip, unchanged) {
                Some(ThongBaoVatPham::Confirmed) => return true,
                Some(ThongBaoVatPham::Finished) => {}
                _ if !equipped => return true,
                _ => {}
            }
        }
        if !equipped {
            self.retry_after.insert(request.item.id, now + Duration::from_secs(30));
        }
        self.pending = None;
        self.next_check = Some(now + Duration::from_millis(300));
        true
    }

    pub(super) fn update(
        &mut self,
        canvas: &KhungGame,
        policy: &QuyTacMacDo,
        now: Instant,
    ) -> bool {
        let inventory = &canvas.game.inven;
        if !policy.enabled
            || !inventory.equipment_ready
            || self.next_check.is_some_and(|at| now < at)
        {
            return false;
        }
        self.next_check = Some(now + Duration::from_millis(300));
        self.retry_after.retain(|_, at| now < *at);
        let player = &canvas.game.player.main;
        let candidate = inventory
            .inventory
            .iter()
            .filter(|item| {
                !self.retry_after.contains_key(&item.id)
                    && policy.selected(item)
                    && wearable(item, player)
            })
            .filter_map(|item| Some((item, upgrade_slot(inventory, item)?)))
            .max_by_key(|(item, _)| rank(item));
        let Some((item, slot)) = candidate else {
            return false;
        };
        if !canvas
            .session
            .try_send_message(GoiLenhGame::build_use_item(item.id as i8, slot as i8))
        {
            return false;
        }
        self.pending = Some(YeuCauMacDo {
            item: item.clone(),
            slot,
            deadline: now + Duration::from_secs(10),
            popup: HopThoaiVatPham::new(canvas),
        });
        true
    }
}

pub(super) struct QuyTacMacDo {
    enabled: bool,
    names: Option<Vec<String>>,
}

impl QuyTacMacDo {
    pub(super) fn new(profile: &CauHinhFarm) -> Self {
        Self {
            enabled: profile.enabled("equip"),
            names: profile.enabled("equip_limit_names").then(|| {
                profile.text("equip_names").unwrap_or_default().split([',', '\n'])
                    .map(normalized_name).filter(|name| !name.is_empty()).collect()
            }),
        }
    }

    fn selected(&self, item: &VatPham) -> bool {
        self.enabled && matches!(item.inventory_use(), CachDungMon::Equip(_))
            && self.names.as_ref().is_none_or(|names| names.contains(&equipment_name(item)))
    }

    pub(super) fn reserved(&self, canvas: &KhungGame, item: &VatPham) -> bool {
        self.selected(item) && (self.names.is_some() || wearable(item, &canvas.game.player.main)
            && (!canvas.game.inven.equipment_ready || upgrade_slot(&canvas.game.inven, item).is_some()))
    }
}

fn wearable(item: &VatPham, player: &DoiTuongGame) -> bool {
    !item.id_is_slot && (0..=i32::from(i8::MAX)).contains(&item.id)
        && (item.class_char_item == 4 || item.class_char_item == player.clazz)
        && (0..=player.lv).contains(&item.lv_item) && (0..=4).contains(&item.color_name_item)
}

fn same_gear(item: &VatPham, original: &VatPham) -> bool {
    item.image_id == original.image_id && item.type_only_item == original.type_only_item
        && rank(item) == rank(original) && equipment_name(item) == equipment_name(original)
}

fn equipment_name(item: &VatPham) -> String {
    let name = if item.item_name_exclude_lv.trim().is_empty() {
        &item.item_name
    } else {
        &item.item_name_exclude_lv
    };
    normalized_name(name)
}

fn normalized_name(name: &str) -> String {
    let folded = folded(name);
    let name = folded
        .strip_suffix("[khoa]")
        .or_else(|| folded.strip_suffix("(khoa)"))
        .unwrap_or(&folded)
        .trim_end();
    let name = match name.rsplit_once('+') {
        Some((base, tier))
            if !tier.is_empty() && tier.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            base.trim_end()
        }
        _ => name,
    };
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn rank(item: &VatPham) -> (i16, i8, i8) {
    (item.lv_item, item.color_name_item, item.tier)
}

fn upgrade_slot(inventory: &HanhTrang, item: &VatPham) -> Option<u8> {
    let CachDungMon::Equip(slot) = item.inventory_use() else {
        return None;
    };
    let slot = if slot == -1 {
        [3, 9]
            .into_iter()
            .min_by_key(|slot| inventory.equip_player.get(slot).map(rank))?
    } else {
        u8::try_from(slot).ok()?
    };
    match inventory.equip_player.get(&slot) {
        None => Some(slot),
        Some(equipped) if equipped.lv_item >= 0 && rank(item) > rank(equipped) => Some(slot),
        _ => None,
    }
}
