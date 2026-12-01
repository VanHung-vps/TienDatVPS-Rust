use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::effect::BongChat;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::item::{HanhTrang, VatPham};
use crate::model::social::{CongDong, GiaoDich};

fn rank_caption(rank: i32) -> String {
    let caption = ["Nhất", "Nhì", "Ba", "Tư"].get(rank as usize).map_or_else(|| (rank + 1).to_string(), |s| s.to_string());
    format!("Hạng {caption}")
}

fn list_scroll_limit(len: usize, row_h: i32, body_h: i32) -> i32 {
    (i32::try_from(len).unwrap_or(i32::MAX).saturating_mul(row_h) - body_h).max(0)
}

fn reveal_list_row(scroll: &mut i32, selected: usize, len: usize, row_h: i32, body_h: i32) {
    let top = (selected.min(len.saturating_sub(1)) as i32).saturating_mul(row_h);
    *scroll = (*scroll).min(top).max(top + row_h - body_h).clamp(0, list_scroll_limit(len, row_h, body_h));
}

#[allow(clippy::too_many_arguments)]
fn paint_form_panel(
    g: &mut DoHoa,
    assets: &TaiNguyenGiaoDien,
    fonts: &BoPhongChu,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    low_graphic: bool,
) {
    GiaoDienNen::paint_form_list(g, assets, fonts, x, y, w, h, title, 22, low_graphic);
}

/// Actions returned by `ClanScreen` (`GameScreen/Clan_Screen.java`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThaoTacBang {
    None,
    Close,
    OpenMenu,
    OpenFunctions,
    RequestMemberList,
    ShowMyInfo,
    RequestClanInventory,
    OpenChatBang,
    OpenGopXu,
    OpenGopGem,
    OpenChangeSlogan,
    OpenChangeNoiQuy,
    OpenChangeNotice,
    LeaveClan,
}

impl ThaoTacBang {
    pub fn menu_entries(role: i8, functions: bool) -> Vec<(&'static str, i32)> {
        if functions {
            return if role == 127 { vec![
                ("Phong/Hạ cấp", 0), ("Thay đổi khẩu hiệu", 8),
                ("Thay đổi nội quy", 9), ("Thay đổi thông báo", 10),
            ] } else { Vec::new() };
        }
        let mut entries = vec![("Danh sách thành viên", 0), ("Thông tin bản thân", 1), ("Chat Bang", 2)];
        if (125..=127).contains(&role) {
            entries.extend([("Chức năng", 3), ("Hành Trang Bang hội", 4)]);
        }
        entries.extend([("Góp vàng", 5), ("Góp ngọc", 6)]);
        if role != 127 { entries.push(("Rời Bang", 7)); }
        entries
    }

    pub fn from_menu_index(index: i32) -> Option<Self> {
        Some(match index {
            0 => Self::RequestMemberList, 1 => Self::ShowMyInfo, 2 => Self::OpenChatBang,
            3 => Self::OpenFunctions, 4 => Self::RequestClanInventory,
            5 => Self::OpenGopXu, 6 => Self::OpenGopGem, 7 => Self::LeaveClan,
            8 => Self::OpenChangeSlogan, 9 => Self::OpenChangeNoiQuy, 10 => Self::OpenChangeNotice,
            _ => return None,
        })
    }

    pub fn allowed_for_role(self, role: i8) -> bool {
        match self {
            Self::OpenFunctions | Self::RequestClanInventory => (125..=127).contains(&role),
            Self::OpenChangeSlogan | Self::OpenChangeNoiQuy | Self::OpenChangeNotice => role == 127,
            Self::LeaveClan => role != 127,
            _ => true,
        }
    }
}

/// Guild overview & management modal matching `GameScreen/Clan_Screen.java`.
pub struct ManBangHoi {
    pub is_show: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scroll_y: i32,
    pub max_scroll: i32,
}

impl ManBangHoi {
    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            is_show: false,
            x: 0,
            y: 0,
            w: 190,
            h: 210,
            scroll_y: 0,
            max_scroll: 0,
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        self.w = (w_screen - 20).min(220).max(165);
        self.h = (h_screen - 22).min(235).max(175);
        self.x = w_screen / 2 - self.w / 2;
        self.y = h_screen / 2 - self.h / 2;
        self.scroll_y = self.scroll_y.min(self.max_scroll);
    }

    pub fn open(&mut self) {
        self.scroll_y = 0;
        self.is_show = true;
    }

    pub fn update_content(&mut self, social: &CongDong, fonts: &BoPhongChu) {
        let height = social.viewed_clan.as_ref().or(social.my_clan.as_ref()).map_or(0, |clan| {
            4 + 16 + 14 * 3 + 15 + fonts.tahoma_7_white.split_font_array(&clan.slogan, self.w - 16).len() as i32 * 12
                + 3 + 13 + 15 + clan.thanh_tich.len() as i32 * 16 + 4
                + fonts.tahoma_7_white.split_font_array(&clan.noi_quy, self.w - 16).len() as i32 * 12
        });
        self.max_scroll = (height - (self.h - 56)).max(0);
        self.scroll_y = self.scroll_y.clamp(0, self.max_scroll);
    }

    pub fn handle_key(&mut self, code: u32) -> ThaoTacBang {
        if !self.is_show {
            return ThaoTacBang::None;
        }
        match code {
            13 => {
                self.is_show = false;
                ThaoTacBang::Close
            }
            2 => {
                self.scroll_y = (self.scroll_y - 14).max(0);
                ThaoTacBang::None
            }
            8 => {
                self.scroll_y = (self.scroll_y + 14).min(self.max_scroll);
                ThaoTacBang::None
            }
            5 => ThaoTacBang::OpenMenu,
            _ => ThaoTacBang::None,
        }
    }

    pub fn handle_click(&mut self, px: i32, py: i32, mode: i8) -> ThaoTacBang {
        if !self.is_show {
            return ThaoTacBang::None;
        }
        if (px - (self.x + self.w - 12)).abs() <= 14 && (py - (self.y + 10)).abs() <= 14 {
            self.is_show = false;
            return ThaoTacBang::Close;
        }
        let bx = self.x + self.w / 2;
        let by = self.y + self.h - 17;
        if (px - bx).abs() <= 45 && (py - by).abs() <= 14 {
            return if mode == 1 { ThaoTacBang::RequestMemberList } else { ThaoTacBang::OpenMenu };
        }
        ThaoTacBang::None
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, social: &CongDong, low_graphic: bool,
        images: &mut crate::game_objects::main_object::KhoAnhGame, session: Option<&crate::clib::session_me::PhienMang>, tick: i32) {
        if !self.is_show {
            return;
        }
        let Some(clan) = social.viewed_clan.as_ref().or(social.my_clan.as_ref()) else {
            return;
        };
        g.reset_trans();
        paint_form_panel(g, assets, fonts, self.x, self.y, self.w, self.h, "Bang hội", low_graphic);

        let body_y = self.y + 24;
        let body_h = self.h - 56;
        g.set_clip(self.x + 4, body_y, self.w - 8, body_h);
        g.translate(0, -self.scroll_y);

        let mut cy = body_y + 4;
        GiaoDienNen::font_3d_white(g, fonts, &clan.name, self.x + self.w / 2, cy, ALIGN_CENTER);
        cy += 16;

        let nx = self.x + 8;
        fonts.tahoma_7b_white.draw_string(g, "Biểu tượng:", nx, cy, ALIGN_LEFT, false);
        paint_clan_icon(g, images, session, clan.id_icon, nx + 70, cy + 6, tick);
        fonts.tahoma_7b_white.draw_string(g, &clan.short_name, nx + 80, cy, ALIGN_LEFT, false);
        cy += 14;
        fonts.tahoma_7b_white.draw_string(
            g,
            &format!("Lv.{} +{},{}%   Hạng: {}", clan.lv, clan.pt_lv / 10, clan.pt_lv % 10, clan.hang),
            nx,
            cy,
            ALIGN_LEFT,
            false,
        );
        cy += 14;
        fonts.tahoma_7b_white.draw_string(g, &format!("Thành viên: {}/{}", clan.num_mem, clan.max_mem), nx, cy, ALIGN_LEFT, false);
        cy += 14;
        fonts.tahoma_7b_white.draw_string(g, &format!("Thủ lĩnh: {}", clan.name_thu_linh), nx, cy, ALIGN_LEFT, false);
        cy += 15;

        for line in fonts.tahoma_7_white.split_font_array(&clan.slogan, self.w - 16) {
            fonts.tahoma_7_yellow.draw_string(g, &line, nx, cy, ALIGN_LEFT, false);
            cy += 12;
        }
        cy += 3;
        fonts.tahoma_7b_white.draw_string(g, &format!("Quỹ Xu: {}", VatPham::dot_number(clan.coin)), nx, cy, ALIGN_LEFT, false);
        cy += 13;
        fonts.tahoma_7b_white.draw_string(g, &format!("Quỹ Ngọc: {}", VatPham::dot_number(clan.gold as i64)), nx, cy, ALIGN_LEFT, false);
        cy += 15;

        for tt in &clan.thanh_tich {
            if let Some(icon) = images.get_clan_achievement(i16::from(tt.id), session) { g.draw_image(icon, nx + 9, cy + 6, HCENTER | VCENTER, false); }
            fonts.tahoma_7b_yellow.draw_string(g, &format!("{}", tt.num), nx + 16, cy + 1, ALIGN_LEFT, false);
            fonts.tahoma_7b_white.draw_string(g, &format!(": {}", tt.name_thanh_tich), nx + 30, cy + 1, ALIGN_LEFT, false);
            cy += 16;
        }
        cy += 4;
        for line in fonts.tahoma_7_white.split_font_array(&clan.noi_quy, self.w - 16) {
            fonts.tahoma_7_white.draw_string(g, &line, nx, cy, ALIGN_LEFT, false);
            cy += 12;
        }
        g.end_clip();
        g.reset_trans();

        // Action button
        let bx = self.x + self.w / 2;
        let by = self.y + self.h - 17;
        if assets.fra_button.img_frame.is_some() {
            assets.fra_button.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
        } else {
            g.set_color(-11777749);
            g.fill_round_rect(bx - 36, by - 10, 72, 20, 4, 4, false);
        }
        let lbl = if social.viewed_clan_mode == 1 { "Thành viên" } else { "Menu" };
        fonts.tahoma_7b_white.draw_string(g, lbl, bx, by - 5, ALIGN_CENTER, false);

        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 12, self.y + 10, 0, HCENTER | VCENTER, g);
        }


    }
}

/// Actions returned by `BuySellScreen` (`GameScreen/Buy_Sell_Screen.java`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacMuaBan {
    OpenMenu,
    CompleteTrade,
    None,
    CloseCancel,
    ToggleOfferInventoryIdx(usize),
    LockTrade,
    ConfirmTrade,
    OpenSetGold,
    OpenChatInput,
}

/// Player-to-player trade dialog matching `GameScreen/Buy_Sell_Screen.java`.
pub struct ManMuaBan {
    pub(crate) revision: u64,
    keyboard_button: Option<usize>,
    pub is_show: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub w_slot: i32,
    pub id_select: usize,
    pub scroll_y: i32,
    chat: [Option<BongChat>; 2],
    pub details: Option<crate::ui::item_details::ChiTietMon>,
    inventory_selected: bool,
    details_partner: bool,
    screen_size: (i32, i32),
}

impl ManMuaBan {
    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            revision: 0,
            keyboard_button: None,
            is_show: false,
            x: 0,
            y: 0,
            w: 224,
            h: 224,
            w_slot: 24,
            id_select: 0,
            scroll_y: 0,
            chat: [None, None], details: None, inventory_selected: false, details_partner: false, screen_size: (w_screen, h_screen),
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        self.screen_size = (w_screen, h_screen); self.details = None;
        self.w_slot = ((h_screen - 90) / 7).min((w_screen - 44) / 6).clamp(12, 24);
        self.w = (9 * self.w_slot + 16).min(w_screen - 16);
        self.h = 7 * self.w_slot + 65;
        self.x = w_screen / 2 - self.w / 2;
        self.y = h_screen / 2 - self.h / 2;
    }

    pub fn open(&mut self) {
        self.invalidate_confirmation();
        self.keyboard_button = None;
        self.is_show = true;
        self.id_select = 0;
        self.scroll_y = 0;
        self.chat = [None, None]; self.details = None; self.inventory_selected = false;
    }

    pub(crate) fn invalidate_confirmation(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn focus_buttons(&mut self, trade: &GiaoDich) {
        let buttons = Self::buttons(trade);
        self.keyboard_button = match self.keyboard_button {
            Some(_) if trade.type_lock < 1 => None,
            _ => buttons.iter().position(Option::is_some),
        };
    }

    fn inventory_origin(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + 17 + self.w_slot)
    }

    pub fn contains_inventory(&self, x: i32, y: i32) -> bool {
        let (left, top) = self.inventory_origin();
        (left..left + 3 * self.w_slot).contains(&x) && (top..top + 6 * self.w_slot).contains(&y)
    }

    fn max_scroll(&self, item_count: usize) -> i32 {
        item_count.div_ceil(3).saturating_sub(6) as i32 * self.w_slot
    }

    pub fn scroll_inventory(&mut self, delta: i32, item_count: usize) {
        self.scroll_y = self.scroll_y.saturating_add(delta).clamp(0, self.max_scroll(item_count));
    }

    fn chat_position(&self, side: usize) -> (i32, i32) {
        if side == 0 {
            (self.x + self.w / 4, self.y + self.h / 3)
        } else {
            (self.x + self.w * 3 / 4, self.y + self.h * 2 / 3)
        }
    }

    pub fn show_chat(&mut self, from_partner: bool, text: &str, fonts: &BoPhongChu) {
        if text.trim().is_empty() {
            return;
        }
        let side = usize::from(from_partner);
        let (x, y) = self.chat_position(side);
        let message = fonts.tahoma_7_black.fit_width(text, 282);
        self.chat[side] = Some(BongChat::new(&message, x, y, true, fonts, 14));
    }

    pub fn update(&mut self, trade: &GiaoDich, inven: &HanhTrang) {
        if let Some(details) = &self.details {
            let live = if self.details_partner {
                trade.partner_items.iter().flatten().find(|it| (it.id,it.item_category)==(details.item.id,details.item.item_category))
            } else { inven.inventory.iter().find(|it| (it.id,it.item_category)==(details.item.id,details.item.item_category)) };
            let valid = live.is_some_and(|it| it.tier==details.item.tier && it.num_potion==details.item.num_potion
                && it.minfo.len()==details.item.minfo.len() && it.minfo.iter().zip(&details.item.minfo).all(|(a,b)|a.id==b.id && a.value==b.value));
            if !valid { self.details=None; }
        }
        for side in 0..self.chat.len() {
            let (x, y) = self.chat_position(side);
            if self.chat[side].as_mut().is_some_and(|bubble| bubble.update(x, y)) {
                self.chat[side] = None;
            }
        }
    }

    fn buttons(trade: &GiaoDich) -> [Option<(ThaoTacMuaBan, &'static str)>; 3] {
        match trade.type_lock {
            -1 | 0 => [
                Some((ThaoTacMuaBan::LockTrade, "Khóa")),
                Some((ThaoTacMuaBan::OpenSetGold, "Đặt vàng")),
                Some((ThaoTacMuaBan::OpenChatInput, "Chat")),
            ],
            1 => [None, None, Some((ThaoTacMuaBan::OpenChatInput, "Chat"))],
            2 if trade.type_action != 0 => [None, Some((ThaoTacMuaBan::ConfirmTrade, "Xác nhận")), None],
            _ => [None, None, None],
        }
    }

    fn button_rect(&self, slot: usize) -> (i32, i32, i32, i32) {
        let center = self.x + (slot as i32 * 2 + 1) * self.w / 6;
        let width = (self.w / 3 - 8).max(1);
        (center - width / 2, self.y + self.h - 25, width, 20)
    }

    pub fn handle_key(&mut self, code: u32, trade: &GiaoDich, item_count: usize) -> ThaoTacMuaBan {
        if !self.is_show {
            return ThaoTacMuaBan::None;
        }
        if code == 13 {
            return ThaoTacMuaBan::CloseCancel;
        }
        if code == 12 { return ThaoTacMuaBan::OpenMenu; }
        let buttons = Self::buttons(trade);
        if trade.type_lock >= 1 && self.keyboard_button.is_none() {
            self.keyboard_button = buttons.iter().position(Option::is_some);
        }
        if let Some(selected) = self.keyboard_button {
            let available: Vec<_> = buttons.iter().enumerate().filter_map(|(i, action)| action.as_ref().map(|_| i)).collect();
            if available.is_empty() { self.keyboard_button = None; return ThaoTacMuaBan::None; }
            let position = available.iter().position(|&i| i == selected).unwrap_or(0);
            let next = match code {
                4 => available[(position + available.len() - 1) % available.len()],
                6 => available[(position + 1) % available.len()],
                2 if trade.type_lock < 1 && item_count > 0 => { self.keyboard_button = None; return ThaoTacMuaBan::None; }
                5 => return buttons[available[position]].as_ref().unwrap().0.clone(),
                _ => available[position],
            };
            self.keyboard_button = Some(next);
            return ThaoTacMuaBan::None;
        }
        if item_count == 0 && matches!(code, 5 | 8) { return ThaoTacMuaBan::OpenMenu; }
        if trade.type_lock >= 1 || item_count == 0 {
            return ThaoTacMuaBan::None;
        }
        self.id_select = self.id_select.min(item_count - 1);
        self.id_select = match code {
            4 => self.id_select.saturating_sub(1),
            6 => (self.id_select + 1).min(item_count - 1),
            2 => self.id_select.saturating_sub(3),
            8 => (self.id_select + 3).min(item_count - 1),
            5 => return ThaoTacMuaBan::ToggleOfferInventoryIdx(self.id_select),
            _ => return ThaoTacMuaBan::None,
        };
        let cell_top = (self.id_select / 3) as i32 * self.w_slot;
        self.scroll_y = self.scroll_y
            .clamp((cell_top - 5 * self.w_slot).max(0), cell_top)
            .min(self.max_scroll(item_count));
        ThaoTacMuaBan::None
    }

    pub fn handle_click(&mut self, px: i32, py: i32, trade: &GiaoDich, inven: &HanhTrang, fonts: &BoPhongChu, class: i8) -> ThaoTacMuaBan {
        self.keyboard_button = None;
        let item_count = inven.inventory.len();
        if !self.is_show {
            return ThaoTacMuaBan::None;
        }
        if (px - (self.x + self.w - 13)).abs() <= 14 && (py - (self.y + 11)).abs() <= 14 {
            return ThaoTacMuaBan::CloseCancel;
        }
        if self.details.as_ref().is_some_and(|d| d.contains(px, py)) { return ThaoTacMuaBan::None; }
        let ws = self.w_slot;
        let (inv_x, inv_y) = self.inventory_origin();
        let gx = inv_x - 3 * ws;
        if (gx..inv_x).contains(&px) && (inv_y + 3 * ws..inv_y + 6 * ws).contains(&py) {
            let index = ((py - inv_y - 3 * ws) / ws * 3 + (px - gx) / ws) as usize;
            self.details = trade.partner_items.get(index).and_then(Option::as_ref).map(|item|
                crate::ui::item_details::ChiTietMon::new(item, inven, fonts, class, (px, py), self.screen_size));
            self.inventory_selected = false; self.details_partner = true;
            return ThaoTacMuaBan::None;
        }
        self.details = None;
        if trade.type_lock < 1 && self.contains_inventory(px, py) {
            let (inv_x, inv_y) = self.inventory_origin();
            let scroll = self.scroll_y.min(self.max_scroll(item_count));
            let col = ((px - inv_x) / self.w_slot) as usize;
            let row = ((py - inv_y + scroll) / self.w_slot) as usize;
            let index = row * 3 + col;
            if index < item_count {
                let repeat = self.inventory_selected && self.id_select == index;
                self.id_select = index; self.inventory_selected = true; self.details_partner = false;
                self.details = Some(crate::ui::item_details::ChiTietMon::new(&inven.inventory[index], inven, fonts, class,
                    (inv_x + (index % 3) as i32 * self.w_slot + self.w_slot / 2,
                     inv_y + (index / 3) as i32 * self.w_slot - scroll + self.w_slot / 2), self.screen_size));
                if repeat { return ThaoTacMuaBan::ToggleOfferInventoryIdx(index); }
                return ThaoTacMuaBan::None;
            }
        }
        for (slot, button) in Self::buttons(trade).into_iter().enumerate() {
            if let Some((action, _)) = button {
                let (x, y, w, h) = self.button_rect(slot);
                if (x..x + w).contains(&px) && (y..y + h).contains(&py) {
                    return action;
                }
            }
        }
        ThaoTacMuaBan::None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        player_name: &str,
        inven: &mut HanhTrang,
        trade: &GiaoDich,
        game_tick: i32,
        low_graphic: bool,
    ) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        GiaoDienNen::paint_dialog(g, assets, self.x, self.y, self.w, self.h, 0, low_graphic);
        let selected = if trade.type_lock < 1 { inven.inventory.get(self.id_select) } else { None };
        let title = selected.map_or_else(|| "Giao dịch".to_owned(), |item| format!("Giao dịch | {}", item.identity_caption()));
        let title = fonts.tahoma_7_black.fit_width(&title, self.w - 36);
        fonts.tahoma_7_black.draw_string(g, &title, self.x + (self.w - 14) / 2, self.y + 5, ALIGN_CENTER, false);

        let ws = self.w_slot;
        let (inv_x, inv_y) = self.inventory_origin();
        let gx = inv_x - ws * 3;
        let gy = inv_y - ws;

        // Top-left & Bottom-left 3x3 trade compartments
        g.set_color(0x7A6D58);
        g.fill_rect(gx, inv_y, ws * 3, ws * 6, false);
        g.set_color(0x5A5041);
        g.fill_rect(inv_x, inv_y, ws * 3, ws * 6, false);
        g.set_color(-4478311);
        g.draw_rect(gx, gy + ws, ws * 6, ws * 6, false);

        fonts.tahoma_7b_black.draw_string(g, player_name, gx, gy + 5, ALIGN_LEFT, false);
        if trade.type_action == 0 {
            fonts.tahoma_7b_red.draw_string(g, "OK", gx + ws * 3 + 12, gy + 5, ALIGN_CENTER, false);
        }
        if trade.my_gold > 0 {
            fonts.tahoma_7_black.draw_string(g, &format!("{} $", trade.my_gold), gx + ws * 6, gy + 5, ALIGN_RIGHT, false);
        }

        fonts.tahoma_7b_black.draw_string(g, &trade.partner_name, gx, gy + ws * 7 + 4, ALIGN_LEFT, false);
        if trade.type_action == 1 {
            fonts.tahoma_7b_red.draw_string(g, "OK", gx + ws * 3 + 12, gy + ws * 7 + 4, ALIGN_CENTER, false);
        }
        if trade.partner_gold > 0 {
            fonts.tahoma_7_black.draw_string(g, &format!("{} $", trade.partner_gold), gx + ws * 6, gy + ws * 7 + 4, ALIGN_RIGHT, false);
        }

        // The right grid scrolls independently of the two offer grids.
        let inventory_scroll = self.scroll_y.min(self.max_scroll(inven.inventory.len()));
        g.save_canvas();
        g.set_clip(inv_x, inv_y, ws * 3 + 1, ws * 6 + 1);
        g.set_color(-4478311);
        for row in 0..=6 {
            let y = inv_y + row * ws - inventory_scroll % ws;
            g.draw_line(inv_x, y, inv_x + ws * 3, y, false);
        }
        if trade.type_lock < 1 {
            let first = (inventory_scroll / ws) as usize * 3;
            let end = (first + 21).min(inven.inventory.len());
            for index in first..end {
                let item = inven.inventory[index].clone();
                let x = inv_x + (index % 3) as i32 * ws;
                let y = inv_y + (index / 3) as i32 * ws - inventory_scroll;
                inven.paint_item_icon(g, assets, fonts, &item, x + ws / 2, y + ws / 2, game_tick as u32);
                if trade.offered_slot(&item).is_some() || index == self.id_select {
                    g.set_color(if index == self.id_select { 0xF1D8A3 } else { -2737107 });
                    g.draw_rect(x + 2, y + 2, ws - 4, ws - 4, false);
                }
            }
        }
        g.restore_canvas();
        let scroll_limit = self.max_scroll(inven.inventory.len());
        if trade.type_lock < 1 && scroll_limit > 0 {
            let track = ws * 6;
            let thumb = (track * track / (track + scroll_limit)).max(10);
            g.set_color(0x6A5B49);
            g.fill_rect(inv_x + ws * 3 + 3, inv_y, 3, track, false);
            g.set_color(0xD4BD90);
            g.fill_rect(inv_x + ws * 3 + 3, inv_y + (track - thumb) * inventory_scroll / scroll_limit, 3, thumb, false);
        }

        // Left offered items (top = mine, bottom = partner)
        for i in 0..9usize {
            let sx = gx + ws / 2 + (i % 3) as i32 * ws;
            let sy_me = gy + ws + ws / 2 + (i / 3) as i32 * ws;
            if let Some(ref it) = trade.my_items[i] {
                inven.paint_item_icon(g, assets, fonts, it, sx, sy_me, game_tick as u32);
            }
            if trade.type_lock > 0 {
                g.set_color(-2737107);
                g.draw_rect(sx - ws / 2 + 1, sy_me - ws / 2 + 1, ws - 2, ws - 2, false);
            }
            let sy_other = gy + ws * 4 + ws / 2 + (i / 3) as i32 * ws;
            if let Some(ref it) = trade.partner_items[i] {
                inven.paint_item_icon(g, assets, fonts, it, sx, sy_other, game_tick as u32);
            }
            if trade.type_lock == 0 || trade.type_lock == 2 {
                g.set_color(-2737107);
                g.draw_rect(sx - ws / 2 + 1, sy_other - ws / 2 + 1, ws - 2, ws - 2, false);
            }
        }
        g.set_color(-4478311);
        for row in 0..=6 {
            g.draw_line(gx, inv_y + row * ws, inv_x, inv_y + row * ws, false);
        }
        for col in 0..=6 {
            g.draw_line(gx + col * ws, gy + ws, gx + col * ws, gy + ws * 7, false);
        }

        for (slot, button) in Self::buttons(trade).into_iter().enumerate() {
            if let Some((_, label)) = button {
                let (x, y, w, h) = self.button_rect(slot);
                GiaoDienNen::paint_dialog(g, assets, x, y, w, h, if self.keyboard_button == Some(slot) { 1 } else { 2 }, low_graphic);
                let caption = fonts.tahoma_7b_white.fit_width(label, (w - 8).max(1));
                GiaoDienNen::font_3d_white(g, fonts, &caption, x + w / 2, y + 4, ALIGN_CENTER);
            }
        }
        let status = match (trade.type_lock, trade.type_action) {
            (1, _) => "Đã khóa lượt của bạn",
            (2, 0) => "Đang chờ đối phương xác nhận",
            _ => "",
        };
        if !status.is_empty() {
            fonts.tahoma_7_black.draw_string(
                g, &fonts.tahoma_7_black.fit_width(status, (self.w - 24).max(1)),
                self.x + 12, self.y + self.h - 21, ALIGN_LEFT, false,
            );
        }

        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 13, self.y + 11, 0, HCENTER | VCENTER, g);
        }
        if let Some(details) = &self.details { details.paint(g, assets, fonts, inven, low_graphic); }
        let _ = (HCENTER, LEFT, TOP);
    }

    pub fn paint_chat(
        &self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        corner: Option<&crate::clib::m_image::Anh>,
        tail: Option<&crate::clib::m_image::Anh>,
    ) {
        if self.is_show {
            for bubble in self.chat.iter().flatten() {
                bubble.paint(g, fonts, corner, tail, 14);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacSuKien {
    None,
    Close,
    OpenInbox,
    SelectEvent(usize),
    DeleteEvent(usize),
}

/// Notifications / invites inbox matching `GameScreen/EventScreen.java`.
pub struct ManSuKien {
    pub is_show: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub h_item: i32,
    pub id_select: usize,
    pub scroll_y: i32,
}

impl ManSuKien {
    pub fn contains_body(&self, x: i32, y: i32) -> bool {
        self.is_show && (self.x + 4..self.x + self.w - 4).contains(&x)
            && (self.y + 26..self.y + self.h - 8).contains(&y)
    }

    pub fn scroll_by(&mut self, delta: i32, event_count: usize) {
        self.scroll_y = self.scroll_y.saturating_add(delta).clamp(0, list_scroll_limit(event_count + 1, self.h_item, self.h - 34));
    }

    fn reveal_selection(&mut self, len: usize) {
        reveal_list_row(&mut self.scroll_y, self.id_select, len, self.h_item, self.h - 34);
    }

    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            is_show: false,
            x: 0,
            y: 0,
            w: 180,
            h: 175,
            h_item: 30,
            id_select: 0,
            scroll_y: 0,
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        self.w = (w_screen / 4 * 3).min(180);
        let rows = ((h_screen / 4 * 3 - 35) / self.h_item + 1).max(1);
        self.h = self.h_item * rows + 35;
        self.x = w_screen / 2 - self.w / 2;
        self.y = (h_screen / 2 - self.h / 2 - 12).max(3);
    }

    pub fn handle_key(&mut self, code: u32, event_count: usize) -> ThaoTacSuKien {
        if !self.is_show {
            return ThaoTacSuKien::None;
        }
        let len = event_count + 1;
        match code {
            13 => {
                self.is_show = false;
                ThaoTacSuKien::Close
            }
            2 => {
                self.id_select = self.id_select.saturating_sub(1);
                self.reveal_selection(len);
                ThaoTacSuKien::None
            }
            8 => {
                if len > 0 {
                    self.id_select = (self.id_select + 1).min(len - 1);
                }
                self.reveal_selection(len);
                ThaoTacSuKien::None
            }
            5 => self.id_select.min(event_count).checked_sub(1)
                .map_or(ThaoTacSuKien::OpenInbox, ThaoTacSuKien::SelectEvent),
            _ => ThaoTacSuKien::None,
        }
    }

    pub fn handle_click(&mut self, px: i32, py: i32, event_count: usize) -> ThaoTacSuKien {
        if !self.is_show {
            return ThaoTacSuKien::None;
        }
        if (px - (self.x + self.w - 12)).abs() <= 13 && (py - (self.y + 10)).abs() <= 13 {
            self.is_show = false;
            return ThaoTacSuKien::Close;
        }
        let y0 = self.y + 26;
        if !self.contains_body(px, py) { return ThaoTacSuKien::None; }
        let row = ((py - y0 + self.scroll_y) / self.h_item) as usize;
        if row == 0 {
            self.id_select = 0;
            return ThaoTacSuKien::OpenInbox;
        }
        if row <= event_count {
            let index = row - 1;
            if px >= self.x + self.w - 28 && px <= self.x + self.w - 6 {
                return ThaoTacSuKien::DeleteEvent(index);
            }
            self.id_select = row;
            return ThaoTacSuKien::SelectEvent(index);
        }
        ThaoTacSuKien::None
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, social: &CongDong, inbox_preview: &str, game_tick: i32, low_graphic: bool) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        paint_form_panel(g, assets, fonts, self.x, self.y, self.w, self.h, "Sự kiện", low_graphic);
        let y0 = self.y + 26;
        let visible_h = self.h - 34;
        let rows = std::iter::once(("Tin đến", inbox_preview, 0, false)).chain(
            social.events.iter().map(|event| (
                event.name_event.as_str(), event.content_event.as_str(), event.kind as usize, event.is_new,
            )),
        );
        g.with_intersected_clip(self.x + 4, y0, self.w - 8, visible_h, |g| {
            for (i, (name, preview, kind, unread)) in rows.enumerate() {
                let ry = y0 + i as i32 * self.h_item - self.scroll_y;
                if ry + self.h_item < y0 || ry > y0 + visible_h {
                    continue;
                }
                if i == self.id_select {
                    g.set_color(-4873075);
                    g.fill_rect(self.x + 4, ry, self.w - 8, self.h_item - 1, false);
                }
                let blink = usize::from(unread && (game_tick % 20) > 9);
                let fr = (kind * 2 + 1).saturating_sub(blink);
                assets.fra_event.draw_frame(fr as i32, self.x + 18, ry + self.h_item / 2, 0, HCENTER | VCENTER, g);
                fonts.tahoma_7b_white.draw_string(g, name, self.x + 34, ry + 2, ALIGN_LEFT, false);
                let preview = fonts.tahoma_7_white.fit_width(preview, self.w - if i == 0 { 45 } else { 65 });
                fonts.tahoma_7_white.draw_string(g, &preview, self.x + 41, ry + 14, ALIGN_LEFT, false);
                if i > 0 {
                    assets.fra_close.draw_frame(0, self.x + self.w - 18, ry + self.h_item / 2, 0, HCENTER | VCENTER, g);
                }
            }
        });
        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 12, self.y + 10, 0, HCENTER | VCENTER, g);
        }
    }
}

/// Interactive Lottery / Lucky Cup minigame matching `InterfaceComponents/TabLottery.java`.
pub struct ManMoLy {
    pub(crate) focused_cup: Option<usize>,
    result_choice: usize,
    keyboard_mode: bool,
    pub is_show: bool,
    pub reward_count: usize,
    pub grid_scroll: i32,
    pub waiting_start: bool,
    pub awaiting_result: bool,
    pub result_ready: bool,
    pub draw_started: bool,
    pub section: u8, // 0 choose reward, 1 drawing cups
    pub selected_reward_idx: usize,
    pub selected_cup: Option<usize>,
    pub lucky_cup: usize,
    pub(crate) managed_reply: Option<KetQuaMoLy>,
    pub(crate) managed_notice: Option<crate::managed_client::task_popup::ThongBaoMoLy>,
    pub(crate) managed_result_popup: Option<crate::managed_client::task_popup::HopKetQua>,
    pub is_drawing: bool,
    pub is_win: bool,
    pub draw_tick: i32,
    move_count: usize,
    cup_slots: [usize; 5],
    cup_offsets: [[f32; 2]; 5],
    swaps: Vec<(usize, usize)>,
    velocity: f32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacMoLy {
    None,
    Close,
    RequestStartDraw { reward_idx: usize },
    PickCup { cup_idx: usize },
    RequestRewards,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KetQuaMoLy {
    AwaitRewards,
    RewardsReady,
    AwaitStart { reward: usize },
    Started { cup: usize },
    AwaitResult,
    Finished { won: bool },
}

impl ManMoLy {
    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            focused_cup: None, result_choice: 1, keyboard_mode: false,
            is_show: false, reward_count: 0, grid_scroll: 0,
            waiting_start: false, awaiting_result: false, result_ready: false, draw_started: false,
            section: 1,
            selected_reward_idx: 0,
            selected_cup: None,
            lucky_cup: 2,
            managed_reply: None,
            managed_notice: None,
            managed_result_popup: None,
            is_drawing: false,
            is_win: false,
            draw_tick: 0, move_count: 0, cup_slots: [0,1,2,3,4],
            cup_offsets: Self::OFFSETS, swaps: Vec::new(), velocity: 0.0,
            x: 0,
            y: 0,
            w: 220,
            h: 220,
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        self.w = (w_screen - 20).min(230).max(175);
        self.h = (h_screen - 24).min(230).max(175);
        self.x = w_screen / 2 - self.w / 2;
        self.y = h_screen / 2 - self.h / 2;
    }

    const OFFSETS: [[f32; 2]; 5] = [[-52.0,-16.0],[-32.0,45.0],[32.0,45.0],[52.0,-16.0],[0.0,-52.0]];
    pub fn reset_draw(&mut self) {
        self.focused_cup = None; self.result_choice = 1;
        self.move_count = 0; self.cup_slots = [0,1,2,3,4]; self.cup_offsets = Self::OFFSETS;
        self.swaps.clear(); self.velocity = 0.0; self.draw_tick = 0;
    }
    pub fn update(&mut self) {
        if !self.is_show || !self.is_drawing { return; }
        self.draw_tick += 1;
        if self.swaps.is_empty() {
            let count = if self.move_count > 16 && crate::model::cres::random_int(2) != 0 { 4 } else { 2 };
            let mut indices = Vec::new();
            while indices.len() < count {
                let index = crate::model::cres::random_int(5) as usize;
                if !indices.contains(&index) { indices.push(index); }
            }
            self.swaps = indices.chunks_exact(2).map(|pair| (pair[0], pair[1])).collect();
            self.velocity = self.move_count.min(16) as f32;
        } else {
            self.velocity = (self.velocity + 1.0).min(16.0);
            let mut done = true;
            for &(a, b) in &self.swaps {
                for (from, to) in [(a,b),(b,a)] {
                    let target = Self::OFFSETS[self.cup_slots[to]];
                    let dx = target[0] - self.cup_offsets[from][0]; let dy = target[1] - self.cup_offsets[from][1];
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance <= self.velocity.max(20.0) { self.cup_offsets[from] = target; }
                    else { self.cup_offsets[from][0] += dx / distance * self.velocity; self.cup_offsets[from][1] += dy / distance * self.velocity; done = false; }
                }
            }
            if done {
                for &(a,b) in &self.swaps { self.cup_slots.swap(a,b); }
                self.swaps.clear(); self.move_count += 1;
                if self.move_count >= 30 { self.is_drawing = false; self.focused_cup = Some(0); }
            }
        }
    }

    pub fn handle_key(&mut self, code: u32) -> ThaoTacMoLy {
        if !self.is_show {
            return ThaoTacMoLy::None;
        }
        if code == 13 {
            self.is_show = false;
            return ThaoTacMoLy::Close;
        }
        if self.waiting_start || self.awaiting_result || self.is_drawing { return ThaoTacMoLy::None; }
        if !matches!(code, 2 | 4 | 5 | 6 | 8 | 12) { return ThaoTacMoLy::None; }
        self.keyboard_mode = true;
        if self.section == 0 {
            if self.reward_count == 0 { return ThaoTacMoLy::None; }
            let cols = ((self.w - 36) / 28).max(1) as usize;
            self.selected_reward_idx = self.selected_reward_idx.min(self.reward_count - 1);
            self.selected_reward_idx = match code {
                2 => self.selected_reward_idx.saturating_sub(cols),
                8 => (self.selected_reward_idx + cols).min(self.reward_count - 1),
                4 => self.selected_reward_idx.saturating_sub(1),
                6 => (self.selected_reward_idx + 1).min(self.reward_count - 1),
                5 | 12 => return self.request_start(),
                _ => self.selected_reward_idx,
            };
            let top = (self.selected_reward_idx / cols) as i32 * 28;
            let visible = self.h - 72;
            if top < self.grid_scroll { self.grid_scroll = top; }
            else if top + 28 > self.grid_scroll + visible { self.grid_scroll = top + 28 - visible; }
            self.scroll_rewards(0);
        } else if !self.draw_started {
            if matches!(code, 5 | 12) { self.begin_draw(); }
        } else if self.result_ready {
            if code == 4 { self.result_choice = 0; }
            if code == 6 { self.result_choice = 1; }
            if matches!(code, 5 | 12) {
                if self.result_choice == 0 { self.waiting_start = true; return ThaoTacMoLy::RequestRewards; }
                return self.request_start();
            }
        } else if self.selected_cup.is_none() {
            let current = self.focused_cup.unwrap_or(0);
            let selected = match code { 4 => (current + 4) % 5, 6 => (current + 1) % 5, _ => current };
            self.focused_cup = Some(selected);
            if matches!(code, 5 | 12) { return self.pick_cup(selected); }
        }
        ThaoTacMoLy::None
    }

    pub(crate) fn request_start(&mut self) -> ThaoTacMoLy {
        if self.selected_reward_idx >= self.reward_count { return ThaoTacMoLy::None; }
        self.waiting_start = true;
        ThaoTacMoLy::RequestStartDraw { reward_idx: self.selected_reward_idx }
    }

    pub(crate) fn begin_draw(&mut self) {
        self.reset_draw(); self.draw_started = true; self.is_drawing = true;
    }

    pub(crate) fn pick_cup(&mut self, index: usize) -> ThaoTacMoLy {
        if index >= 5 { return ThaoTacMoLy::None; }
        self.selected_cup = Some(index); self.awaiting_result = true;
        ThaoTacMoLy::PickCup { cup_idx: index }
    }

    pub fn scroll_rewards(&mut self, delta: i32) {
        let cols = ((self.w - 36) / 28).max(1) as usize;
        let rows = self.reward_count.div_ceil(cols) as i32;
        self.grid_scroll = (self.grid_scroll + delta).clamp(0, (rows * 28 - (self.h - 72)).max(0));
    }

    pub fn handle_click(&mut self, px: i32, py: i32) -> ThaoTacMoLy {
        if !self.is_show { return ThaoTacMoLy::None; }
        self.keyboard_mode = false;
        if (px - (self.x + self.w - 12)).abs() <= 13 && (py - (self.y + 10)).abs() <= 13 {
            self.is_show = false; return ThaoTacMoLy::Close;
        }
        if self.waiting_start || self.awaiting_result || self.is_drawing { return ThaoTacMoLy::None; }
        if self.section == 0 {
            let cols = ((self.w - 36) / 28).max(1);
            if px >= self.x + 22 && px < self.x + 22 + cols * 28 && py >= self.y + 34 && py < self.y + self.h - 38 {
                let index = ((py - self.y - 34 + self.grid_scroll) / 28 * cols + (px - self.x - 22) / 28) as usize;
                if index < self.reward_count { self.selected_reward_idx = index; }
                return ThaoTacMoLy::None;
            }
            if (self.x + 8..self.x + self.w - 8).contains(&px) && py >= self.y + self.h - 32 && py <= self.y + self.h - 8 && self.selected_reward_idx < self.reward_count {
                return self.request_start();
            }
        } else if !self.draw_started {
            if (self.x + 8..self.x + self.w - 8).contains(&px) && py >= self.y + self.h - 32 && py <= self.y + self.h - 8 {
                self.begin_draw();
            }
        } else if !self.result_ready && self.selected_cup.is_none() {
            for (idx, pos) in self.cup_positions().iter().enumerate() {
                if (px - pos[0]).abs() <= 15 && (py - pos[1]).abs() <= 16 {
                    return self.pick_cup(idx);
                }
            }
        } else if self.result_ready && (self.x + 8..self.x + self.w - 8).contains(&px) && (self.y + self.h - 30..self.y + self.h - 6).contains(&py) {
            if px < self.x + self.w / 2 { self.waiting_start = true; return ThaoTacMoLy::RequestRewards; }
            return self.request_start();
        }
        ThaoTacMoLy::None
    }

    fn cup_positions(&self) -> [[i32; 2]; 5] {
        let cx = self.x + self.w / 2;
        let cy = self.y + self.h / 2 - 4;
        [
            [cx - 52, cy - 16],
            [cx - 32, cy + 45],
            [cx + 32, cy + 45],
            [cx + 52, cy - 16],
            [cx, cy - 52],
        ]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        inven: &mut HanhTrang,
        social: &CongDong,
        game_tick: i32,
        low_graphic: bool,
    ) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        paint_form_panel(g, assets, fonts, self.x, self.y, self.w, self.h, "Vòng quay may mắn", low_graphic);
        if self.section == 0 {
            let gx = self.x + 22; let gy = self.y + 34;
            let cols = ((self.w - 36) / 28).max(1) as usize;
            g.set_clip(self.x + 4, gy, self.w - 8, self.h - 72);
            for (i, item) in social.lottery_rewards.iter().enumerate() {
                let bx = gx + (i % cols) as i32 * 28;
                let by = gy + (i / cols) as i32 * 28 - self.grid_scroll;
                g.set_color(if i == self.selected_reward_idx { -256 } else { -11777749 });
                g.draw_rect(bx, by, 26, 26, false);
                inven.paint_item_icon(g, assets, fonts, item, bx + 13, by + 13, game_tick as u32);
            }
            g.end_clip();
            let by = self.y + self.h - 26;
            if !self.waiting_start && self.reward_count > 0 {
                GiaoDienNen::paint_dialog(g, assets, self.x + self.w / 2 - 40, by, 80, 20, 2, low_graphic);
                fonts.tahoma_7b_white.draw_string(g, "Chọn", self.x + self.w / 2, by + 4, ALIGN_CENTER, false);
            }
        } else {
            let cx = self.x + self.w / 2;
            if let Some(star) = &assets.img_star_rebuild {
                let cy = self.y + self.h / 2 - 4;
                g.draw_image(star, cx - 54, cy - 52, LEFT | TOP, false);
                g.draw_region(star, 0, 0, 54, 105, crate::clib::m_graphics::TRANS_MIRROR, cx, cy - 52, LEFT | TOP, false);
            }
            let cups = self.cup_positions();
            for (idx, pos) in cups.iter().enumerate() {
                let moving = [cx + self.cup_offsets[idx][0] as i32, self.y + self.h / 2 - 4 + self.cup_offsets[idx][1] as i32];
                let p = if self.is_drawing { &moving } else { pos };
                if self.result_ready && self.lucky_cup == idx {
                    if let Some(icon) = &assets.img_hotkey { g.draw_image(icon, pos[0], pos[1], HCENTER | VCENTER, false); }
                    if let Some(item) = social.lottery_rewards.get(self.selected_reward_idx) {
                        inven.paint_item_icon(g, assets, fonts, item, pos[0], pos[1], game_tick as u32);
                    }
                } else if self.result_ready && !self.is_win && self.selected_cup == Some(idx) {
                } else if let Some(cup) = &assets.img_glass { g.draw_image(cup, p[0], p[1], HCENTER | VCENTER, false); }
            }
            if self.keyboard_mode && !self.is_drawing && !self.result_ready && !self.awaiting_result && self.draw_started {
                if let Some(pos) = self.focused_cup.and_then(|index| cups.get(index)) {
                    if let Some(image) = &assets.img_new_focus {
                        g.draw_region(image, 0, 0, image.width, image.height / 10, 0,
                            pos[0], pos[1] - 10 - game_tick.rem_euclid(5), HCENTER | VCENTER, false);
                    }
                }
            }
            let status = if self.waiting_start || self.awaiting_result { "Xin chờ." } else if self.result_ready {
                if self.is_win { "Chúc mừng bạn đã trúng thưởng!" } else { "Chúc bạn may mắn lần sau!" }
            } else if !self.draw_started { "Bấm Bắt đầu để mở ly" } else if self.is_drawing { "Đang quay" } else { "Chọn 1 chiếc cốc bất kỳ" };
            for (index, line) in fonts.tahoma_7b_yellow.split_font_array(status, self.w - 16).iter().enumerate() {
                fonts.tahoma_7b_yellow.draw_string(g, line, cx, self.y + 26 + index as i32 * 12, ALIGN_CENTER, false);
            }
            let by = self.y + self.h - 26;
            if self.result_ready && !self.waiting_start {
                for (index, (x, caption)) in [(self.x + 16, "Chọn lại"), (self.x + self.w - 96, "Tiếp tục")].into_iter().enumerate() {
                    GiaoDienNen::paint_dialog(g, assets, x, by, 80, 20, if self.keyboard_mode && self.result_choice == index { 1 } else { 2 }, low_graphic);
                    fonts.tahoma_7b_white.draw_string(g, caption, x + 40, by + 4, ALIGN_CENTER, false);
                }
            } else if !self.draw_started && !self.waiting_start {
                GiaoDienNen::paint_dialog(g, assets, cx - 40, by, 80, 20, 2, low_graphic);
                fonts.tahoma_7b_white.draw_string(g, "Bắt đầu", cx, by + 4, ALIGN_CENTER, false);
            }
        }
        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 12, self.y + 10, 0, HCENTER | VCENTER, g);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacMayChu {
    None,
    Close,
    InspectPlayer(String),
    OpenRow(usize),
    PrivateChat(String),
    RemoveFriend(String),
    InspectClan(i32),
    PrevPage,
    NextPage,
    RefreshFriends,
}

/// Unified list modal for Friend List, Clan Members, Top Heroes & Top Clans (`GameScreen/List_Server.java`).
pub struct ManChonMayChu {
    pub is_show: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub h_item: i32,
    pub id_select: usize,
    pub scroll_y: i32,
}

impl ManChonMayChu {
    pub fn contains_body(&self, x: i32, y: i32) -> bool {
        self.is_show && (self.x + 4..self.x + self.w - 4).contains(&x)
            && (self.y + 26..self.y + self.h - 30).contains(&y)
    }

    pub fn scroll_by(&mut self, delta: i32, len: usize) {
        self.scroll_y = self.scroll_y.saturating_add(delta).clamp(0, list_scroll_limit(len, self.h_item, self.h - 56));
    }

    fn reveal_selection(&mut self, len: usize) {
        reveal_list_row(&mut self.scroll_y, self.id_select, len, self.h_item, self.h - 56);
    }

    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            is_show: false,
            x: 0,
            y: 0,
            w: 220,
            h: 210,
            h_item: 50,
            id_select: 0,
            scroll_y: 0,
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        self.w = (w_screen * 3 / 4).clamp(160, 280).min(w_screen - 8);
        self.h = (h_screen * 4 / 5).clamp(210, 280).min(h_screen - 8);
        self.x = w_screen / 2 - self.w / 2;
        self.y = h_screen / 2 - self.h / 2;
    }

    pub fn handle_key(&mut self, code: u32, social: &CongDong) -> ThaoTacMayChu {
        if !self.is_show {
            return ThaoTacMayChu::None;
        }
        let entries = if social.server_list_kind == 0 && social.server_list_entries.is_empty() {
            &social.friends
        } else {
            &social.server_list_entries
        };
        match code {
            13 => {
                self.is_show = false;
                ThaoTacMayChu::Close
            }
            2 => {
                self.id_select = self.id_select.saturating_sub(1);
                self.reveal_selection(entries.len());
                ThaoTacMayChu::None
            }
            8 => {
                if !entries.is_empty() {
                    self.id_select = (self.id_select + 1).min(entries.len() - 1);
                }
                self.reveal_selection(entries.len());
                ThaoTacMayChu::None
            }
            5 => {
                if entries.get(self.id_select).is_some_and(|row| row.rank >= 0) { return ThaoTacMayChu::OpenRow(self.id_select); }
                ThaoTacMayChu::None
            }
            _ => ThaoTacMayChu::None,
        }
    }

    pub fn handle_click(&mut self, px: i32, py: i32, social: &CongDong) -> ThaoTacMayChu {
        if !self.is_show {
            return ThaoTacMayChu::None;
        }
        if (px - (self.x + self.w - 12)).abs() <= 13 && (py - (self.y + 10)).abs() <= 13 {
            self.is_show = false;
            return ThaoTacMayChu::Close;
        }
        let entries = if social.server_list_kind == 0 && social.server_list_entries.is_empty() {
            &social.friends
        } else {
            &social.server_list_entries
        };
        let y0 = self.y + 26;
        if self.contains_body(px, py) {
            for (i, row) in entries.iter().enumerate() {
                let ry = y0 + i as i32 * self.h_item - self.scroll_y;
                if py >= ry && py < ry + self.h_item {
                    self.id_select = i;
                    if px >= self.x + self.w - 58 && social.server_list_kind == 0 {
                        return ThaoTacMayChu::PrivateChat(row.name.clone());
                    }
                    return if row.rank >= 0 { ThaoTacMayChu::OpenRow(i) } else { ThaoTacMayChu::None };
                }
            }
        }
        let btn_y = self.y + self.h - 24;
        if py >= btn_y - 2 && py <= btn_y + 20 {
            if px >= self.x + 10 && px <= self.x + 76 {
                return if social.server_list_kind == 0 {
                    ThaoTacMayChu::RefreshFriends
                } else if social.server_list_prev_page().is_some() {
                    ThaoTacMayChu::PrevPage
                } else {
                    ThaoTacMayChu::None
                };
            }
            if px >= self.x + self.w - 76 && px <= self.x + self.w - 10 {
                if let Some(row) = entries.get(self.id_select) {
                    if social.server_list_kind == 0 {
                        return ThaoTacMayChu::RemoveFriend(row.name.clone());
                    }
                }
                return if social.server_list_next_page().is_some() {
                    ThaoTacMayChu::NextPage
                } else {
                    ThaoTacMayChu::None
                };
            }
        }
        ThaoTacMayChu::None
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, social: &CongDong, low_graphic: bool, parts: &mut crate::game_objects::char_part_info::KhoAnhBoPhan, images: &mut crate::game_objects::main_object::KhoAnhGame, session: Option<&crate::clib::session_me::PhienMang>, tick: i32) {
        if !self.is_show {
            return;
        }
        let title = if social.server_list_title.is_empty() {
            match social.server_list_kind {
                0 => "Danh sách Bạn bè",
                3 => "Top Bang hội",
                4 => "Thành viên Bang",
                _ => "Bảng xếp hạng",
            }
        } else {
            &social.server_list_title
        };
        let entries = if social.server_list_kind == 0 && social.server_list_entries.is_empty() {
            &social.friends
        } else {
            &social.server_list_entries
        };

        g.reset_trans();
        paint_form_panel(g, assets, fonts, self.x, self.y, self.w, self.h, title, low_graphic);
        let y0 = self.y + 26;
        let visible_h = self.h - 56;
        if entries.is_empty() {
            fonts.tahoma_7_white.draw_string(g, "Chưa có dữ liệu", self.x + self.w / 2, y0 + 18, ALIGN_CENTER, false);
        } else {
            g.set_clip(self.x + 4, y0, self.w - 8, visible_h);
            for (i, row) in entries.iter().enumerate() {
                let ry = y0 + i as i32 * self.h_item - self.scroll_y;
                if ry + self.h_item < y0 || ry > y0 + visible_h {
                    continue;
                }
                if i == self.id_select {
                    g.set_color(-4873075);
                    g.fill_rect(self.x + 4, ry, self.w - 8, self.h_item - 1, false);
                }
                if row.rank < 0 {
                    fonts.tahoma_7b_white.draw_string(g, "...", self.x + 50, ry + 5, ALIGN_LEFT, false);
                } else if row.is_clan_row {
                    paint_clan_icon(g, images, session, row.clan_icon, self.x + 12, ry + 11, tick);
                    fonts.tahoma_7b_white.draw_string(g, &format!("{} - {}", row.clan_short, row.name), self.x + 24, ry + 5, ALIGN_LEFT, false);
                    fonts.tahoma_7_white.draw_string(g, &row.slogan, self.x + 10, ry + 20, ALIGN_LEFT, false);
                    fonts.tahoma_7_white.draw_string(g, &rank_caption(row.rank), self.x + 10, ry + 35, ALIGN_LEFT, false);
                } else {
                    if let Some(preview) = &row.preview { preview.paint_show_player(g, assets, parts, session, self.x + 20, ry + 40, 0, tick); }
                    g.set_color(if row.is_online == 1 { -13263058 } else { -8355712 });
                    g.fill_round_rect(self.x + 37, ry + 10, 6, 6, 3, 3, false);
                    let mut name_x = self.x + 50;
                    if row.clan_icon >= 0 && !row.clan_short.is_empty() {
                        paint_clan_icon(g, images, session, row.clan_icon, name_x + 6, ry + 11, tick); name_x += 16;
                    }
                    let name = if row.clan_short.is_empty() { row.name.clone() } else { format!("{} - {}", row.clan_short, row.name) };
                    fonts.tahoma_7b_white.draw_string(g, &name, name_x, ry + 5, ALIGN_LEFT, false);
                    let detail = if matches!(social.server_list_kind, 4 | 5) { format!("Cấp: {}", row.lv) } else { row.info.clone() };
                    fonts.tahoma_7_white.draw_string(g, &detail, self.x + 40, ry + 20, ALIGN_LEFT, false);
                    let last = if matches!(social.server_list_kind, 4 | 5) { crate::model::social::BangHoi::role_name(row.clan_chuc_vu).into() }
                        else if matches!(social.server_list_kind, 1 | 6) { rank_caption(row.rank) } else { String::new() };
                    fonts.tahoma_7_white.draw_string(g, &last, self.x + 40, ry + 35, ALIGN_LEFT, false);
                }
                g.set_color(-11777749);
                g.fill_rect(self.x + 8, ry + self.h_item - 1, self.w - 16, 1, false);
            }
            g.end_clip();
        }

        let btn_y = self.y + self.h - 24;
        if social.server_list_kind == 0 || social.server_list_prev_page().is_some() {
            g.set_color(-12870958);
            g.fill_round_rect(self.x + 10, btn_y, 68, 19, 4, 4, false);
            fonts.tahoma_7b_white.draw_string(g,
                if social.server_list_kind == 0 { "Cập nhật" } else { "Trang trước" },
                self.x + 44, btn_y + 3, ALIGN_CENTER, false);
        }
        if social.server_list_kind == 0 || social.server_list_next_page().is_some() {
            g.set_color(-11777749);
            g.fill_round_rect(self.x + self.w - 78, btn_y, 68, 19, 4, 4, false);
            fonts.tahoma_7b_white.draw_string(g,
                if social.server_list_kind == 0 { "Xóa bạn" } else { "Trang sau" },
                self.x + self.w - 44, btn_y + 3, ALIGN_CENTER, false);
        }
        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 12, self.y + 10, 0, HCENTER | VCENTER, g);
        }
    }
}

fn paint_clan_icon(g: &mut DoHoa, images: &mut crate::game_objects::main_object::KhoAnhGame,
    session: Option<&crate::clib::session_me::PhienMang>, id: i16, x: i32, y: i32, tick: i32) {
    if let Some(icon) = images.get_clan_icon(id, session) {
        if icon.height / 18 == 3 {
            g.draw_region(icon, 0, [0, 1, 2, 1][tick.div_euclid(6).rem_euclid(4) as usize] * 18,
                18, 18, 0, x, y, HCENTER | VCENTER, false);
        } else { g.draw_image(icon, x, y, HCENTER | VCENTER, false); }
    }
}
