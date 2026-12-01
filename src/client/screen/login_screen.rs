use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::clib::m_image::Anh;
use crate::clib::m_system::HeThong;
use crate::clib::rms::{load_credentials, save_credentials};
use crate::clib::t_field::{OVanBan, INPUT_TYPE_PASSWORD};
use crate::map::background::NenMap;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::text_vn::ChuGiaoDien;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};

pub const VERSION_STR: &str = "4.0.3";

pub struct ManDangNhap {
    pub section: i32,
    pub hpaint: i32,
    pub hitem: i32,
    pub h_border: i32,
    pub w_border: i32,
    pub y_border: i32,
    pub y_login_box: i32,
    pub w_box_text: i32,
    pub h_box_text: i32,
    pub is_auto_login: bool,
    pub is_paint_hotline: bool,
    pub index_info_login: i8,
    pub logo: Option<Anh>,
    pub tf_username: OVanBan,
    pub tf_password: OVanBan,
    pub username: String,
    pub password: String,
    pub user_sv: String,
    pub cmd_login: LenhGiaoDien,
    pub cmd_quick_play: LenhGiaoDien,
    pub cmd_new_play: LenhGiaoDien,
    pub cmd_play: LenhGiaoDien,
    pub cmd_user_account: LenhGiaoDien,
    pub cmd_choose_server: LenhGiaoDien,
    pub cmd_ok: LenhGiaoDien,
    pub cmd_sub_menu: LenhGiaoDien,
    pub cmd_change_password: LenhGiaoDien,
    pub cmd_thoat: LenhGiaoDien,
    pub left: Option<LenhGiaoDien>,
    pub center: Option<LenhGiaoDien>,
    pub right: Option<LenhGiaoDien>,
}

impl ManDangNhap {
    pub fn new(
        w: i32,
        h: i32,
        is_touch: bool,
        sys: &HeThong,
        index_server: i32,
        lang_server: &[i32],
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) -> Self {
        let hw = w / 2;
        let hh = h / 2;
        let mut hpaint = if h < 240 { 10 } else { 0 };
        let mut y_border = hh - 30 + hpaint;
        if h - y_border < 160 {
            y_border = h - 160 + hpaint + 20;
        }
        let (mut w_border, hitem, y_login_box) = if is_touch {
            (hw + 40, 10, hh - 50)
        } else {
            (w / 2, 10, 0)
        };
        if w_border < 130 {
            w_border = 130 + hw / 2;
        }
        let mut is_paint_hotline = !sys.is_indo_sv && !sys.is_usa_server;
        if lang_server.get(index_server as usize).copied().unwrap_or(0) != 0 {
            is_paint_hotline = false;
        }

        let (mut tf_username, mut tf_password) = if is_touch {
            let u = OVanBan::new(hw - w_border / 2 + 15, y_login_box + hitem + hitem / 2, w_border - 30, 0, is_touch);
            let p = OVanBan::new(
                hw - w_border / 2 + 15,
                y_login_box + hitem * 2 + hitem / 2 + u.height,
                w_border - 30,
                40,
                is_touch,
            );
            (u, p)
        } else {
            let u = OVanBan::new(hw - w_border / 2 + 15, y_border + hitem + hitem / 2, w_border - 30, 0, is_touch);
            let p = OVanBan::new(
                hw - w_border / 2 + 15,
                y_border + hitem * 2 + hitem / 2 + u.height,
                w_border - 30,
                0,
                is_touch,
            );
            (u, p)
        };
        tf_username.set_string_null(text.username);
        tf_password.set_string_null(text.password);
        tf_password.set_input_type(INPUT_TYPE_PASSWORD);
        if !is_touch {
            tf_username.set_focus(true);
        }

        let sv_name = sys
            .list_server
            .get(index_server as usize)
            .map(|s| s.name.as_str())
            .unwrap_or("Server");

        if h < 240 {
            hpaint = -15;
        }
        let mut s = Self {
            section: 0,
            hpaint,
            hitem,
            h_border: 0,
            w_border,
            y_border,
            y_login_box,
            w_box_text: 160,
            h_box_text: 25,
            is_auto_login: true,
            is_paint_hotline,
            index_info_login: if w < 200 || h < 200 { 2 } else { 1 },
            logo: Anh::create_image("/interface/logo.png"),
            tf_username,
            tf_password,
            username: String::new(),
            password: String::new(),
            user_sv: String::new(),
            cmd_login: LenhGiaoDien::new(text.choi_daco_tk, 0, 0, NoiNhanLenh::LoginScreen),
            cmd_quick_play: LenhGiaoDien::new(text.choimoi, 1, 0, NoiNhanLenh::LoginScreen),
            cmd_new_play: LenhGiaoDien::new(text.choimoi, 1, 0, NoiNhanLenh::LoginScreen),
            cmd_play: LenhGiaoDien::new(text.choi_daco_tk, 4, 0, NoiNhanLenh::LoginScreen),
            cmd_user_account: LenhGiaoDien::new(text.daco_tk, 5, 0, NoiNhanLenh::LoginScreen),
            cmd_choose_server: LenhGiaoDien::new(
                &format!("{}: {sv_name}", text.maychu),
                6,
                0,
                NoiNhanLenh::LoginScreen,
            ),
            cmd_ok: LenhGiaoDien::new("OK", 2, 0, NoiNhanLenh::LoginScreen),
            cmd_sub_menu: LenhGiaoDien::new(text.menu, 3, 0, NoiNhanLenh::LoginScreen),
            cmd_change_password: LenhGiaoDien::new(text.quenpass, 7, 0, NoiNhanLenh::LoginScreen),
            cmd_thoat: LenhGiaoDien::new(&format!("{} Game", text.exit), -1, 0, NoiNhanLenh::LoginScreen),
            left: None,
            center: None,
            right: None,
        };
        s.set_height_border(w, h, is_touch, assets, fonts);
        s.set_screen(h, is_touch);
        s
    }

    pub fn set_logo_for_lang(&mut self, is_vn: bool, is_ip_truc_tiep: bool) {
        let path = match (is_vn, is_ip_truc_tiep) {
            (false, true) => "/interface/logoeip.png",
            (false, false) => "/interface/logoe.png",
            (true, true) => "/interface/logoip.png",
            (true, false) => "/interface/logo.png",
        };
        self.logo = Anh::create_image(path).or_else(|| Anh::create_image("/interface/logo.png"));
    }

    pub fn set_caption_cmd(&mut self, text: &ChuGiaoDien, sys: &HeThong, index_server: i32) {
        self.tf_username.set_string_null(text.username);
        self.tf_password.set_string_null(text.password);
        self.cmd_login.caption = text.choi_daco_tk.to_string();
        self.cmd_quick_play.caption = text.choimoi.to_string();
        self.cmd_new_play.caption = text.choimoi.to_string();
        self.cmd_play.caption = text.choi_daco_tk.to_string();
        self.cmd_ok.caption = "OK".to_string();
        self.cmd_thoat.caption = text.exit.to_string();
        self.cmd_change_password.caption = text.quenpass.to_string();
        self.set_cmd_cap(text, sys, index_server, true);
    }

    pub fn set_height_border(
        &mut self,
        w: i32,
        h: i32,
        is_touch: bool,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
    ) {
        self.h_border = self.tf_username.height * 2 + self.hitem * 4;
        if is_touch {
            self.h_border += LenhGiaoDien::H_BUTTON_CMD + 3;
        } else {
            self.h_border += (h / 2) / 8;
        }
        self.set_pos_cmd(w, h, is_touch, assets, fonts);
    }

    pub fn set_pos_cmd(
        &mut self,
        w: i32,
        h: i32,
        is_touch: bool,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
    ) {
        let hw = w / 2;
        let mut n2 = self.y_border + self.h_border - LenhGiaoDien::H_BUTTON_CMD / 2 - self.hitem;
        if n2 + LenhGiaoDien::H_BUTTON_CMD / 2 > h {
            n2 = h - LenhGiaoDien::H_BUTTON_CMD / 2;
        }
        let mut n = self.y_login_box + self.h_border - LenhGiaoDien::H_BUTTON_CMD / 2 - self.hitem;
        if n + LenhGiaoDien::H_BUTTON_CMD / 2 > h {
            n = h - LenhGiaoDien::H_BUTTON_CMD / 2;
        }
        self.w_box_text = if is_touch { 160 } else { 140 };
        self.h_box_text = 25;

        if is_touch {
            let cap_ok = self.cmd_ok.caption.clone();
            self.cmd_ok.set_pos(hw - LenhGiaoDien::W_BUTTON_CMD / 2 - 5, n, false, &cap_ok);

            let nx = self.tf_password.x + self.tf_password.width - assets.fra_forget_pass.frame_width / 2 - 10;
            let cap_fg = self.cmd_change_password.caption.clone();
            self.cmd_change_password.set_pos(nx, n - 37, false, &cap_fg);
            self.cmd_change_password.set_fra_caption(assets.fra_forget_pass.clone(), 2, 0, fonts);

            let cap_np = self.cmd_new_play.caption.clone();
            self.cmd_new_play.set_pos(hw + LenhGiaoDien::W_BUTTON_CMD / 2 + 5, n, false, &cap_np);

            let cap_p = self.cmd_play.caption.clone();
            self.cmd_play.set_pos_box_text(hw - self.w_box_text / 2, n2 - 80, &cap_p, self.w_box_text, self.h_box_text);
            let cap_l = self.cmd_login.caption.clone();
            self.cmd_login.set_pos_box_text(hw - self.w_box_text / 2, n2 - 80, &cap_l, self.w_box_text, self.h_box_text);
            let cap_q = self.cmd_quick_play.caption.clone();
            self.cmd_quick_play.set_pos_box_text(hw - self.w_box_text / 2, n2 - 80, &cap_q, self.w_box_text, self.h_box_text);
            let cap_ua = self.cmd_user_account.caption.clone();
            self.cmd_user_account.set_pos_box_text(hw - self.w_box_text / 2, n2 - 45, &cap_ua, self.w_box_text, self.h_box_text);
            let cap_cs = self.cmd_choose_server.caption.clone();
            self.cmd_choose_server.set_pos_box_text(hw - self.w_box_text / 2, n2 - 10, &cap_cs, self.w_box_text, self.h_box_text);
        } else {
            let cap_ua = self.cmd_user_account.caption.clone();
            self.cmd_user_account.set_pos_box_text(hw - self.w_box_text / 2, n2 - 60, &cap_ua, self.w_box_text, self.h_box_text);
            let cap_cs = self.cmd_choose_server.caption.clone();
            self.cmd_choose_server.set_pos_box_text(hw - self.w_box_text / 2, n2 - 20, &cap_cs, self.w_box_text, self.h_box_text);
        }
    }

    pub fn set_screen(&mut self, h: i32, is_touch: bool) {
        match self.section {
            0 => {
                if h < 240 {
                    self.hpaint = 10;
                }
                self.tf_username.set_focus(false);
                self.tf_password.set_focus(false);
                self.left = if !is_touch { Some(self.cmd_sub_menu.clone()) } else { None };
                if !self.tf_username.get_text().is_empty() {
                    self.center = Some(self.cmd_login.clone());
                } else if !self.username.is_empty() {
                    self.center = Some(self.cmd_play.clone());
                } else {
                    self.center = Some(self.cmd_quick_play.clone());
                }
            }
            1 => {
                if !is_touch {
                    self.tf_username.set_focus(true);
                    self.tf_password.set_focus(false);
                } else {
                    self.tf_username.set_focus(false);
                    self.tf_password.set_focus(false);
                }
                self.left = Some(self.cmd_new_play.clone());
                self.center = Some(self.cmd_ok.clone());
                if h < 240 {
                    self.hpaint = 10;
                }
            }
            _ => {
                self.left = None;
                self.center = None;
            }
        }
    }

    pub fn set_cmd_cap(&mut self, text: &ChuGiaoDien, sys: &HeThong, index_server: i32, is_touch: bool) {
        let sv_name = sys
            .list_server
            .get(index_server as usize)
            .map(|s| s.name.as_str())
            .unwrap_or("Server");
        self.cmd_choose_server.caption = format!("{}: {sv_name}", text.maychu);

        let u = self.tf_username.get_text().to_string();
        if is_touch {
            if !u.is_empty() {
                self.cmd_user_account.caption = text.doi_tk_khac.to_string();
                let cap = if u.chars().count() > 13 {
                    if u != self.user_sv {
                        let prefix: String = u.chars().take(12).collect();
                        format!("{}: {prefix}...", text.choi_daco_tk)
                    } else {
                        text.choimoi.to_string()
                    }
                } else {
                    format!("{}: {u}", text.choi_daco_tk)
                };
                self.cmd_login.caption = cap.clone();
                self.cmd_play.caption = cap;
                if self.section == 0 {
                    self.center = Some(self.cmd_login.clone());
                }
            } else if !self.username.is_empty() {
                self.cmd_user_account.caption = text.doi_tk_khac.to_string();
            } else {
                self.cmd_user_account.caption = text.daco_tk.to_string();
            }
        }
    }

    pub fn load_user_pass(&mut self) {
        if let Some(raw) = load_credentials() {
            let mut pos = 0usize;
            if let Some(u) = read_utf_at(&raw, &mut pos) {
                let p = read_utf_at(&raw, &mut pos).unwrap_or_default();
                if u.starts_with("knightauto") {
                    self.username = u;
                    self.password = p;
                    self.tf_username.set_text("");
                    self.tf_password.set_text("");
                } else {
                    self.tf_username.set_text(&u);
                    self.tf_password.set_text(&p);
                }
            }
        }
    }

    pub fn save_user_pass(&self) {
        let mut out = Vec::new();
        write_java_utf(&mut out, self.tf_username.get_text());
        write_java_utf(&mut out, self.tf_password.get_text());
        save_credentials(&out);
    }

    pub fn update(
        &mut self,
        bg: &mut NenMap,
        w: i32,
        text: &ChuGiaoDien,
        sys: &HeThong,
        index_server: i32,
        is_touch: bool,
        fonts: &BoPhongChu,
    ) {
        if self.section != 0 {
            self.tf_username.update(fonts);
            self.tf_password.update(fonts);
        } else {
            self.set_cmd_cap(text, sys, index_server, is_touch);
        }
        bg.update_sky(w);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        bg: &mut NenMap,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        sys: &HeThong,
        w: i32,
        h: i32,
        w_cmd: i32,
        h_cmd: i32,
        low_graphic: bool,
        is_touch: bool,
        is_paint_logo: bool,
        show_bottom_cmds: bool,
    ) {
        let hw = w / 2;
        let hh = h / 2;
        bg.paint(g, w, h);
        bg.paint_static_cloud(g, h);

        if is_paint_logo {
            if self.section != 1 {
                if let Some(ref logo) = self.logo {
                    let ly = if is_touch { hh - hh / 2 } else { hh - 60 - hh / 8 };
                    g.draw_image(logo, hw, ly, HCENTER | VCENTER, false);
                }
            }
            bg.paint_cloud_on_logo(g);
            match self.section {
                0 => {
                    self.cmd_user_account.paint_button(
                        g,
                        assets,
                        self.cmd_user_account.x_cmd,
                        self.cmd_user_account.y_cmd,
                        low_graphic,
                        is_touch,
                    );
                    self.cmd_choose_server.paint_button(
                        g,
                        assets,
                        self.cmd_choose_server.x_cmd,
                        self.cmd_choose_server.y_cmd,
                        low_graphic,
                        is_touch,
                    );
                    self.cmd_user_account.paint_caption_image(
                        g,
                        fonts,
                        self.cmd_user_account.x_cmd,
                        self.cmd_user_account.y_cmd - 6,
                        ALIGN_CENTER,
                    );
                    self.cmd_choose_server.paint_caption_image(
                        g,
                        fonts,
                        self.cmd_choose_server.x_cmd,
                        self.cmd_choose_server.y_cmd - 6,
                        ALIGN_CENTER,
                    );
                }
                1 => {
                    let box_y = if is_touch { self.y_login_box - 5 } else { self.y_border - 5 };
                    GiaoDienNen::paint_tab_new(
                        g,
                        assets,
                        hw - self.w_border / 2,
                        box_y,
                        self.w_border,
                        self.h_border + 5,
                        true,
                        14,
                        low_graphic,
                    );
                    self.tf_username.paint(g, fonts, assets, w, h);
                    self.tf_password.paint(g, fonts, assets, w, h);
                    self.cmd_change_password.paint_image(
                        g,
                        self.cmd_change_password.x_cmd,
                        self.cmd_change_password.y_cmd - 6,
                        HCENTER | VCENTER,
                    );
                }
                _ => {}
            }
        }

        g.reset_trans();
        let ver_label = if !sys.is_ip_truc_tiep {
            format!("version: {VERSION_STR}")
        } else {
            format!("in-house test version: {VERSION_STR}")
        };
        fonts.tahoma_7_yellow.draw_string(g, &ver_label, w - 2, 2, ALIGN_RIGHT, false);
        if let Some(ref img18) = assets.img_18_plus {
            g.draw_image(img18, 0, 0, TOP | LEFT, false);
        }

        if show_bottom_cmds {
            let paint_slot = |cmd: &LenhGiaoDien, default_x: i32, default_y: i32, g: &mut DoHoa| {
                if cmd.is_pos_cmd() {
                    cmd.paint(g, assets, fonts, low_graphic, is_touch);
                } else {
                    cmd.paint_button(g, assets, default_x, default_y, low_graphic, is_touch);
                    cmd.paint_caption_image(g, fonts, default_x, default_y - 6, ALIGN_CENTER);
                }
            };
            if let Some(ref cmd) = self.left {
                paint_slot(cmd, w_cmd, h - LenhGiaoDien::H_BUTTON_CMD / 2 - 1, g);
            }
            if let Some(ref cmd) = self.right {
                paint_slot(cmd, w - w_cmd, h - LenhGiaoDien::H_BUTTON_CMD / 2 - 1, g);
            }
            if let Some(ref cmd) = self.center {
                paint_slot(cmd, hw, h - LenhGiaoDien::H_BUTTON_CMD / 2 - 1, g);
            }
        }
        let _ = h_cmd;
    }
}

fn read_utf_at(raw: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 2 > raw.len() {
        return None;
    }
    let len = u16::from_be_bytes([raw[*pos], raw[*pos + 1]]) as usize;
    *pos += 2;
    if *pos + len > raw.len() {
        return None;
    }
    let s = String::from_utf8_lossy(&raw[*pos..*pos + len]).into_owned();
    *pos += len;
    Some(s)
}

fn write_java_utf(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u16).to_be_bytes());
    out.extend_from_slice(b);
}
