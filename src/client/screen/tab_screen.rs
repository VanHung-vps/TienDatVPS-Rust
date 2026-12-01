use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, TRANS_NONE, VCENTER};
use crate::clib::m_image::Anh;
use crate::clib::session_me::PhienMang;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::TrangThaiNhanVat;
use crate::model::item::{HanhTrang, CachDungMon, VatPham, DuLieuNhiemVu, CuaHangNpc, MonChoPetAn, LoaiCuaHang};
use crate::model::rebuild::{LoaiVatLieuRen, CheDoRen, TrangThaiRen};
use crate::model::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::screen::rebuild::{ThaoTacRen, BangRen};
use crate::skill::BoKyNang;
use crate::ui::chat::{draw_colored_text, MAIN_TAB_TEXT_COLORS};

pub const TAB_INVEN: usize = 0;
pub const TAB_EQUIP: usize = 1;
pub const TAB_INFO: usize = 2;
pub const TAB_SKILL: usize = 3;
pub const TAB_QUEST: usize = 4;
pub const TAB_CONFIG: usize = 5;
const QUEST_LIST_TOP: i32 = 26;
const QUEST_ROW_H: i32 = 22;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacTab {
    None,
    Close,
    UseInventoryItem { idx: usize },
    EquipToSlot { inv_idx: usize, equip_slot: u8 },
    DeleteInventoryItem { idx: usize },
    SellInventoryItem { idx: usize },
    OpenItemContextMenu { idx: usize },
    OpenChestItemContextMenu { idx: usize },
    InspectEquipment { slot: u8 },
    RequestMountInfo,
    ReadQuest { completed: bool, id: i16, is_main: bool },
    CancelQuest { id: i16, is_main: bool },
    OpenItemHotkeyMenu { item_id: i16, type_potion: i8 },
    PromptDeleteInventoryItem { idx: usize },
    PromptSellInventoryItem { idx: usize },
    SellMoreItems { color: i8 },
    DoOtherInventoryItem { idx: usize },
    OpenShopBuyMenu { idx: usize },
    PromptConfirmBuyShop { idx: usize, qty: i16 },
    OpenBuyCustomQty { idx: usize },
    OpenOwnStoreMenu { idx: usize },
    DepositChestItem { idx: usize },
    WithdrawChestItem { idx: usize },
    AssignItemHotkey { item_id: i16, type_potion: i8, slot: usize },
    BuyShopItem { id_tab: i8, item_id: i16, qty: i16 },
    BuyOtherPlayerShopItem { idx: usize },
    UseClanInventoryItem { idx: usize },
    NextClanIcons,
    DepositPetItem { idx: usize },
    WithdrawPetItem { idx: usize },
    FeedPetItem { idx: usize },
    PickPetFoodItem { idx: usize },
    PutRebuildItem { idx: usize },
    TakeRebuildItem { idx: usize },
    RebuildUiAction(ThaoTacRen),
    AddStatPoint { stat_id: i8 },
    PromptStatPoint { stat_id: i8 },
    UpgradeSkillPoint { skill_id: i8 },
    PromptSkillPoint { skill_id: i8 },
    OpenSkillHotkeyMenu { skill_id: i16 },
    OpenSkillDetails { idx: usize },
    AssignSkillHotkey { skill_id: i16, slot: usize },
    ToggleAutoFire,
    ToggleTouchMode,
    ToggleHidePlayers,
    ToggleHideEffects,
    ToggleTaiTho,
    Dismount,
    OpenHelp,
    OpenLottery5,
    OpenParty,
    SetPkMode(i8),
    OpenWorldMap,
    OpenMapChart,
    OpenMiniMap,
    ChangeArea,
    OpenFriends,
    OpenClan,
    OpenEvents,
    OpenChatWorld,
    Logout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LenhCaiDat {
    Help,
    Clan,
    Party,
    ChatWorld,
    Dismount,
    HidePlayers,
    OtherLottery,
    HideEffects,
    TaiTho,
    Logout,
}

/// Unified Tabbed Character, Inventory, Skills, Quests, Config, and NPC Shop screen
/// matching `GameScreen/TabScreenNew.java`, `InterfaceComponents/MainTabNew.java`,
/// `TabMySeftNew.java`, `TabShopNew.java`, `TabSkillsNew.java`, `TabQuest.java`,
/// `TabInfoChar.java`, and `TabConfig.java`.
pub struct BangTabGame {
    pub is_show: bool,
    pub select_tab: usize,
    pub is_shop_mode: bool,
    pub is_single_shop_tab: bool,
    pub is_rebuild_mode: bool,
    pub id_select: usize,
    pub scroll_y: i32,
    pub hide_other_players: bool,
    pub hide_effects: bool,
    pub tai_tho: bool,
    pub equip_page: u8,
    cell_tooltips_enabled: bool,
    compact_tip: bool,
    preview_scroll: i32,
    preview_bounds: Option<(i32, i32, i32, i32, i32)>,
    pet_food_picker: Option<ChonDoPetAn>,
    pub quest_sub_tab: usize, // 0 doing, 1 finished
    quest_detail_key: Option<(bool, i16, bool)>,
    quest_detail_lines: Vec<String>,
    quest_detail_text: String,
    quest_detail_width: i32,
    pub(crate) quest_detail_scroll: i32,
    pub img_tab: [Option<Anh>; 15],
    pub img_select_1: Option<Anh>,
    pub img_pk_icn: Option<Anh>,
    pub img_sk_icn: Option<Anh>,
    img_arena_icn: Option<Anh>,
    // Computed layout coordinates (423x383 -> MainTabNew formulas)
    pub w_screen: i32,
    pub h_screen: i32,
    pub w_one_item: i32,
    pub w_one_5: i32,
    pub x_tab: i32,
    pub y_tab: i32,
    pub w_small: i32,
    pub h_small: i32,
    pub w_black: i32,
    pub h_black: i32,
    pub x_begin: i32,
    pub y_begin: i32,
    pub x_long: i32,
    pub y_long: i32,
    pub w_long: i32,
    pub x_money: i32,
    pub y_money: i32,
    pub num_w_inven: i32,
    pub hotkey_picker_target: Option<OChonPhimTat>,
}

struct ChonDoPetAn {
    target: MonChoPetAn,
    previous_tab: usize,
    previous_item: usize,
    previous_scroll: i32,
    previous_visible: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum OChonPhimTat {
    Skill(i16),
    Potion { id: i16, type_potion: i8 },
}

impl Default for BangTabGame {
    fn default() -> Self {
        Self::new(423, 383, true)
    }
}

pub fn item_cell_size(w: i32, h: i32, is_touch: bool) -> i32 {
    if is_touch && h >= 240 {
        26
    } else if is_touch || w >= 240 {
        24
    } else {
        20
    }
}

impl BangTabGame {
    pub fn new(w: i32, h: i32, is_touch: bool) -> Self {
        let img_tab = std::array::from_fn(|i| Anh::create_image(&format!("/interface/screentab{i}.img")));
        let img_select_1 = Anh::create_image("/interface/imgselect_1.img");
        let img_pk_icn = Anh::create_image("/interface/pk_icn.img");
        let img_sk_icn = Anh::create_image("/interface/sk_icn.img");
        let img_arena_icn = Anh::create_image("/interface/arena_icn.png");
        let mut st = Self {
            is_show: false,
            select_tab: TAB_INVEN,
            is_shop_mode: false,
            is_single_shop_tab: false,
            is_rebuild_mode: false,
            id_select: 0,
            scroll_y: 0,
            hide_other_players: false,
            hide_effects: false,
            tai_tho: false,
            equip_page: 0,
            cell_tooltips_enabled: false,
            compact_tip: false,
            preview_scroll: 0,
            preview_bounds: None,
            pet_food_picker: None,
            quest_sub_tab: 0,
            quest_detail_key: None,
            quest_detail_lines: Vec::new(),
            quest_detail_text: String::new(),
            quest_detail_width: 0,
            quest_detail_scroll: 0,
            img_tab,
            img_select_1,
            img_pk_icn,
            img_sk_icn,
            img_arena_icn,
            w_screen: w,
            h_screen: h,
            w_one_item: 26,
            w_one_5: 5,
            x_tab: 0,
            y_tab: 0,
            w_small: 0,
            h_small: 0,
            w_black: 0,
            h_black: 0,
            x_begin: 0,
            y_begin: 0,
            x_long: 0,
            y_long: 0,
            w_long: 0,
            x_money: 0,
            y_money: 0,
            num_w_inven: 6,
            hotkey_picker_target: None,
        };
        st.set_item_view_size(w, h);
        st.recompute_layout(w, h, is_touch);
        st
    }

    pub fn set_item_view_size(&mut self, w: i32, h: i32) {
        self.cell_tooltips_enabled = (w, h) == (300, 300);
        if !self.cell_tooltips_enabled {
            self.close_pet_food_inventory();
            self.compact_tip = false;
        }
    }

    pub fn cell_tooltips_enabled(&self) -> bool {
        self.cell_tooltips_enabled
    }

    pub fn recompute_layout(&mut self, w: i32, h: i32, is_touch: bool) {
        self.w_screen = w;
        self.h_screen = h;
        let w_one = item_cell_size(w, h, is_touch);
        let w5 = w_one / 5;
        let detail_w = if w >= 380 { 170 } else if w >= 316 { 130 } else { 0 };
        let n2 = ((w - detail_w) / w_one).clamp(5, 9);
        let n_rows = ((h * 4 / 5 - if is_touch { 0 } else { 12 }) / w_one).clamp(4, 8);
        self.w_one_item = w_one;
        self.w_one_5 = w5;
        self.w_small = (n2 - 1) * w_one - w5 * 3;
        self.h_small = (n_rows * w_one + w5) & !1;
        self.w_long = detail_w;
        self.x_tab = ((w - n2 * w_one - self.w_long) / 2).max(2);
        self.y_tab = 0;
        self.x_long = w - self.x_tab - self.w_long;
        self.y_long = h / 5;
        self.w_black = (self.w_small / w_one) * w_one;
        self.h_black = ((self.h_small / w_one) - 1) * w_one;
        self.x_begin = self.x_tab + w_one + w5 * 3;
        self.y_begin = self.y_tab + h / 5 + w_one;
        self.num_w_inven = (self.w_black / w_one).max(1);
        // Exact `MainTabNew.java:198-203`: `xMoney = w - 112`, `yMoney = 5`
        let mut xm = w - (self.x_tab - 9) - 72;
        if xm > w - 112 {
            xm = w - 112;
        }
        self.x_money = xm;
        self.y_money = 5;
    }

    /// Exact port of `PaintInfoGameScreen.paintInfoPlayer` (`PaintInfoGameScreen.java:785-830`),
    /// shared by in-game HUD `(0, 0)` and `MainTabNew.paintTab` `(0, 0)` (`MainTabNew.java:295`).
    pub fn paint_info_player_bar(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        player: &TrangThaiNhanVat,
        mut x: i32,
        mut y: i32,
    ) {
        if let Some(ref info_bg) = assets.img_info_char {
            g.draw_region(info_bg, 0, 0, 16, 42, TRANS_NONE, x + 1, y + 2, TOP | LEFT, false);
            g.draw_region(info_bg, 0, 84, 16, 42, TRANS_NONE, x + 96 - 16, y + 2, TOP | LEFT, false);
            for k in 0..4 {
                g.draw_region(info_bg, 0, 42, 16, 42, TRANS_NONE, x + 17 + 16 * k, y + 2, TOP | LEFT, false);
            }
            x += 8;
            y += 4;
        }
        if let Some(ref ico) = assets.img_hpmp {
            g.draw_image(ico, x + 2, y + 3, TOP | LEFT, false);
        }
        if let Some(ref back) = assets.img_color_hpmp_back {
            g.draw_region(back, 0, 0, 62, 9, TRANS_NONE, x + 19, y + 3, TOP | LEFT, false);
            g.draw_region(back, 0, 9, 62, 9, TRANS_NONE, x + 19, y + 15, TOP | LEFT, false);
        }
        if let Some(ref bar) = assets.img_color_hpmp {
            if player.main.hp > 0 && player.main.max_hp > 0 {
                let hp_w = ((player.main.hp as i64 * 60) / player.main.max_hp as i64).clamp(1, 60) as i32;
                g.draw_region(bar, 0, 0, hp_w, 7, TRANS_NONE, x + 20, y + 4, TOP | LEFT, false);
            }
            if player.main.mp > 0 && player.main.max_mp > 0 {
                let mp_w = ((player.main.mp as i64 * 60) / player.main.max_mp as i64).clamp(1, 60) as i32;
                g.draw_region(bar, 0, 7, mp_w, 7, TRANS_NONE, x + 20, y + 16, TOP | LEFT, false);
            }
        }
        let lv_text = format!(
            "Lv.{} + {},{}%",
            player.main.lv,
            player.main.phantram_lv / 10,
            player.main.phantram_lv % 10
        );
        fonts.tahoma_7_white.draw_string(g, &lv_text, x + 3, y + 24, ALIGN_LEFT, false);
        if player.main.phantram_lv > 0 {
            let exp_w = (player.main.phantram_lv / 10) as i32 * 77 / 100;
            g.set_color(-13263058);
            g.fill_rect(x + 3, y + 35, exp_w.clamp(0, 77), 2, false);
        }
        fonts.tahoma_7_white.draw_string(
            g,
            &format!("{}/{}", player.main.hp, player.main.max_hp),
            x + 50,
            y + 2,
            ALIGN_CENTER,
            false,
        );
        fonts.tahoma_7_white.draw_string(
            g,
            &format!("{}/{}", player.main.mp, player.main.max_mp),
            x + 50,
            y + 14,
            ALIGN_CENTER,
            false,
        );
    }

    pub fn open_hero_tabs(&mut self, tab: usize) {
        self.pet_food_picker = None;
        self.compact_tip = false;
        self.is_show = true;
        self.is_shop_mode = false;
        self.is_single_shop_tab = false;
        self.is_rebuild_mode = false;
        self.select_tab = tab.min(TAB_CONFIG);
        self.equip_page = 0;
        self.id_select = 0;
        self.scroll_y = 0;
        self.hotkey_picker_target = None;
    }

    pub fn open_shop_with_kind(&mut self, single_tab: bool) {
        self.pet_food_picker = None;
        self.compact_tip = false;
        self.is_show = true;
        self.is_shop_mode = true;
        self.is_single_shop_tab = single_tab;
        self.is_rebuild_mode = false;
        self.select_tab = if single_tab { 0 } else { 1 };
        self.id_select = 0;
        self.scroll_y = 0;
        self.hotkey_picker_target = None;
    }

    pub fn open_shop(&mut self) {
        self.open_shop_with_kind(false);
    }

    pub fn open_rebuild_tab(&mut self) {
        self.pet_food_picker = None;
        self.compact_tip = false;
        self.is_show = true;
        self.is_shop_mode = true;
        self.is_single_shop_tab = false;
        self.is_rebuild_mode = true;
        self.select_tab = 1;
        self.id_select = 0;
        self.scroll_y = 0;
        self.hotkey_picker_target = None;
    }

    pub fn open_pet_food_inventory(&mut self, target: MonChoPetAn) {
        self.close_pet_food_inventory();
        self.pet_food_picker = Some(ChonDoPetAn {
            target,
            previous_tab: self.select_tab,
            previous_item: self.id_select,
            previous_scroll: self.scroll_y,
            previous_visible: self.is_show,
        });
        self.is_show = true;
        self.select_tab = TAB_INVEN;
        self.id_select = 0;
        self.scroll_y = 0;
        self.compact_tip = false;
    }

    pub fn pet_food_target(&self) -> Option<&MonChoPetAn> {
        self.pet_food_picker.as_ref().map(|picker| &picker.target)
    }

    pub fn close_pet_food_inventory(&mut self) -> bool {
        let Some(picker) = self.pet_food_picker.take() else { return false };
        self.is_show &= picker.previous_visible;
        self.select_tab = picker.previous_tab;
        self.id_select = picker.previous_item;
        self.scroll_y = picker.previous_scroll;
        self.compact_tip = false;
        true
    }

    pub(crate) fn close(&mut self) {
        self.close_pet_food_inventory();
        self.is_show = false;
        self.compact_tip = false;
        self.preview_scroll = 0;
        self.preview_bounds = None;
        self.hotkey_picker_target = None;
    }

    pub fn is_shop_tab_active(&self) -> bool {
        self.pet_food_picker.is_none()
            && self.is_shop_mode && (self.is_single_shop_tab || self.select_tab == 1)
    }

    pub(crate) fn is_chest_mode(&self, inven: &HanhTrang) -> bool {
        self.pet_food_picker.is_none() && self.is_shop_mode && !self.is_rebuild_mode
            && inven.active_shop.as_ref().is_some_and(|shop| shop.kind == LoaiCuaHang::InvenAndChest)
    }

    fn chest_item_menu(&self, idx: usize, inven: &HanhTrang) -> ThaoTacTab {
        if self.is_shop_tab_active() {
            if idx < inven.chest.len() {
                return ThaoTacTab::OpenChestItemContextMenu { idx };
            }
        } else if idx < inven.inventory.len() {
            return ThaoTacTab::OpenItemContextMenu { idx };
        }
        ThaoTacTab::None
    }

    pub fn scroll_by(&mut self, delta_y: i32) {
        self.scroll_y = (self.scroll_y + delta_y).clamp(0, 600);
    }

    fn is_item_grid(&self) -> bool {
        self.pet_food_picker.is_some() || (self.is_shop_mode || self.select_tab == TAB_INVEN)
            && !(self.is_rebuild_mode && self.select_tab == 1)
    }

    fn grid_slots(&self, inven: &HanhTrang) -> usize {
        if self.is_shop_tab_active() {
            match inven.active_shop.as_ref() {
                Some(shop) if shop.kind == LoaiCuaHang::InvenAndChest => {
                    inven.chest.len().max(inven.max_chest.max(0) as usize)
                }
                Some(shop) if shop.kind == LoaiCuaHang::InvenAndPetKeeper => inven.pet_container.len(),
                Some(shop) if shop.kind == LoaiCuaHang::OwnStore => shop.items.len().max(self.num_w_inven as usize),
                Some(shop) => shop.items.len(),
                None => 0,
            }
        } else {
            inven.inventory.len().max(inven.max_inven.max(0) as usize)
        }
    }

    fn grid_height(&self, slots: usize) -> i32 {
        let cols = self.num_w_inven as usize;
        (slots.div_ceil(cols) as i32 * self.w_one_item).max(self.h_black)
    }

    fn quest_list_scroll_limit(&self, inven: &HanhTrang) -> i32 {
        (self.quest_map_content_y(inven) + 18 - self.h_black).max(0)
    }

    fn quest_map_content_y(&self, inven: &HanhTrang) -> i32 {
        let count = inven.journal_quests(self.quest_sub_tab == 1).count() as i32;
        QUEST_LIST_TOP + if count == 0 { 45 } else { count * QUEST_ROW_H + QUEST_ROW_H / 2 }
    }

    pub(crate) fn quest_map_button_rect(&self, inven: &HanhTrang) -> (i32, i32, i32, i32) {
        let scroll = self.scroll_y.clamp(0, self.quest_list_scroll_limit(inven));
        (self.x_begin + self.w_black / 2 - 48,
            self.y_begin + self.quest_map_content_y(inven) - scroll, 96, 16)
    }

    pub(crate) fn character_info_rect(&self) -> (i32, i32, i32, i32) {
        if self.w_long > 0 {
            (self.x_long, self.y_long + self.w_one_item + 4, self.w_long,
                (self.h_small - self.w_one_item - 6).max(1))
        } else {
            // TabInfoChar: the four potential rows remain fixed above the scrollable stats.
            (self.x_begin, self.y_begin + 101, self.w_black, (self.h_black - 101).max(1))
        }
    }

    fn read_quest(&self, quest: &DuLieuNhiemVu) -> ThaoTacTab {
        ThaoTacTab::ReadQuest {
            completed: self.quest_sub_tab == 1,
            id: quest.id,
            is_main: quest.is_main,
        }
    }

    pub(crate) fn prepare_quest_detail(&mut self, key: Option<(bool, i16, bool)>, text: &str, fonts: &BoPhongChu) {
        if self.quest_detail_key != key { self.quest_detail_scroll = 0; }
        if self.quest_detail_key != key || self.quest_detail_text != text || self.quest_detail_width != self.w_long {
            self.quest_detail_lines = if self.w_long > 0 {
                fonts.tahoma_7_white.split_font_array(text, (self.w_long - 12).max(1))
            } else { Vec::new() };
            self.quest_detail_text = text.to_owned();
            self.quest_detail_width = self.w_long;
        }
        self.quest_detail_key = key;
        self.quest_detail_scroll = self.quest_detail_scroll.clamp(0, self.quest_detail_limit());
    }

    pub(crate) fn quest_detail_rect(&self) -> (i32, i32, i32, i32) {
        (self.x_long, self.y_long + 36, self.w_long,
            (self.h_small - 36 - if self.quest_sub_tab == 0 { 32 } else { 0 }).max(1))
    }

    fn quest_detail_limit(&self) -> i32 {
        (self.quest_detail_lines.len() as i32 * 14 - self.quest_detail_rect().3).max(0)
    }

    pub(crate) fn contains_quest_detail(&self, x: i32, y: i32) -> bool {
        let (left, top, w, h) = self.quest_detail_rect();
        self.is_show && !self.is_shop_mode && self.select_tab == TAB_QUEST && w > 0
            && self.quest_detail_key.is_some() && (left..left + w).contains(&x) && (top..top + h).contains(&y)
    }

    pub(crate) fn scroll_quest_detail_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        if !self.contains_quest_detail(x, y) { return false; }
        self.quest_detail_scroll = self.quest_detail_scroll.saturating_add(delta).clamp(0, self.quest_detail_limit());
        true
    }

    pub fn max_scroll_for_active(
        &self,
        player: &TrangThaiNhanVat,
        inven: &HanhTrang,
        skills: &BoKyNang,
        has_party: bool,
    ) -> i32 {
        if self.is_item_grid() {
            self.grid_height(self.grid_slots(inven)) - self.h_black
        } else if self.is_rebuild_mode {
            0
        } else if self.select_tab == TAB_EQUIP {
            0
        } else if self.select_tab == TAB_INFO {
            let info_src = if !inven.player_info_char.is_empty() {
                &inven.player_info_char
            } else {
                &inven.item_more_info
            };
            let visible = info_src.iter().filter(|inf| !(23..=26).contains(&inf.id)).count() as i32;
            let (_, _, _, clip_h) = self.character_info_rect();
            (visible * 14 - clip_h + 6).max(0)
        } else if self.select_tab == TAB_SKILL {
            self.skill_tree_positions(skills).1
        } else if self.select_tab == TAB_QUEST {
            self.quest_list_scroll_limit(inven)
        } else {
            let entries = self.config_entries(player, has_party);
            ((entries.len() as i32) * 28 - self.h_black).max(0)
        }
    }

    pub fn scroll_by_clamped(
        &mut self,
        delta_y: i32,
        player: &TrangThaiNhanVat,
        inven: &HanhTrang,
        skills: &BoKyNang,
        has_party: bool,
    ) {
        let max_s = self.max_scroll_for_active(player, inven, skills, has_party);
        self.scroll_y = (self.scroll_y + delta_y).clamp(0, max_s);
    }

    fn preview_at(&self, x: i32, y: i32) -> Option<i32> {
        let (left, top, width, height, limit) = self.preview_bounds?;
        (self.is_show && self.compact_tip
            && (left..left + width).contains(&x) && (top..top + height).contains(&y)).then_some(limit)
    }

    pub(crate) fn scroll_preview_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        let Some(limit) = self.preview_at(x, y).filter(|limit| *limit > 0) else { return false };
        self.preview_scroll = self.preview_scroll.saturating_add(delta).clamp(0, limit);
        true
    }

    fn config_entries(&self, player: &TrangThaiNhanVat, has_party: bool) -> Vec<(LenhCaiDat, String)> {
        // Touch-mode entries from TabConfig.java.
        let mut out = Vec::with_capacity(10);
        out.push((LenhCaiDat::Help, "Hướng dẫn".into()));
        if player.main.my_clan.is_some() {
            out.push((LenhCaiDat::Clan, "Bang hội".into()));
        }
        if has_party {
            out.push((LenhCaiDat::Party, "Nhóm".into()));
        }
        out.push((LenhCaiDat::ChatWorld, "Kênh thế giới".into()));
        if player.main.type_mount != -1 || player.main.id_horse != -1 {
            out.push((LenhCaiDat::Dismount, "Xuống ngựa".into()));
        }
        out.push((
            LenhCaiDat::HidePlayers,
            if self.hide_other_players {
                "Hiện người chơi".into()
            } else {
                "Ẩn người chơi".into()
            },
        ));
        out.push((LenhCaiDat::OtherLottery, "Khác".into()));
        out.push((
            LenhCaiDat::HideEffects,
            if self.hide_effects {
                "Bật hiệu ứng".into()
            } else {
                "Tắt hiệu ứng".into()
            },
        ));
        out.push((
            LenhCaiDat::TaiTho,
            if self.tai_tho {
                "Ẩn tai thỏ".into()
            } else {
                "Tai thỏ".into()
            },
        ));
        out.push((LenhCaiDat::Logout, "Đăng xuất".into()));
        out
    }

    fn skill_tree_positions(&self, skills: &BoKyNang) -> (Vec<(i32, i32)>, i32) {
        // Exact `TabSkillsNew.java:245-270` (`setXYSkill`): uses `type_paint` for left/right branches
        let size_k = 22;
        let x_b = self.x_begin + (self.w_black % 8) / 2;
        let mut cur_y = self.y_begin + self.w_one_item / 2 + 14;
        let mut coords = Vec::with_capacity(skills.skills.len());
        let len = skills.skills.len();
        for (i, sk) in skills.skills.iter().enumerate() {
            if i == 0 {
                coords.push((x_b + self.w_black / 2, cur_y));
                cur_y += size_k * 2;
                continue;
            }
            if sk.type_paint == 0 {
                coords.push((x_b + self.w_black / 4, cur_y));
                if skills.skills.get(i + 1).map(|nx| nx.type_paint == 0).unwrap_or(false) {
                    cur_y += size_k * 2;
                }
            } else {
                coords.push((x_b + self.w_black * 3 / 4, cur_y));
                if i + 1 < len {
                    cur_y += size_k * 2;
                }
            }
        }
        let last_y = coords.last().map(|c| c.1).unwrap_or(self.y_begin);
        let max_scroll = (last_y - self.y_begin + size_k - self.h_black + 22).max(0);
        (coords, max_scroll)
    }

    pub fn tab_count(&self) -> usize {
        if self.pet_food_picker.is_some() || self.is_single_shop_tab {
            1
        } else if self.is_shop_mode {
            2
        } else {
            6
        }
    }

    fn tab_title(&self, shop: Option<&CuaHangNpc>, rebuild: &TrangThaiRen) -> String {
        if self.pet_food_picker.is_some() {
            return "Chọn thức ăn".into();
        }
        if self.is_shop_mode {
            if !self.is_single_shop_tab && self.select_tab == 0 {
                return "Hành Trang".into();
            }
            if self.is_rebuild_mode {
                let mtitle = match rebuild.mode {
                    CheDoRen::Rebuild if rebuild.is_tab_hop_nl => "Hợp nguyên liệu",
                    CheDoRen::Rebuild => "Cường hóa",
                    CheDoRen::ReplacePlus => "Chuyển hóa",
                    CheDoRen::RebuildWing => "Chế tạo Cánh",
                    CheDoRen::KhamNgoc => "Khảm ngọc",
                    CheDoRen::GhepNgoc => "Ghép ngọc",
                    CheDoRen::DucLo => "Đục lỗ",
                    CheDoRen::Any => match rebuild.any_sub {
                        LoaiVatLieuRen::CreateMedal => "Tạo Mề đay",
                        LoaiVatLieuRen::UpgradeMedal => "Nâng cấp Mề đay",
                        LoaiVatLieuRen::HopNguyenLieu => "Hợp nguyên liệu",
                        LoaiVatLieuRen::HopRac => "Hợp đồ",
                    },
                };
                return if !rebuild.content_show.is_empty() && rebuild.content_show.chars().count() <= 24 {
                    rebuild.content_show.clone()
                } else {
                    mtitle.into()
                };
            }
            return shop
                .map(|s| s.title.clone())
                .unwrap_or_else(|| "Cửa hàng".into());
        }
        match self.select_tab {
            TAB_INVEN => "Hành Trang".into(),
            TAB_EQUIP => "Trang bị".into(),
            TAB_INFO => "Nhân vật".into(),
            TAB_SKILL => "Kỹ năng".into(),
            TAB_QUEST => "Nhiệm vụ".into(),
            _ => "Cài đặt".into(),
        }
    }

    fn equipment_grid_origin(&self) -> (i32, i32) {
        let h12 = (self.h_black / 12).max(12);
        let x = self.x_begin + self.w_black / 2 - 3 * self.w_one_item + 3;
        let y = (self.y_begin + h12 * 10 - self.w_one_item)
            .min(self.h_screen - 2 * self.w_one_item - 32);
        (x, y)
    }

    fn equipment_page_button(&self) -> (i32, i32) {
        let (x, y) = self.equipment_grid_origin();
        (x + 3 * self.w_one_item, y + 2 * self.w_one_item + 15)
    }

    fn equipment_mount_button(&self) -> Option<(i32, i32)> {
        let (page_x, page_y) = self.equipment_page_button();
        (self.cell_tooltips_enabled && self.equipment_key() == 21 && page_x + 64 <= self.w_screen - 30)
            .then_some((page_x + 64, page_y))
    }

    fn equipment_key(&self) -> u8 {
        self.equip_page * 12 + self.id_select.min(11) as u8
    }

    fn activate_shop_item(&self, inven: &HanhTrang) -> ThaoTacTab {
        let idx = self.id_select;
        if !self.is_shop_tab_active() {
            return if inven.inventory.get(idx).is_some() {
                ThaoTacTab::OpenItemContextMenu { idx }
            } else {
                ThaoTacTab::None
            };
        }
        let Some(shop) = &inven.active_shop else { return ThaoTacTab::None };
        match shop.kind {
            LoaiCuaHang::OwnStore => ThaoTacTab::OpenOwnStoreMenu { idx },
            LoaiCuaHang::InvenAndChest if inven.chest.get(idx).is_some() => ThaoTacTab::WithdrawChestItem { idx },
            LoaiCuaHang::InvenAndPetKeeper => match inven.pet_container.get(idx) {
                Some(item) if item.item_category == 9 => ThaoTacTab::FeedPetItem { idx },
                Some(_) => ThaoTacTab::WithdrawPetItem { idx },
                None => ThaoTacTab::None,
            },
            _ => {
                let Some(item) = shop.items.get(idx) else { return ThaoTacTab::None };
                let menu_for_stall = shop.kind == LoaiCuaHang::OtherPlayer && self.cell_tooltips_enabled;
                let menu_for_npc = shop.kind == LoaiCuaHang::Normal && shop.raw_tab != 13
                    && (self.cell_tooltips_enabled || self.w_long == 0 && matches!(item.item_category, 4 | 7));
                if menu_for_stall || menu_for_npc {
                    return ThaoTacTab::OpenShopBuyMenu { idx };
                }
                self.shop_action_buttons(item, shop).into_iter().next().map_or(ThaoTacTab::None, |(_, action, _, _)| action)
            }
        }
    }

    pub fn handle_key(&mut self, code: u32, inven: &HanhTrang) -> ThaoTacTab {
        if matches!(code, 2 | 4 | 5 | 6 | 8 | 13) {
            self.compact_tip = false;
        }
        if self.is_item_grid() && matches!(code, 4 | 6) && self.hotkey_picker_target.is_none() {
            let slots = self.grid_slots(inven);
            self.id_select = if code == 4 {
                self.id_select.saturating_sub(1)
            } else {
                self.id_select.saturating_add(1)
            }.min(slots.saturating_sub(1));
            let top = self.id_select as i32 / self.num_w_inven * self.w_one_item;
            let bottom = top + self.w_one_item;
            self.scroll_y = self.scroll_y.max(bottom - self.h_black).min(top);
            return ThaoTacTab::None;
        }
        match code {
            5 if !self.is_shop_mode && self.select_tab == TAB_SKILL => {
                ThaoTacTab::OpenSkillDetails { idx: self.id_select }
            }
            5 if !self.is_shop_mode && self.select_tab == TAB_QUEST => {
                inven.journal_quests(self.quest_sub_tab == 1).nth(self.id_select)
                    .map_or(ThaoTacTab::OpenMapChart, |quest| self.read_quest(quest))
            }
            4 | 6 if !self.is_shop_mode && self.select_tab == TAB_QUEST => {
                let count = inven.journal_quests(self.quest_sub_tab == 1).count();
                self.id_select = if code == 4 { self.id_select.saturating_sub(1) }
                    else { self.id_select.saturating_add(1) }.min(count);
                let top = if self.id_select == count { self.quest_map_content_y(inven) }
                    else { QUEST_LIST_TOP + self.id_select as i32 * QUEST_ROW_H };
                self.scroll_y = self.scroll_y.min(top - QUEST_LIST_TOP)
                    .max(top + 18 - self.h_black).clamp(0, self.quest_list_scroll_limit(inven));
                ThaoTacTab::None
            }
            5 if self.pet_food_picker.is_some() => {
                if self.id_select < inven.inventory.len() {
                    ThaoTacTab::PickPetFoodItem { idx: self.id_select }
                } else {
                    ThaoTacTab::None
                }
            }
            5 if self.cell_tooltips_enabled && self.w_long == 0 && self.is_chest_mode(inven) => {
                self.chest_item_menu(self.id_select, inven)
            }
            5 if self.is_shop_mode && !self.is_rebuild_mode => self.activate_shop_item(inven),
            5 if !self.is_shop_mode && self.select_tab == TAB_INVEN && self.w_long == 0
                && self.hotkey_picker_target.is_none() && self.id_select < inven.inventory.len() => ThaoTacTab::OpenItemContextMenu { idx: self.id_select },
            5 if !self.is_shop_mode && self.select_tab == TAB_EQUIP => {
                let slot = self.equipment_key();
                if slot == 21 {
                    return ThaoTacTab::RequestMountInfo;
                }
                if inven.equip_player.contains_key(&slot) {
                    ThaoTacTab::InspectEquipment { slot }
                } else {
                    ThaoTacTab::None
                }
            }
            // ESC / right softkey closes
            13 => {
                if self.close_pet_food_inventory() {
                    return ThaoTacTab::None;
                }
                if self.hotkey_picker_target.is_some() {
                    self.hotkey_picker_target = None;
                    return ThaoTacTab::None;
                }
                self.is_show = false;
                ThaoTacTab::Close
            }
            2 => {
                if self.select_tab > 0 {
                    self.select_tab -= 1;
                } else {
                    self.select_tab = self.tab_count() - 1;
                }
                self.id_select = 0;
                self.scroll_y = 0;
                ThaoTacTab::None
            }
            8 => {
                self.select_tab = (self.select_tab + 1) % self.tab_count();
                self.id_select = 0;
                self.scroll_y = 0;
                ThaoTacTab::None
            }
            4 => {
                self.id_select = self.id_select.saturating_sub(1);
                ThaoTacTab::None
            }
            6 => {
                self.id_select += 1;
                ThaoTacTab::None
            }
            _ => ThaoTacTab::None,
        }
    }

    pub fn handle_click(
        &mut self,
        px: i32,
        py: i32,
        player: &TrangThaiNhanVat,
        inven: &HanhTrang,
        skills: &BoKyNang,
        rebuild: &TrangThaiRen,
        has_party: bool,
    ) -> ThaoTacTab {
        if !self.is_show {
            return ThaoTacTab::None;
        }
        let in_body = (self.x_begin..self.x_begin + self.w_black).contains(&px)
            && (self.y_begin..self.y_begin + self.h_black).contains(&py);
        if self.preview_at(px, py).is_some() && !(in_body && self.is_item_grid()) {
            return ThaoTacTab::None;
        }
        self.preview_scroll = 0;
        self.preview_bounds = None;
        let had_tip = std::mem::take(&mut self.compact_tip);
        // Hotkey assignment picker modal overlay (1..=5)
        if let Some(target) = self.hotkey_picker_target {
            let px0 = self.w_screen / 2 - 80;
            let py0 = self.h_screen / 2 - 42;
            for slot in 0..5 {
                let bx = px0 + 10 + (slot as i32) * 30;
                let by = py0 + 36;
                if px >= bx && px <= bx + 26 && py >= by && py <= by + 26 {
                    self.hotkey_picker_target = None;
                    return match target {
                        OChonPhimTat::Skill(skill_id) => ThaoTacTab::AssignSkillHotkey { skill_id, slot },
                        OChonPhimTat::Potion { id, type_potion } => ThaoTacTab::AssignItemHotkey {
                            item_id: id,
                            type_potion,
                            slot,
                        },
                    };
                }
            }
            self.hotkey_picker_target = None;
            return ThaoTacTab::None;
        }

        // Top-right close button `(X)`
        if (px - (self.w_screen - 20)).abs() <= 16 && (py - 17).abs() <= 16 {
            if self.close_pet_food_inventory() {
                return ThaoTacTab::None;
            }
            self.is_show = false;
            return ThaoTacTab::Close;
        }

        // Left sidebar tabs
        let side_x = self.x_tab + self.w_one_5;
        let side_w = self.w_one_5 + self.w_one_item;
        let count = self.tab_count();
        for i in 0..count {
            let ty = self.y_tab + self.h_screen / 5 + self.w_one_item * (i as i32);
            if px >= side_x && px <= side_x + side_w && py >= ty && py <= ty + self.w_one_item {
                self.select_tab = i;
                self.id_select = 0;
                self.scroll_y = 0;
                return ThaoTacTab::None;
            }
        }

        // Right detail pane bottom action buttons (when `w_long > 0`, `TabShopNew.doMenu` + `MainTabNew.setPosCmd`)
        if self.is_rebuild_mode && self.select_tab == 1 {
            let act = BangRen::handle_forge_box_click(
                px,
                py,
                self.x_begin,
                self.y_begin,
                self.w_black,
                self.h_black,
                self.x_long,
                self.y_long,
                self.w_long,
                self.h_small,
                self.w_screen,
                self.h_screen,
                rebuild,
            );
            if act != ThaoTacRen::None {
                return ThaoTacTab::RebuildUiAction(act);
            }
        }
        if self.w_long > 0 {
            let btn_y = self.y_long + self.h_small - 26;
            if !self.is_shop_mode && self.select_tab == TAB_QUEST && self.quest_sub_tab == 0
                && (px - (self.x_long + self.w_long / 2)).abs() <= 40
                && (py - (self.y_long + self.h_small - 15)).abs() <= 14
            {
                if let Some(quest) = inven.journal_quests(false).nth(self.id_select) {
                    return ThaoTacTab::CancelQuest { id: quest.id, is_main: quest.is_main };
                }
            }
            if self.is_shop_tab_active() && !self.is_rebuild_mode {
                let is_chest = inven
                    .active_shop
                    .as_ref()
                    .map(|s| s.kind == LoaiCuaHang::InvenAndChest)
                    .unwrap_or(false);
                let is_pet = inven
                    .active_shop
                    .as_ref()
                    .map(|s| s.kind == LoaiCuaHang::InvenAndPetKeeper)
                    .unwrap_or(false);
                if is_chest {
                    if py >= btn_y - 2 && py <= btn_y + 22 && inven.chest.get(self.id_select).is_some()
                        && px >= self.x_long + 12
                        && px <= self.x_long + self.w_long - 12
                    {
                        return ThaoTacTab::WithdrawChestItem { idx: self.id_select };
                    }
                } else if let Some(ref shop) = inven.active_shop {
                    let items = if is_pet { &inven.pet_container } else { &shop.items };
                    if let Some(item) = items.get(self.id_select) {
                        for (_, act, bx, by) in self.shop_action_buttons(item, shop) {
                            if (px - bx).abs() <= self.w_long / 4 && (py - by).abs() <= 12 {
                                return act;
                            }
                        }
                    }
                }
            } else if (self.is_shop_mode && !self.is_single_shop_tab && self.select_tab == 0)
                || (!self.is_shop_mode && self.select_tab == TAB_INVEN)
            {
                if let Some(item) = inven.inventory.get(self.id_select) {
                    for (_, act, bx, by) in self.inven_action_buttons(item, inven, rebuild) {
                        if (px - bx).abs() <= self.w_long / 4 && (py - by).abs() <= 11 {
                            return act;
                        }
                    }
                }
            } else if !self.is_shop_mode && self.select_tab == TAB_SKILL && py >= btn_y - 2 && py <= btn_y + 22 {
                if let Some(sk) = skills.skills.get(self.id_select) {
                    if px >= self.x_long + 6 && px <= self.x_long + self.w_long / 2 - 2 {
                        return ThaoTacTab::PromptSkillPoint { skill_id: sk.id as i8 };
                    }
                    if px >= self.x_long + self.w_long / 2 + 2 && px <= self.x_long + self.w_long - 6 {
                        return ThaoTacTab::OpenSkillHotkeyMenu {
                            skill_id: sk.id as i16,
                        };
                    }
                }
            }
        }

        if !self.is_shop_mode && self.select_tab == TAB_EQUIP {
            if self.equipment_mount_button().is_some_and(|(x, y)| (px - x).abs() <= 30 && (py - y).abs() <= 10) {
                return ThaoTacTab::RequestMountInfo;
            }
            let (page_x, page_y) = self.equipment_page_button();
            if (px - page_x).abs() <= 30 && (py - page_y).abs() <= 10 {
                self.equip_page ^= 1;
                self.id_select = 0;
                return ThaoTacTab::None;
            }
            let (x, y) = self.equipment_grid_origin();
            let cell = self.w_one_item;
            if (x..x + 6 * cell).contains(&px) && (y..y + 2 * cell).contains(&py) {
                let slot = ((py - y) / cell * 6 + (px - x) / cell) as usize;
                let already = self.id_select == slot;
                self.id_select = slot;
                let key = self.equipment_key();
                if key == 21 && already && !self.cell_tooltips_enabled {
                    return ThaoTacTab::RequestMountInfo;
                }
                if let Some(item) = inven.equip_player.get(&key) {
                    if self.w_long == 0 {
                        if !self.cell_tooltips_enabled || already && had_tip {
                            return ThaoTacTab::InspectEquipment { slot: key };
                        }
                        self.compact_tip = true;
                        return ThaoTacTab::None;
                    }
                    if item.item_category == 9 || self.equip_page == 1 && already {
                        return ThaoTacTab::InspectEquipment { slot: key };
                    }
                }
                if self.equip_page == 0 && already {
                    const EQUIP_TYPES: [i8; 12] = [-1, 0, 3, 4, 5, 12, 2, 1, 6, 4, 7, -2];
                    let wanted = match EQUIP_TYPES[slot] {
                        -1 => match player.main.clazz { 2 => 11, 3 => 10, class => 8 + class },
                        kind => kind,
                    };
                    if wanted >= 0 {
                        if let Some(inv_idx) = inven.inventory.iter().position(|item| {
                            item.item_category == 3 && item.type_only_item == wanted
                                && item.inventory_use() != crate::model::item::CachDungMon::Open
                        }) {
                            return ThaoTacTab::EquipToSlot { inv_idx, equip_slot: key };
                        }
                    }
                }
                return ThaoTacTab::None;
            }
        }

        // Main panel body hit test
        if in_body {
            if self.is_item_grid() {
                let cols = self.num_w_inven;
                let slots = self.grid_slots(inven);
                let max_scroll = self.grid_height(slots) - self.h_black;
                let cur_scroll = self.scroll_y.clamp(0, max_scroll);
                let col = (px - self.x_begin) / self.w_one_item;
                let row = (py - self.y_begin + cur_scroll) / self.w_one_item;
                if col >= 0 && col < cols && row >= 0 {
                    let slot = (row * cols + col) as usize;
                    if slot >= slots {
                        self.id_select = slots;
                        return ThaoTacTab::None;
                    }
                    let already = self.id_select == slot;
                    self.id_select = slot;
                    if self.pet_food_picker.is_some() {
                        if slot >= inven.inventory.len() {
                            return ThaoTacTab::None;
                        }
                        if already && had_tip {
                            return ThaoTacTab::PickPetFoodItem { idx: slot };
                        }
                        self.compact_tip = true;
                        return ThaoTacTab::None;
                    }
                    if self.cell_tooltips_enabled && self.w_long == 0 && self.is_chest_mode(inven) {
                        let action = self.chest_item_menu(slot, inven);
                        if action == ThaoTacTab::None || already && had_tip {
                            return action;
                        }
                        self.compact_tip = true;
                        return ThaoTacTab::None;
                    }
                    if !self.is_shop_mode && self.w_long == 0 && slot < inven.inventory.len() {
                        if !self.cell_tooltips_enabled || already && had_tip {
                            return ThaoTacTab::OpenItemContextMenu { idx: slot };
                        }
                        self.compact_tip = true;
                        return ThaoTacTab::None;
                    }
                    if self.cell_tooltips_enabled && self.w_long == 0 && self.is_shop_tab_active() {
                        if inven.active_shop.as_ref().is_some_and(|shop| {
                            !matches!(shop.kind, LoaiCuaHang::InvenAndChest | LoaiCuaHang::InvenAndPetKeeper)
                                && shop.items.get(slot).is_some()
                        }) {
                            if !already || !had_tip {
                                self.compact_tip = true;
                                return ThaoTacTab::None;
                            }
                            return self.activate_shop_item(inven);
                        }
                    }
                    if self.is_shop_tab_active() && inven.is_own_store() {
                        return self.activate_shop_item(inven);
                    }
                    if already && self.is_shop_mode && (self.is_shop_tab_active() || self.w_long == 0) {
                        return self.activate_shop_item(inven);
                    }
                }
            } else if self.select_tab == TAB_INFO {
                let (_, info_y, _, _) = self.character_info_rect();
                if self.w_long == 0 && py >= info_y {
                    self.id_select = 4;
                    return ThaoTacTab::None;
                }
                // Exact `TabInfoChar.java:342-354`: clicking any of the 4 base stat rows opens point prompt if `diemTiemNang > 0`
                let hitem = 22;
                let base_y = self.y_begin + 18;
                for stat_id in 0..4 {
                    let ry = base_y + (stat_id as i32) * hitem;
                    if py >= ry - 2 && py <= ry + hitem - 2 {
                        self.id_select = stat_id;
                        if player.diem_tiem_nang > 0 {
                            return ThaoTacTab::PromptStatPoint {
                                stat_id: stat_id as i8,
                            };
                        }
                        break;
                    }
                }
            } else if self.select_tab == TAB_SKILL {
                let size_k = 22;
                let (coords, max_scroll) = self.skill_tree_positions(skills);
                let cur_scroll = self.scroll_y.clamp(0, max_scroll);
                if py >= self.y_begin + 16 {
                    let world_py = py + cur_scroll;
                    for (idx, &(sx, sy)) in coords.iter().enumerate() {
                        if (px - sx).abs() <= size_k / 2 + 5 && (world_py - (sy + size_k / 2)).abs() <= size_k / 2 + 5 {
                            let already = idx == self.id_select;
                            self.id_select = idx;
                            if self.w_long == 0 {
                                if already && (!self.cell_tooltips_enabled || had_tip) {
                                    return ThaoTacTab::OpenSkillDetails { idx };
                                }
                                self.compact_tip = self.cell_tooltips_enabled;
                            }
                            break;
                        }
                    }
                }
            } else if self.select_tab == TAB_QUEST {
                let (x, y, width, height) = self.quest_map_button_rect(inven);
                if (x..x + width).contains(&px) && (y..y + height).contains(&py) {
                    self.id_select = inven.journal_quests(self.quest_sub_tab == 1).count();
                    return ThaoTacTab::OpenMapChart;
                }
                // Sub-tabs row at top of black box
                let sub_y = self.y_begin + 2;
                if py >= sub_y && py <= sub_y + 20 {
                    self.quest_sub_tab = if px < self.x_begin + self.w_black / 2 { 0 } else { 1 };
                    self.id_select = 0;
                    self.scroll_y = 0;
                    return ThaoTacTab::None;
                }
                let row_y = py - self.y_begin - QUEST_LIST_TOP;
                if row_y >= 0 {
                    let scroll = self.scroll_y.clamp(0, self.quest_list_scroll_limit(inven));
                    let idx = ((row_y + scroll) / QUEST_ROW_H) as usize;
                    if let Some(quest) = inven.journal_quests(self.quest_sub_tab == 1).nth(idx) {
                        if self.w_long == 0 && self.id_select == idx {
                            return self.read_quest(quest);
                        }
                        self.id_select = idx;
                    }
                }
            } else if self.select_tab == TAB_CONFIG {
                let entries = self.config_entries(player, has_party);
                let h_item = 28;
                let max_scroll = ((entries.len() as i32) * h_item - self.h_black).max(0);
                let cur_scroll = self.scroll_y.clamp(0, max_scroll);
                let row = ((py - self.y_begin + cur_scroll) / h_item).max(0) as usize;
                if let Some(&(cmd, _)) = entries.get(row) {
                    self.id_select = row;
                    return match cmd {
                        LenhCaiDat::Help => ThaoTacTab::OpenHelp,
                        LenhCaiDat::Clan => ThaoTacTab::OpenClan,
                        LenhCaiDat::Party => ThaoTacTab::OpenParty,
                        LenhCaiDat::ChatWorld => ThaoTacTab::OpenChatWorld,
                        LenhCaiDat::Dismount => ThaoTacTab::Dismount,
                        LenhCaiDat::HidePlayers => {
                            self.hide_other_players = !self.hide_other_players;
                            ThaoTacTab::ToggleHidePlayers
                        }
                        LenhCaiDat::OtherLottery => ThaoTacTab::OpenLottery5,
                        LenhCaiDat::HideEffects => {
                            self.hide_effects = !self.hide_effects;
                            ThaoTacTab::ToggleHideEffects
                        }
                        LenhCaiDat::TaiTho => {
                            self.tai_tho = !self.tai_tho;
                            ThaoTacTab::ToggleTaiTho
                        }
                        LenhCaiDat::Logout => {
                            self.is_show = false;
                            ThaoTacTab::Logout
                        }
                    };
                }
            }
        }
        ThaoTacTab::None
    }

    fn skill_cell_pos(&self, i: usize) -> (i32, i32) {
        let top = self.y_begin + 20;
        let row_step = 42;
        if i == 0 {
            (self.x_begin + self.w_black / 2, top)
        } else {
            let row = (i - 1) / 2 + 1;
            let cx = if i % 2 == 1 {
                self.x_begin + self.w_black / 4
            } else {
                self.x_begin + self.w_black * 3 / 4
            };
            (cx, top + (row as i32) * row_step)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        session: Option<&PhienMang>,
        player: &TrangThaiNhanVat,
        inven: &mut HanhTrang,
        skills: &mut BoKyNang,
        rebuild: &TrangThaiRen,
        rebuild_panel: &BangRen,
        my_clan: Option<&crate::model::social::BangHoi>,
        has_party: bool,
        low_graphic: bool,
        tick: u32,
    ) {
        self.preview_bounds = None;
        if !self.is_show {
            return;
        }
        g.reset_trans();
        let w = self.w_screen;
        let h = self.h_screen;

        // Full-screen tiled wooden tab background `imgTab[0]` (`MainTabNew.java:267-271`)
        if let Some(ref bg) = self.img_tab[0] {
            for gx in 0..=(w / 32) {
                for gy in 0..=(h / 32) {
                    g.draw_image(bg, gx * 32, gy * 32, TOP | LEFT, false);
                }
            }
        } else {
            g.set_color(-14276561);
            g.fill_rect(0, 0, w, h, false);
        }

        // Top coin & gem strip (`imgTab[1]` + `imgTab[4]`, `MainTabNew.java:306-317`: clan coin/gold when `isClan`)
        if let Some(ref box_tile) = self.img_tab[1] {
            for k in 0..3 {
                g.draw_image(box_tile, self.x_money + k * 22, self.y_money, TOP | LEFT, false);
            }
        }
        if let Some(ref coins) = self.img_tab[4] {
            g.draw_region(coins, 0, 0, 14, 14, 0, self.x_money + 4, self.y_money + 2, TOP | LEFT, false);
            g.draw_region(coins, 0, 14, 14, 14, 0, self.x_money + 4, self.y_money + 17, TOP | LEFT, false);
        }
        let is_clan_tab = self.pet_food_picker.is_none() && self.is_shop_mode
            && inven.active_shop.as_ref().map(|s| s.is_clan).unwrap_or(false);
        let (show_coin, show_gold) = if is_clan_tab {
            if assets.fra_event.img_frame.is_some() {
                assets.fra_event.draw_frame(10, self.x_money - 12, self.y_money + 10, 0, HCENTER | VCENTER, g);
            }
            my_clan
                .map(|c| (c.coin, c.gold as i64))
                .unwrap_or((player.coin, player.gold as i64))
        } else {
            (player.coin, player.gold as i64)
        };
        fonts.tahoma_7_white.draw_string(
            g,
            &VatPham::dot_number(show_coin),
            self.x_money + 19,
            self.y_money + 3,
            ALIGN_LEFT,
            false,
        );
        fonts.tahoma_7_white.draw_string(
            g,
            &VatPham::dot_number(show_gold),
            self.x_money + 19,
            self.y_money + 18,
            ALIGN_LEFT,
            false,
        );

        // Main outer border panel (`wSmall x hSmall` using `imgTab[1]` border-only, `MainTabNew.java:275-294`)
        let panel_x = self.x_tab + self.w_one_item + self.w_one_5 * 2;
        let panel_y = self.y_tab + h / 5;
        self.paint_border_panel(g, 1, panel_x, panel_y, self.w_small, self.h_small);
        let tab_title = self.tab_title(inven.active_shop.as_ref(), rebuild);
        let tab_title = fonts.tahoma_7b_white.fit_width(&tab_title, self.w_small - 10);
        GiaoDienNen::font_3d_white(
            g,
            fonts,
            &tab_title,
            panel_x + self.w_small / 2,
            panel_y + if self.w_long == 0 { 1 } else { self.w_one_item / 2 - 6 },
            ALIGN_CENTER,
        );

        // Top-left HUD character HP/MP/Lv bar (`MainTabNew.java:295`: `paintInfoPlayer(g, 0, 0, ...)`)
        Self::paint_info_player_bar(g, assets, fonts, player, 0, 0);

        // Close button top-right (`fraCloseMenu` sprite from JAR)
        assets.fra_close_menu.draw_frame(0, w - 20, 17, 0, HCENTER | VCENTER, g);

        // Selected sidebar tab glow + icons (`imgTab[3]`) + `fralevelup` badges (`MainTabNew.java:310-340`)
        let side_x = self.x_tab + self.w_one_5;
        let tab_w = self.w_one_5 + self.w_one_item;
        let sel_y = self.y_tab + h / 5 + self.w_one_item * (self.select_tab as i32);
        if let Some(ref sel_tile) = self.img_tab[1] {
            if tab_w > 32 {
                g.draw_region(sel_tile, 0, 0, self.w_one_item, self.w_one_item, 0, side_x, sel_y, TOP | LEFT, false);
                g.draw_region(sel_tile, 0, 0, self.w_one_5, self.w_one_item, 0, side_x + self.w_one_item, sel_y, TOP | LEFT, false);
            } else {
                g.draw_region(sel_tile, 0, 0, tab_w, self.w_one_item, 0, side_x, sel_y, TOP | LEFT, false);
            }
        }
        let count = self.tab_count();
        for i in 0..count {
            let ty = self.y_tab + h / 5 + self.w_one_item * (i as i32);
            if i != self.select_tab {
                g.set_color(MAIN_TAB_TEXT_COLORS[0]);
                g.draw_rect(side_x, ty, tab_w, self.w_one_item, false);
            }
            let shop_kind = inven.active_shop.as_ref().map(|s| s.kind).unwrap_or(LoaiCuaHang::Normal);
            let icon_row = if self.pet_food_picker.is_some() {
                0
            } else if self.is_rebuild_mode && i == 1 {
                10
            } else if self.is_single_shop_tab {
                if shop_kind == LoaiCuaHang::ClanInventory { 12 } else { 8 }
            } else if self.is_shop_mode {
                if i == 0 {
                    0
                } else if shop_kind == LoaiCuaHang::InvenAndChest {
                    9
                } else if shop_kind == LoaiCuaHang::InvenAndPetKeeper {
                    13
                } else {
                    8
                }
            } else {
                i
            };
            let bob = if i == self.select_tab { -1 + ((tick / 2) % 3) as i32 } else { 0 };
            if let Some(ref icns) = self.img_tab[3] {
                let row_px = ((icon_row as i32) * 16).min((icns.height - 16).max(0));
                g.draw_region(
                    icns,
                    0,
                    row_px,
                    16,
                    16,
                    0,
                    side_x + tab_w / 2 + bob,
                    ty + self.w_one_item / 2,
                    HCENTER | VCENTER,
                    false,
                );
            }
            if !self.is_shop_mode && i == TAB_INFO && player.diem_tiem_nang > 0 && assets.fra_level_up.n_frame >= 2 {
                assets.fra_level_up.draw_frame(
                    ((tick / 4) % 2) as i32,
                    side_x + tab_w + bob - 4,
                    ty + self.w_one_item - 6,
                    0,
                    HCENTER | VCENTER,
                    g,
                );
            } else if !self.is_shop_mode && i == TAB_SKILL && player.diem_ky_nang > 0 && assets.fra_level_up.n_frame >= 4 {
                assets.fra_level_up.draw_frame(
                    2 + ((tick / 4) % 2) as i32,
                    side_x + tab_w + bob - 4,
                    ty + self.w_one_item - 6,
                    0,
                    HCENTER | VCENTER,
                    g,
                );
            }
        }

        // Inner dark panel (`imgTab[2]`, dimensions `w_black x h_black`, `MainTabNew.java:344-361`)
        self.paint_tiled_panel(g, 2, self.x_begin, self.y_begin, self.w_black, self.h_black);

        // Right detail pane (`x_long, y_long, w_long, h_small` using `imgTab[12]`, `MainTabNew.java:362-395`)
        if self.w_long > 0 {
            self.paint_tiled_panel(g, 12, self.x_long, self.y_long, self.w_long, self.h_small);
            g.set_color(MAIN_TAB_TEXT_COLORS[1]);
            for dx in (0..self.w_long).step_by(6) {
                g.fill_rect(self.x_long + dx, self.y_long + self.w_one_item, 4, 1, false);
            }
        }

        // Tab-specific content & detail pane
        if self.is_shop_mode && self.pet_food_picker.is_none() {
            let shop_opt = inven.active_shop.clone();
            let shop_kind = shop_opt.as_ref().map(|s| s.kind).unwrap_or(LoaiCuaHang::Normal);
            if self.is_rebuild_mode && self.select_tab == 1 {
                let info_x = if self.w_long > 0 { self.x_long } else { self.x_begin };
                let info_y = if self.w_long > 0 { self.y_long } else { self.y_begin };
                let info_w = self.w_long;
                let info_h = if self.w_long > 0 { self.h_small } else { self.h_black };
                rebuild_panel.paint_forge_contents(
                    g,
                    assets,
                    fonts,
                    rebuild,
                    inven,
                    self.x_begin,
                    self.y_begin,
                    self.w_black,
                    self.h_black,
                    info_x,
                    info_y,
                    info_w,
                    info_h,
                    tick as i32,
                );
            } else if !self.is_single_shop_tab && self.select_tab == 0 {
                let items: Vec<VatPham> = inven.inventory.clone();
                self.paint_item_grid(g, assets, fonts, inven, rebuild, &items, tick);
                self.paint_selected_item_details(g, assets, fonts, inven, player, rebuild, items.get(self.id_select), false);
            } else if matches!(shop_kind, LoaiCuaHang::InvenAndChest | LoaiCuaHang::InvenAndPetKeeper) {
                let items = if shop_kind == LoaiCuaHang::InvenAndPetKeeper {
                    inven.pet_container.clone()
                } else {
                    inven.chest.clone()
                };
                self.paint_item_grid(g, assets, fonts, inven, rebuild, &items, tick);
                self.paint_selected_item_details(g, assets, fonts, inven, player, rebuild, items.get(self.id_select), true);
            } else if let Some(shop) = shop_opt {
                if shop.kind == LoaiCuaHang::Hair {
                    let preview_hair = shop
                        .items
                        .get(self.id_select)
                        .map(|it| it.image_id)
                        .unwrap_or(player.main.hair);
                    let mut preview = player.main.clone();
                    preview.hair = preview_hair;
                    preview.paint_show_player(g, assets, parts, session, self.w_screen / 2, self.h_screen / 10 + 18, 0, tick as i32);
                }
                self.paint_item_grid(g, assets, fonts, inven, rebuild, &shop.items, tick);
                self.paint_selected_item_details(g, assets, fonts, inven, player, rebuild, shop.items.get(self.id_select), true);
            }
        } else {
            match self.select_tab {
                TAB_INVEN => {
                    let items = inven.inventory.clone();
                    self.paint_item_grid(g, assets, fonts, inven, rebuild, &items, tick);
                    self.paint_selected_item_details(g, assets, fonts, inven, player, rebuild, items.get(self.id_select), false);
                }
                TAB_EQUIP => self.paint_tab_equip(g, assets, fonts, parts, session, inven, player, tick),
                TAB_INFO => self.paint_tab_info(g, fonts, inven, player, low_graphic),
                TAB_SKILL => self.paint_tab_skills(g, assets, fonts, player, skills, &inven.attr_meta, tick),
                TAB_QUEST => self.paint_tab_quest(g, assets, fonts, inven),
                _ => self.paint_tab_config(g, fonts, player, has_party, low_graphic),
            }
        }

        // Hotkey assignment picker modal overlay if open
        if self.hotkey_picker_target.is_some() {
            let px0 = self.w_screen / 2 - 80;
            let py0 = self.h_screen / 2 - 42;
            GiaoDienNen::paint_dialog(g, assets, px0, py0, 160, 74, 0, low_graphic);
            fonts.tahoma_7b_white.draw_string(
                g,
                "Chọn phím tắt (1-5)",
                self.w_screen / 2,
                py0 + 12,
                ALIGN_CENTER,
                false,
            );
            for slot in 0..5 {
                let bx = px0 + 10 + (slot as i32) * 30;
                let by = py0 + 36;
                g.set_color(-11777749);
                g.fill_round_rect(bx, by, 26, 26, 4, 4, false);
                fonts.tahoma_7b_white.draw_string(
                    g,
                    &(slot + 1).to_string(),
                    bx + 13,
                    by + 8,
                    ALIGN_CENTER,
                    false,
                );
            }
        }
    }

    fn paint_border_panel(&self, g: &mut DoHoa, img_idx: usize, x: i32, y: i32, w: i32, h: i32) {
        if let Some(ref tile) = self.img_tab[img_idx] {
            let max_c = w / 32;
            let max_r = h / 32;
            for c in 0..=max_c {
                for r in 0..=max_r {
                    if c != 0 && c != max_c && r != 0 && r != max_r {
                        continue;
                    }
                    let dx = if c == max_c { x + w - 32 } else { x + c * 32 };
                    let dy = if r == max_r { y + h - 32 } else { y + r * 32 };
                    g.draw_image(tile, dx, dy, TOP | LEFT, false);
                }
            }
        } else {
            self.paint_tiled_panel(g, img_idx, x, y, w, h);
        }
    }

    fn paint_tiled_panel(&self, g: &mut DoHoa, img_idx: usize, x: i32, y: i32, w: i32, h: i32) {
        if let Some(ref tile) = self.img_tab[img_idx] {
            let max_c = w / 32;
            let max_r = h / 32;
            for c in 0..=max_c {
                for r in 0..=max_r {
                    let dx = if c == max_c { x + w - 32 } else { x + c * 32 };
                    let dy = if r == max_r { y + h - 32 } else { y + r * 32 };
                    g.draw_image(tile, dx, dy, TOP | LEFT, false);
                }
            }
        } else {
            g.set_color(MAIN_TAB_TEXT_COLORS[2]);
            g.fill_rect(x, y, w, h, false);
            g.set_color(MAIN_TAB_TEXT_COLORS[0]);
            g.draw_rect(x, y, w, h, false);
        }
    }

    fn paint_item_grid(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        inven: &mut HanhTrang,
        rebuild: &TrangThaiRen,
        items: &[VatPham],
        tick: u32,
    ) {
        let cols = self.num_w_inven;
        let slots = self.grid_slots(inven);
        let grid_height = self.grid_height(slots);
        let max_scroll = grid_height - self.h_black;
        let cur_scroll = self.scroll_y.clamp(0, max_scroll);

        g.save_canvas();
        g.set_clip(self.x_begin, self.y_begin, self.w_black, self.h_black);
        g.translate(0, -cur_scroll);

        for (idx, item) in items.iter().enumerate() {
            let cx = self.x_begin + (idx as i32 % cols) * self.w_one_item + self.w_one_item / 2;
            let cy = self.y_begin + (idx as i32 / cols) * self.w_one_item + self.w_one_item / 2;
            if cy + self.w_one_item < self.y_begin + cur_scroll
                || cy - self.w_one_item > self.y_begin + cur_scroll + self.h_black
            {
                continue;
            }
            inven.paint_item_icon(g, assets, fonts, item, cx, cy, tick);
            if self.is_rebuild_mode && self.pet_food_picker.is_none() {
                let slotted = rebuild.item_re.as_ref().map(|r| r.id == item.id && r.item_category == item.item_category).unwrap_or(false)
                    || rebuild.item_plus.as_ref().map(|r| r.id == item.id && r.item_category == item.item_category).unwrap_or(false)
                    || rebuild.item_free.as_ref().map(|r| r.id == item.id && r.item_category == item.item_category).unwrap_or(false)
                    || rebuild.has_gem(item.id, item.item_category)
                    || (rebuild.mode == CheDoRen::Rebuild && item.item_category == 7 && item.type_material == 11 && rebuild.is_lucky);
                if slotted {
                    g.set_color(-397307);
                    g.draw_rect(
                        cx - self.w_one_item / 2 + 3,
                        cy - self.w_one_item / 2 + 3,
                        self.w_one_item - 6,
                        self.w_one_item - 6,
                        false,
                    );
                }
            }
        }
        g.set_color(MAIN_TAB_TEXT_COLORS[1]);
        let first_row = cur_scroll / self.w_one_item;
        let last_row = (cur_scroll + self.h_black) / self.w_one_item;
        for c in 1..cols {
            let lx = self.x_begin + c * self.w_one_item;
            g.draw_line(lx, self.y_begin + cur_scroll, lx, self.y_begin + cur_scroll + self.h_black, false);
        }
        for r in first_row.max(1)..=last_row {
            let ly = self.y_begin + r * self.w_one_item;
            g.draw_line(self.x_begin, ly, self.x_begin + cols * self.w_one_item, ly, false);
        }
        if self.id_select < slots {
            let sx = self.x_begin + (self.id_select as i32 % cols) * self.w_one_item;
            let sy = self.y_begin + (self.id_select as i32 / cols) * self.w_one_item;
            g.set_color(MAIN_TAB_TEXT_COLORS[3]);
            g.draw_rect(sx, sy, self.w_one_item, self.w_one_item, false);
            g.set_color(MAIN_TAB_TEXT_COLORS[2]);
            g.draw_rect(sx + 1, sy + 1, self.w_one_item - 2, self.w_one_item - 2, false);
        }

        g.reset_trans();
        g.restore_canvas();
        if max_scroll > 0 {
            let x = self.x_begin + self.w_black + 2;
            let thumb_h = (self.h_black * self.h_black / grid_height).max(6);
            let thumb_y = self.y_begin + (self.h_black - thumb_h) * cur_scroll / max_scroll;
            g.set_color(0x54463A);
            g.fill_rect(x, self.y_begin, 2, self.h_black, false);
            g.set_color(0xEBCC9A);
            g.fill_rect(x, thumb_y, 2, thumb_h, false);
        }
    }

    fn layout_action_buttons<'a>(&self, cmds: Vec<(&'a str, ThaoTacTab)>) -> Vec<(&'a str, ThaoTacTab, i32, i32)> {
        let n = cmds.len();
        let base_y = self.y_long + self.h_small;
        let rows = ((n + 1) / 2).max(1) as i32;
        let row_step = 24;
        cmds.into_iter()
            .enumerate()
            .map(|(i, (lbl, act))| {
                let cx = if n == 1 || (i == n - 1 && n % 2 == 1) {
                    self.x_long + self.w_long / 2
                } else if i % 2 == 0 {
                    self.x_long + self.w_long / 4
                } else {
                    self.x_long + self.w_long * 3 / 4 + 2
                };
                let row_idx = (i / 2) as i32;
                let cy = base_y - 15 - (rows - 1 - row_idx) * row_step;
                (lbl, act, cx, cy)
            })
            .collect()
    }

    pub fn shop_action_buttons<'a>(&self, item: &VatPham, shop: &'a CuaHangNpc) -> Vec<(&'a str, ThaoTacTab, i32, i32)> {
        let mut cmds: Vec<(&'a str, ThaoTacTab)> = Vec::new();
        match shop.kind {
            LoaiCuaHang::OwnStore => {
                cmds.push(("Thao tác", ThaoTacTab::OpenOwnStoreMenu { idx: self.id_select }));
            }
            LoaiCuaHang::ClanInventory => {
                cmds.push(("Sử dụng", ThaoTacTab::UseClanInventoryItem { idx: self.id_select }));
            }
            LoaiCuaHang::InvenAndChest => {
                cmds.push(("Lấy ra", ThaoTacTab::WithdrawChestItem { idx: self.id_select }));
            }
            LoaiCuaHang::InvenAndPetKeeper => {
                if item.item_category == 9 {
                    cmds.push(("Cho ăn", ThaoTacTab::FeedPetItem { idx: self.id_select }));
                }
                cmds.push(("Lấy ra", ThaoTacTab::WithdrawPetItem { idx: self.id_select }));
            }
            LoaiCuaHang::OtherPlayer => {
                cmds.push(("Mua", ThaoTacTab::BuyOtherPlayerShopItem { idx: self.id_select }));
            }
            LoaiCuaHang::Wing => {
                cmds.push(("Tạo cánh", ThaoTacTab::BuyShopItem { id_tab: shop.id_tab, item_id: item.id as i16, qty: 1 }));
            }
            LoaiCuaHang::ClanShop if matches!(shop.raw_tab, 6 | 7) => {
                cmds.push(("Chọn", ThaoTacTab::PromptConfirmBuyShop { idx: self.id_select, qty: 1 }));
                cmds.push(("Sau", ThaoTacTab::NextClanIcons));
            }
            LoaiCuaHang::Normal if shop.raw_tab == 13 => {}
            _ => {
                // Exact `TabShopNew.doMenu` + `cmdListBig` (`TabShopNew.java:1420-1445, 2265-2285`):
                // Potion/Material items in shop expose [Mua 1, Mua 10, Mua 30, Mua nhiều] directly;
                // equipment / paid hair items confirm single purchase; free hair uses "Sử dụng".
                if (item.item_category == 4 || item.item_category == 7)
                    && shop.raw_tab != 100
                    && item.dia_hoi_event.is_empty()
                {
                    cmds.push(("Mua 1", ThaoTacTab::BuyShopItem { id_tab: shop.id_tab, item_id: item.id as i16, qty: 1 }));
                    cmds.push(("Mua 10", ThaoTacTab::PromptConfirmBuyShop { idx: self.id_select, qty: 10 }));
                    cmds.push(("Mua 30", ThaoTacTab::PromptConfirmBuyShop { idx: self.id_select, qty: 30 }));
                    cmds.push(("Mua nhiều", ThaoTacTab::OpenBuyCustomQty { idx: self.id_select }));
                } else if shop.raw_tab == 100 || !item.dia_hoi_event.is_empty() {
                    let lbl: &'a str = if shop.raw_tab == 100 && !shop.cmd_name.is_empty() {
                        shop.cmd_name.as_str()
                    } else {
                        "Mua"
                    };
                    cmds.push((lbl, ThaoTacTab::BuyShopItem {
                        id_tab: shop.id_tab,
                        item_id: item.id as i16,
                        qty: 1,
                    }));
                } else if shop.kind == LoaiCuaHang::Hair && item.price_item <= 0 {
                    cmds.push(("Sử dụng", ThaoTacTab::PromptConfirmBuyShop { idx: self.id_select, qty: 1 }));
                } else {
                    cmds.push(("Mua", ThaoTacTab::PromptConfirmBuyShop { idx: self.id_select, qty: 1 }));
                }
            }
        }
        self.layout_action_buttons(cmds)
    }

    /// Exact port of `TabShopNew.doMenu(Item)` + `MainTabNew.setPosCmd(vecListCmd)` (`lines 1242-1459, 911-961`).
    fn inven_action_buttons(
        &self,
        item: &VatPham,
        inven: &HanhTrang,
        rebuild: &TrangThaiRen,
    ) -> Vec<(&'static str, ThaoTacTab, i32, i32)> {
        let shop_kind = inven.active_shop.as_ref().map(|s| s.kind).unwrap_or(LoaiCuaHang::Normal);
        let mut cmds: Vec<(&'static str, ThaoTacTab)> = Vec::new();
        if self.is_shop_mode && shop_kind == LoaiCuaHang::OwnStore {
            cmds.push(("Thao tác", ThaoTacTab::OpenItemContextMenu { idx: self.id_select }));
        } else if self.is_rebuild_mode {
            match rebuild.mode {
                CheDoRen::DucLo => {
                    if item.item_category == 7 && item.type_material == 50 {
                        cmds.push(("Bỏ vào", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    } else if item.item_category == 3 {
                        cmds.push(("Đục lỗ", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    }
                }
                CheDoRen::Any => {
                    if rebuild.any_sub == LoaiVatLieuRen::UpgradeMedal && item.item_category == 3 {
                        cmds.push(("Bỏ vào", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    } else if item.item_category == 7 {
                        if rebuild.has_gem(item.id, item.item_category) {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Hợp rác", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    }
                }
                CheDoRen::GhepNgoc => {
                    if item.item_category == 7 && item.type_material == 49 {
                        if rebuild.has_gem(item.id, item.item_category) {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Bỏ vào", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    }
                }
                CheDoRen::KhamNgoc => {
                    if item.item_category == 3 {
                        cmds.push(("Khảm ngọc", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    } else if item.item_category == 7 && item.type_material == 49 {
                        if rebuild.has_gem(item.id, item.item_category) {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Bỏ vào", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    }
                }
                CheDoRen::ReplacePlus => {
                    if item.item_category == 3 {
                        cmds.push(("Chuyển hóa", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    }
                }
                CheDoRen::RebuildWing => {
                    if item.item_category == 3 && item.type_only_item == 7 {
                        cmds.push(("Nâng cấp", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                    }
                }
                CheDoRen::Rebuild => {
                    let is_slotted_re = rebuild
                        .item_re
                        .as_ref()
                        .map(|r| r.id == item.id && r.item_category == item.item_category)
                        .unwrap_or(false);
                    if item.item_category == 3 && !rebuild.is_tab_hop_nl {
                        if is_slotted_re {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Đập đồ", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    } else if item.item_category == 7 && item.type_material == 11 && !rebuild.is_tab_hop_nl {
                        if rebuild.is_lucky {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Đập đồ", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    } else if item.item_category == 7 && rebuild.is_tab_hop_nl {
                        if is_slotted_re {
                            cmds.push(("Lấy ra", ThaoTacTab::TakeRebuildItem { idx: self.id_select }));
                        } else {
                            cmds.push(("Hợp thành", ThaoTacTab::PutRebuildItem { idx: self.id_select }));
                        }
                    }
                }
            }
            cmds.push(("Khác", ThaoTacTab::DoOtherInventoryItem { idx: self.id_select }));
        } else if self.is_shop_mode && shop_kind == LoaiCuaHang::InvenAndChest {
            if item.item_category != 5 {
                cmds.push(("Cất vào", ThaoTacTab::DepositChestItem { idx: self.id_select }));
            }
            cmds.push(("Khác", ThaoTacTab::DoOtherInventoryItem { idx: self.id_select }));
        } else if self.is_shop_mode && shop_kind == LoaiCuaHang::InvenAndPetKeeper {
            if item.item_category == 3 && item.type_only_item == 14 {
                cmds.push(("Ấp trứng", ThaoTacTab::DepositPetItem { idx: self.id_select }));
            }
            cmds.push(("Khác", ThaoTacTab::DoOtherInventoryItem { idx: self.id_select }));
        } else if self.is_shop_mode {
            if item.can_sell != 0 {
                cmds.push(("Bán", ThaoTacTab::PromptSellInventoryItem { idx: self.id_select }));
                if item.item_category == 3 {
                    cmds.push(("Bán nhiều", ThaoTacTab::SellMoreItems { color: item.color_name_item }));
                }
            }
            cmds.push(("Khác", ThaoTacTab::DoOtherInventoryItem { idx: self.id_select }));
        } else {
            cmds.push((item.inventory_use().label(), ThaoTacTab::UseInventoryItem { idx: self.id_select }));
            if item.item_category == 4 && item.type_potion < 2 {
                cmds.push((
                    "Gán phím",
                    ThaoTacTab::OpenItemHotkeyMenu {
                        item_id: item.id as i16,
                        type_potion: item.type_potion,
                    },
                ));
            }
            cmds.push(("Vứt bỏ", ThaoTacTab::PromptDeleteInventoryItem { idx: self.id_select }));
            cmds.push(("Khác", ThaoTacTab::DoOtherInventoryItem { idx: self.id_select }));
        }
        self.layout_action_buttons(cmds)
    }

    fn paint_compact_item_identity(&self, g: &mut DoHoa, fonts: &BoPhongChu, item: &VatPham, colored: bool) {
        let center = self.x_begin + self.w_black / 2;
        let y = self.y_begin - 12;
        if !colored {
            let caption = item.identity_caption();
            let caption = fonts.tahoma_7_white.fit_width(&caption, self.w_black - 4);
            fonts.tahoma_7_white.draw_string(g, &caption, center, y, ALIGN_CENTER, false);
            return;
        }

        let category = format!("Loại {}", item.item_category);
        let shadow = &fonts.tahoma_7_black;
        if item.id_is_slot {
            fonts.tahoma_7_green.draw_string_shadow(g, &category, center, y, ALIGN_CENTER, shadow, false);
        } else {
            let id = format!("ID {}", item.id);
            let separator = " / ";
            let id_width = fonts.tahoma_7_blue.get_width(&id);
            let separator_width = fonts.tahoma_7_white.get_width(separator);
            let total = id_width + separator_width + fonts.tahoma_7_green.get_width(&category);
            let x = center - total / 2;
            fonts.tahoma_7_blue.draw_string_shadow(g, &id, x, y, ALIGN_LEFT, shadow, false);
            fonts.tahoma_7_white.draw_string_shadow(g, separator, x + id_width, y, ALIGN_LEFT, shadow, false);
            fonts.tahoma_7_green.draw_string_shadow(g, &category, x + id_width + separator_width, y, ALIGN_LEFT, shadow, false);
        }
    }

    fn comparison_item<'a>(item: &VatPham, inven: &'a HanhTrang, clazz: i8) -> Option<&'a VatPham> {
        if item.class_char_item != clazz && item.class_char_item != 4 {
            return None;
        }
        let CachDungMon::Equip(slot) = item.inventory_use() else { return None };
        let equipped = if slot == -1 {
            [9, 3].into_iter().filter_map(|slot| inven.equip_player.get(&slot))
                .min_by_key(|item| item.minfo.iter().map(|info| i64::from(info.value)).sum::<i64>())
        } else {
            inven.equip_player.get(&(slot as u8))
        }?;
        (equipped.type_only_item == item.type_only_item
            && !equipped.minfo.iter().any(|info| {
                inven.attr_meta.get(info.id).is_some_and(|meta| meta.is_percent == 4)
            })).then_some(equipped)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_compact_tooltip(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        inven: &mut HanhTrang,
        player: &TrangThaiNhanVat,
        item: &VatPham,
        cell_x: i32,
        cell_y: i32,
        compare: bool,
    ) {
        const LINE_H: i32 = 12;
        const SOCKET_CELL: i32 = 18;
        let sockets = item.gem_sockets(inven);
        let name_font = fonts.by_color_name(i32::from(item.color_name_item));
        let name = item.display_name();
        let clazz = player.main.clazz;
        let equipped = compare.then(|| Self::comparison_item(item, inven, clazz)).flatten();
        let mut rows = item.tooltip_rows(
            inven, "Vàng", "Ngọc", &["Chiến binh", "Sát thủ", "Pháp sư", "Xạ thủ"],
            clazz, "Lv yêu cầu: ", None,
        ).into_iter().map(|(line, color, attr)| {
            let diff = attr.and_then(|id| {
                let reference = equipped?.minfo.iter().find(|info| info.id == id)?;
                let current = item.minfo.iter().find(|info| info.id == id)?;
                let delta = current.value.saturating_sub(reference.value);
                let amount = delta.saturating_abs();
                let value = match inven.attr_meta[id].is_percent {
                    2 => format!("{},{}s", amount / 1000, (amount % 1000) / 100),
                    3 => format!("{amount}$"),
                    6 => format!("{amount} Vàng"),
                    7 => return None,
                    style => VatPham::percent_str(style, amount),
                };
                let sign = if delta >= 0 { '+' } else { '-' };
                Some((format!(" {sign}{value}"), delta >= 0))
            });
            (line, color, diff)
        }).collect::<Vec<_>>();
        if rows.is_empty() {
            rows.push((item.identity_caption(), 0, None));
        }
        let mut max_width = (self.w_screen - 8).max(1);
        if self.cell_tooltips_enabled {
            max_width = max_width.min(180);
        }
        let mut width = name_font.get_width(&name).max(sockets.len() as i32 * SOCKET_CELL);
        for (line, color, diff) in &rows {
            let font = draw_colored_text(fonts, *color);
            let diff_width = diff.as_ref().map_or(0, |(text, up)| {
                let font = if *up { &fonts.tahoma_7_green } else { &fonts.tahoma_7_red };
                font.get_width(text)
            });
            width = width.max(font.get_width(line) + diff_width);
        }
        let width = (width + 12).clamp(64.min(max_width), max_width);
        let title_width = width - 12;
        let title = if self.cell_tooltips_enabled {
            name_font.split_font_array(&name, title_width)
        } else {
            vec![name_font.fit_width(&name, title_width).into_owned()]
        };
        let title_count = title.len().clamp(1, 2) as i32;
        let sockets_per_row = ((width - 12) / SOCKET_CELL).max(1) as usize;
        let sockets_h = sockets.len().div_ceil(sockets_per_row) as i32 * SOCKET_CELL;
        // Chừa hàng đầu của lưới để dễ nhìn và chọn vật phẩm khi đang xem mô tả.
        let top_limit = if self.is_item_grid() { self.y_begin + self.w_one_item } else { 4 };
        let below_y = (cell_y + self.w_one_item + 3).max(top_limit);
        let space_above = (cell_y - top_limit - 3).max(0);
        let space_below = (self.h_screen - below_y - 4).max(0);
        let display_rows = rows.iter().flat_map(|(line, color, diff)| {
            let font = draw_colored_text(fonts, *color);
            let diff_width = diff.as_ref().map_or(0, |(text, up)| {
                let font = if *up { &fonts.tahoma_7_green } else { &fonts.tahoma_7_red };
                font.get_width(text)
            });
            let lines = font.split_font_array(line, (width - 12 - diff_width).max(16));
            let last = lines.len().saturating_sub(1);
            lines.into_iter().enumerate().map(move |(index, line)| {
                (line, *color, if index == last { diff.as_ref() } else { None })
            })
        }).collect::<Vec<_>>();
        let content_h = sockets_h + display_rows.len() as i32 * LINE_H;
        let header_h = title_count * LINE_H + 8;
        let height = header_h + content_h;
        let above = height <= space_above || space_above > space_below && height > space_below;
        let space = if above { space_above } else { space_below };
        let body_h = (space - header_h).max(LINE_H).min(content_h);
        let limit = content_h - body_h;
        let scroll = self.preview_scroll.clamp(0, limit);
        let height = header_h + body_h;
        let x = (cell_x + self.w_one_item / 2 - width / 2).clamp(4, self.w_screen - width - 4);
        let y = if above { cell_y - height - 3 } else { below_y };
        self.preview_bounds = Some((x, y, width, height, limit));
        g.set_color(0x3f3930);
        g.fill_rect(x, y, width, height, false);
        g.with_intersected_clip(x + 1, y + 1, width - 2, height - 2, |g| {
            GiaoDienNen::paint_rect_nice(g, assets, x + 1, y + 1, width - 2, height - 2, 12, false);
        });
        g.set_color(MAIN_TAB_TEXT_COLORS[10]);
        g.draw_rect(x, y, width - 1, height - 1, false);
        for (index, title_line) in title.iter().take(title_count as usize).enumerate() {
            let title_y = y + 4 + index as i32 * LINE_H;
            if index == 1 && title.len() > 2 {
                let end = format!("{title_line}…");
                name_font.draw_string(g, &name_font.fit_width(&end, title_width), x + width / 2, title_y, ALIGN_CENTER, false);
            } else {
                name_font.draw_string(g, title_line, x + width / 2, title_y, ALIGN_CENTER, false);
            }
        }
        let body_y = y + 4 + title_count * LINE_H;
        g.with_intersected_clip(x + 2, body_y, width - 5, body_h, |g| {
            for (index, gem_id) in sockets.into_iter().enumerate() {
                let gx = x + 6 + (index % sockets_per_row) as i32 * SOCKET_CELL;
                let gy = body_y + (index / sockets_per_row) as i32 * SOCKET_CELL - scroll;
                if gy + SOCKET_CELL <= body_y || gy >= body_y + body_h {
                    continue;
                }
                g.set_color(MAIN_TAB_TEXT_COLORS[4]);
                g.draw_rect(gx, gy, SOCKET_CELL - 2, SOCKET_CELL - 2, false);
                if let Some(icon) = gem_id.and_then(|id| inven.socket_icon_id(id))
                    .and_then(|id| inven.get_or_request_icon(7, id))
                {
                    g.draw_image(icon, gx + 8, gy + 8, HCENTER | VCENTER, false);
                }
            }
            let first = ((scroll - sockets_h).max(0) / LINE_H) as usize;
            for (index, (line, color, diff)) in display_rows.iter().enumerate().skip(first) {
                let row_y = body_y + sockets_h + index as i32 * LINE_H - scroll;
                if row_y >= body_y + body_h {
                    break;
                }
                let font = draw_colored_text(fonts, *color);
                font.draw_string(g, line, x + 6, row_y, ALIGN_LEFT, false);
                if let Some((text, up)) = diff {
                    let difference_font = if *up { &fonts.tahoma_7_green } else { &fonts.tahoma_7_red };
                    difference_font.draw_string(g, text, x + 6 + font.get_width(line), row_y, ALIGN_LEFT, false);
                }
            }
        });
        if limit > 0 {
            let thumb = (body_h * body_h / content_h).max(4);
            g.set_color(MAIN_TAB_TEXT_COLORS[10]);
            g.fill_rect(x + width - 3, body_y + (body_h - thumb) * scroll / limit, 1, thumb, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_selected_item_details(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        inven: &mut HanhTrang,
        player: &TrangThaiNhanVat,
        rebuild: &TrangThaiRen,
        item: Option<&VatPham>,
        is_shop: bool,
    ) {
        let Some(item) = item else { return };
        let price_label = inven.active_shop.as_ref().filter(|shop| is_shop
            && !matches!(shop.kind, LoaiCuaHang::InvenAndChest | LoaiCuaHang::InvenAndPetKeeper | LoaiCuaHang::ClanInventory)
        ).map(|shop| if shop.kind == LoaiCuaHang::OwnStore { "Giá bán" } else { "Giá mua" });
        if self.w_long == 0 {
            let colored = self.cell_tooltips_enabled && price_label.is_some();
            self.paint_compact_item_identity(g, fonts, item, colored);
            if self.compact_tip {
                let cols = self.num_w_inven;
                let x = self.x_begin + self.id_select as i32 % cols * self.w_one_item;
                let max_scroll = self.grid_height(self.grid_slots(inven)) - self.h_black;
                let y = self.y_begin + self.id_select as i32 / cols * self.w_one_item
                    - self.scroll_y.clamp(0, max_scroll);
                if y < self.y_begin + self.h_black && y + self.w_one_item > self.y_begin {
                    self.paint_compact_tooltip(
                        g, assets, fonts, inven, player, item, x, y, !is_shop && self.pet_food_picker.is_none(),
                    );
                }
            }
            if let Some(price) = price_label.and_then(|label| item.price_caption(label, "Vàng", "Ngọc")) {
                let (x, y) = (self.x_begin + self.w_black / 2, self.y_begin + self.h_black + 5);
                if colored {
                    fonts.tahoma_7b_orange.draw_string_shadow(g, &price, x, y, ALIGN_CENTER, &fonts.tahoma_7b_black, false);
                } else {
                    GiaoDienNen::font_3d_white(g, fonts, &price, x, y, ALIGN_CENTER);
                }
            }
            return;
        }
        let title = item.display_name();
        let title_font = fonts.by_color_name(item.color_name_item as i32);
        let title = title_font.fit_width(&title, self.w_long - 12);
        title_font.draw_string(
            g,
            &title,
            self.x_long + self.w_long / 2,
            self.y_long + 8,
            ALIGN_CENTER,
            false,
        );
        let mut lines = item.tooltip_lines(
            inven,
            "Vàng",
            "Ngọc",
            &["Chiến binh", "Sát thủ", "Pháp sư", "Xạ thủ"],
            player.main.clazz,
            "Yêu cầu Lv",
            price_label,
        );
        lines.insert(0, (item.identity_caption(), 0));
        let owned_btns: Vec<(String, i32, i32)>;
        if is_shop {
            if let Some(ref shop) = inven.active_shop {
                owned_btns = self
                    .shop_action_buttons(item, shop)
                    .into_iter()
                    .map(|(lbl, _, bx, by)| (lbl.to_string(), bx, by))
                    .collect();
            } else {
                owned_btns = Vec::new();
            }
        } else {
            owned_btns = self
                .inven_action_buttons(item, inven, rebuild)
                .into_iter()
                .map(|(lbl, _, bx, by)| (lbl.to_string(), bx, by))
                .collect();
        }
        let text_bottom = owned_btns.iter().map(|&(_, _, by)| by - 12).min()
            .unwrap_or(self.y_long + self.h_small - 3);
        let mut cy = self.y_long + self.w_one_item + 6;
        'tooltip: for (line, col_id) in lines {
            let font = draw_colored_text(fonts, col_id);
            for wrap in font.split_font_array(&line, self.w_long - 12) {
                if cy + 12 > text_bottom {
                    break 'tooltip;
                }
                font.draw_string(
                    g,
                    &wrap,
                    self.x_long + 6,
                    cy,
                    ALIGN_LEFT,
                    false,
                );
                cy += 13;
            }
        }
        let use_big_btn = is_shop && owned_btns.len() == 1;
        for (lbl, bx, by) in owned_btns {
            if use_big_btn {
                assets.fra_button.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
            } else {
                assets.fra_button2.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
            }
            GiaoDienNen::font_3d_white(g, fonts, &lbl, bx, by - 6, ALIGN_CENTER);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_tab_equip(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        session: Option<&PhienMang>,
        inven: &mut HanhTrang,
        player: &TrangThaiNhanVat,
        tick: u32,
    ) {
        let h12 = (self.h_black / 12).max(12);
        let w5 = self.w_black / 5;

        // Live animated character preview (`TabMySeftNew.java:269`: `player.paintShowPlayer(...)`)
        player.main.paint_show_player(
            g,
            assets,
            parts,
            session,
            self.x_begin + w5,
            self.y_begin + h12 * 5 / 2 + 15,
            0,
            tick as i32,
        );

        // Exact dividers (`TabMySeftNew.java:270-275`)
        g.set_color(MAIN_TAB_TEXT_COLORS[1]);
        g.fill_rect(self.x_begin + w5 / 4, self.y_begin + h12 * 6 - h12 / 2, w5 * 2 - w5 / 2, 1, false);
        g.fill_rect(
            self.x_begin + w5 * 2 + w5 / 4,
            self.y_begin + h12 * 6 - h12 / 2,
            w5 * 2 + w5 / 2,
            1,
            false,
        );
        g.fill_rect(self.x_begin + w5 * 2, self.y_begin + h12 / 4, 1, h12 * 8 - h12 / 2, false);

        // PK + Stamina (`PointSucKhoe`) icons & numbers (`TabMySeftNew.java:276-279`)
        let pk_y = self.y_begin + h12 * 6 - h12 / 2 + 4;
        if let Some(ref pk_icn) = self.img_pk_icn {
            g.draw_image(pk_icn, self.x_begin + 4, pk_y, TOP | LEFT, false);
        }
        fonts.tahoma_7_orange.draw_string(
            g,
            &player.main.point_pk.to_string(),
            self.x_begin + 15,
            pk_y,
            ALIGN_LEFT,
            false,
        );
        if let Some(ref sk_icn) = self.img_sk_icn {
            g.draw_image(sk_icn, self.x_begin + 4, pk_y + 14, TOP | LEFT, false);
        }
        fonts.tahoma_7_orange.draw_string(
            g,
            &player.suc_khoe.to_string(),
            self.x_begin + 15,
            pk_y + 14,
            ALIGN_LEFT,
            false,
        );

        // 5 Elemental Resistance icons (`imgTab[5]`, `TabMySeftNew.java:280-293`)
        let resists_x = self.x_begin + w5 * 2 + 4;
        let resists_y = pk_y - 1;
        if let Some(ref res_icn) = self.img_tab[5] {
            for n in 0..5usize {
                let rx = resists_x + (n as i32 % 3) * w5;
                let ry = resists_y + (n as i32 / 3) * h12;
                g.draw_region(res_icn, 0, (n as i32) * 10, 10, 10, 0, rx, ry + 1, TOP | LEFT, false);
                let val = if inven.eff_skill_resists[n].is_empty() {
                    "0"
                } else {
                    inven.eff_skill_resists[n].as_str()
                };
                fonts.tahoma_7_white.draw_string(g, val, rx + 12, ry, ALIGN_LEFT, false);
            }
        }

        let arena_x = resists_x + 2 * w5;
        let arena_y = resists_y + h12;
        if let Some(icon) = &self.img_arena_icn {
            g.draw_region(icon, 0, 0, 10, 9, TRANS_NONE, arena_x, arena_y + 1, TOP | LEFT, false);
        }
        fonts.tahoma_7_orange.draw_string(
            g, &player.arena_points.to_string(), arena_x + 12, arena_y, ALIGN_LEFT, false,
        );

        // Primary combat stats (`GameScreen.player.mInfoChar`: `id <= 4 || id == 40 || id == 14`, `TabMySeftNew.java:327, 370-406`)
        let mut sy = self.y_begin + 4;
        let info_src = if !inven.player_info_char.is_empty() {
            &inven.player_info_char
        } else {
            &inven.item_more_info
        };
        for info in info_src {
            if (info.id <= 4 || info.id == 14 || info.id == 40) && info.value != 0 {
                if let Some(m) = inven.attr_meta.get(info.id) {
                    let s = format!("{}: {}", m.name, VatPham::percent_str(m.is_percent, info.value));
                    let x = self.x_begin + w5 * 2 + 4;
                    let font = draw_colored_text(fonts, m.color);
                    font.draw_string(g, &s, x, sy, ALIGN_LEFT, false);
                    let bonus = player.main.buffs.iter().flat_map(|buff| &buff.attributes)
                        .filter(|value| value.id == info.id)
                        .fold(0i32, |sum, value| sum.saturating_add(value.value));
                    if bonus != 0 {
                        let amount = VatPham::percent_str(m.is_percent, bonus);
                        let label = if bonus > 0 { format!(" +{amount}") } else { format!(" {amount}") };
                        let color = if bonus > 0 { &fonts.tahoma_7_green } else { &fonts.tahoma_7_red };
                        color.draw_string(g, &label, x + font.get_width(&s), sy, ALIGN_LEFT, false);
                    }
                    sy += 12;
                    if sy > self.y_begin + h12 * 5 {
                        break;
                    }
                }
            }
        }

        // Bottom 12 equip slots (`6x2`, `TabMySeftNew.java:79-81, 296-319`)
        let cols = 6;
        let (x_start, y_start) = self.equipment_grid_origin();
        let page_start = self.equip_page * 12;
        for slot in 0..12u8 {
            let sx = x_start + (slot as i32 % cols) * self.w_one_item;
            let sy_slot = y_start + (slot as i32 / cols) * self.w_one_item;
            let cx = sx + self.w_one_item / 2;
            let cy = sy_slot + self.w_one_item / 2;
            if let Some(item) = inven.equip_player.get(&(page_start + slot)).cloned() {
                inven.paint_item_icon(g, assets, fonts, &item, cx, cy, tick);
            } else if self.equip_page == 0 {
                if let Some(ref empty_icns) = self.img_tab[6] {
                    let ry = ((slot as i32) * 20).min((empty_icns.height - 20).max(0));
                    g.draw_region(empty_icns, 0, ry, 20, 20, 0, cx, cy, HCENTER | VCENTER, false);
                }
            }
            g.set_color(MAIN_TAB_TEXT_COLORS[4]);
            g.draw_rect(sx, sy_slot, self.w_one_item, self.w_one_item, false);
        }
        let sel_slot = self.id_select.min(11) as i32;
        let sel_x = x_start + (sel_slot % cols) * self.w_one_item;
        let sel_y = y_start + (sel_slot / cols) * self.w_one_item;
        g.set_color(MAIN_TAB_TEXT_COLORS[3]);
        g.draw_rect(sel_x, sel_y, self.w_one_item, self.w_one_item, false);
        g.set_color(MAIN_TAB_TEXT_COLORS[2]);
        g.draw_rect(sel_x + 1, sel_y + 1, self.w_one_item - 2, self.w_one_item - 2, false);

        let (page_x, page_y) = self.equipment_page_button();
        let label = if self.equip_page == 0 { "Trang bị 2" } else { "Trang bị 1" };
        assets.fra_button2.draw_frame(0, page_x, page_y, 0, HCENTER | VCENTER, g);
        GiaoDienNen::font_3d_white(g, fonts, label, page_x, page_y - 6, ALIGN_CENTER);
        if let Some((x, y)) = self.equipment_mount_button() {
            assets.fra_button2.draw_frame(0, x, y, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, "Xem", x, y - 6, ALIGN_CENTER);
        }

        let slot_key = self.equipment_key();
        if self.w_long == 0 {
            if let Some(item) = inven.equip_player.get(&slot_key).cloned() {
                self.paint_compact_item_identity(g, fonts, &item, false);
                if self.compact_tip {
                    self.paint_compact_tooltip(g, assets, fonts, inven, player, &item, sel_x, sel_y, false);
                }
            }
        }
        // Right detail pane for the selected equipped slot.
        if self.w_long > 0 {
            if let Some(eq_item) = inven.equip_player.get(&slot_key) {
                fonts
                    .by_color_name(eq_item.color_name_item as i32)
                    .draw_string(
                        g,
                        &eq_item.display_name(),
                        self.x_long + self.w_long / 2,
                        self.y_long + 8,
                        ALIGN_CENTER,
                        false,
                    );
                let mut lines = eq_item.tooltip_lines(
                    inven,
                    "Vàng",
                    "Ngọc",
                    &["Chiến binh", "Sát thủ", "Pháp sư", "Xạ thủ"],
                    player.main.clazz,
                    "Yêu cầu Lv",
                    None,
                );
                lines.insert(0, (eq_item.identity_caption(), 0));
                let mut cy = self.y_long + self.w_one_item + 6;
                for (line, col_id) in lines {
                    for wrap in fonts.tahoma_7_white.split_font_array(&line, self.w_long - 12) {
                        if cy > self.y_long + self.h_small - 14 {
                            break;
                        }
                        draw_colored_text(fonts, col_id).draw_string(
                            g,
                            &wrap,
                            self.x_long + 6,
                            cy,
                            ALIGN_LEFT,
                            false,
                        );
                        cy += 13;
                    }
                }
            } else {
                fonts.tahoma_7b_white.draw_string(
                    g,
                    "Trang bị đang mặc",
                    self.x_long + self.w_long / 2,
                    self.y_long + 8,
                    ALIGN_CENTER,
                    false,
                );
                let mut ry = self.y_long + 32;
                for (_slot, item) in inven.equip_player.iter().take(10) {
                    fonts.by_color_name(item.color_name_item as i32).draw_string(
                        g,
                        &item.display_name(),
                        self.x_long + 6,
                        ry,
                        ALIGN_LEFT,
                        false,
                    );
                    ry += 14;
                }
            }
        }
    }

    /// Exact port of `InterfaceComponents/TabInfoChar.java:171-274`.
    fn paint_tab_info(
        &self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        inven: &HanhTrang,
        player: &TrangThaiNhanVat,
        low_graphic: bool,
    ) {
        let header = format!("Điểm tiềm năng: {}", player.diem_tiem_nang);
        fonts.tahoma_7_white.draw_string(g, &header, self.x_begin + 4, self.y_begin + 4, ALIGN_LEFT, false);

        let hitem = 22;
        let plus_touch = 2;
        let w4 = self.w_black / 4;
        let xplus = 30;
        let n4_base = self.y_begin + 18;
        let names = ["Sức mạnh:", "Khéo léo:", "Thể lực:", "Tinh thần:"];

        for (i, label) in names.iter().enumerate() {
            let n2 = self.x_begin + w4 - w4 / 4 + xplus;
            let n = n4_base + hitem * (i as i32) + plus_touch;
            if !low_graphic {
                if let Some(ref box_bg) = self.img_tab[12] {
                    g.draw_region(
                        box_bg,
                        0,
                        0,
                        24 + plus_touch,
                        13 + plus_touch,
                        0,
                        n2 + 2 - plus_touch / 2,
                        n - 1 - plus_touch / 2,
                        TOP | LEFT,
                        false,
                    );
                }
            } else {
                g.set_color(MAIN_TAB_TEXT_COLORS[4]);
                g.fill_rect(n2 + 2 - plus_touch / 2, n - 1 - plus_touch / 2, 24 + plus_touch, 13 + plus_touch, false);
            }
            fonts.tahoma_7b_white.draw_string(
                g,
                label,
                n2 - plus_touch / 2 - xplus - w4 / 2,
                n,
                ALIGN_LEFT,
                false,
            );
            fonts.tahoma_7b_white.draw_string(
                g,
                &player.tiem_nang[0][i].to_string(),
                n2 + 14,
                n,
                ALIGN_CENTER,
                false,
            );
            let bonus = player.tiem_nang[1][i];
            if bonus > 0 {
                fonts.tahoma_7b_blue.draw_string(
                    g,
                    &format!("+{bonus}"),
                    n2 + 28 + plus_touch,
                    n,
                    ALIGN_LEFT,
                    false,
                );
            }
            if i == self.id_select {
                g.set_color(MAIN_TAB_TEXT_COLORS[3]);
                g.draw_rect(
                    n2 + 2 - plus_touch / 2,
                    n - 1 - plus_touch / 2,
                    24 + plus_touch,
                    13 + plus_touch,
                    false,
                );
            }
        }

        if self.w_long > 0 {
            fonts.tahoma_7b_white.draw_string(
                g,
                "Thông tin",
                self.x_long + self.w_long / 2,
                self.y_long + self.w_one_item / 4,
                ALIGN_CENTER,
                false,
            );
        }
        let info_src = if !inven.player_info_char.is_empty() { &inven.player_info_char } else { &inven.item_more_info };
        let visible_rows: Vec<_> = info_src.iter().filter(|info| !(23..=26).contains(&info.id)).collect();
        let (clip_x, clip_y, clip_w, clip_h) = self.character_info_rect();
        let max_scroll = (visible_rows.len() as i32 * 14 - clip_h + 6).max(0);
        let scroll = self.scroll_y.clamp(0, max_scroll);
        g.with_intersected_clip(clip_x, clip_y, clip_w, clip_h, |g| {
            let mut y = clip_y + if self.w_long > 0 { 2 } else { 5 } - scroll;
            for info in visible_rows {
                let meta = inven.attr_meta.get(info.id);
                let percent = meta.map_or(0, |meta| meta.is_percent);
                let text = meta.map_or_else(|| format!("Chỉ số #{}: {}", info.id, info.value),
                    |meta| format!("{}: {}", meta.name, VatPham::percent_str(percent, info.value)));
                draw_colored_text(fonts, meta.map_or(0, |meta| meta.color))
                    .draw_string(g, &text, clip_x + 4, y, ALIGN_LEFT, false);
                let bonus = player.main.buffs.iter().flat_map(|buff| &buff.attributes)
                    .filter(|attribute| attribute.id == info.id)
                    .fold(0i32, |sum, attribute| sum.saturating_add(attribute.value));
                if bonus != 0 {
                    let addition = format!(" {}{}", if bonus > 0 { "+" } else { "" }, VatPham::percent_str(percent, bonus));
                    let font = if bonus > 0 { &fonts.tahoma_7_green } else { &fonts.tahoma_7_red };
                    font.draw_string(g, &addition, clip_x + 4 + fonts.tahoma_7_white.get_width(&text), y, ALIGN_LEFT, false);
                }
                y += 14;
            }
            if let Some(arrows) = &self.img_tab[7] {
                if scroll > 0 { g.draw_region(arrows, 0, 0, 13, 8, 0, clip_x + clip_w - 16, clip_y, TOP | LEFT, false); }
                if scroll < max_scroll { g.draw_region(arrows, 0, 8, 13, 8, 0, clip_x + clip_w - 16, clip_y + clip_h - 8, TOP | LEFT, false); }
            }
        });
    }

    /// Exact port of `InterfaceComponents/TabSkillsNew.java:272-329` with proper clip + scroll!
    fn paint_tab_skills(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        player: &TrangThaiNhanVat,
        skills: &mut BoKyNang,
        attributes: &[crate::model::item::MauThuocTinh],
        tick: u32,
    ) {
        fonts.tahoma_7_white.draw_string(
            g,
            &format!("Điểm kỹ năng: {}", player.diem_ky_nang),
            self.x_begin + 2,
            self.y_begin + 3,
            ALIGN_LEFT,
            false,
        );
        let size_k = 22;
        let w8 = self.w_black / 8;
        let (coords, max_scroll) = self.skill_tree_positions(skills);
        let cur_scroll = self.scroll_y.clamp(0, max_scroll);
        let sk_snapshot: Vec<_> = skills.skills.iter().map(|s| (s.id, s.icon_id, s.lv_min)).collect();

        // Clip strictly inside the dark skill panel (`TabSkillsNew.java:276`)!
        g.save_canvas();
        g.set_clip(self.x_begin, self.y_begin + 16, self.w_black, self.h_black - 16);
        g.translate(0, -cur_scroll);

        // Tree connecting lines (`TabSkillsNew.paintLine`, lines `314-329`)
        g.set_color(MAIN_TAB_TEXT_COLORS[6]);
        for (n, &(sx, sy)) in coords.iter().enumerate() {
            if n == 0 && coords.len() > 1 {
                g.fill_rect(sx, sy + size_k, 1, size_k / 2, false);
                g.fill_rect(sx - 2 * w8, sy + size_k + size_k / 2, w8 * 4 + 1, 1, false);
                g.fill_rect(sx - 2 * w8, sy + size_k + size_k / 2 + 1, 1, size_k / 2, false);
                g.fill_rect(sx + 2 * w8, sy + size_k + size_k / 2 + 1, 1, size_k / 2, false);
            } else if n > 0 && n + 2 < coords.len() {
                g.fill_rect(sx, sy + size_k, 1, 8 + size_k, false);
            }
        }

        for (i, &(id, icon_id, lv_min)) in sk_snapshot.iter().enumerate() {
            let Some(&(sx, sy)) = coords.get(i) else { continue };
            skills.paint_skill_icon(g, assets, icon_id, sx, sy + size_k / 2, tick);
            if i == self.id_select {
                if let Some(ref sel) = self.img_select_1 {
                    g.draw_image(sel, sx - size_k / 2 - 2, sy - 2, TOP | LEFT, false);
                } else {
                    g.set_color(MAIN_TAB_TEXT_COLORS[2]);
                    g.draw_rect(sx - 12, sy - 1, 24, 24, false);
                }
            }
            if lv_min > player.main.lv {
                if let Some(ref dimg) = assets.img_delay_skill {
                    g.draw_region(dimg, 0, 0, 20, 20, 0, sx, sy + size_k / 2, HCENTER | VCENTER, false);
                } else {
                    g.fill_rect_alpha(sx - 10, sy + 1, 20, 20, 0x8000_0000);
                }
            }
            if i > 0 {
                let cur_lv = skills.cur_lv_skill.get(id as usize).copied().unwrap_or(0);
                let plus_lv = skills.plus_lv_skill.get(id as usize).copied().unwrap_or(0);
                GiaoDienNen::font_3d_white(g, fonts, &cur_lv.to_string(), sx + size_k / 2 + 4, sy + size_k / 2 - 10, ALIGN_LEFT);
                if plus_lv > 0 {
                    fonts.tahoma_7b_blue.draw_string_shadow(
                        g,
                        &format!("+{plus_lv}"),
                        sx + size_k / 2 + 4,
                        sy + size_k - 10,
                        ALIGN_LEFT,
                        &fonts.tahoma_7b_black,
                        false,
                    );
                }
            }
        }

        g.reset_trans();
        g.restore_canvas();

        if self.w_long == 0 && self.compact_tip {
            if let (Some(skill), Some(&(x, y))) = (skills.skills.get(self.id_select), coords.get(self.id_select)) {
                let top = y - cur_scroll;
                if (self.y_begin + 16..self.y_begin + self.h_black).contains(&(top + size_k / 2)) {
                    let level = skills.learned_level(skill.id);
                    let bonus = skills.plus_lv_skill.get(skill.id as usize).copied().unwrap_or(0);
                    let lines = skill.tooltip_lines(player.main.lv.into(), level, bonus, attributes);
                    self.paint_skill_preview(g, assets, fonts, &skill.name, &lines, (x, top, size_k));
                }
            }
        } else if self.w_long > 0 {
            if let Some(sk) = skills.skills.get(self.id_select) {
                fonts.tahoma_7b_white.draw_string(
                    g,
                    &sk.name,
                    self.x_long + self.w_long / 2,
                    self.y_long + 8,
                    ALIGN_CENTER,
                    false,
                );
                let cur = skills.cur_lv_skill.get(sk.id as usize).copied().unwrap_or(0);
                let plus = skills.plus_lv_skill.get(sk.id as usize).copied().unwrap_or(0);
                let mut cy = self.y_long + self.w_one_item + 6;
                for line in sk.tooltip_lines(player.main.lv.into(), cur, plus, attributes) {
                    for wline in fonts.tahoma_7_white.split_font_array(&line, self.w_long - 12) {
                        if cy > self.y_long + self.h_small - 34 {
                            break;
                        }
                        fonts.tahoma_7_white.draw_string(g, &wline, self.x_long + 6, cy, ALIGN_LEFT, false);
                        cy += 13;
                    }
                }
                let btn_y = self.y_long + self.h_small - 16;
                let half_cx1 = self.x_long + self.w_long / 4 + 2;
                let half_cx2 = self.x_long + self.w_long * 3 / 4 - 2;
                if sk.id != 0 && cur < 10 && player.diem_ky_nang > 0 && player.main.lv >= sk.lv_min {
                    assets.fra_button2.draw_frame(0, half_cx1, btn_y, 0, HCENTER | VCENTER, g);
                    GiaoDienNen::font_3d_white(g, fonts, "Cộng", half_cx1, btn_y - 6, ALIGN_CENTER);
                }
                if skills.can_assign_skill(sk.id) {
                    assets.fra_button2.draw_frame(0, half_cx2, btn_y, 0, HCENTER | VCENTER, g);
                    GiaoDienNen::font_3d_white(g, fonts, "Gán phím", half_cx2, btn_y - 6, ALIGN_CENTER);
                }
            }
        }
    }

    fn paint_skill_preview(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        title: &str,
        lines: &[String],
        (skill_x, skill_y, skill_h): (i32, i32, i32),
    ) {
        const WIDTH: i32 = 130;
        const LINE_H: i32 = 12;
        let font = &fonts.tahoma_7_white;
        let rows: Vec<_> = lines.iter().flat_map(|line| font.split_font_array(line, WIDTH - 12)).collect();
        let above = skill_y - 3;
        let below = skill_y + skill_h + 3;
        let space_above = above - 4;
        let space_below = self.h_screen - below - 4;
        let desired_height = 8 + (rows.len() as i32 + 1) * LINE_H;
        let place_above = desired_height > space_below && space_above > space_below;
        let space = if place_above { space_above } else { space_below };
        let visible = rows.len().min(((space - 8) / LINE_H - 1).max(0) as usize);
        let height = 8 + (visible as i32 + 1) * LINE_H;
        let x = (skill_x - WIDTH / 2).clamp(4, self.w_screen - WIDTH - 4);
        let y = if place_above { above - height } else { below };
        let limit = rows.len().saturating_sub(visible) as i32 * LINE_H;
        let scroll = self.preview_scroll.clamp(0, limit);
        self.preview_bounds = Some((x, y, WIDTH, height, limit));
        g.set_color(0x3f3930);
        g.fill_rect(x, y, WIDTH, height, false);
        g.with_intersected_clip(x + 1, y + 1, WIDTH - 2, height - 2, |g| {
            GiaoDienNen::paint_rect_nice(g, assets, x + 1, y + 1, WIDTH - 2, height - 2, 12, false);
        });
        g.set_color(MAIN_TAB_TEXT_COLORS[10]);
        g.draw_rect(x, y, WIDTH - 1, height - 1, false);
        let title_font = &fonts.tahoma_7b_white;
        title_font.draw_string(g, &title_font.fit_width(title, WIDTH - 12), x + WIDTH / 2, y + 4, ALIGN_CENTER, false);
        let text_y = y + 4 + LINE_H;
        let text_h = visible as i32 * LINE_H;
        if text_h > 0 {
            g.with_intersected_clip(x + 3, text_y, WIDTH - 7, text_h, |g| {
                let first = (scroll / LINE_H) as usize;
                for (i, row) in rows.iter().enumerate().skip(first).take(visible + 1) {
                    font.draw_string(g, row, x + 6, text_y + i as i32 * LINE_H - scroll, ALIGN_LEFT, false);
                }
            });
            if limit > 0 {
                let thumb = (text_h * text_h / (text_h + limit)).max(4);
                g.set_color(MAIN_TAB_TEXT_COLORS[10]);
                g.fill_rect(x + WIDTH - 3, text_y + (text_h - thumb) * scroll / limit, 1, thumb, false);
            }
        }
    }

    fn paint_tab_quest(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, inven: &HanhTrang) {
        let half = self.w_black / 2 - 4;
        for (idx, title) in ["Đang làm", "Hoàn thành"].iter().enumerate() {
            let bx = self.x_begin + 4 + (idx as i32) * half;
            let by = self.y_begin + 2;
            g.set_color(if idx == self.quest_sub_tab { -11777749 } else { MAIN_TAB_TEXT_COLORS[0] });
            g.fill_rect(bx, by, half - 2, 18, false);
            fonts.tahoma_7b_white.draw_string(g, title, bx + half / 2, by + 3, ALIGN_CENTER, false);
        }
        let top = self.y_begin + QUEST_LIST_TOP;
        let bottom = self.y_begin + self.h_black;
        let mut quests = inven.journal_quests(self.quest_sub_tab == 1).peekable();
        let count = inven.journal_quests(self.quest_sub_tab == 1).count();
        if quests.peek().is_none() {
            fonts.tahoma_7_white.draw_string(
                g,
                "Không có nhiệm vụ",
                self.x_begin + self.w_black / 2,
                top + 14,
                ALIGN_CENTER,
                false,
            );
        } else {
            let scroll = self.scroll_y.clamp(0, self.quest_list_scroll_limit(inven));
            g.with_intersected_clip(self.x_begin, top, self.w_black, bottom - top, |g| {
                for (i, quest) in quests.enumerate().skip((scroll / QUEST_ROW_H) as usize) {
                    let y = top + i as i32 * QUEST_ROW_H - scroll;
                    if y >= bottom {
                        break;
                    }
                    if i == self.id_select {
                        g.set_color(-3689060);
                        g.fill_rect(self.x_begin + 4, y, self.w_black - 8, 18, false);
                    }
                    let font = &fonts.tahoma_7b_white;
                    let name = font.fit_width(&quest.name, self.w_black - 15);
                    font.draw_string(g, &name, self.x_begin + 10, y + 2, ALIGN_LEFT, false);
                }
            });
        }
        let (map_x, map_y, map_w, map_h) = self.quest_map_button_rect(inven);
        g.with_intersected_clip(self.x_begin, top, self.w_black, bottom - top, |g| {
            if self.id_select == count {
                g.set_color(MAIN_TAB_TEXT_COLORS[3]);
                g.fill_rect(map_x - 1, map_y - 1, map_w + 2, map_h + 2, false);
            }
            if let Some(background) = &self.img_tab[8] {
                for offset in (0..map_w).step_by(24) {
                    g.draw_region(background, 0, 0, 24, map_h, 0, map_x + offset, map_y, TOP | LEFT, false);
                }
            } else {
                g.set_color(MAIN_TAB_TEXT_COLORS[4]); g.fill_rect(map_x, map_y, map_w, map_h, false);
            }
            fonts.tahoma_7_white.draw_string(g, "Bản đồ", map_x + map_w / 2, map_y + 2, ALIGN_CENTER, false);
        });
        if self.w_long > 0 {
            if let Some(quest) = inven.journal_quests(self.quest_sub_tab == 1).nth(self.id_select) {
                fonts.tahoma_7b_white.draw_string(
                    g,
                    &fonts.tahoma_7b_white.fit_width(&quest.name, self.w_long - 12),
                    self.x_long + self.w_long / 2,
                    self.y_long + 8,
                    ALIGN_CENTER,
                    false,
                );
                let (x, y, w, h) = self.quest_detail_rect();
                g.with_intersected_clip(x, y, w, h, |g| {
                    for (i, wline) in self.quest_detail_lines.iter().enumerate() {
                        let dy = y + i as i32 * 14 - self.quest_detail_scroll;
                        if dy + 14 >= y && dy < y + h {
                            fonts.tahoma_7_white.draw_string(g, wline, x + 6, dy, ALIGN_LEFT, false);
                        }
                    }
                    let limit = self.quest_detail_limit();
                    if limit > 0 {
                        let thumb = (h * h / (h + limit)).max(4);
                        g.set_color(MAIN_TAB_TEXT_COLORS[10]);
                        g.fill_rect(x + w - 3, y + (h - thumb) * self.quest_detail_scroll / limit, 1, thumb, false);
                    }
                });
                if self.quest_sub_tab == 0 {
                    let (cx, cy) = (self.x_long + self.w_long / 2, self.y_long + self.h_small - 15);
                    assets.fra_button.draw_frame(0, cx, cy, 0, HCENTER | VCENTER, g);
                    GiaoDienNen::font_3d_white(g, fonts, "Hủy nhiệm vụ", cx, cy - 6, ALIGN_CENTER);
                }
            }
        }
    }

    /// Exact port of `InterfaceComponents/TabConfig.java:470-504` (`hItem = 28`, `imgTab[8]` focus bar, authentic rows!).
    #[allow(clippy::too_many_arguments)]
    fn paint_tab_config(
        &self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        player: &TrangThaiNhanVat,
        has_party: bool,
        low_graphic: bool,
    ) {
        let entries = self.config_entries(player, has_party);
        let h_item = 28;
        let w2 = self.w_black / 2;
        let w_focus = (self.w_black - self.w_one_5 * 2).min(130);
        let max_scroll = ((entries.len() as i32) * h_item - self.h_black).max(0);
        let cur_scroll = self.scroll_y.clamp(0, max_scroll);

        g.save_canvas();
        g.set_clip(self.x_begin, self.y_begin, self.w_black, self.h_black);
        g.translate(0, -cur_scroll);

        if self.id_select < entries.len() {
            let fy = self.y_begin + (self.id_select as i32) * h_item + h_item / 2 - 10;
            g.set_color(MAIN_TAB_TEXT_COLORS[5]);
            g.fill_rect(self.x_begin + w2 - w_focus / 2 - 1, fy - 1, w_focus + 2, 22, false);
            if !low_graphic {
                if let Some(ref f_tile) = self.img_tab[8] {
                    let steps = w_focus / 24;
                    for k in 0..=steps {
                        let fx = if k == steps {
                            self.x_begin + w2 + w_focus / 2 - 24
                        } else {
                            self.x_begin + w2 - w_focus / 2 + 24 * k
                        };
                        g.draw_region(f_tile, 0, 0, 24, 20, 0, fx, fy, TOP | LEFT, false);
                    }
                }
            }
        }

        for (i, (_, caption)) in entries.iter().enumerate() {
            let ry = self.y_begin + (i as i32) * h_item;
            fonts.tahoma_7b_white.draw_string(
                g,
                caption,
                self.x_begin + w2,
                ry + h_item / 2 - 6,
                ALIGN_CENTER,
                true,
            );
            if i + 1 < entries.len() {
                g.set_color(MAIN_TAB_TEXT_COLORS[4]);
                g.fill_rect(self.x_begin + 8, ry + h_item - 1, self.w_black - 16, 1, true);
            }
        }

        g.reset_trans();
        g.restore_canvas();
    }
}

#[cfg(test)]
mod inventory_grid_tests {
    use super::*;

    #[test]
    fn inventory_preview_leaves_top_row_visible_and_passes_clicks_to_the_grid() {
        let canvas = crate::game_canvas::KhungGame::new(300, 300);
        let mut tab = BangTabGame::new(300, 300, true);
        let player = TrangThaiNhanVat::new();
        let skills = BoKyNang::default();
        let rebuild = TrangThaiRen::default();
        let item = VatPham {
            id: 95,
            item_category: 7,
            item_name: "Kí tự A".into(),
            content: "Dùng để ghép chữ.".into(),
            ..Default::default()
        };
        let mut inven = HanhTrang::default();
        inven.inventory = vec![item.clone(); tab.num_w_inven as usize * 3];
        tab.open_hero_tabs(TAB_INVEN);
        let cell = tab.w_one_item;
        let x = tab.x_begin + cell;
        let y = tab.y_begin + cell;
        assert_eq!(tab.handle_click(x + 5, y + 5, &player, &inven, &skills, &rebuild, false), ThaoTacTab::None);

        let mut frame = DoHoa::new(300, 300);
        tab.paint_compact_tooltip(&mut frame, &canvas.assets, &canvas.fonts, &mut inven, &player, &item, x, y, false);
        let (_, top, _, _, _) = tab.preview_bounds.unwrap();
        assert!(top >= tab.y_begin + cell);

        let (hit_x, hit_y) = (x + 5, top + 1);
        assert!(tab.preview_at(hit_x, hit_y).is_some());
        assert_eq!(tab.handle_click(hit_x, hit_y, &player, &inven, &skills, &rebuild, false), ThaoTacTab::None);
        let third_row_slot = 2 * tab.num_w_inven as usize + 1;
        assert_eq!(tab.id_select, third_row_slot);
        assert_eq!(tab.handle_click(hit_x, hit_y, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::OpenItemContextMenu { idx: third_row_slot });
    }

    #[test]
    fn compact_inventory_and_equipment_pages_have_clickable_details() {
        let mut tab = BangTabGame::new(300, 300, true);
        let player = TrangThaiNhanVat::new();
        let skills = BoKyNang::default();
        let rebuild = TrangThaiRen::default();
        let mut inven = HanhTrang::default();
        inven.inventory = vec![VatPham::default(), VatPham::default()];
        inven.equip_player.insert(12, VatPham::default());

        tab.open_hero_tabs(TAB_INVEN);
        let inv_x = tab.x_begin + tab.w_one_item + 5;
        let inv_y = tab.y_begin + 5;
        assert_eq!(tab.handle_click(inv_x, inv_y, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::None);
        assert!(tab.compact_tip);
        assert_eq!(tab.handle_click(inv_x, inv_y, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::OpenItemContextMenu { idx: 1 });

        tab.open_hero_tabs(TAB_EQUIP);
        let (page_x, page_y) = tab.equipment_page_button();
        assert!((0..300).contains(&page_y));
        tab.handle_click(page_x, page_y, &player, &inven, &skills, &rebuild, false);
        assert_eq!(tab.equip_page, 1);
        assert!(tab.equipment_mount_button().is_none());
        let (x, y) = tab.equipment_grid_origin();
        assert_eq!(tab.handle_click(x + 5, y + 5, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::None);
        assert!(tab.compact_tip);
        assert_eq!(tab.handle_click(x + 5, y + 5, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::InspectEquipment { slot: 12 });
        let (slot_x, slot_y) = (x + tab.w_one_item * 3 + 5, y + tab.w_one_item + 5);
        assert_eq!(tab.handle_click(slot_x, slot_y, &player, &inven, &skills, &rebuild, false), ThaoTacTab::None);
        assert_eq!(tab.equipment_key(), 21);
        let (mount_x, mount_y) = tab.equipment_mount_button().unwrap();
        assert_eq!(tab.handle_click(mount_x, mount_y, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::RequestMountInfo);
        tab.handle_click(page_x, page_y, &player, &inven, &skills, &rebuild, false);
        assert_eq!(tab.equip_page, 0);
        assert!(tab.equipment_mount_button().is_none());

        tab.set_item_view_size(301, 300);
        tab.open_hero_tabs(TAB_INVEN);
        assert_eq!(tab.handle_click(inv_x, inv_y, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::OpenItemContextMenu { idx: 1 });
        assert!(!tab.compact_tip);
        tab.open_hero_tabs(TAB_EQUIP);
        tab.handle_click(page_x, page_y, &player, &inven, &skills, &rebuild, false);
        assert_eq!(tab.handle_click(x + 5, y + 5, &player, &inven, &skills, &rebuild, false),
            ThaoTacTab::InspectEquipment { slot: 12 });
    }

    #[test]
    fn inventory_stat_comparison_uses_the_weaker_compatible_ring() {
        use crate::model::item::{MauThuocTinh, ChiTietThuocTinh};
        let mut inven = HanhTrang::default();
        let ring = VatPham {
            item_category: 3, type_only_item: 4, class_char_item: 4,
            minfo: vec![ChiTietThuocTinh::new(0, 116)], ..Default::default()
        };
        inven.equip_player.insert(3, VatPham {
            minfo: vec![ChiTietThuocTinh::new(0, 179)], ..ring.clone()
        });
        inven.equip_player.insert(9, VatPham {
            minfo: vec![ChiTietThuocTinh::new(0, 210)], ..ring.clone()
        });
        let comparison = BangTabGame::comparison_item(&ring, &inven, 2).unwrap();
        assert_eq!(ring.minfo[0].value - comparison.minfo[0].value, -63);
        inven.attr_meta = vec![MauThuocTinh::default(), MauThuocTinh { is_percent: 4, ..Default::default() }];
        inven.equip_player.get_mut(&3).unwrap().minfo.push(ChiTietThuocTinh::new(1, 23));
        assert!(BangTabGame::comparison_item(&ring, &inven, 2).is_none());
    }

    #[test]
    fn keyboard_selection_scrolls_to_the_last_available_slot() {
        let mut tab = BangTabGame::default();
        let inven = HanhTrang { max_inven: 84, ..Default::default() };
        tab.open_hero_tabs(TAB_INVEN);
        for _ in 0..100 {
            tab.handle_key(6, &inven);
        }
        assert_eq!(tab.id_select, 83);
        assert_eq!(tab.scroll_y, tab.grid_height(84) - tab.h_black);
        for _ in 0..100 {
            tab.handle_key(4, &inven);
        }
        assert_eq!(tab.id_select, 0);
        assert_eq!(tab.scroll_y, 0);
    }
}
