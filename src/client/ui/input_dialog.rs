use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::clib::t_field::{OVanBan, INPUT_TYPE_ANY, INPUT_TYPE_NUMERIC};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::ui::captcha::{XacMinhChienTruong, CT_VERIFY_ID, CT_VERIFY_KIND};

/// Identifies which screen/protocol command triggered an `InputDialog`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MucDichNhap {
    TradeGold,
    TradeChat { partner: String },
    ClanGopXu,
    ClanGopGem,
    ClanSlogan,
    ClanNoiQuy,
    ClanChat,
    ClanRenameNotice,
    ChatWorld,
    AddFriendByName,
    ServerMoreInfo { id_npc: i16, kind: i16 },
    NapThe { kind: i16 },
    StoreOpenShop,
    StoreSetPrice { category: i8, item_id: i16 },
    AddStatPoints { stat_id: i8 },
    UpgradeSkillPoints { skill_id: i8 },
    BuyCustomQty { id_tab: i8, item_id: i16, unit_price: i64, price_type: i8 },
    MoveChestStack { take: bool, category: i8, id: i32 },
}

impl MucDichNhap {
    pub(crate) fn is_battlefield_verification(&self) -> bool {
        matches!(self, Self::ServerMoreInfo { id_npc: CT_VERIFY_ID, kind: CT_VERIFY_KIND })
    }

    fn has_validation_row(&self) -> bool {
        matches!(self, Self::BuyCustomQty { .. }) || self.is_battlefield_verification()
    }
}

pub(crate) fn parse_buy_quantity(value: &str) -> Option<i16> {
    value.trim().parse().ok().filter(|qty| (1..=999).contains(qty))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacNhap {
    None,
    Closed,
    Submitted {
        purpose: MucDichNhap,
        values: Vec<String>,
    },
}

/// Text & numeric prompt dialog matching `InterfaceComponents/InputDialog.java`.
#[derive(Clone)]
pub struct HopNhap {
    pub is_show: bool,
    pub title: String,
    pub labels: Vec<String>,
    pub fields: Vec<OVanBan>,
    pub focus_idx: usize,
    pub purpose: MucDichNhap,
    pub(crate) clan_target: Option<i32>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scroll_y: i32,
    pub max_scroll_y: i32,
    validation_error: Option<&'static str>,
    confirm_caption: String,
    multi_field: bool,
}

impl HopNhap {
    pub fn new() -> Self {
        Self {
            is_show: false,
            title: String::new(),
            labels: Vec::new(),
            fields: Vec::new(),
            focus_idx: 0,
            purpose: MucDichNhap::ChatWorld,
            clan_target: None,
            x: 0,
            y: 0,
            w: 200,
            h: 110,
            scroll_y: 0,
            max_scroll_y: 0,
            validation_error: None,
            confirm_caption: String::new(),
            multi_field: false,
        }
    }

    pub fn open_single(
        &mut self,
        prompt: &str,
        title: &str,
        numeric: bool,
        purpose: MucDichNhap,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
    ) {
        self.title = title.to_string();
        self.multi_field = false;
        self.labels = vec![prompt.to_string()];
        self.purpose = purpose;
        self.clan_target = None;
        self.validation_error = None;
        self.confirm_caption = "Xác nhận".into();
        let is_purchase = matches!(self.purpose, MucDichNhap::BuyCustomQty { .. });
        self.w = (w_screen - 30).min(210).max(160);
        self.h = if self.purpose.has_validation_row() { 130 } else { 114 };
        self.x = w_screen / 2 - self.w / 2;
        self.y = (h_screen - h_cmd * 2 - self.h + 10).max(20);
        let mut tf = OVanBan::new(self.x + 12, self.y + 48, self.w - 24, self.w - 24, true);
        tf.set_input_type(if numeric && !is_purchase { INPUT_TYPE_NUMERIC } else { INPUT_TYPE_ANY });
        tf.max_text_length = 120;
        tf.set_focus(true);
        tf.set_string_null(prompt);
        self.fields = vec![tf];
        self.focus_idx = 0;
        self.scroll_y = 0;
        self.max_scroll_y = 0;
        self.is_show = true;
    }

    pub fn open_multi(
        &mut self,
        title: &str,
        prompts: Vec<String>,
        defaults: Vec<String>,
        show_hint: bool,
        confirm_caption: &str,
        purpose: MucDichNhap,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
    ) {
        let is_verification = purpose.is_battlefield_verification();
        if is_verification && prompts.len() == 1 {
            self.open_single(&prompts[0], title, false, purpose, w_screen, h_screen, h_cmd);
            return;
        }

        self.title = title.to_string();
        self.labels = prompts.clone();
        self.multi_field = true;
        self.purpose = purpose;
        self.clan_target = None;
        self.validation_error = None;
        self.confirm_caption = confirm_caption.to_owned();
        let n = self.labels.len().max(1);
        self.w = (w_screen - 30).clamp(60, 140);
        if n > 3 {
            self.h = (h_screen * 4 / 5).clamp(200, 260);
            self.x = w_screen / 2 - self.w / 2;
            self.y = (h_screen / 2 - self.h / 2).max(12);
            self.max_scroll_y = ((n as i32 * 48) - (self.h - 70)).max(0);
        } else {
            self.h = (46 * n as i32 + 54).max(106);
            self.x = w_screen / 2 - self.w / 2;
            self.y = (h_screen - h_cmd * 2 - self.h + 10).max(18);
            self.max_scroll_y = 0;
        }
        self.scroll_y = 0;
        self.fields.clear();
        for (i, label) in self.labels.iter().enumerate() {
            let fy = self.y + 38 + i as i32 * 46;
            let mut tf = OVanBan::new(self.x + 12, fy, self.w - 24, self.w - 24, true);
            if matches!(self.purpose, MucDichNhap::StoreSetPrice { .. }) {
                tf.set_input_type(INPUT_TYPE_NUMERIC);
            }
            tf.set_focus(i == 0);
            if show_hint {
                tf.set_string_null(label);
            }
            if let Some(def) = defaults.get(i).filter(|_| !is_verification || i != 0) {
                tf.set_text(def);
            }
            self.fields.push(tf);
        }
        self.focus_idx = 0;
        self.max_scroll_y = self.fields.last().map_or(0, |field|
            (field.y + field.height + 2 - (self.y + self.h - 34)).max(0));
        self.is_show = true;
    }

    pub fn contains_body(&self, x: i32, y: i32) -> bool {
        self.is_show && (self.x + 4..self.x + self.w - 4).contains(&x)
            && (self.y + 24..self.y + self.h - 34).contains(&y)
    }

    pub fn resize(&mut self, w: i32, h: i32, h_cmd: i32) {
        if !self.is_show { return; }
        let count = self.fields.len().max(1);
        self.w = if self.multi_field { (w - 30).clamp(60, 140) } else { (w - 30).clamp(60, 210) };
        self.h = if self.multi_field {
            if count > 3 { (h * 4 / 5).clamp(100, 260) } else { (46 * count as i32 + 54).max(106) }
        } else if self.purpose.has_validation_row() { 130 } else { 114 };
        self.h = self.h.min((h - 24).max(80));
        self.x = (w - self.w) / 2;
        self.y = if self.multi_field && count > 3 { (h - self.h) / 2 }
            else { (h - h_cmd * 2 - self.h + 10).max(12).min((h - self.h - 8).max(0)) };
        for (i, field) in self.fields.iter_mut().enumerate() {
            field.x = self.x + 12;
            field.y = self.y + if self.multi_field { 38 + i as i32 * 46 } else { 48 };
            field.width = (self.w - 24).max(1);
            field.width_touch = field.width;
        }
        self.max_scroll_y = self.fields.last().map_or(0, |field|
            (field.y + field.height + 2 - (self.y + self.h - 34)).max(0));
        self.scroll_y = self.scroll_y.clamp(0, self.max_scroll_y);
        self.ensure_focus_visible();
    }

    pub fn scroll_by(&mut self, delta: i32) {
        self.scroll_y = self.scroll_y.saturating_add(delta).clamp(0, self.max_scroll_y);
    }

    pub fn update(&mut self, fonts: &BoPhongChu) {
        if !self.is_show {
            return;
        }
        for (i, tf) in self.fields.iter_mut().enumerate() {
            tf.set_focus(i == self.focus_idx);
            tf.update(fonts);
        }
        if self.validation_error.is_some() {
            self.validation_error = self.validate_first_value().err();
        }
    }

    pub fn insert_char(&mut self, ch: char, fonts: &BoPhongChu) {
        if !self.is_show {
            return;
        }
        if let Some(tf) = self.fields.get_mut(self.focus_idx) {
            tf.insert_char(ch, fonts);
        }
    }

    pub fn handle_key(&mut self, code: u32, fonts: &BoPhongChu) -> ThaoTacNhap {
        if !self.is_show {
            return ThaoTacNhap::None;
        }
        match code {
            // ESC / Right softkey
            13 => {
                self.is_show = false;
                ThaoTacNhap::Closed
            }
            // Tab / Up / Down cycles fields
            2 | 8 => {
                if !self.fields.is_empty() {
                    if code == 2 {
                        self.focus_idx = self.focus_idx.saturating_sub(1);
                    } else {
                        self.focus_idx = (self.focus_idx + 1) % self.fields.len();
                    }
                    self.ensure_focus_visible();
                }
                ThaoTacNhap::None
            }
            // Fire / Enter submits
            5 | 12 => self.submit(),
            4 => {
                if let Some(tf) = self.fields.get_mut(self.focus_idx) {
                    tf.move_left();
                }
                ThaoTacNhap::None
            }
            6 => {
                if let Some(tf) = self.fields.get_mut(self.focus_idx) {
                    tf.move_right();
                }
                ThaoTacNhap::None
            }
            // Clear/backspace mapped in GameCanvas or Ctrl/8 -> caller can call `backspace()` directly too
            _ => {
                let _ = fonts;
                ThaoTacNhap::None
            }
        }
    }

    pub fn backspace(&mut self, fonts: &BoPhongChu) {
        if !self.is_show {
            return;
        }
        if let Some(tf) = self.fields.get_mut(self.focus_idx) {
            tf.clear();
            tf.update(fonts);
        }
    }

    pub fn handle_click(&mut self, px: i32, py: i32) -> ThaoTacNhap {
        if !self.is_show {
            return ThaoTacNhap::None;
        }
        // Top-right close icon
        if (px - (self.x + self.w - 13)).abs() <= 14 && (py - (self.y + 10)).abs() <= 14 {
            self.is_show = false;
            return ThaoTacNhap::Closed;
        }
        // Bottom OK button
        let ok_cx = self.x + self.w / 2;
        let ok_cy = self.y + self.h - 17;
        if (px - ok_cx).abs() <= 40 && (py - ok_cy).abs() <= 14 {
            return self.submit();
        }
        // Clipped fields cannot receive clicks outside the scrolling body.
        if !self.contains_body(px, py) { return ThaoTacNhap::None; }
        for (i, tf) in self.fields.iter().enumerate() {
            let fy = tf.y - self.scroll_y;
            if px >= tf.x && px <= tf.x + tf.width && py >= fy && py <= fy + tf.height {
                self.focus_idx = i;
                return ThaoTacNhap::None;
            }
        }
        ThaoTacNhap::None
    }

    fn ensure_focus_visible(&mut self) {
        if self.max_scroll_y > 0 {
            if let Some(field) = self.fields.get(self.focus_idx) {
                let top = field.y - 16;
                let bottom = field.y + field.height + 2;
                if top - self.scroll_y < self.y + 24 { self.scroll_y = top - self.y - 24; }
                if bottom - self.scroll_y > self.y + self.h - 34 { self.scroll_y = bottom - self.y - self.h + 34; }
                self.scroll_y = self.scroll_y.clamp(0, self.max_scroll_y);
            }
        }
    }

    fn validate_first_value(&self) -> Result<Option<String>, &'static str> {
        let value = self.fields.first().map_or("", OVanBan::get_text);
        if self.purpose.is_battlefield_verification() {
            let value = value.trim();
            if value.is_empty() {
                return Err("Hãy nhập mã xác minh.");
            }
            let code = XacMinhChienTruong::validate_input(value).unwrap_or_else(|| value.to_owned());
            return Ok(Some(code));
        }
        if matches!(self.purpose, MucDichNhap::BuyCustomQty { .. })
            && parse_buy_quantity(value).is_none()
        {
            return Err("Nhập số lượng từ 1 đến 999.");
        }
        Ok(None)
    }

    fn submit(&mut self) -> ThaoTacNhap {
        let code = match self.validate_first_value() {
            Ok(code) => code,
            Err(error) => {
                self.validation_error = Some(error);
                return ThaoTacNhap::None;
            }
        };
        let mut values: Vec<String> = self.fields.iter().map(|f| f.get_text().to_string()).collect();
        if let Some(code) = code {
            values[0] = code;
        }
        self.is_show = false;
        ThaoTacNhap::Submitted {
            purpose: self.purpose.clone(),
            values,
        }
    }

    fn purchase_total(&self) -> Option<String> {
        let MucDichNhap::BuyCustomQty { unit_price, price_type, .. } = self.purpose else { return None };
        let quantity = self.fields.first().and_then(|field| parse_buy_quantity(field.get_text()));
        let currency = if price_type == 1 { "Ngọc" } else { "Vàng" };
        let amount = unit_price.saturating_mul(i64::from(quantity.unwrap_or(0)));
        Some(format!("Tổng giá: {} {currency}", crate::model::item::VatPham::dot_number(amount)))
    }

    pub fn paint(&mut self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, low_graphic: bool, w: i32, h: i32) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        GiaoDienNen::paint_dialog(g, assets, self.x, self.y, self.w, self.h, 0, low_graphic);
        let title = fonts.tahoma_7b_white.fit_width(&self.title, self.w - 48);
        GiaoDienNen::font_3d_white(g, fonts, &title, self.x + self.w / 2, self.y + 6, ALIGN_CENTER);

        g.set_clip(self.x + 4, self.y + 24, self.w - 8, self.h - 58);
        g.translate(0, -self.scroll_y);
        for i in 0..self.fields.len() {
            let label = self.labels.get(i).map(|s| s.as_str()).unwrap_or("");
            let base_y = self.fields[i].y;
            for (li, line) in fonts.tahoma_7_white.split_font_array(label, self.w - 20).iter().take(2).enumerate() {
                fonts.tahoma_7_white.draw_string(
                    g,
                    line,
                    self.x + 12,
                    base_y - 16 + li as i32 * 11,
                    ALIGN_LEFT,
                    false,
                );
            }
            self.fields[i].paint(g, fonts, assets, w, h);
        }
        g.end_clip();
        g.reset_trans();

        if let Some(error) = self.validation_error {
            GiaoDienNen::font_3d_white(g, fonts, error, self.x + self.w / 2, self.y + self.h - 48, ALIGN_CENTER);
        } else if let Some(total) = self.purchase_total() {
            GiaoDienNen::font_3d_white(g, fonts, &total, self.x + self.w / 2, self.y + 82, ALIGN_CENTER);
        }

        // OK & Close buttons
        let bx = self.x + self.w / 2;
        let by = self.y + self.h - 17;
        if assets.fra_button.img_frame.is_some() {
            assets.fra_button.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
        } else {
            g.set_color(-11777749);
            g.fill_round_rect(bx - 36, by - 11, 72, 22, 4, 4, false);
        }
        fonts.tahoma_7b_white.draw_string(g, &self.confirm_caption, bx, by - 5, ALIGN_CENTER, false);
        if assets.fra_close_menu.img_frame.is_some() {
            assets.fra_close_menu.draw_frame(0, self.x + self.w - 13, self.y + 10, 0, HCENTER | VCENTER, g);
        } else {
            fonts.tahoma_7b_red.draw_string(g, "x", self.x + self.w - 13, self.y + 5, ALIGN_CENTER, false);
        }
    }
}

impl Default for HopNhap {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_purchase_quantity_keeps_the_dialog_open() {
        let mut dialog = HopNhap::new();
        let purpose = MucDichNhap::BuyCustomQty { id_tab: 2, item_id: 41, unit_price: 150, price_type: 1 };
        dialog.open_single("Nhập số lượng", "Bình mẫu", true, purpose.clone(), 423, 383, 25);
        let fonts = BoPhongChu::load_all();
        for value in ["", "0", "-1", "1000", "99999999999"] {
            dialog.fields[0].set_text(value);
            assert_eq!(dialog.handle_key(5, &fonts), ThaoTacNhap::None);
            assert!(dialog.is_show && dialog.validation_error.is_some());
        }
        dialog.fields[0].set_text(" 999 ");
        assert_eq!(dialog.purchase_total().as_deref(), Some("Tổng giá: 149.850 Ngọc"));
        let (x, y) = (dialog.x + dialog.w / 2, dialog.y + dialog.h - 17);
        assert_eq!(dialog.handle_click(x, y), ThaoTacNhap::Submitted {
            purpose,
            values: vec![" 999 ".into()],
        });
        assert!(!dialog.is_show);
    }
}
