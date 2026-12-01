use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::frame_image::KhungAnh;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiNhanLenh {
    LoginScreen,
    ListIpServer,
    SelectChar,
    CreateChar,
    GameScreen,
    MsgDialog,
    Menu2,
    None,
}

#[derive(Clone)]
pub struct LenhGiaoDien {
    pub caption: String,
    pub index_menu: i32,
    pub sub_index: i32,
    pub player_target: Option<String>,
    pub store_seller_id: Option<i16>,
    pub inventory_target: Option<(i8, i32)>,
    pub bulk_sale_targets: Option<Vec<(i8, i32)>>,
    pub shop_item_target: Option<(i8, i8, i32)>,
    pub store_offer: Option<crate::model::item::MonBan>,
    pub pet_food_target: Option<crate::model::item::MonChoPetAn>,
    pub quest_target: Option<(i16, bool)>,
    pub point_target: Option<(i8, i8, i16)>,
    pub clan_target: Option<i32>,
    pub social_action: Option<crate::model::social::ThaoTacCongDong>,
    pub owner: NoiNhanLenh,
    pub is_select: bool,
    pub x_cmd: i32,
    pub y_cmd: i32,
    pub frame_cmd: i32,
    pub w_img_cmd: i32,
    pub h_img_cmd: i32,
    pub is_button_dai: bool,
    pub use_close_icon: bool,
    pub fra_caption: Option<KhungAnh>,
    pub n_frame_cap: i32,
    pub begin_frame_cap: i32,
    pub w_str: i32,
}

impl LenhGiaoDien {
    pub const W_BUTTON_CMD: i32 = 80;
    pub const H_BUTTON_CMD: i32 = 30;

    pub fn new(caption: &str, index_menu: i32, sub_index: i32, owner: NoiNhanLenh) -> Self {
        Self {
            caption: caption.to_string(),
            index_menu,
            sub_index,
            player_target: None,
            store_seller_id: None,
            inventory_target: None,
            bulk_sale_targets: None,
            shop_item_target: None,
            store_offer: None,
            pet_food_target: None,
            quest_target: None,
            point_target: None,
            clan_target: None,
            social_action: None,
            owner,
            is_select: false,
            x_cmd: -1,
            y_cmd: -1,
            frame_cmd: 0,
            w_img_cmd: 70,
            h_img_cmd: 24,
            is_button_dai: false,
            use_close_icon: false,
            fra_caption: None,
            n_frame_cap: 1,
            begin_frame_cap: 0,
            w_str: 0,
        }
    }

    pub fn set_pos(&mut self, x: i32, y: i32, use_fra_btn: bool, caption: &str) {
        self.caption = caption.to_string();
        self.x_cmd = x;
        self.y_cmd = y;
        if use_fra_btn {
            self.w_img_cmd = 80;
            self.h_img_cmd = 30;
        } else {
            self.w_img_cmd = 70;
            self.h_img_cmd = Self::H_BUTTON_CMD;
        }
    }

    pub fn set_pos_box_text(&mut self, x: i32, y: i32, caption: &str, w: i32, h: i32) {
        self.is_button_dai = true;
        self.caption = caption.to_string();
        self.x_cmd = x;
        self.y_cmd = y;
        self.w_img_cmd = w;
        self.h_img_cmd = h;
    }

    pub fn set_fra_caption(&mut self, fra: KhungAnh, n_frame: i32, begin_frame: i32, fonts: &BoPhongChu) {
        self.w_str = fonts.tahoma_7b_white.get_width(&self.caption);
        self.fra_caption = Some(fra);
        self.n_frame_cap = n_frame;
        self.begin_frame_cap = begin_frame;
    }

    pub fn is_pos_cmd(&self) -> bool {
        self.x_cmd > 0 && self.y_cmd > 0
    }

    pub fn hit_test_update(
        &mut self,
        px: i32,
        py: i32,
        is_down: bool,
        is_move: bool,
        is_select: bool,
    ) -> bool {
        if !self.is_pos_cmd() {
            return false;
        }
        let (rx, ry, rw, rh) = if self.is_button_dai {
            (self.x_cmd - 5, self.y_cmd - 5, self.w_img_cmd + 10, self.h_img_cmd + 10)
        } else {
            (
                self.x_cmd - self.w_img_cmd / 2 - 5,
                self.y_cmd - self.h_img_cmd / 2 - 5,
                self.w_img_cmd + 10,
                self.h_img_cmd + 10,
            )
        };
        let inside = px >= rx && px <= rx + rw && py >= ry && py <= ry + rh;
        if is_down || is_move {
            self.frame_cmd = if inside { 1 } else { 0 };
            if self.is_button_dai {
                self.is_select = inside;
            }
        } else {
            self.frame_cmd = 0;
            if self.is_button_dai {
                self.is_select = false;
            }
        }
        if is_select && inside {
            self.frame_cmd = 0;
            if self.is_button_dai {
                self.is_select = false;
            }
            return true;
        }
        false
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, low_graphic: bool, is_touch: bool) {
        if !self.is_pos_cmd() {
            return;
        }
        if self.use_close_icon {
            assets
                .fra_close_menu
                .draw_frame(self.frame_cmd, self.x_cmd, self.y_cmd, 0, HCENTER | VCENTER, g);
            return;
        }
        self.paint_button(g, assets, self.x_cmd, self.y_cmd, low_graphic, is_touch);
        self.paint_caption_image(g, fonts, self.x_cmd, self.y_cmd - 6, ALIGN_CENTER);
    }

    pub fn paint_button(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        low_graphic: bool,
        is_touch: bool,
    ) {
        if is_touch && !self.is_button_dai {
            assets
                .fra_button
                .draw_frame(self.frame_cmd, x, y, 0, HCENTER | VCENTER, g);
        } else if !self.is_button_dai {
            GiaoDienNen::paint_dialog(
                g,
                assets,
                x - Self::W_BUTTON_CMD / 2,
                y - Self::H_BUTTON_CMD / 2,
                Self::W_BUTTON_CMD,
                Self::H_BUTTON_CMD,
                if self.is_select { 1 } else { 2 },
                low_graphic,
            );
        } else {
            GiaoDienNen::paint_dialog(
                g,
                assets,
                x,
                y,
                self.w_img_cmd,
                self.h_img_cmd,
                if self.is_select { 1 } else { 2 },
                low_graphic,
            );
        }
    }

    pub fn paint_caption_image(&self, g: &mut DoHoa, fonts: &BoPhongChu, x: i32, y: i32, align: i32) {
        let mut n4 = 0;
        if let Some(ref fra) = self.fra_caption {
            if align == ALIGN_CENTER {
                n4 = fra.frame_width / 2;
            } else if align == ALIGN_LEFT {
                n4 = fra.frame_width + 6;
            }
        }
        if !self.is_button_dai {
            GiaoDienNen::font_3d_color(g, fonts, &self.caption, x + n4, y, align, 0);
        } else {
            GiaoDienNen::font_3d_color(
                g,
                fonts,
                &self.caption,
                x + n4 + self.w_img_cmd / 2,
                y + self.h_img_cmd / 2 + 1,
                align,
                0,
            );
        }
    }

    pub fn paint_caption_image_menu(&self, g: &mut DoHoa, fonts: &BoPhongChu, x: i32, y: i32, align: i32) {
        if let Some(ref fra) = self.fra_caption {
            let nf = self.n_frame_cap.max(1);
            let f = (self.begin_frame_cap % fra.n_frame.max(1)).max(0);
            let _ = nf;
            let text_w = fonts.tahoma_7b_white.get_width(&self.caption);
            let icon_x = if align == ALIGN_CENTER {
                x - text_w / 2 - fra.frame_width / 2 - 4
            } else {
                x + fra.frame_width / 2
            };
            fra.draw_frame(f, icon_x, y + 6, 0, HCENTER | VCENTER, g);
            let text_x = if align == ALIGN_CENTER {
                x + fra.frame_width / 2
            } else {
                x + fra.frame_width + 6
            };
            GiaoDienNen::font_3d_color_and_color(g, fonts, &self.caption, text_x, y, align, 7, 0);
        } else {
            GiaoDienNen::font_3d_color_and_color(g, fonts, &self.caption, x, y, align, 7, 0);
        }
    }

    pub fn paint_image(&self, g: &mut DoHoa, x: i32, y: i32, anchor: i32) {
        if let Some(ref fra) = self.fra_caption {
            let f = if self.begin_frame_cap + self.frame_cmd == 1 { 1 } else { 0 };
            let f = if f >= fra.n_frame { 0 } else { f };
            fra.draw_frame(f, x, y + fra.frame_height / 2, 0, anchor, g);
        }
    }
}
