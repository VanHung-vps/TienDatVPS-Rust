use std::collections::{BTreeMap, HashMap, HashSet};

use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, VCENTER};
use crate::clib::m_image::Anh;
use crate::map::load_map::{BanDo, T_MAP_SLOW};
use crate::model::av_main::TaiNguyenGiaoDien;
use crate::model::cres;
use crate::net::phase3_service::load_rms_image;

#[derive(Clone, Debug, Default)]
pub struct ChiTietThuocTinh {
    pub id: usize,
    pub value: i32,
    pub max_dam: i32,
}

impl ChiTietThuocTinh {
    pub fn new(id: usize, value: i32) -> Self {
        Self {
            id,
            value,
            max_dam: 0,
        }
    }

    pub fn with_max_dam(id: usize, value: i32, max_dam: i32) -> Self {
        Self { id, value, max_dam }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MauThuocTinh {
    pub name: String,
    pub color: i8,
    pub is_percent: i8,
}

#[derive(Clone, Debug, Default)]
pub struct MauTieuHao {
    pub id: i16,
    pub icon_id: i16,
    pub price: i64,
    pub name: String,
    pub content: String,
    pub type_potion: i8,
    pub money_type: i8,
    pub sell_potion: i8,
    pub value_potion: i16,
    pub can_trade: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MauTrangBi {
    pub id: i16,
    pub name: String,
    pub type_item: i8,
    pub id_part_item: i8,
    pub class_item: i8,
    pub icon_id: i16,
    pub values: Vec<i32>,
    pub value_names: Vec<i8>,
}

/// Maps `type_only_item` (0..=11) -> equip slot index (`MainTemplateItem.mItem_Rotate_Tem_Equip`).
pub const M_ITEM_ROTATE_TEM_EQUIP: [i8; 13] = [1, 7, 6, 2, -1, 4, 8, 10, 0, 0, 0, 0, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachDungMon {
    Equip(i8),
    Use,
    Open,
    Quest,
}

impl CachDungMon {
    pub fn label(self) -> &'static str {
        match self {
            Self::Equip(_) => "Mặc trang bị",
            Self::Use | Self::Quest => "Sử dụng",
            Self::Open => "Mở",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChiSoPet {
    pub age_hours: i32,
    pub experience: i16,
    pub food: i16,
    pub food_max: i16,
    pub groups: [i16; 4],
    pub group_max: i16,
    pub sprite_id: i16,
    pub sprite_rows: i32,
}

#[derive(Clone, Debug, Default)]
pub struct VatPham {
    pub id: i32,
    // Equipment inspection messages put the equipment slot in the ID field.
    pub id_is_slot: bool,
    pub item_name: String,
    pub item_name_exclude_lv: String,
    pub content: String,
    pub image_id: i16,
    pub item_category: i8, // 3 equip, 4 potion, 5 quest, 7 material, 9 pet
    pub type_only_item: i8,
    pub id_tem: Option<i16>,
    pub tier: i8,
    pub color_name_item: i8,
    pub class_char_item: i8,
    pub lv_item: i16,
    pub id_part: i16,
    pub num_potion: i16,
    pub type_potion: i8,
    pub price_item: i64,
    pub price_type: i8, // 0 coin, 1 gem
    pub can_sell: i8,
    pub can_trade: i8,
    pub is_lock: i8,
    pub time_use: i32,
    pub type_material: i8,
    pub value: i32,
    pub can_sell_for_other: i8,
    pub time_default_fashion: i32,
    pub dia_hoi_event: String,
    pub minfo: Vec<ChiTietThuocTinh>,
    pub pet_stats: Option<ChiSoPet>,
    pub index_sort: i8,
}

impl VatPham {
    /// `TabShopNew.commandPointer(11)`: NPC resale price, independent of purchase price.
    pub fn resale_price(&self, inventory: &HanhTrang) -> i64 {
        match self.item_category {
            3 if self.color_name_item == 0 => 1,
            3 if self.color_name_item == 1 => 3,
            3 => {
                let level = i64::from(self.lv_item.max(0)) / i64::from(inventory.heso_lv.max(1));
                let color = 100 + i64::from(self.color_name_item) * i64::from(inventory.heso_color);
                ((1 + level) * i64::from(inventory.price_sell_item) * color / 100)
                    .clamp(0, i64::from(inventory.max_price_item.max(0)))
            }
            5 => i64::from(self.num_potion.max(0)) * i64::from(inventory.price_sell_quest.max(0)),
            _ => i64::from(inventory.price_sell_potion.max(0)),
        }
    }

    pub fn gem_sockets(&self, inventory: &HanhTrang) -> Vec<Option<i16>> {
        self.minfo.iter()
            .filter(|info| inventory.attr_meta.get(info.id).is_some_and(|meta| meta.is_percent == 4))
            .map(|info| i16::try_from(info.value).ok().filter(|id| *id >= 0))
            .collect()
    }

    pub fn dot_number(mut n: i64) -> String {
        if n < 0 {
            return format!("-{}", Self::dot_number(-n));
        }
        let s = n.to_string();
        let bytes = s.as_bytes();
        let mut out = String::new();
        for (idx, &b) in bytes.iter().enumerate() {
            if idx > 0 && (bytes.len() - idx) % 3 == 0 {
                out.push('.');
            }
            out.push(b as char);
        }
        let _ = &mut n;
        out
    }

    pub fn percent_str(is_percent: i8, val: i32) -> String {
        match is_percent {
            1 => {
                if val % 100 == 0 {
                    format!("{}%", val / 100)
                } else if val % 10 == 0 {
                    format!("{}.{}%", val / 100, (val % 100).abs() / 10)
                } else {
                    format!("{}.{:02}%", val / 100, (val % 100).abs())
                }
            }
            2 => {
                if val % 10 == 0 {
                    format!("{}%", val / 10)
                } else {
                    format!("{}.{}%", val / 10, (val % 10).abs())
                }
            }
            _ => val.to_string(),
        }
    }

    /// Exact port of `MainItem.getNopercent(int)` used for `mKhangChar[0..5]`.
    pub fn no_percent_str(val: i32) -> String {
        if val % 100 == 0 {
            format!("{}", val / 100)
        } else if val % 10 == 0 {
            format!("{}.{}", val / 100, (val % 100).abs() / 10)
        } else {
            format!("{}.{:02}", val / 100, (val % 100).abs())
        }
    }

    pub fn new_potion(
        id: i32,
        image_id: i16,
        name: String,
        content: String,
        num: i16,
        cat: i8,
        price: i64,
        type_potion: i8,
        price_type: i8,
        can_sell: i8,
        can_trade: i8,
    ) -> Self {
        Self {
            id,
            image_id,
            item_name: name,
            content,
            num_potion: num,
            item_category: cat,
            price_item: price,
            type_potion,
            price_type,
            can_sell,
            can_trade,
            index_sort: 0,
            ..Default::default()
        }
    }

    pub fn new_material(
        id: i32,
        name: String,
        image_id: i16,
        cat: i8,
        price: i64,
        price_type: i8,
        content: String,
        value: i32,
        type_material: i8,
        num: i16,
        can_sell: i8,
        can_trade: i8,
    ) -> Self {
        Self {
            id,
            item_name: name,
            image_id,
            item_category: cat,
            price_item: price,
            price_type,
            content,
            value,
            type_material,
            num_potion: num,
            can_sell,
            can_trade,
            index_sort: 2,
            ..Default::default()
        }
    }

    pub fn display_name(&self) -> String {
        if self.item_name.is_empty() {
            return self.item_name_exclude_lv.clone();
        }
        if self.tier > 0 && !self.item_name.contains('+') {
            format!("{} +{}", self.item_name, self.tier)
        } else {
            self.item_name.clone()
        }
    }

    pub fn inventory_use(&self) -> CachDungMon {
        if self.item_category == 5 {
            return CachDungMon::Quest;
        }
        let name = if self.item_name.is_empty() { &self.item_name_exclude_lv } else { &self.item_name };
        let name = name.trim().to_lowercase();
        if name.split_whitespace().next().is_some_and(|word| matches!(word, "rương" | "hộp")) {
            return CachDungMon::Open;
        }
        // Java uses wear slots for types 0 through 11. Other type-3 items use the generic action.
        if self.item_category == 3 && (0..12).contains(&self.type_only_item) {
            return CachDungMon::Equip(M_ITEM_ROTATE_TEM_EQUIP[self.type_only_item as usize]);
        }
        CachDungMon::Use
    }

    pub fn identity_caption(&self) -> String {
        if self.id_is_slot {
            format!("Loại {}", self.item_category)
        } else {
            format!("ID {} / Loại {}", self.id, self.item_category)
        }
    }

    pub fn price_caption(&self, label: &str, coin_label: &str, gem_label: &str) -> Option<String> {
        let currency = if self.price_type == 1 { gem_label } else { coin_label };
        (self.price_item > 0).then(|| format!("{label}: {} {currency}", Self::dot_number(self.price_item)))
    }

    pub fn tooltip_lines(
        &self,
        inventory: &HanhTrang,
        coin_label: &str,
        gem_label: &str,
        class_names: &[&str],
        player_clazz: i8,
        lv_req_prefix: &str,
        price_prefix: Option<&str>,
    ) -> Vec<(String, i8)> {
        self.tooltip_rows(inventory, coin_label, gem_label, class_names, player_clazz, lv_req_prefix, price_prefix)
            .into_iter().map(|(line, color, _)| (line, color)).collect()
    }

    pub fn tooltip_rows(
        &self,
        inventory: &HanhTrang,
        coin_label: &str,
        gem_label: &str,
        class_names: &[&str],
        player_clazz: i8,
        lv_req_prefix: &str,
        price_prefix: Option<&str>,
    ) -> Vec<(String, i8, Option<usize>)> {
        let mut out = Vec::new();
        if self.item_category == 3 && self.class_char_item >= 0 && (self.class_char_item as usize) < class_names.len() {
            let color = if self.class_char_item == player_clazz { 0 } else { 6 };
            out.push((format!("[{}]", class_names[self.class_char_item as usize]), color, None));
        }
        if self.lv_item > 0 && self.type_only_item != 14 {
            out.push((format!("{}{}", lv_req_prefix, self.lv_item), 0, None));
        }
        if let Some(price) = price_prefix.and_then(|label| self.price_caption(label, coin_label, gem_label)) {
            out.push((price, 2, None));
        }
        if !self.content.is_empty() {
            out.push((self.content.clone(), 0, None));
        }
        let mut attributes: Vec<_> = self.minfo.iter().collect();
        attributes.sort_by_key(|info| info.id);
        for info in attributes {
            let Some(meta) = inventory.attr_meta.get(info.id) else { continue };
            if meta.name.is_empty() || meta.is_percent == 4 || inventory.hidden_attr_formats.contains(&meta.is_percent) {
                continue;
            }
            let line = if info.value == 0 || meta.is_percent == 7 {
                meta.name.clone()
            } else {
                let mut value = match meta.is_percent {
                    2 => format!("{},{}s", info.value / 1000, (info.value % 1000).abs() / 100),
                    3 => format!("{}$", info.value),
                    6 => format!("{} {}", info.value, coin_label),
                    _ if info.id == 70 => Self::dot_number(i64::from(info.value)),
                    _ => Self::percent_str(meta.is_percent, info.value),
                };
                if self.type_only_item == 14 && info.max_dam > 0 {
                    value.push_str(&format!("-{}", info.max_dam));
                }
                format!("{}: {value}", meta.name)
            };
            out.push((line, meta.color, Some(info.id)));
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct DoRot {
    pub id: i32,
    pub type_object: i8, // 3 equip, 4 potion, 5 quest, 7 material
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub to_x: i32,
    pub to_y: i32,
    pub vx: i32,
    pub vy: i32,
    pub time: i32,
    pub image_id: i16,
    pub color_name: i8,
    pub time_remove: i32,
    pickup_requested_at: Option<i32>,
    pub(crate) owner_id: Option<i32>,
    has_ground_position: bool,
    distant_pickup_attempted: bool,
    follows_local_collector: bool,
    pub is_remove: bool,
    pub is_run_attack: bool,
    pub age_ticks: i32,
    in_water: bool,
}

impl DoRot {
    pub fn new(
        id: i32,
        type_object: i8,
        name: String,
        mut x: i32,
        mut y: i32,
        max_w: i32,
        max_h: i32,
        image_id: i16,
        color_name: i8,
    ) -> Self {
        if max_w > 96 {
            x = x.clamp(48, max_w - 48);
        }
        if max_h > 96 {
            y = y.clamp(48, max_h - 48);
        }
        Self {
            id,
            type_object,
            name,
            x,
            y,
            to_x: x,
            to_y: y,
            vx: cres::random_am(1, 5),
            vy: -cres::random_range(3, 10),
            time: cres::random_range(3, 9),
            image_id,
            color_name,
            time_remove: 60,
            pickup_requested_at: None,
            owner_id: None,
            has_ground_position: true,
            distant_pickup_attempted: false,
            follows_local_collector: false,
            is_remove: false,
            is_run_attack: false,
            age_ticks: 0,
            in_water: false,
        }
    }

    pub(crate) fn without_position(
        id: i32,
        type_object: i8,
        name: String,
        image_id: i16,
        color_name: i8,
    ) -> Self {
        let mut drop = Self::new(id, type_object, name, 0, 0, 0, 0, image_id, color_name);
        drop.has_ground_position = false;
        drop.time = 0;
        drop
    }

    pub(crate) fn ground_position(&self) -> Option<(i32, i32)> {
        self.has_ground_position.then_some((self.x, self.y))
    }

    pub fn update(&mut self, map: &BanDo) {
        self.age_ticks += 1;
        if self.pickup_requested_at.is_some_and(|tick| self.age_ticks - tick > 40) {
            self.pickup_requested_at = None;
        }
        if self.is_run_attack {
            let dx = self.to_x - self.x;
            let dy = self.to_y - self.y;
            if dx.abs() < 12 && dy.abs() < 12 {
                self.is_remove = true;
                return;
            }
            self.x += (dx / 3).clamp(-16, 16);
            self.y += (dy / 3).clamp(-16, 16);
            if self.x == self.to_x || dx.abs() < 3 {
                self.x = self.to_x;
            }
            if self.y == self.to_y || dy.abs() < 3 {
                self.y = self.to_y;
            }
            return;
        }
        if self.time > 0 {
            self.x += self.vx;
            self.y += self.vy;
            self.vy += 2;
            self.time -= 1;
            if self.time == 0 {
                self.in_water = map.get_tile(self.x, self.y) == T_MAP_SLOW;
            }
        }
        if self.age_ticks > self.time_remove * 25 {
            self.is_remove = true;
        }
    }

    pub fn can_request_pickup(&self) -> bool {
        !self.is_remove && !self.is_run_attack && self.pickup_requested_at.is_none()
    }

    pub fn mark_pickup_requested(&mut self) {
        self.pickup_requested_at = Some(self.age_ticks);
    }

    pub(crate) fn can_request_distant_pickup(&self, collector_id: i32) -> bool {
        !self.distant_pickup_attempted && self.owner_id.is_none_or(|owner| owner == collector_id)
    }

    pub(crate) fn mark_distant_pickup_requested(&mut self) {
        self.mark_pickup_requested();
        self.distant_pickup_attempted = true;
    }

    pub(crate) fn pull_to_local_collector(&mut self, x: i32, y: i32) {
        self.start_pickup(x, y);
        self.follows_local_collector = true;
    }

    pub fn start_pickup(&mut self, px: i32, py: i32) {
        self.pickup_requested_at = None;
        self.follows_local_collector = false;
        self.to_x = px;
        self.to_y = py;
        self.is_run_attack = true;
        self.in_water = false;
    }
}

#[cfg(test)]
mod item_drop_tests {
    use super::*;

    #[test]
    fn pulled_drop_follows_the_local_collector_during_the_pickup_animation() {
        let map = BanDo::new(423, 383);
        let mut inventory = HanhTrang::default();
        let mut drop = DoRot::new(5, 4, "Xu".into(), 140, 120, 423, 383, 0, 0);
        drop.pull_to_local_collector(48, 72);
        inventory.active_drops.push(drop);
        inventory.update_drops(&map, (48, 96));
        let drop = &inventory.active_drops[0];
        assert_eq!((drop.to_x, drop.to_y), (48, 96));
        assert!(drop.x < 140 && drop.is_run_attack);
    }

    #[test]
    fn item_pickup_can_retry_after_the_server_response_window() {
        let map = BanDo::new(423, 383);
        let mut drop = DoRot::new(5, 3, "Áo".into(), 90, 120, 400, 400, 10, 1);
        assert!(drop.can_request_pickup());
        drop.mark_pickup_requested();
        for _ in 0..40 {
            drop.update(&map);
            assert!(!drop.can_request_pickup());
        }
        drop.update(&map);
        assert!(drop.can_request_pickup());
        drop.mark_pickup_requested();
        drop.start_pickup(90, 120);
        assert!(!drop.can_request_pickup());
    }
}

#[derive(Clone, Debug, Default)]
pub struct DuLieuNhiemVu {
    pub id: i16,
    pub is_main: bool,
    pub kind_state: u8, // 0 available, 1 finish, 2 doing
    pub type_quest: i8, // 0 nhat item, 1 kill monster, 2 chuyen do, 3 talk
    pub id_npc_from: i16,
    pub id_npc_to: i16,
    pub name: String,
    pub str_detail_talk: String,
    pub str_detail_help: String,
    pub str_short_detail: String,
    pub id_targets: Vec<i16>,
    pub totals: Vec<i16>,
    pub got: Vec<i16>,
}

impl DuLieuNhiemVu {
    pub fn journal_text(&self, completed: bool, mut target_name: impl FnMut(i16) -> Option<String>) -> String {
        use std::fmt::Write as _;
        let mut text = self.journal_detail().trim().to_owned();
        if !completed && matches!(self.type_quest, 0 | 1) && !self.id_targets.is_empty() {
            if !text.is_empty() { text.push_str("\n\n"); }
            text.push_str("Mức độ hoàn thành");
            for ((&id, &got), &total) in self.id_targets.iter().zip(&self.got).zip(&self.totals) {
                if let Some(name) = target_name(id).filter(|name| !name.is_empty()) {
                    let _ = write!(text, "\n{name}: {got}/{total}");
                } else { let _ = write!(text, "\n{got}/{total}"); }
            }
        }
        if text.is_empty() { text.push_str("Chưa có nội dung nhiệm vụ."); }
        text
    }

    pub fn journal_detail(&self) -> &str {
        let fields = if self.kind_state == 1 {
            [&self.str_detail_help, &self.str_detail_talk]
        } else {
            [&self.str_short_detail, &self.str_detail_help]
        };
        fields.into_iter().find(|text| !text.trim().is_empty()).map_or("", String::as_str)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LoaiCuaHang {
    #[default]
    Normal = 0,
    Hair = 1,
    InvenAndChest = 2,
    Rebuild = 3,
    ClanShop = 4,
    ClanInventory = 5,
    Wing = 7,
    InvenAndPetKeeper = 8,
    OtherPlayer = 15,
    OwnStore = 16,
}

pub const STORE_TICKET_TYPE: i8 = 51;
pub const MAX_STORE_OFFERS: usize = i8::MAX as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonBan {
    pub item_id: i16,
    pub category: i8,
    pub price: i32,
    pub quantity: i16,
}

#[derive(Clone, Debug, Default)]
pub struct CuaHangNpc {
    pub title: String,
    pub id_tab: i8,
    pub raw_tab: i8,
    pub kind: LoaiCuaHang,
    pub id_seller: i16,
    pub cmd_name: String,
    pub is_clan: bool,
    pub is_single_tab: bool,
    pub items: Vec<VatPham>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonChoPetAn {
    InKeeper(i32),
    Equipped { slot: u8, name: String, image_id: i16 },
}

impl MonChoPetAn {
    pub fn for_equipped(slot: u8, item: &VatPham) -> Option<Self> {
        (item.item_category == 9 && item.type_only_item == 14).then(|| Self::Equipped {
            slot, name: item.item_name.clone(), image_id: item.image_id,
        })
    }

    pub fn wire_target(&self, inventory: &HanhTrang) -> Option<(i16, i8)> {
        match self {
            Self::InKeeper(id) => {
                if inventory.pet_container.iter().any(|pet| pet.item_category == 9 && pet.id == *id) {
                    Some((i16::try_from(*id).ok()?, 0))
                } else {
                    None
                }
            }
            Self::Equipped { slot, name, image_id } => inventory.equip_player.get(slot)
                .filter(|pet| pet.item_category == 9 && pet.type_only_item == 14
                    && pet.item_name == *name && pet.image_id == *image_id)
                .and_then(|pet| {
                    let id = if pet.id_is_slot { i16::from(*slot) } else { i16::try_from(pet.id).ok()? };
                    Some((id, 1))
                }),
        }
    }
}

pub struct HanhTrang {
    pub attr_meta: Vec<MauThuocTinh>,
    pub hidden_attr_formats: Vec<i8>,
    pub potion_tem: HashMap<i16, MauTieuHao>,
    pub material_tem: HashMap<i16, VatPham>,
    pub equip_tem: HashMap<i16, MauTrangBi>,
    pub pet_tem: HashMap<i16, i8>,
    pub equip_player: BTreeMap<u8, VatPham>,
    pub(crate) equipment_ready: bool,
    pub inventory: Vec<VatPham>,
    pub chest: Vec<VatPham>,
    pub pet_container: Vec<VatPham>,
    pub player_info_char: Vec<ChiTietThuocTinh>,
    pub item_more_info: Vec<ChiTietThuocTinh>,
    pub max_inven: i16,
    pub max_chest: i16,
    pub eff_skill_resists: [String; 5],
    pub price_sell_potion: i16,
    pub price_sell_item: i16,
    pub heso_lv: i16,
    pub heso_color: i16,
    pub price_sell_quest: i16,
    pub max_price_item: i16,
    pub price_icon_clan: i16,
    pub price_chat_world: i16,
    pub paint_18_plus: i8,
    pub quests_available: Vec<DuLieuNhiemVu>,
    pub quests_finish: Vec<DuLieuNhiemVu>,
    pub quests_doing_main: Vec<DuLieuNhiemVu>,
    pub quests_doing_sub: Vec<DuLieuNhiemVu>,
    pub(crate) quest_snapshots: [u64; 3],
    pub quest_item_names: Vec<String>,
    pub active_drops: Vec<DoRot>,
    pub active_shop: Option<CuaHangNpc>,
    pub own_store_items: Vec<VatPham>,
    pub(crate) store_items_revision: u64,
    pub(crate) store_reported_items: Vec<knight_client::market::KhoaMon>,
    pub store_draft: Vec<MonBan>,
    pub own_store_open: bool,
    pub store_request_until: i64,
    // Image caches keyed by `-51` request id (`2000+id` item, `4000+id` potion, `5000+id` quest, `5500+id` material)
    pub dynamic_icons: HashMap<i16, Option<Anh>>,
    pub pending_icon_requests: Vec<i16>,
    pub pending_material_requests: Vec<i16>,
    pub(crate) requested_socket_materials: HashSet<i16>,
}

fn default_vn_attr_meta() -> Vec<MauThuocTinh> {
    let entries: &[(&str, i8, i8)] = &[
        ("Tấn công", 0, 0),
        ("Sát thương vật lý", 0, 0),
        ("Sát thương băng", 1, 0),
        ("Sát thương lửa", 6, 0),
        ("Sát thương ánh sáng", 2, 0),
        ("Sát thương độc", 5, 0),
        ("Sát thương vật lý", 0, 1),
        ("Sát thương băng", 1, 1),
        ("Sát thương lửa", 6, 1),
        ("Sát thương ánh sáng", 2, 1),
        ("Sát thương độc", 5, 1),
        ("Chí mạng", 2, 1),
        ("Xuyên giáp", 4, 1),
        ("Né đòn", 5, 1),
        ("Phòng thủ", 0, 0),
        ("Phòng thủ", 0, 1),
        ("Kháng vật lý", 0, 1),
        ("Kháng băng", 1, 1),
        ("Kháng lửa", 6, 1),
        ("Kháng ánh sáng", 2, 1),
        ("Kháng độc", 5, 1),
        ("Máu", 6, 0),
        ("Năng lượng", 1, 0),
        ("Sức mạnh", 0, 0),
        ("Khéo léo", 0, 0),
        ("Thể lực", 0, 0),
        ("Tinh thần", 0, 0),
        ("Phản sát thương", 3, 1),
        ("Hồi máu", 5, 1),
        ("Hồi năng lượng", 1, 1),
        ("Tăng máu", 6, 1),
        ("Tăng năng lượng", 1, 1),
        ("Hút máu", 6, 1),
        ("Hút năng lượng", 1, 1),
        ("Kinh nghiệm", 2, 1),
        ("Vàng rơi", 2, 1),
        ("Giảm sát thương", 5, 1),
        ("Tốc độ chạy", 5, 0),
        ("Chính xác", 2, 1),
        ("Kháng tất cả", 3, 1),
        ("Tấn công", 2, 2),
    ];
    entries
        .iter()
        .map(|&(name, color, is_percent)| MauThuocTinh {
            name: name.into(),
            color,
            is_percent,
        })
        .collect()
}

impl Default for HanhTrang {
    fn default() -> Self {
        Self {
            attr_meta: default_vn_attr_meta(),
            hidden_attr_formats: Vec::new(),
            potion_tem: HashMap::new(),
            material_tem: HashMap::new(),
            equip_tem: HashMap::new(),
            pet_tem: HashMap::new(),
            equip_player: BTreeMap::new(),
            equipment_ready: false,
            inventory: Vec::new(),
            chest: Vec::new(),
            pet_container: Vec::new(),
            player_info_char: Vec::new(),
            item_more_info: Vec::new(),
            max_inven: 42,
            max_chest: 42,
            eff_skill_resists: ["0".into(), "0".into(), "0".into(), "0".into(), "0".into()],
            price_sell_potion: 0,
            price_sell_item: 0,
            heso_lv: 0,
            heso_color: 0,
            price_sell_quest: 0,
            max_price_item: 0,
            price_icon_clan: 0,
            price_chat_world: 5,
            paint_18_plus: 0,
            quests_available: Vec::new(),
            quests_finish: Vec::new(),
            quests_doing_main: Vec::new(),
            quests_doing_sub: Vec::new(),
            quest_snapshots: [0; 3],
            quest_item_names: Vec::new(),
            active_drops: Vec::new(),
            active_shop: None,
            own_store_items: Vec::new(),
            store_items_revision: 0,
            store_reported_items: Vec::new(),
            store_draft: Vec::new(),
            own_store_open: false,
            store_request_until: 0,
            dynamic_icons: HashMap::new(),
            pending_icon_requests: Vec::new(),
            pending_material_requests: Vec::new(),
            requested_socket_materials: HashSet::new(),
        }
    }
}

impl HanhTrang {
    pub fn journal_quests(&self, completed: bool) -> impl Iterator<Item = &DuLieuNhiemVu> {
        let (first, second): (&[DuLieuNhiemVu], &[DuLieuNhiemVu]) = if completed {
            (&self.quests_finish, &[])
        } else {
            (&self.quests_doing_main, &self.quests_doing_sub)
        };
        first.iter().chain(second)
    }

    /// Clears per-character inventory/equip/quests on `listChar` while preserving server `cmd 25` templates!
    pub fn reset_character_items(&mut self) {
        self.equip_player.clear();
        self.equipment_ready = false;
        self.inventory.clear();
        self.chest.clear();
        self.pet_container.clear();
        self.player_info_char.clear();
        self.item_more_info.clear();
        self.max_inven = 42;
        self.max_chest = 42;
        self.eff_skill_resists = ["0".into(), "0".into(), "0".into(), "0".into(), "0".into()];
        self.quests_available.clear();
        self.quests_finish.clear();
        self.quests_doing_main.clear();
        self.quests_doing_sub.clear();
        self.quest_snapshots = [0; 3];
        self.active_drops.clear();
        self.active_shop = None;
        self.own_store_items.clear();
        self.store_items_revision = 0;
        self.store_reported_items.clear();
        self.store_draft.clear();
        self.own_store_open = false;
        self.store_request_until = 0;
        self.requested_socket_materials.clear();
    }
    pub fn store_item(&self, category: i8, id: i16) -> Option<&VatPham> {
        if !matches!(category, 3 | 4 | 7) {
            return None;
        }
        self.inventory.iter().find(|item| {
            item.item_category == category && item.id == i32::from(id)
                && (category != 4 || item.type_potion != STORE_TICKET_TYPE)
        })
    }

    pub fn store_offer_is_available(&self, offer: MonBan) -> bool {
        self.store_item(offer.category, offer.item_id).is_some_and(|item| {
            let available = if matches!(item.item_category, 4 | 7) { item.num_potion } else { 1 };
            offer.price > 0 && (1..=available).contains(&offer.quantity)
        })
    }

    pub fn is_own_store(&self) -> bool {
        self.active_shop.as_ref().is_some_and(|shop| shop.kind == LoaiCuaHang::OwnStore)
    }

    pub fn store_request_pending(&self) -> bool {
        self.store_request_until > crate::clib::m_system::current_time_millis()
    }

    pub fn begin_store_request(&mut self) {
        self.store_request_until = crate::clib::m_system::current_time_millis() + 8_000;
    }

    pub fn store_draft_editable(&self) -> bool {
        self.is_own_store() && !self.own_store_open && !self.store_request_pending()
    }

    pub fn refresh_own_store(&mut self) {
        if !self.is_own_store() {
            return;
        }
        let items = if self.own_store_open {
            self.own_store_items.clone()
        } else {
            self.store_draft.iter().filter_map(|offer| {
                let mut item = self.store_item(offer.category, offer.item_id)?.clone();
                item.price_item = i64::from(offer.price);
                item.price_type = 0;
                if matches!(offer.category, 4 | 7) {
                    item.num_potion = offer.quantity;
                }
                Some(item)
            }).collect()
        };
        if let Some(shop) = &mut self.active_shop {
            shop.items = items;
        }
    }

    pub fn item_ids_csv(&self) -> (String, usize) {
        use std::fmt::Write as _;

        // IDs are unique within a category, and an equipment slot is not an item ID.
        let mut rows = std::collections::BTreeSet::new();
        rows.extend(self.potion_tem.keys().map(|&id| (4, i32::from(id))));
        rows.extend(self.material_tem.keys().map(|&id| (7, i32::from(id))));
        rows.extend(self.equip_tem.keys().map(|&id| (3, i32::from(id))));
        rows.extend(self.pet_tem.keys().map(|&id| (9, i32::from(id))));

        let shop = self.active_shop.as_ref().map_or(&[][..], |shop| shop.items.as_slice());
        let items = self.inventory.iter()
            .chain(&self.chest)
            .chain(&self.pet_container)
            .chain(shop);
        rows.extend(items.filter(|item| !item.id_is_slot).map(|item| (item.item_category, item.id)));

        let count = rows.len();
        let mut csv = String::from("\u{feff}ID,Loại\r\n");
        for (category, id) in rows {
            let _ = write!(csv, "{id},{category}\r\n");
        }
        (csv, count)
    }

    pub fn icon_request_id(category: i8, image_id: i16) -> i16 {
        match category {
            3 => image_id.saturating_add(2000),
            4 => image_id.saturating_add(4000),
            5 => image_id.saturating_add(5000),
            7 => image_id.saturating_add(5500),
            8 => image_id.saturating_add(7000),
            9 => image_id.saturating_add(10000),
            _ => image_id.saturating_add(2000),
        }
    }

    pub fn find_inventory(&self, category: i8, id: i32) -> Option<&VatPham> {
        self.inventory
            .iter()
            .find(|i| i.item_category == category && i.id == id)
    }

    pub(crate) fn socket_icon_id(&mut self, id: i16) -> Option<i16> {
        if id < 0 {
            return None;
        }
        if let Some(item) = self.material_tem.get(&id) {
            return Some(item.image_id);
        }
        if self.requested_socket_materials.insert(id) {
            self.pending_material_requests.push(id);
        }
        None
    }

    pub fn find_inventory_mut(&mut self, category: i8, id: i32) -> Option<&mut VatPham> {
        self.inventory
            .iter_mut()
            .find(|i| i.item_category == category && i.id == id)
    }

    pub fn get_or_request_icon(&mut self, category: i8, image_id: i16) -> Option<&Anh> {
        let req_id = Self::icon_request_id(category, image_id);
        if !self.dynamic_icons.contains_key(&req_id) {
            let local_path = match category {
                3 => format!("/resLocal/icon/icon_{image_id}.png"),
                4 => format!("/resLocal/potion/potionIcon_{:02}.png", image_id + 1),
                5 => format!("/resLocal/iconq/{image_id}.png"),
                7 => format!("/resLocal/material/{image_id}.png"),
                8 => format!("/resLocal/iconclan/{image_id}.png"),
                9 => format!("/resLocal/pet/icon/icon_pet_{image_id}.png"),
                _ => format!("/resLocal/icon/icon_{image_id}.png"),
            };
            let img = Anh::create_image(&local_path)
                .or_else(|| load_rms_image(req_id));
            if img.is_none() {
                self.pending_icon_requests.push(req_id);
            }
            self.dynamic_icons.insert(req_id, img);
        }
        self.dynamic_icons.get(&req_id).and_then(|o| o.as_ref())
    }

    pub fn store_loaded_image(&mut self, req_id: i16, img: Anh) {
        self.dynamic_icons.insert(req_id, Some(img));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_item_icon(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        item: &VatPham,
        cx: i32,
        cy: i32,
        tick: u32,
    ) {
        self.paint_item_icon_ex(g, assets, fonts, item, cx, cy, tick, true, 26);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_item_icon_ex(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        item: &VatPham,
        cx: i32,
        cy: i32,
        tick: u32,
        paint_color_bg: bool,
        cell_size: i32,
    ) {
        let cat = if item.item_category == 0 { 3 } else { item.item_category };
        let background_size = cell_size - 1;
        let background_offset = background_size / 2;
        if paint_color_bg && item.color_name_item > 0 {
            if let Some(ref cimg) = assets.img_color_item {
                let mut n6 = item.color_name_item as i32;
                if (20..30).contains(&n6) {
                    n6 = 6;
                } else if (30..40).contains(&n6) {
                    n6 = 7;
                } else if (40..50).contains(&n6) {
                    n6 = 8;
                }
                let sy = (n6 - 1).clamp(0, 7) * 32;
                g.draw_region(
                    cimg,
                    0,
                    sy.min((cimg.height - background_size).max(0)),
                    background_size.min(cimg.width),
                    background_size.min(cimg.height),
                    crate::clib::m_graphics::TRANS_MIRROR,
                    cx - background_offset,
                    cy - background_offset,
                    crate::clib::m_graphics::TOP | crate::clib::m_graphics::LEFT,
                    false,
                );
            }
        }
        if let Some(img) = self.get_or_request_icon(cat, item.image_id) {
            // Exact `Item.java:172-183`: 3-frame animated 18x54 icons vs static icon
            if img.height == 54 && img.width >= 18 {
                const FRAME_ICON: [i32; 4] = [0, 1, 2, 1];
                let fy = FRAME_ICON[((tick / 6) as usize) % 4] * 18;
                g.draw_region(img, 0, fy, 18, 18, 0, cx, cy, VCENTER | HCENTER, false);
            } else {
                g.draw_image(img, cx, cy, VCENTER | HCENTER, false);
            }
        } else if let Some(ref load_img) = assets.img_load_img {
            g.draw_region(
                load_img,
                0,
                (tick as i32 % 12) * 16,
                16,
                16,
                0,
                cx,
                cy,
                VCENTER | HCENTER,
                false,
            );
        }
        if cat == 3 && item.tier > 0 {
            let eff_tier = if item.type_only_item == 7 {
                (item.tier / 2) as i32
            } else {
                item.tier as i32
            };
            crate::effect::paint_upgrade_effect(g, cx, cy, eff_tier, cell_size - 4, tick as i32, 0);
        }
        // Exact `Item.java:196-201`: `number_Yellow_Small` for stack count, `AvMain.imgLock` for locked items (NO green +tier text!)
        if item.num_potion > 1 {
            let n5 = if paint_color_bg { 0 } else { 3 };
            let s = item.num_potion.to_string();
            fonts
                .number_yellow
                .draw_string(g, &s, cx + cell_size / 2 - 1 - n5, cy + cell_size / 2 - 9 - n5, ALIGN_RIGHT, false);
        }
        if paint_color_bg && item.is_lock > 0 {
            if let Some(ref lock_img) = assets.img_lock_icon {
                g.draw_image(
                    lock_img,
                    cx + 4,
                    cy + 3,
                    crate::clib::m_graphics::TOP | crate::clib::m_graphics::LEFT,
                    false,
                );
            }
        }
    }

    /// Matches `NPC.checkNV()` + returns overhead `fraQuest` frame (`0` none, `1` new `!`, `2` doing `?`, `3` finish `?`).
    pub fn npc_quest_marker(&self, npc_id: i32) -> usize {
        if self.quests_finish.iter().any(|q| q.id_npc_to as i32 == npc_id) {
            3
        } else if self.quests_available.iter().any(|q| q.id_npc_from as i32 == npc_id) {
            1
        } else if self
            .quests_doing_main
            .iter()
            .chain(self.quests_doing_sub.iter())
            .any(|q| q.id_npc_to as i32 == npc_id)
        {
            2
        } else {
            0
        }
    }

    /// Exact port of `MainQuest.updateQuestKillMonster` matching `catalogy_monster` and returning progress banner text.
    pub fn update_quest_kill_monster(&mut self, catalogy_id: i16, monster_name: &str) -> Option<String> {
        let mut prog = Vec::new();
        for q in self.quests_doing_main.iter_mut().chain(self.quests_doing_sub.iter_mut()) {
            if q.type_quest == 1 {
                let len = q.id_targets.len().min(q.got.len()).min(q.totals.len());
                for idx in 0..len {
                    if q.id_targets[idx] == catalogy_id && q.got[idx] < q.totals[idx] {
                        q.got[idx] += 1;
                        prog.push(format!("{}/{}", q.got[idx], q.totals[idx]));
                    }
                }
            }
        }
        if prog.is_empty() {
            None
        } else {
            Some(format!("Giết {}: {}", monster_name, prog.join(" , ")))
        }
    }

    /// Exact port of `MainQuest.updateQuestGetItem`.
    pub fn update_quest_get_item(&mut self, category: i8, item_id: i16, item_name: &str) -> Option<String> {
        let mut prog = Vec::new();
        for q in self.quests_doing_main.iter_mut().chain(self.quests_doing_sub.iter_mut()) {
            if q.type_quest == 0 && (!q.is_main || category == 5) {
                let len = q.id_targets.len().min(q.got.len()).min(q.totals.len());
                for idx in 0..len {
                    if q.id_targets[idx] == item_id && q.got[idx] < q.totals[idx] {
                        q.got[idx] += 1;
                        prog.push(format!("{}/{}", q.got[idx], q.totals[idx]));
                    }
                }
            }
        }
        if prog.is_empty() {
            None
        } else {
            Some(format!("Nhặt {}: {}", item_name, prog.join(" , ")))
        }
    }

    pub fn paint_ground_drop(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        index: usize,
        game_tick: i32,
        show_names: bool,
    ) {
        let drop = &self.active_drops[index];
        let (cat, id, x, y, rarity, in_water) = (
            drop.type_object, drop.image_id, drop.x, drop.y, drop.color_name, drop.in_water,
        );
        if !matches!(cat, 3 | 4 | 5 | 7) || id < 0 {
            return;
        }
        let height = if let Some(icon) = self.get_or_request_icon(cat, id) {
            g.draw_image(icon, x, y, HCENTER | BOTTOM, false);
            let frame = (i32::from(rarity) - 1) * 3 + game_tick.div_euclid(3).rem_euclid(3);
            if cat == 3 && rarity > 1 && frame < assets.fra_item_drop.n_frame {
                assets.fra_item_drop.draw_frame(frame, x + 6, y - 14, 0, HCENTER | VCENTER, g);
            }
            icon.height
        } else {
            0
        };
        if in_water {
            if let Some(sprite) = &assets.img_water {
                let frame = game_tick.div_euclid(2).rem_euclid(2);
                g.draw_region(sprite, 0, frame * 17, 28, 17, 0, x, y - 2, HCENTER | VCENTER, false);
            }
        }
        if show_names {
            let color = if cat == 3 { rarity } else { 0 };
            crate::ui::chat::draw_colored_text(fonts, color).draw_string(
                g, &self.active_drops[index].name, x, y - height - 12, ALIGN_CENTER, false,
            );
        }
    }

    pub(crate) fn register_server_drop(&mut self, mut drop: DoRot) {
        let existing = self.active_drops.iter_mut().find(|existing| {
            existing.id == drop.id && existing.type_object == drop.type_object
                && !existing.is_remove && !existing.is_run_attack
        });
        if let Some(existing) = existing {
            if existing.has_ground_position || !drop.has_ground_position {
                existing.owner_id = drop.owner_id.or(existing.owner_id);
                return;
            }
            // A later announcement can supply the origin while a pickup is pending.
            drop.owner_id = drop.owner_id.or(existing.owner_id);
            drop.age_ticks = existing.age_ticks;
            drop.pickup_requested_at = existing.pickup_requested_at;
            drop.distant_pickup_attempted = existing.distant_pickup_attempted;
            *existing = drop;
        } else {
            self.active_drops.push(drop);
        }
    }

    pub fn update_drops(&mut self, map: &BanDo, local_collector: (i32, i32)) {
        for d in &mut self.active_drops {
            if d.follows_local_collector {
                (d.to_x, d.to_y) = local_collector;
            }
            d.update(map);
        }
        self.active_drops.retain(|d| !d.is_remove);
    }

    pub fn seed_demo_items(&mut self) {
        if !self.inventory.is_empty() {
            return;
        }
        if self.attr_meta.len() < 6 {
            self.attr_meta = default_vn_attr_meta();
        }
        self.inventory.push(VatPham::new_potion(
            0, 0, "Bình HP nhỏ".into(), "Hồi phục 300 HP ngay lập tức".into(),
            25, 4, 50, 0, 0, 1, 1,
        ));
        self.inventory.push(VatPham::new_potion(
            1, 3, "Bình MP nhỏ".into(), "Hồi phục 250 MP ngay lập tức".into(),
            18, 4, 60, 1, 0, 1, 1,
        ));
        self.inventory.push(VatPham {
            id: 101,
            item_name: "Đại Đao Hỏa Long".into(),
            content: String::new(),
            image_id: 2,
            item_category: 3,
            type_only_item: 8,
            tier: 7,
            color_name_item: 3,
            class_char_item: 0,
            lv_item: 15,
            price_item: 15000,
            price_type: 0,
            can_sell: 1,
            can_trade: 1,
            minfo: vec![
                ChiTietThuocTinh::new(0, 420),
                ChiTietThuocTinh::new(3, 500),
                ChiTietThuocTinh::new(4, 300),
            ],
            ..Default::default()
        });
        self.inventory.push(VatPham::new_material(
            20, "Đá Cường Hóa".into(), 1, 7, 1000, 0, "Dùng để cường hóa trang bị".into(), 1, 0, 12, 1, 1,
        ));
        let weapon = self.inventory[2].clone();
        self.equip_player.insert(0, weapon);
        self.quests_doing_main.push(DuLieuNhiemVu {
            id: 1,
            is_main: true,
            kind_state: 2,
            type_quest: 1,
            id_npc_from: 0,
            id_npc_to: 0,
            name: "Bảo vệ Làng Sói".into(),
            str_detail_talk: "Tiêu diệt Sói Xám quanh bìa rừng".into(),
            str_detail_help: "Gặp Trưởng Làng Lisa để trả nhiệm vụ".into(),
            str_short_detail: "Sói Xám: 3/10".into(),
            id_targets: vec![0],
            totals: vec![10],
            got: vec![3],
        });
    }
}

#[cfg(test)]
mod item_identity_tests {
    use super::VatPham;

    #[test]
    fn only_a_sale_listing_shows_its_purchase_price() {
        let state = super::HanhTrang::default();
        let item = VatPham::new_potion(20, 2, "Bình HP".into(), "Hồi máu".into(), 1, 4, 1234, 0, 0, 1, 1);
        let owned = item.tooltip_lines(&state, "Vàng", "Ngọc", &[], 0, "", None);
        let listing = item.tooltip_lines(&state, "Vàng", "Ngọc", &[], 0, "", Some("Giá mua"));
        assert_eq!(owned, [("Hồi máu".into(), 0)]);
        assert_eq!(listing[0], ("Giá mua: 1.234 Vàng".into(), 2));
        assert_eq!(item.price_item, 1234);
    }

    #[test]
    fn catalog_lists_unique_id_and_category_pairs() {
        let mut state = super::HanhTrang::default();
        state.potion_tem.insert(4, super::MauTieuHao { id: 4, ..Default::default() });
        state.inventory.push(VatPham { item_category: 3, id: 4, ..Default::default() });
        state.chest.push(VatPham { item_category: 4, id: 4, ..Default::default() });
        state.inventory.push(VatPham { id: 99, id_is_slot: true, ..Default::default() });
        let (csv, count) = state.item_ids_csv();
        assert_eq!(count, 2);
        assert_eq!(csv, "\u{feff}ID,Loại\r\n4,3\r\n4,4\r\n");
    }

    #[test]
    fn identity_shows_category_and_only_real_item_ids() {
        let item = VatPham {
            id: 1245, id_tem: Some(0), image_id: 215, item_category: 3,
            ..Default::default()
        };
        assert_eq!(item.identity_caption(), "ID 1245 / Loại 3");
        let slot = VatPham { id: 5, id_is_slot: true, image_id: 35, item_category: 9, ..Default::default() };
        assert_eq!(slot.identity_caption(), "Loại 9");
    }
}
