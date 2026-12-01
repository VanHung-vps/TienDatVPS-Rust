use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, TOP, VCENTER};
use crate::clib::m_image::Anh;
use crate::clib::session_me::PhienMang;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{DoiTuongGame, KhoAnhGame, AC_FIRE, AC_MOVE, DIR_DOWN};
use crate::map::background::NenMap;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::text_vn::ChuGiaoDien;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};

/// Exact port of `GameScreen.SelectCharScreen`.
pub struct ManChonNhanVat {
    pub w_rect_char: i32,
    pub h_rect_char: i32,
    pub select_char: i32,
    pub w_center: i32,
    pub vec_select_char: Vec<DoiTuongGame>,
    pub m_shadow: [[i32; 2]; 3],
    pub is_select: bool,
    pub is_send: bool,
    pub id_char: i32,
    pub time_select: i32,
    pub cmd_exit: LenhGiaoDien,
    pub name_server_banner: String,
    pub time_name_map: i32,
}

impl ManChonNhanVat {
    pub fn new(w: i32, h: i32, is_touch: bool, assets: &TaiNguyenGiaoDien, text: &ChuGiaoDien) -> Self {
        let w_rect = 50;
        let w_center = (w - w_rect * 3) / 4;
        let mut cmd_exit = LenhGiaoDien::new(text.exit, 1, 0, NoiNhanLenh::SelectChar);
        if is_touch {
            cmd_exit.set_pos(
                assets.fra_back.frame_width / 2,
                h - assets.fra_back.frame_height / 2,
                true,
                text.exit,
            );
        }
        let mut sc = Self {
            w_rect_char: w_rect,
            h_rect_char: 80,
            select_char: 0,
            w_center,
            vec_select_char: Vec::new(),
            m_shadow: [[0; 2]; 3],
            is_select: false,
            is_send: false,
            id_char: -1,
            time_select: 0,
            cmd_exit,
            name_server_banner: String::new(),
            time_name_map: 80,
        };
        sc.recompute_slots(w, h);
        sc
    }

    pub fn recompute_slots(&mut self, w: i32, h: i32) {
        let hw = w / 2;
        for i in 0..3 {
            let nx = hw - 80 + (i as i32) * 80;
            let ny = h - 60 - (i as i32 % 2) * 25;
            if let Some(ch) = self.vec_select_char.get_mut(i) {
                ch.x = nx;
                ch.y = ny;
            }
            self.m_shadow[i] = [nx, ny];
        }
    }

    pub fn set_pos_paint(&mut self, chars: Vec<DoiTuongGame>, w: i32, h: i32) {
        self.vec_select_char = chars;
        self.is_select = false;
        self.is_send = false;
        self.time_select = 0;
        self.time_name_map = 80;
        self.recompute_slots(w, h);
    }

    pub fn start_select(&mut self) -> ThaoTacChonNick {
        if (self.select_char as usize) >= self.vec_select_char.len() {
            ThaoTacChonNick::OpenCreate(self.select_char as i8)
        } else {
            self.is_select = true;
            self.time_select = 1;
            let ch = &mut self.vec_select_char[self.select_char as usize];
            ch.action = AC_FIRE;
            ch.f = 0;
            ch.splash_timer = 0;
            ch.direction = DIR_DOWN;
            ThaoTacChonNick::Selecting
        }
    }

    pub fn update(&mut self, w: i32) -> Option<i32> {
        let _ = w;
        if self.time_name_map > 0 {
            self.time_name_map -= 1;
        }
        if self.time_select > 0 {
            self.time_select += 1;
            if self.time_select == 18 {
                if let Some(ch) = self.vec_select_char.get_mut(self.select_char as usize) {
                    ch.f = 0;
                    ch.action = AC_MOVE;
                }
            }
        }
        let mut triggered_char_id = None;
        for (i, ch) in self.vec_select_char.iter_mut().enumerate() {
            if ch.action == AC_FIRE {
                ch.update_action_person();
            } else if ch.action == AC_MOVE {
                ch.f += 1;
                if ch.f >= crate::game_objects::main_object::A_MOVE.len() {
                    ch.f = 0;
                }
                ch.frame = crate::game_objects::main_object::A_MOVE[ch.f];
                if self.is_select && !self.is_send && i == self.select_char as usize {
                    self.id_char = ch.id;
                    self.is_send = true;
                    triggered_char_id = Some(ch.id);
                }
            } else {
                ch.update_action_person();
            }
            ch.update_eye();
        }
        triggered_char_id
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        bg: &mut NenMap,
        logo: Option<&Anh>,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        text: &ChuGiaoDien,
        server_name: &str,
        w: i32,
        h: i32,
        game_tick: i32,
        low_graphic: bool,
    ) {
        let hw = w / 2;
        let hh = h / 2;
        bg.paint(g, w, h);
        if let Some(lg) = logo {
            g.draw_image(lg, hw, hh - 60, HCENTER | VCENTER, false);
        }
        bg.paint_cloud_on_logo(g);
        if self.time_name_map > 0 {
            let nw = fonts.tahoma_7b_white.get_width(server_name);
            GiaoDienNen::paint_dialog(g, assets, hw - nw / 2 - 10, 4, nw + 20, 20, 12, low_graphic);
            fonts.tahoma_7b_white.draw_string(g, server_name, hw, 8, ALIGN_CENTER, false);
        }
        bg.paint_floating_platform(g);
        bg.paint_static_cloud(g, h);

        for i in 0..3 {
            if let Some(ch) = self.vec_select_char.get(i) {
                ch.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, -1, false, None);
                let lv_str = format!("{}{}", text.level, ch.lv);
                fonts.tahoma_7b_black.draw_string(
                    g,
                    &lv_str,
                    ch.x,
                    ch.y - ch.h_one - 10,
                    ALIGN_CENTER,
                    false,
                );
                let name_y = ch.y - ch.h_one;
                GiaoDienNen::font_border_color(g, fonts, &ch.name, ch.x, name_y - 24, ALIGN_CENTER, 0);
                if let Some(ref clan) = ch.my_clan {
                    if let Some(img) = world_imgs.get_clan_icon(clan.id_icon, session).cloned() {
                        let n4 = (fonts.tahoma_7b_white.get_width(&clan.short_name) + 11) / 2;
                        g.draw_image(&img, ch.x - n4 + 6, name_y - 32, HCENTER | VCENTER, false);
                        fonts.tahoma_7b_white.draw_string(
                            g,
                            &clan.short_name,
                            ch.x - n4 + 15,
                            name_y - 38,
                            0,
                            false,
                        );
                    }
                }
            } else {
                GiaoDienNen::font_border_color(
                    g,
                    fonts,
                    text.create_char,
                    self.m_shadow[i][0],
                    self.m_shadow[i][1] - 24,
                    ALIGN_CENTER,
                    0,
                );
            }
        }

        if !self.is_select {
            // Paint exit button using fra_back
            assets.fra_back.draw_frame(
                self.cmd_exit.frame_cmd,
                self.cmd_exit.x_cmd,
                self.cmd_exit.y_cmd,
                0,
                HCENTER | VCENTER,
                g,
            );
            fonts.tahoma_7b_white.draw_string(
                g,
                &self.cmd_exit.caption,
                self.cmd_exit.x_cmd,
                self.cmd_exit.y_cmd - 6,
                ALIGN_CENTER,
                true,
            );
        }
        if let Some(ref p18) = assets.img_18_plus {
            g.draw_image(p18, 0, 0, TOP | 4, false);
        }
    }
}

pub enum ThaoTacChonNick {
    Selecting,
    OpenCreate(i8),
}
