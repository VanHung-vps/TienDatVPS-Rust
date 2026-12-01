use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};
use crate::clib::m_graphics::{
    DoHoa, HCENTER, LEFT, TOP, TRANS_MIRROR, TRANS_MIRROR_ROT90, TRANS_NONE, TRANS_ROT90, VCENTER,
};
use crate::clib::m_image::Anh;
use crate::model::item::HanhTrang;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::cres;
use crate::model::frame_image::KhungAnh;
use crate::skill::{BoKyNang, HOTKEY_POTION, HOTKEY_SKILL};

const OUTER_HOTKEY_SLOTS: [usize; 4] = [0, 1, 3, 4];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThaoTacHud {
    None,
    AttackOrHotkey(usize), // 0..=4
    ToggleHotkeyTab,
    OpenMainMenu,
    OpenTabScreen,
    OpenChatPopup,
    ToggleMsgChat,
    NextFocus,
    ToggleAutoFire,
    ToggleQuickMenu,
    QuickMenuCommand(usize),
    DpadDirection(u8), // 1 up, 0 down, 2 left, 3 right
}

/// Phase 3 HUD assets & layout matching `GameScreen/PaintInfoGameScreen.java`.
pub struct BangDieuKhien {
    pub img_fire: [Option<Anh>; 2],
    pub img_move: [Option<Anh>; 3],
    pub img_other: [Option<Anh>; 5],
    pub fra_icon_quick: [KhungAnh; 11],
    pub img_back_quick: Option<Anh>,
    pub img_delay_skill: Option<Anh>,
    pub img_lock: Option<Anh>,
    pub img_icon_auto: Option<Anh>,
    pub fra_close_menu: KhungAnh,
    pub show_quick_menu: bool,
    pub quick_hover_idx: Option<usize>,
    quick_scroll_x: i32,
    pub quick_has_mount: bool,
    pub quick_has_clan: bool,
    pub quick_has_party: bool,
    pub active_key_highlight: i32,
    pub highlight_timer: i32,
    pub chat_hold_elapsed_ms: Option<i64>,
    pub is_touch_controls: bool,
    pub(crate) ghost_prompt_active: bool,
    pub is_auto_fire: bool,
    pub is_show_info_auto: bool,
    pub is_level_point: bool,
    pub auto_hpmp_active: bool,
    pub auto_item_active: bool,
    pub auto_buff_active: bool,
    pub server_banner: String,
    pub banner_scroll_x: i32,
    pub w_screen: i32,
    pub h_screen: i32,
    pub x_point_kill: i32,
    pub y_point_kill: i32,
    pub x_point_move: i32,
    pub y_point_move: i32,
    pub l_skill: i32,
    pub m_pos_kill: [[i32; 2]; 4],
    pub m_pos_other: [[i32; 2]; 5],
}

impl BangDieuKhien {
    pub fn new(w_screen: i32, h_screen: i32, is_touch: bool) -> Self {
        let img_fire = [
            Anh::create_image("/point/fire_0.img"),
            Anh::create_image("/point/fire_1.img"),
        ];
        let img_move = [
            Anh::create_image("/point/move_0.img"),
            None,
            Anh::create_image("/point/move_2.img"),
        ];
        let img_other = [
            Anh::create_image("/point/other_0.img"),
            Anh::create_image("/point/other_1.img"),
            Anh::create_image("/point/other_2.img"),
            Anh::create_image("/point/other_3.img"),
            Anh::create_image("/point/other_4.img"),
        ];
        // Exact J2ME path (`PaintInfoGameScreen.java:252`): `/point/quick_{n}.png` (30x30 FrameImage)
        let fra_icon_quick = std::array::from_fn(|i| {
            KhungAnh::from_image(Anh::create_image(&format!("/point/quick_{i}.png")), 30, 30)
        });
        let img_back_quick = Anh::create_image("/point/backquick.img");
        let img_delay_skill = Anh::create_image("/interface/delayskill.img");
        let img_lock = Anh::create_image("/interface/lock.img");
        let img_icon_auto = Anh::create_image("/interface/iconauto.img");
        let fra_close_menu = KhungAnh::from_image(
            Anh::create_image("/point/closemenu.img"),
            21,
            21,
        );
        let mut st = Self {
            img_fire,
            img_move,
            img_other,
            fra_icon_quick,
            img_back_quick,
            img_delay_skill,
            img_lock,
            img_icon_auto,
            fra_close_menu,
            show_quick_menu: false,
            quick_hover_idx: None,
            quick_scroll_x: 0,
            quick_has_mount: false,
            quick_has_clan: false,
            quick_has_party: false,
            active_key_highlight: -1,
            highlight_timer: 0,
            chat_hold_elapsed_ms: None,
            is_touch_controls: is_touch,
            ghost_prompt_active: false,
            is_auto_fire: false,
            is_show_info_auto: true,
            is_level_point: false,
            auto_hpmp_active: false,
            auto_item_active: false,
            auto_buff_active: false,
            server_banner: String::new(),
            banner_scroll_x: 0,
            w_screen,
            h_screen,
            x_point_kill: 0,
            y_point_kill: 0,
            x_point_move: 0,
            y_point_move: 0,
            l_skill: 50,
            m_pos_kill: [[0; 2]; 4],
            m_pos_other: [[0; 2]; 5],
        };
        st.recompute_layout(w_screen, h_screen);
        st
    }

    pub fn recompute_layout(&mut self, w: i32, h: i32) {
        self.w_screen = w;
        self.h_screen = h;
        // Exact J2ME coordinates (`PaintInfoGameScreen.java:61-62, 198-220, 1980-1985`)
        self.x_point_kill = w - 35;
        self.y_point_kill = h - 50;
        self.x_point_move = 55;
        self.y_point_move = h - 55;
        self.l_skill = 50;
        let angles = [285, 240, 195, 150];
        for (i, &ang) in angles.iter().enumerate() {
            let a = cres::fix_angle(ang);
            self.m_pos_kill[i][0] = self.x_point_kill + (cres::cos_deg(a) * self.l_skill) / 1000;
            self.m_pos_kill[i][1] = self.y_point_kill + (cres::sin_deg(a) * self.l_skill) / 1000;
        }
        // Authentic 5 edge action buttons (`PaintInfoGameScreen.java:207-220`):
        // 0: MENU button under top-left HP bar (8, 43)
        // 1: Chat bubble under MENU button (8, 73)
        // 2: Switch Skill Tab 1/2 (w - 27, h - 145)
        // 3: Next Target Focus <-> (w - 27, h - 175)
        // 4: Quick Menu bottom-center tab (hw - 20, h - 16)
        self.m_pos_other = [
            [8, 43],
            [8, 73],
            [w - 27, h - 145],
            [w - 27, h - 175],
            [w / 2 - 20, h - 16],
        ];
        self.apply_touch_layout();
    }

    pub fn set_touch_layout(&mut self, alternate: bool) {
        self.is_level_point = alternate;
        self.apply_touch_layout();
    }

    fn apply_touch_layout(&mut self) {
        self.m_pos_other[2][1] = self.h_screen - if self.is_level_point { 31 } else { 145 };
        self.m_pos_other[4][0] = if self.is_level_point { 0 } else { self.w_screen / 2 - 20 };
    }

    pub fn set_tai_tho(&mut self, on: bool) {
        self.x_point_move = if on { 85 } else { 55 };
        self.m_pos_other[1][0] = if on { 38 } else { 8 };
    }

    pub fn uses_hotkey_row(&self) -> bool {
        !self.is_touch_controls || self.is_level_point
    }

    /// `paintKillPlayer`: touch uses the 32px row; keypad devices use 24px.
    pub fn hotkey_row_geometry(&self) -> (i32, i32, i32) {
        if self.is_touch_controls {
            (self.w_screen - 6 * 32, self.h_screen - 29, 32)
        } else {
            (self.w_screen / 2 - 60, self.h_screen - 25 - 19, 24)
        }
    }

    fn row_slot_at(&self, x: i32, y: i32) -> Option<usize> {
        let (left, top, spacing) = self.hotkey_row_geometry();
        let x0 = left + 11 - spacing / 2;
        let y0 = top + 11 - spacing / 2;
        (x >= x0 && x < x0 + 5 * spacing && y >= y0 && y < y0 + spacing)
            .then(|| ((x - x0) / spacing) as usize)
    }

    pub(crate) fn hotkey_slot_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.uses_hotkey_row() {
            return self.row_slot_at(x, y);
        }
        if (x - self.x_point_kill).abs() <= 25 && (y - self.y_point_kill).abs() <= 25 {
            return Some(2);
        }
        self.m_pos_kill.iter().zip(OUTER_HOTKEY_SLOTS).find_map(|(&[cx, cy], slot)| {
            ((x - cx).abs() <= 16 && (y - cy).abs() <= 16).then_some(slot)
        })
    }

    fn other_button_visible(&self, idx: usize, player_lv: i16) -> bool {
        self.is_touch_controls && !(idx == 0 && player_lv > 10 || idx == 3 && self.is_level_point)
    }

    /// Continuous virtual D-pad touch/mouse hold (`PaintInfoGameScreen.java:1407-1421`).
    /// Returns `Some(key_code)` (`2` Up, `8` Down, `4` Left, `6` Right, or `0` deadzone) when pointer is inside D-pad.
    pub fn update_dpad_hold(&mut self, px: i32, py: i32, is_down: bool) -> Option<usize> {
        if !is_down || !self.is_touch_controls || self.is_level_point || self.show_quick_menu {
            return None;
        }
        let dx = px - self.x_point_move;
        let dy = py - self.y_point_move;
        if dx.abs() > 56 || dy.abs() > 56 {
            return None;
        }
        if dx.abs() <= 5 && dy.abs() <= 5 {
            return Some(0);
        }
        let key = if dy.abs() >= dx.abs() {
            if dy < 0 { 2 } else { 8 }
        } else if dx < 0 {
            4
        } else {
            6
        };
        self.active_key_highlight = key as i32;
        self.highlight_timer = 3;
        Some(key)
    }

    pub fn is_in_touch_pad_zone(&self, px: i32, py: i32) -> bool {
        if !self.is_touch_controls || self.show_quick_menu {
            return false;
        }
        if self.is_level_point {
            return self.row_slot_at(px, py).is_some();
        }
        let in_dpad = (px - self.x_point_move).abs() <= 58 && (py - self.y_point_move).abs() <= 58;
        let in_skills = (px - self.x_point_kill).abs() <= self.l_skill + 25
            && (py - self.y_point_kill).abs() <= self.l_skill + 25;
        in_dpad || in_skills
    }

    pub fn update(&mut self) {
        if self.highlight_timer > 0 {
            self.highlight_timer -= 1;
            if self.highlight_timer == 0 {
                self.active_key_highlight = -1;
            }
        }
        if !self.server_banner.is_empty() {
            self.banner_scroll_x += 2;
            let approx_px = (self.server_banner.chars().count() as i32) * 6 + 240;
            if self.banner_scroll_x > approx_px {
                self.banner_scroll_x = 0;
                self.server_banner.clear();
            }
        }
    }

    pub fn trigger_highlight(&mut self, key_id: i32) {
        self.active_key_highlight = key_id;
        self.highlight_timer = 4;
    }

    pub fn sync_quick_state(&mut self, has_mount: bool, has_clan: bool, has_party: bool) {
        self.quick_has_mount = has_mount;
        self.quick_has_clan = has_clan;
        self.quick_has_party = has_party;
        if self.show_quick_menu {
            self.quick_scroll_x = self.quick_scroll_x.min(self.max_quick_scroll());
        }
    }

    pub fn update_quick_hover(&mut self, px: i32, py: i32, is_down_or_move: bool) {
        if !self.show_quick_menu || !is_down_or_move {
            self.quick_hover_idx = None;
            return;
        }
        self.quick_hover_idx = self.quick_index_at(px, py);
    }

    /// Mirrors `Menu2.setAt_Quick` (`Menu2.java:576-655`): `cmdNgua` always included, clan/party conditional,
    /// includes `Đồ sát`, and button labels render ONLY while pressed/hovered (`iCommand.paintClickCaption`).
    pub fn quick_menu_entries(&self) -> Vec<(usize, &'static str, usize)> {
        let mut out = Vec::with_capacity(10);
        let horse_label = if self.quick_has_mount { "Xuống ngựa" } else { "Ngựa" };
        out.push((10, horse_label, 0));
        out.push((0, "Sự kiện", 1));
        out.push((1, "Bạn bè", 2));
        if self.quick_has_clan {
            out.push((6, "Bang hội", 3));
        }
        if self.quick_has_party {
            out.push((7, "Đội nhóm", 4));
        }
        out.push((2, "Tự động", 5));
        out.push((3, "Cài PK", 6));
        out.push((4, "Đồ sát", 13));
        out.push((5, if self.is_level_point { "Bàn phím" } else { "Cảm ứng" }, 9));
        out.push((8, "Thoát", 8));
        out
    }

    pub fn quick_bar_geometry(&self) -> (i32, i32, i32, usize) {
        let cell = 40;
        let visible = ((self.w_screen - 40) / cell).max(1) as usize;
        let visible = visible.min(self.quick_menu_entries().len());
        let x0 = (self.w_screen - visible as i32 * cell) / 2;
        let y0 = self.h_screen - 40;
        (x0, y0, cell, visible)
    }

    fn max_quick_scroll(&self) -> i32 {
        let (_, _, cell, visible) = self.quick_bar_geometry();
        (self.quick_menu_entries().len().saturating_sub(visible) as i32) * cell
    }

    pub fn contains_quick_bar(&self, x: i32, y: i32) -> bool {
        let (x0, y0, cell, visible) = self.quick_bar_geometry();
        (x0..x0 + visible as i32 * cell).contains(&x)
            && (y0..y0 + cell).contains(&y)
    }

    fn quick_index_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x0, _, cell, _) = self.quick_bar_geometry();
        self.contains_quick_bar(x, y)
            .then(|| ((x - x0 + self.quick_scroll_x) / cell) as usize)
    }

    pub fn scroll_quick_menu(&mut self, delta: i32) {
        self.quick_scroll_x = self.quick_scroll_x.saturating_add(delta).clamp(0, self.max_quick_scroll());
        self.quick_hover_idx = None;
    }

    pub fn handle_pointer(&mut self, px: i32, py: i32, player_lv: i16) -> ThaoTacHud {
        if self.show_quick_menu {
            let selected = self.quick_index_at(px, py);
            self.quick_hover_idx = None;
            self.show_quick_menu = false;
            if let Some(cmd_idx) = selected.and_then(|idx| self.quick_menu_entries().get(idx).map(|entry| entry.2)) {
                return ThaoTacHud::QuickMenuCommand(cmd_idx);
            }
            return ThaoTacHud::ToggleQuickMenu;
        }
        if let Some(slot) = self.hotkey_slot_at(px, py) {
            self.trigger_highlight(if slot == 2 { 5 } else { slot as i32 });
            return ThaoTacHud::AttackOrHotkey(slot);
        }
        // D-pad hit check when touch controls shown
        if self.is_touch_controls && !self.is_level_point {
            let dx = px - self.x_point_move;
            let dy = py - self.y_point_move;
            if dx * dx + dy * dy <= 44 * 44 {
                if dy.abs() > dx.abs() {
                    return ThaoTacHud::DpadDirection(if dy < 0 { 1 } else { 0 });
                } else {
                    return ThaoTacHud::DpadDirection(if dx < 0 { 2 } else { 3 });
                }
            }
        }
        // Authentic 5 edge buttons (`PaintInfoGameScreen.selectPointer` + `GameScreen.cmdMenu` -> `AllInfo.Show`!)
        for (idx, pos) in self.m_pos_other.iter().enumerate() {
            if !self.other_button_visible(idx, player_lv) {
                continue;
            }
            let (bw, bh) = self.other_btn_size(idx);
            if (idx == 1 && self.contains_chat_button(px, py))
                || (idx != 1 && px >= pos[0] - 2 && px <= pos[0] + bw + 2 && py >= pos[1] - 2 && py <= pos[1] + bh + 2)
            {
                self.trigger_highlight(100 + idx as i32);
                return match idx {
                    // Exact `PaintInfoGameScreen.selectPointer(0)` -> `GameScreen.cmdMenu.perform()` -> `GameCanvas.AllInfo.Show`!
                    0 => ThaoTacHud::OpenTabScreen,
                    1 => ThaoTacHud::OpenChatPopup,
                    2 => ThaoTacHud::ToggleHotkeyTab,
                    3 => ThaoTacHud::NextFocus,
                    4 => {
                        self.show_quick_menu = !self.show_quick_menu;
                        self.quick_scroll_x = 0;
                        self.quick_hover_idx = None;
                        ThaoTacHud::ToggleQuickMenu
                    }
                    _ => ThaoTacHud::None,
                };
            }
        }
        ThaoTacHud::None
    }

    pub fn contains_chat_button(&self, x: i32, y: i32) -> bool {
        self.chat_button_contains(x, y, 4)
    }

    pub fn retains_chat_button_press(&self, x: i32, y: i32) -> bool {
        self.chat_button_contains(x, y, 12)
    }

    fn chat_button_contains(&self, x: i32, y: i32, padding: i32) -> bool {
        if !self.is_touch_controls || self.show_quick_menu { return false; }
        let [left, top] = self.m_pos_other[1];
        let (width, height) = self.other_btn_size(1);
        x >= left - padding && x < left + width + padding
            && y >= top - padding && y < top + height + padding
    }

    fn other_btn_size(&self, idx: usize) -> (i32, i32) {
        if let Some(ref img) = self.img_other[idx] {
            (img.width, (img.height / 2).max(16))
        } else {
            (26, 26)
        }
    }

    pub fn paint_server_banner(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, x: i32, y: i32, w: i32) {
        if self.server_banner.is_empty() || w <= 0 {
            return;
        }
        g.save_canvas();
        g.set_clip(x, y, w, 20);
        if let Some(back) = assets.img_back_info.as_ref().filter(|img| img.width > 0) {
            for offset in (0..w).step_by(back.width as usize) {
                let span = (w - offset).min(back.width);
                g.draw_region(back, 0, 0, span, back.height.min(20), 0, x + offset, y, TOP | LEFT, false);
            }
        } else {
            g.set_color(0x392F29);
            g.fill_rect(x, y, w, 20, false);
        }
        fonts.tahoma_7_yellow.draw_string(g, &self.server_banner,
            x + w - self.banner_scroll_x, y + 4, ALIGN_LEFT, true);
        g.restore_canvas();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        skills: &mut BoKyNang,
        inven: &mut HanhTrang,
        tick: u32,
        player_dead: bool,
        player_lv: i16,
        is_giao_tiep: bool,
    ) {
        g.reset_trans();
        // Server announcement ticker (`PaintInfoGameScreen.paintInfoChar`, `yBeginInfo`, strictly between HP box and target focus)
        if !self.server_banner.is_empty() {
            let y_info = (self.h_screen / 4 - if self.is_touch_controls { 75 } else { 30 }).max(1);
            let w_info_sv = (self.w_screen * 2 / 3 - 63).max(120);
            let clip_raw = w_info_sv - if self.is_touch_controls { 25 } else { 0 };
            let bx = (self.w_screen / 2 - w_info_sv / 2).max(106);
            let right_limit = if self.is_touch_controls {
                self.w_screen - 75 - 55 - 8
            } else {
                self.w_screen - 58
            };
            let bw = clip_raw.min((right_limit - bx).max(80));
            self.paint_server_banner(g, assets, fonts, bx, y_info, bw);
        }

        if player_dead {
            return;
        }

        if !self.show_quick_menu {
            // Edge action buttons (`other_0..4`, hiding `other_0` when `Lv > 10`)
            for (idx, pos) in self.m_pos_other.iter().enumerate() {
                if !self.other_button_visible(idx, player_lv) {
                    continue;
                }
                let frame_row = if self.active_key_highlight == 100 + idx as i32 { 1 } else { 0 };
                if let Some(ref img) = self.img_other[idx] {
                    let fh = (img.height / 2).max(1);
                    if idx == 1 && self.chat_hold_elapsed_ms.is_some() {
                        // Java paintPoiterAll fills the original pressed chat frame from the top.
                        g.draw_region(img, 0, 0, img.width, fh, 0, pos[0], pos[1], TOP | LEFT, false);
                        let elapsed = self.chat_hold_elapsed_ms.unwrap_or(0);
                        let fill = if elapsed < 100 { 0 } else { ((elapsed - 100) / 80 + 1).min(i64::from(fh)) as i32 };
                        if fill > 0 {
                            g.draw_region(img, 0, fh, img.width, fill, 0, pos[0], pos[1], TOP | LEFT, false);
                        }
                    } else {
                        g.draw_region(img, 0, frame_row * fh, img.width, fh, 0, pos[0], pos[1], TOP | LEFT, false);
                    }
                }
            }

            // Virtual touch D-pad bottom-left + active directional arrow highlight (`PaintInfoGameScreen.java:83, 185-188, 1314-1322`)
            if self.is_touch_controls && !self.is_level_point {
                if let Some(ref m0) = self.img_move[0] {
                    g.draw_image(m0, self.x_point_move, self.y_point_move, HCENTER | VCENTER, false);
                }
                if let Some(ref m2) = self.img_move[2] {
                    // `wArrowMove = 30`, `mKeyMove = [4, 6, 2, 8]`, `mRotateMove = [2, 0, 3, 1] + (idx > 1 ? 4 : 0)`
                    let w_arr = 30;
                    let draw_spec = match self.active_key_highlight {
                        4 => Some((self.x_point_move - w_arr, self.y_point_move, TRANS_MIRROR)),
                        6 => Some((self.x_point_move + w_arr, self.y_point_move, TRANS_NONE)),
                        2 => Some((self.x_point_move, self.y_point_move - w_arr, TRANS_MIRROR_ROT90)),
                        8 => Some((self.x_point_move, self.y_point_move + w_arr, TRANS_ROT90)),
                        _ => None,
                    };
                    if let Some((ax, ay, trans)) = draw_spec {
                        g.draw_region(
                            m2,
                            0,
                            0,
                            m2.width.min(32),
                            m2.height.min(56),
                            trans,
                            ax,
                            ay,
                            HCENTER | VCENTER,
                            false,
                        );
                    }
                }
            }

            if self.ghost_prompt_active {
                self.paint_ghost_hotkeys(g, assets, fonts);
                return;
            }
            if self.uses_hotkey_row() {
                self.paint_hotkey_row(g, assets, fonts, skills, inven, tick);
            } else {
                // Center Attack / Main Skill / GiaoTiep orb (`hotkey[tab][2]`, `PaintInfoGameScreen.paintPoiterAll`)
                let center_down = if self.active_key_highlight == 5 { 1 } else { 0 };
                if let Some(ref hk_bg) = assets.img_hotkey {
                    g.draw_image(hk_bg, self.x_point_kill, self.y_point_kill, HCENTER | VCENTER, false);
                }
                if is_giao_tiep {
                    if let Some(ref gt_img) = assets.img_icongt {
                        g.draw_image(gt_img, self.x_point_kill, self.y_point_kill, HCENTER | VCENTER, false);
                    }
                } else {
                    self.paint_hotkey_slot_contents(
                        g,
                        assets,
                        fonts,
                        skills,
                        inven,
                        2,
                        self.x_point_kill,
                        self.y_point_kill,
                        tick,
                        "",
                    );
                }
                if let Some(ref f0) = self.img_fire[0] {
                    let fh = (f0.height / 2).max(50);
                    g.draw_region(
                        f0,
                        0,
                        center_down * fh,
                        f0.width,
                        fh,
                        0,
                        self.x_point_kill,
                        self.y_point_kill,
                        HCENTER | VCENTER,
                        false,
                    );
                }

                // 4 Radial Skill & Potion hotkeys (`m_pos_kill[0..4]`) -> slots [0, 1, 3, 4]
                for (pos, hk_idx) in self.m_pos_kill.iter().zip(OUTER_HOTKEY_SLOTS) {
                    let is_down = if self.active_key_highlight == hk_idx as i32 { 1 } else { 0 };
                    if let Some(ref f1) = self.img_fire[1] {
                        let fh = (f1.height / 2).max(50);
                        g.draw_region(
                            f1,
                            0,
                            is_down * fh,
                            f1.width,
                            fh,
                            0,
                            pos[0],
                            pos[1],
                            HCENTER | VCENTER,
                            false,
                        );
                    }
                    if let Some(ref hk_bg) = assets.img_hotkey {
                        g.draw_image(hk_bg, pos[0], pos[1], HCENTER | VCENTER, false);
                    }
                    self.paint_hotkey_slot_contents(
                        g,
                        assets,
                        fonts,
                        skills,
                        inven,
                        hk_idx,
                        pos[0],
                        pos[1],
                        tick,
                        "",
                    );
                }
            }
        }

        // Authentic bottom-center horizontal Quick Menu (`Menu2.paintMenu` `isNPCMenu == 2`, lines `1329-1360`)
        if self.show_quick_menu {
            let (x0, y0, cell, count) = self.quick_bar_geometry();
            let total_w = (count as i32) * cell;
            if let Some(ref side) = self.img_other[4] {
                if side.width >= 40 && side.height >= 16 {
                    g.draw_region(side, 0, 0, 20, 16, 0, x0 - 20, y0 + cell - 16, TOP | LEFT, false);
                    g.draw_region(side, 20, 0, 20, 16, 0, x0 + total_w, y0 + cell - 16, TOP | LEFT, false);
                }
            }
            if let Some(ref bq) = self.img_back_quick {
                let bw = bq.width.min(40).max(1);
                let bh = bq.height.min(40).max(1);
                let mid_sy = if bq.height >= 60 { 20 } else { 0 };
                for i in 0..count {
                    let tx = x0 + (i as i32) * cell;
                    if i == 0 {
                        g.draw_region(bq, 0, 0, bw, bh, TRANS_MIRROR, tx, y0, TOP | LEFT, false);
                    } else if i + 1 == count {
                        g.draw_region(bq, 0, 0, bw, bh, 0, tx, y0, TOP | LEFT, false);
                    } else {
                        g.draw_region(bq, 0, mid_sy, bw, bh, 0, tx, y0, TOP | LEFT, false);
                    }
                }
            } else {
                GiaoDienNen::paint_dialog(g, assets, x0 - 4, y0 - 2, total_w + 8, cell + 4, 12, false);
            }
            g.with_intersected_clip(x0, y0 - 18, total_w, cell + 18, |g| {
                for (i, &(icon_idx, label, _cmd_idx)) in self.quick_menu_entries().iter().enumerate() {
                    let cx = x0 + (i as i32) * cell + cell / 2 - self.quick_scroll_x;
                    let cy = y0 + cell / 2;
                    let is_hover = self.quick_hover_idx == Some(i);
                    let frame = i32::from(is_hover && self.fra_icon_quick[icon_idx].n_frame > 1);
                    if self.fra_icon_quick[icon_idx].img_frame.is_some() {
                        self.fra_icon_quick[icon_idx].draw_frame(frame, cx, cy, 0, HCENTER | VCENTER, g);
                    }
                    if is_hover {
                        let half = fonts.tahoma_7b_white.get_width(label) / 2 + 2;
                        let cx = cx.clamp(x0 + half, (x0 + total_w - half).max(x0 + half));
                        GiaoDienNen::font_3d_color(g, fonts, label, cx, y0 - 16, ALIGN_CENTER, 0);
                    }
                }
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_ghost_hotkeys(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu) {
        for (slot, digit) in [1, 3, 5, 7, 9].iter().enumerate() {
            let (x, y) = if self.uses_hotkey_row() {
                let (left, top, spacing) = self.hotkey_row_geometry();
                (left + slot as i32 * spacing + 11, top + 11)
            } else if slot == 2 {
                (self.x_point_kill, self.y_point_kill)
            } else {
                let [x, y] = self.m_pos_kill[slot - usize::from(slot > 2)];
                (x, y)
            };
            if !self.uses_hotkey_row() {
                if let Some(button) = &self.img_fire[1] {
                    let height = button.height / 2;
                    let pressed = i32::from(self.active_key_highlight == *digit);
                    g.draw_region(button, 0, pressed * height, button.width, height,
                        0, x, y, HCENTER | VCENTER, false);
                }
            }
            if let Some(background) = &assets.img_hotkey {
                g.draw_image(background, x, y, HCENTER | VCENTER, false);
            }
            GiaoDienNen::font_3d_white(g, fonts, &digit.to_string(), x, y - 5, ALIGN_CENTER);
        }
    }

    fn paint_hotkey_row(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        skills: &mut BoKyNang,
        inven: &mut HanhTrang,
        tick: u32,
    ) {
        let (left, top, spacing) = self.hotkey_row_geometry();
        for slot in 0..5 {
            let x = left + slot as i32 * spacing;
            if let Some(background) = &assets.img_hotkey {
                g.draw_image(background, x, top, TOP | LEFT, false);
            }
            self.paint_hotkey_slot_contents(g, assets, fonts, skills, inven, slot, x + 11, top + 11, tick, "");
            if !self.is_touch_controls {
                fonts.tahoma_7b_white.draw_string(g, &(slot + 1).to_string(), x + 12, top - 11, ALIGN_CENTER, false);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_hotkey_slot_contents(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        skills: &mut BoKyNang,
        inven: &mut HanhTrang,
        slot_idx: usize,
        cx: i32,
        cy: i32,
        tick: u32,
        key_hint: &str,
    ) {
        let hk = skills.usable_hotkey(slot_idx);
        let mut cd_opt: Option<(i32, i32)> = None;
        match hk.kind {
            HOTKEY_SKILL => {
                let icon_id = skills
                    .get_skill(hk.id as i32)
                    .map(|s| s.icon_id)
                    .unwrap_or(hk.id);
                skills.paint_skill_icon(g, assets, icon_id, cx, cy, tick);
                cd_opt = skills.displayed_skill_cooldown(
                    hk.id as usize, crate::clib::m_system::current_time_millis(),
                );
            }
            HOTKEY_POTION => {
                let maybe_item = inven
                    .find_inventory(4, hk.id as i32)
                    .cloned()
                    .or_else(|| {
                        inven
                            .inventory
                            .iter()
                            .find(|it| it.item_category == 4 && it.type_potion == hk.type_potion && it.num_potion > 0)
                            .cloned()
                    });
                if let Some(item) = maybe_item {
                    skills.hotkeys[skills.level_tab][slot_idx].id = item.id as i16;
                    inven.paint_item_icon(g, assets, fonts, &item, cx, cy, tick);
                    if (item.type_potion as usize) < skills.delay_potion.len() {
                        let d = &skills.delay_potion[item.type_potion as usize];
                        if d.limit > 0 {
                            cd_opt = Some((d.value, d.limit));
                        }
                    }
                }
            }
            _ => {}
        }
        // Exact cooldown sweep & flash (`PaintInfoGameScreen.java:1255-1270`)
        if let Some((val, lim)) = cd_opt {
            if val > 0 && lim > 0 {
                let fill_h = (20 * val / lim).clamp(1, 20);
                if let Some(ref dimg) = assets.img_delay_skill.as_ref().or(self.img_delay_skill.as_ref()) {
                    g.draw_region(dimg, 0, 0, 20, fill_h, 0, cx - 10, cy - 10, TOP | LEFT, false);
                } else {
                    g.fill_rect_alpha(cx - 10, cy - 10, 20, fill_h, 0x9000_0000);
                }
                let tenths = 1 + (val - 1) / 100;
                let txt = if tenths < 10 {
                    format!("0.{tenths}")
                } else {
                    (tenths / 10).to_string()
                };
                fonts.tahoma_7b_white.draw_string(g, &txt, cx, cy - 5, ALIGN_CENTER, false);
            } else if val > -150 && val != 0 {
                g.set_color(-1118516);
                g.fill_round_rect(cx - 10, cy - 10, 20, 20, 4, 4, false);
            }
        }
        if !key_hint.is_empty() && !self.is_touch_controls {
            fonts.tahoma_7_white.draw_string(
                g,
                key_hint,
                cx - 10,
                cy - 14,
                ALIGN_LEFT,
                false,
            );
        }
        let _ = ALIGN_RIGHT;
    }
}
