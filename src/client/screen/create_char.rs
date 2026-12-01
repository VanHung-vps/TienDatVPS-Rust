use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, TOP, TRANS_ROT270, TRANS_ROT90, VCENTER};
use crate::clib::session_me::PhienMang;
use crate::clib::t_field::OVanBan;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{DoiTuongGame, KhoAnhGame, AC_FIRE, AC_MOVE, AC_STAND, CAT_PLAYER, DIR_DOWN};
use crate::map::background::NenMap;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::camera::MayQuay;
use crate::model::cres::random_int;
use crate::model::text_vn::ChuGiaoDien;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};

/// Exact port of `GameScreen.CreateChar`.
pub struct ManTaoNhanVat {
    pub w_rect_char: i32,
    pub h_rect_char: i32,
    pub tf_name_char: OVanBan,
    pub vec_default_char: Vec<DoiTuongGame>,
    pub time_change_class: i32,
    pub f_focus: i32,
    pub select_class: i32,
    pub index_char: i32,
    pub slot_index: i8,
    pub num_hair: i16,
    pub num_eye: i16,
    pub camera_sub: MayQuay,
    pub vec_cmd: Vec<LenhGiaoDien>,
    pub cmd_create: LenhGiaoDien,
    pub cmd_back: LenhGiaoDien,
}

impl ManTaoNhanVat {
    pub fn resize(&mut self, w: i32, h: i32, h_command: i32, is_touch: bool) {
        let (hw, hh) = (w / 2, h / 2);
        self.tf_name_char.x = hw - self.w_rect_char / 2 + self.w_rect_char / 5 - 25;
        self.tf_name_char.y = hh - self.h_rect_char / 2 + self.h_rect_char / 2 + 10;
        if is_touch {
            let dx = (LenhGiaoDien::W_BUTTON_CMD / 2).max(self.w_rect_char / 4);
            self.cmd_create.x_cmd = hw - dx;
            self.cmd_create.y_cmd = hh + self.h_rect_char / 2 + 4;
            self.cmd_back.x_cmd = hw + dx;
            self.cmd_back.y_cmd = self.cmd_create.y_cmd;
        }
        for (i, command) in self.vec_cmd.iter_mut().enumerate() {
            command.x_cmd = hw - self.w_rect_char / 2 + self.w_rect_char / 3 * 2;
            command.y_cmd = hh - self.h_rect_char / 2 - h_command / 2
                + self.h_rect_char / 5 * (i as i32 + 1) + 5;
        }
    }

    pub fn new(w: i32, h: i32, is_touch: bool, slot_index: i8, h_command: i32, text: &ChuGiaoDien) -> Self {
        let hw = w / 2;
        let hh = h / 2;
        let (w_rect_char, h_rect_char) = if is_touch { (200, 182) } else { (180, 160) };

        let mut vec_default_char = Vec::with_capacity(4);
        for n in 0..4i16 {
            let mut ch = DoiTuongGame::new_player(n as i32, CAT_PLAYER, "", 0, 0);
            ch.clazz = n as i8;
            ch.leg = n;
            ch.body = n;
            ch.hat = -1;
            ch.head = 0;
            ch.hair = n;
            ch.eye = 8 + n;
            ch.eye_main = 8 + n;
            ch.direction = DIR_DOWN;
            ch.wing = -1;
            ch.x = w_rect_char / 5 + (n as i32) * w_rect_char / 4;
            ch.y = h_rect_char / 5 * 2;
            ch.weapon_type = 0;
            vec_default_char.push(ch);
        }

        let index_char = random_int(4).clamp(0, 3);
        let mut camera_sub = MayQuay::new();
        camera_sub.set_all(4 * w_rect_char / 4, 0, index_char * w_rect_char / 4, 0);

        let mut tf_name_char = OVanBan::new(
            hw - w_rect_char / 2 + w_rect_char / 5 - 25,
            hh - h_rect_char / 2 + h_rect_char / 2 + 10,
            60,
            0,
            is_touch,
        );
        tf_name_char.set_focus(true);

        let mut cmd_create = LenhGiaoDien::new(text.create, 0, 0, NoiNhanLenh::CreateChar);
        let mut cmd_back = LenhGiaoDien::new(text.back, 1, 0, NoiNhanLenh::CreateChar);
        if is_touch {
            let dx = (LenhGiaoDien::W_BUTTON_CMD / 2).max(w_rect_char / 4);
            cmd_create.set_pos(hw - dx, hh + h_rect_char / 2 + 4, false, text.create);
            cmd_back.set_pos(hw + dx, hh + h_rect_char / 2 + 4, false, text.back);
        }

        let cur = &vec_default_char[index_char as usize];
        let mut cmds = vec![
            LenhGiaoDien::new(text.m_class[index_char as usize], 10, 0, NoiNhanLenh::CreateChar),
            LenhGiaoDien::new(
                text.m_create_char_hair[(index_char / 2) as usize][(cur.hair % 2) as usize],
                11,
                0,
                NoiNhanLenh::CreateChar,
            ),
            LenhGiaoDien::new(
                text.m_create_char_eye_face[0][((cur.eye_main - 8).clamp(0, 3)) as usize],
                12,
                0,
                NoiNhanLenh::CreateChar,
            ),
            LenhGiaoDien::new(
                text.m_create_char_eye_face[1][(cur.head.clamp(0, 1)) as usize],
                13,
                0,
                NoiNhanLenh::CreateChar,
            ),
        ];

        let n3 = hw - w_rect_char / 2;
        let n4 = hh - h_rect_char / 2 - h_command / 2;
        for (i, c) in cmds.iter_mut().enumerate() {
            let cap = c.caption.clone();
            c.set_pos(n3 + w_rect_char / 3 * 2, n4 + h_rect_char / 5 * (i as i32 + 1) + 5, false, &cap);
            c.w_img_cmd = 60;
            c.h_img_cmd = 19;
        }

        let mut sc = Self {
            w_rect_char,
            h_rect_char,
            tf_name_char,
            vec_default_char,
            time_change_class: 0,
            f_focus: 0,
            select_class: 0,
            index_char,
            slot_index,
            num_hair: 2,
            num_eye: 2,
            camera_sub,
            vec_cmd: cmds,
            cmd_create,
            cmd_back,
        };
        sc.sync_labels(text);
        sc
    }

    pub fn sync_labels(&mut self, text: &ChuGiaoDien) {
        let idx = self.index_char.clamp(0, 3) as usize;
        let ch = &self.vec_default_char[idx];
        self.vec_cmd[0].caption = text.m_class[idx].to_string();
        self.vec_cmd[1].caption =
            text.m_create_char_hair[idx / 2][(ch.hair % self.num_hair) as usize].to_string();
        self.vec_cmd[2].caption =
            text.m_create_char_eye_face[0][((ch.eye_main - 8).clamp(0, 3)) as usize].to_string();
        self.vec_cmd[3].caption =
            text.m_create_char_eye_face[1][(ch.head.clamp(0, 1)) as usize].to_string();
    }

    pub fn edit_char(&mut self, delta: i32, text: &ChuGiaoDien) {
        let idx = self.index_char.clamp(0, 3) as usize;
        let ch = &mut self.vec_default_char[idx];
        match self.select_class {
            1 => {
                let base = (self.index_char / self.num_hair as i32) * self.num_hair as i32;
                let mut offset = ch.hair as i32 - base + delta;
                if offset < 0 {
                    offset = self.num_hair as i32 - 1;
                } else if offset >= self.num_hair as i32 {
                    offset = 0;
                }
                ch.hair = (base + offset) as i16;
                self.vec_cmd[1].caption =
                    text.m_create_char_hair[idx / 2][(ch.hair % self.num_hair) as usize].to_string();
            }
            2 => {
                let base = 8 + (self.index_char / self.num_eye as i32) * self.num_eye as i32;
                let mut offset = ch.eye_main as i32 - base + delta;
                if offset < 0 {
                    offset = self.num_eye as i32 - 1;
                } else if offset >= self.num_eye as i32 {
                    offset = 0;
                }
                ch.eye = (base + offset) as i16;
                ch.eye_main = ch.eye;
                self.vec_cmd[2].caption =
                    text.m_create_char_eye_face[0][((ch.eye - 8).clamp(0, 3)) as usize].to_string();
            }
            3 => {
                ch.head = if ch.head == 0 { 1 } else { 0 };
                self.vec_cmd[3].caption =
                    text.m_create_char_eye_face[1][(ch.head.clamp(0, 1)) as usize].to_string();
            }
            _ => {}
        }
    }

    pub fn next_class(&mut self, delta: i32, text: &ChuGiaoDien) {
        self.select_class = 0;
        self.index_char += delta;
        self.time_change_class = 0;
        if self.index_char > 3 {
            self.camera_sub.x_cam = -self.w_rect_char / 4;
            self.index_char = 0;
        } else if self.index_char < 0 {
            self.camera_sub.x_cam = 4 * self.w_rect_char / 4;
            self.index_char = 3;
        }
        self.camera_sub.x_to = self.index_char * self.w_rect_char / 4;
        let idx = self.index_char as usize;
        let ch = &self.vec_default_char[idx];
        self.vec_cmd[0].caption = text.m_class[idx].to_string();
        self.vec_cmd[1].caption =
            text.m_create_char_hair[idx / 2][(ch.hair % self.num_hair) as usize].to_string();
        self.vec_cmd[2].caption =
            text.m_create_char_eye_face[0][((ch.eye_main - 8).clamp(0, 3)) as usize].to_string();
        self.vec_cmd[3].caption =
            text.m_create_char_eye_face[1][(ch.head.clamp(0, 1)) as usize].to_string();
    }

    pub fn update(&mut self, fonts: &BoPhongChu) {
        let idx = self.index_char.clamp(0, 3) as usize;
        if self.time_change_class == 0 {
            self.vec_default_char[idx].direction = DIR_DOWN;
            self.vec_default_char[idx].action = AC_STAND;
        } else if self.time_change_class == 10 || self.time_change_class == 30 {
            self.vec_default_char[idx].action = AC_FIRE;
            self.vec_default_char[idx].f = 0;
            self.vec_default_char[idx].splash_timer = 0;
        } else if self.time_change_class == 50 {
            self.vec_default_char[idx].action = AC_MOVE;
            self.vec_default_char[idx].f = 0;
        } else if self.time_change_class > 80 {
            self.time_change_class = 1;
            self.vec_default_char[idx].action = AC_STAND;
            self.vec_default_char[idx].f = 0;
            self.vec_default_char[idx].direction = (self.vec_default_char[idx].direction + 1) % 4;
        }
        self.vec_default_char[idx].update_action_person();
        self.time_change_class += 1;
        self.tf_name_char.update(fonts);
        self.f_focus += 1;
        // Double camera update matching CreateChar.java:292-293
        self.camera_sub.update_camera();
        self.camera_sub.update_camera();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        bg: &mut NenMap,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        text: &ChuGiaoDien,
        w: i32,
        h: i32,
        h_command: i32,
        game_tick: i32,
        low_graphic: bool,
        is_touch: bool,
    ) {
        let hw = w / 2;
        let hh = h / 2;
        bg.paint(g, w, h);

        let rx = hw - self.w_rect_char / 2;
        let ry = hh - self.h_rect_char / 2 - h_command / 2;
        GiaoDienNen::paint_tab_new(g, assets, rx, ry, self.w_rect_char, self.h_rect_char, true, 0, low_graphic);
        g.translate(rx, ry);

        for (n, label) in text.text_create_char.iter().enumerate() {
            fonts.tahoma_7b_black.draw_string(
                g,
                label,
                self.w_rect_char / 3 * 2,
                self.h_rect_char / 5 * (n as i32) + self.h_rect_char / 10,
                ALIGN_CENTER,
                false,
            );
        }

        if !is_touch {
            let ch = &self.vec_default_char[self.index_char.clamp(0, 3) as usize];
            GiaoDienNen::font_border_color(g, fonts, text.m_class[self.index_char as usize], self.w_rect_char / 3 * 2, self.h_rect_char / 5, ALIGN_CENTER, 2);
            GiaoDienNen::font_border_color(g, fonts, text.m_create_char_hair[self.index_char as usize / 2][(ch.hair % self.num_hair) as usize], self.w_rect_char / 3 * 2, self.h_rect_char / 5 * 2, ALIGN_CENTER, 2);
            GiaoDienNen::font_border_color(g, fonts, text.m_create_char_eye_face[0][((ch.eye_main - 8).clamp(0, 3)) as usize], self.w_rect_char / 3 * 2, self.h_rect_char / 5 * 3, ALIGN_CENTER, 2);
            GiaoDienNen::font_border_color(g, fonts, text.m_create_char_eye_face[1][(ch.head.clamp(0, 1)) as usize], self.w_rect_char / 3 * 2, self.h_rect_char / 5 * 4, ALIGN_CENTER, 2);
            if let Some(ref foc) = assets.img_focus {
                let off = (self.f_focus / 2) % 4;
                g.draw_region(foc, 0, 0, 11, 9, TRANS_ROT90, self.w_rect_char / 3 * 2 - 35 - off, self.h_rect_char / 5 * (self.select_class + 1) + 4, HCENTER | VCENTER, false);
                g.draw_region(foc, 0, 0, 11, 9, TRANS_ROT270, self.w_rect_char / 3 * 2 + 35 + off, self.h_rect_char / 5 * (self.select_class + 1) + 4, HCENTER | VCENTER, false);
            }
        }

        fonts.tahoma_7_black.draw_string(
            g,
            text.name_player,
            self.w_rect_char / 5 + 4,
            self.h_rect_char / 2 + 5,
            ALIGN_CENTER,
            false,
        );

        g.set_clip(8, 2, self.w_rect_char / 5 * 2 - 12, self.h_rect_char - 4);
        g.translate(-self.camera_sub.x_cam, 0);
        for (n, ch) in self.vec_default_char.iter().enumerate() {
            if n == 0 {
                ch.paint_show_player(
                    g,
                    assets,
                    parts,
                    session,
                    ch.x + self.w_rect_char / 4 * 4,
                    ch.y,
                    ch.direction,
                    game_tick,
                );
            }
            if n == 3 {
                ch.paint_show_player(
                    g,
                    assets,
                    parts,
                    session,
                    ch.x - self.w_rect_char / 4 * 4,
                    ch.y,
                    ch.direction,
                    game_tick,
                );
            }
            ch.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, -1, false, None);
        }

        g.end_clip();
        g.reset_trans();

        for c in &self.vec_cmd {
            assets.fra_button2.draw_frame(c.frame_cmd, c.x_cmd, c.y_cmd, 0, HCENTER | VCENTER, g);
            fonts.tahoma_7b_white.draw_string(g, &c.caption, c.x_cmd, c.y_cmd - 6, ALIGN_CENTER, true);
        }

        self.tf_name_char.paint(g, fonts, assets, w, h);

        if is_touch {
            self.cmd_create.paint(g, assets, fonts, low_graphic, is_touch);
            self.cmd_back.paint(g, assets, fonts, low_graphic, is_touch);
        }
        if let Some(ref p18) = assets.img_18_plus {
            g.draw_image(p18, 0, 0, TOP | 4, false);
        }
    }
}
