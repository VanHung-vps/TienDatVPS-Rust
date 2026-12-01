use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, TRANS_MIRROR, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::frame_image::KhungAnh;

pub const AV_COLOR: [i32; 5] = [-12052464, -477112, -6778760, -2043720, -6649744];
pub const AV_COLOR_DIA: [i32; 5] = [-8902126, -460632, -11467264, -477112, -477112];
pub const TAB_COLOR: [i32; 11] = [
    -5727870, -4543854, -477112, -1315861, -5859456, -3689060, -4807282, -9411756, -1845826,
    -5267575, -460632,
];
pub const TAB_COLOR_LOW: [i32; 5] = [-2701394, -6517641, -9411756, -7832985, -11844807];

pub struct TaiNguyenGiaoDien {
    pub tab: [Option<Anh>; 4],
    pub wimg: i32,
    pub img_tab: Vec<Option<Anh>>,
    pub img_textfield: Option<Anh>,
    pub img_popup: Option<Anh>,
    pub img_select: Option<Anh>,
    pub img_18_plus: Option<Anh>,
    pub img_rect: Option<Anh>,
    pub fra_forget_pass: KhungAnh,
    pub fra_waiting: KhungAnh,
    pub fra_button: KhungAnh,
    pub fra_button2: KhungAnh,
    pub fra_close_menu: KhungAnh,
    // Phase 2 character, HUD & world sprites
    pub img_focus: Option<Anh>,
    pub img_new_focus: Option<Anh>,
    pub img_shadow: Option<Anh>,
    pub img_shadow1: Option<Anh>,
    pub img_water: Option<Anh>,
    pub fra_player_die: KhungAnh,
    pub img_eye_die: Option<Anh>,
    pub img_load_img: Option<Anh>,
    pub fra_pk: KhungAnh,
    pub fra_quest: KhungAnh,
    pub img_back_info: Option<Anh>,
    pub img_hpmp: Option<Anh>,
    pub img_color_hpmp: Option<Anh>,
    pub img_color_hpmp_back: Option<Anh>,
    pub img_info_char: Option<Anh>,
    pub fra_obj_minimap: KhungAnh,
    pub fra_item_drop: KhungAnh,
    pub fra_focus_ingame: KhungAnh,
    pub fra_eff_in_map0: KhungAnh,
    pub img_hotkey: Option<Anh>,
    pub img_icongt: Option<Anh>,
    pub img_mess: Option<Anh>,
    pub fra_status_area: KhungAnh,
    pub img_move: Option<Anh>,
    pub fra_back: KhungAnh,
    pub img_glass: Option<Anh>,
    pub img_lock_icon: Option<Anh>,
    pub img_star_rebuild: Option<Anh>,
    pub img_star_rebuild2: Option<Anh>,
    pub fra_event: KhungAnh,
    pub img_world_map: Option<Anh>,
    pub img_color_hp_small: Option<Anh>,
    pub img_color_hp_small_back: Option<Anh>,
    pub fra_level_up: KhungAnh,
    pub img_icon_auto: Option<Anh>,
    pub img_icon_xp: Option<Anh>,
    pub img_delay_skill: Option<Anh>,
    pub img_color_item: Option<Anh>,
    pub fra_close: KhungAnh,
}

impl TaiNguyenGiaoDien {
    pub fn load() -> Self {
        let tab = [
            Anh::create_image("/interface/tab0.img"),
            Anh::create_image("/interface/tab1.img"),
            Anh::create_image("/interface/tab2.img"),
            Anh::create_image("/interface/tab3.img"),
        ];
        let wimg = tab[0].as_ref().map(|i| i.width).unwrap_or(16);
        let mut img_tab = Vec::with_capacity(15);
        for i in 0..15 {
            img_tab.push(Anh::create_image(&format!("/interface/screentab{i}.img")));
        }
        let lv_up_img = Anh::create_image("/interface/levelup.png");
        let lv_up_w = lv_up_img.as_ref().map(|i| i.width.max(1)).unwrap_or(11);
        let lv_up_h = lv_up_img.as_ref().map(|i| (i.height / 4).max(1)).unwrap_or(11);
        Self {
            tab,
            wimg,
            img_tab,
            img_textfield: Anh::create_image("/interface/textf.img"),
            img_popup: Anh::create_image("/interface/popup.img"),
            img_select: Anh::create_image("/interface/selected_hand.img"),
            img_18_plus: Anh::create_image("/interface/18.png"),
            img_rect: Anh::create_image("/interface/rect.png"),
            fra_forget_pass: KhungAnh::from_image(
                Anh::create_image("/point/fgpass.png"),
                14,
                14,
            ),
            fra_waiting: KhungAnh::from_image(
                Anh::create_image("/interface/waiting.img"),
                18,
                18,
            ),
            fra_button: KhungAnh::from_image(
                Anh::create_image("/point/button.img"),
                80,
                30,
            ),
            fra_button2: KhungAnh::from_image(
                Anh::create_image("/point/button2.img"),
                60,
                19,
            ),
            fra_close_menu: KhungAnh::from_image(
                Anh::create_image("/point/closemenu.img"),
                21,
                21,
            ),
            img_focus: Anh::create_image("/interface/focus.img"),
            img_new_focus: Anh::create_image("/interface/newfocus.png"),
            img_shadow: Anh::create_image("/shadow.png"),
            img_shadow1: Anh::create_image("/shadow1.png"),
            img_water: Anh::create_image("/water.img"),
            fra_player_die: KhungAnh::from_image(
                Anh::create_image("/interface/die_char.img"),
                28,
                42,
            ),
            img_eye_die: Anh::create_image("/interface/eyedie.img"),
            img_load_img: Anh::create_image("/interface/loadimg.img"),
            fra_pk: KhungAnh::from_image(
                Anh::create_image("/interface/iconpk.png"),
                12,
                12,
            ),
            fra_quest: KhungAnh::from_image(
                Anh::create_image("/interface/quest.img"),
                12,
                19,
            ),
            img_back_info: Anh::create_image("/interface/backinfo.png"),
            img_hpmp: Anh::create_image("/interface/hp_mp.png"),
            img_color_hpmp: Anh::create_image("/interface/color_hp_mp.png"),
            img_color_hpmp_back: Anh::create_image("/interface/color_hp_mpback.png"),
            img_info_char: Anh::create_image("/interface/infochar.png"),
            fra_obj_minimap: KhungAnh::from_image(
                Anh::create_image("/interface/objminimap.png"),
                7,
                7,
            ),
            fra_item_drop: KhungAnh::from_image(Anh::create_image("/interface/effitemdrop.img"), 15, 15),
            fra_focus_ingame: KhungAnh::from_image(
                Anh::create_image("/interface/focusingame.png"),
                32,
                11,
            ),
            fra_eff_in_map0: KhungAnh::from_image(
                Anh::create_image("/interface/eff_inmap0.png"),
                16,
                16,
            ),
            img_hotkey: Anh::create_image("/interface/hotkey.png"),
            img_icongt: Anh::create_image("/interface/gt.png"),
            img_mess: Anh::create_image("/interface/mess.png"),
            fra_status_area: KhungAnh::from_image(
                Anh::create_image("/interface/statusarea.png"),
                11,
                11,
            ),
            img_move: Anh::create_image("/interface/move.png"),
            fra_back: KhungAnh::from_image(
                Anh::create_image("/point/buttonback.png"),
                57,
                30,
            ),
            img_glass: Anh::create_image("/interface/glass.img"),
            img_lock_icon: Anh::create_image("/interface/lock.img"),
            img_star_rebuild: Anh::create_image("/interface/rebuild.img"),
            img_star_rebuild2: Anh::create_image("/interface/rebuild2.img"),
            fra_event: KhungAnh::from_image(
                Anh::create_image("/interface/event.img"),
                22,
                22,
            ),
            img_world_map: Anh::create_image("/interface/worldmap.img"),
            img_color_hp_small: Anh::create_image("/interface/imghpsmall.png"),
            img_color_hp_small_back: Anh::create_image("/interface/imghpsmall_back.png"),
            fra_level_up: KhungAnh::from_image(lv_up_img, lv_up_w, lv_up_h),
            img_icon_auto: Anh::create_image("/interface/iconauto.png"),
            img_icon_xp: Anh::create_image("/interface/iconxp.png"),
            img_delay_skill: Anh::create_image("/interface/delayskill.png"),
            img_color_item: Anh::create_image("/interface/coloritem.png"),
            fra_close: KhungAnh::from_image(Anh::create_image("/point/close.img"), 14, 14),
        }
    }
}

pub struct GiaoDienNen;

impl GiaoDienNen {
    pub fn paint_rect_low_graphic(g: &mut DoHoa, x: i32, y: i32, w: i32, h: i32, idx: usize) {
        let c = TAB_COLOR_LOW[idx.min(TAB_COLOR_LOW.len() - 1)];
        g.set_color(c);
        g.fill_rect(x, y, w, h, false);
    }

    pub fn paint_dialog(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        w: i32,
        mut h: i32,
        mut tab_idx: usize,
        low_graphic: bool,
    ) {
        let w = w.max(35);
        let n6 = (w - 6) / 32;
        let n7 = (h - 6) / 32;
        if h % 2 != 0 {
            h += 1;
        }
        if low_graphic {
            if tab_idx > 2 {
                tab_idx = if tab_idx == 8 || tab_idx == 12 { 4 } else { 3 };
            }
            g.set_color(AV_COLOR_DIA[0]);
            g.fill_rect(x, y, w, h, false);
            g.set_color(AV_COLOR_DIA[4]);
            g.draw_rect(x + 1, y + 1, w - 3, h - 3, false);
            Self::paint_rect_low_graphic(g, x + 3, y + 3, w - 6, h - 6, tab_idx);
            return;
        }

        if let Some(Some(ref tile)) = assets.img_tab.get(tab_idx) {
            if h < 32 {
                for i in 0..=n6 {
                    for j in 0..=n7 {
                        let dx = if i == n6 { x - 3 + w - 32 } else { x + 3 + i * 32 };
                        let dy = if j == n7 { y } else { y + 3 + 32 * j };
                        g.draw_region(tile, 0, 0, 32, h, 0, dx, dy, TOP | LEFT, false);
                    }
                }
            } else {
                for i in 0..=n6 {
                    for j in 0..=n7 {
                        let dx = if i == n6 { x - 3 + w - 32 } else { x + 3 + i * 32 };
                        let dy = if j == n7 { y - 3 + h - 32 } else { y + 3 + 32 * j };
                        g.draw_image(tile, dx, dy, TOP | LEFT, false);
                    }
                }
            }
        }
        if let Some(ref popup) = assets.img_popup {
            g.draw_region(popup, 0, 0, 5, 5, 0, x, y, TOP | LEFT, false);
            g.draw_region(popup, 0, 5, 5, 5, 0, x + w - 5, y, TOP | LEFT, false);
            g.draw_region(popup, 0, 15, 5, 5, 0, x, y + h - 5, TOP | LEFT, false);
            g.draw_region(popup, 0, 10, 5, 5, 0, x + w - 5, y + h - 5, TOP | LEFT, false);
        }
        g.set_color(AV_COLOR_DIA[0]);
        g.fill_rect(x + 3, y, w - 6, 1, false);
        g.fill_rect(x, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[1]);
        g.fill_rect(x + 3, y + 1, w - 6, 1, false);
        g.fill_rect(x + 1, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[2]);
        g.fill_rect(x + 3, y + 2, w - 6, 1, false);
        g.fill_rect(x + 2, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[2]);
        g.fill_rect(x + 3, y + h - 1, w - 6, 1, false);
        g.fill_rect(x + w - 1, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[4]);
        g.fill_rect(x + 3, y + h - 2, w - 6, 1, false);
        g.fill_rect(x + w - 2, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[0]);
        g.fill_rect(x + 3, y + h - 3, w - 6, 1, false);
        g.fill_rect(x + w - 3, y + 3, 1, h - 6, false);
    }

    pub fn paint_dialog_new(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        w: i32,
        mut h: i32,
        tab_idx: usize,
        low_graphic: bool,
    ) {
        if low_graphic {
            Self::paint_dialog(g, assets, x, y, w, h, tab_idx, true);
            return;
        }
        let n6 = (w - 6) / 32;
        let n7 = (h - 6) / 32;
        if h % 2 != 0 {
            h += 1;
        }
        if let Some(Some(ref tile)) = assets.img_tab.get(tab_idx) {
            for i in 0..=n6 {
                for j in 0..=n7 {
                    if j > 1 && j < n7 - 1 && i != 0 && i != n6 {
                        continue;
                    }
                    let dx = if i == n6 { x - 3 + w - 32 } else { x + 3 + i * 32 };
                    let dy = if j == n7 { y - 3 + h - 32 } else { y + 3 + 32 * j };
                    g.draw_image(tile, dx, dy, TOP | LEFT, false);
                }
            }
        }
        if let Some(ref popup) = assets.img_popup {
            g.draw_region(popup, 0, 0, 5, 5, 0, x, y, TOP | LEFT, false);
            g.draw_region(popup, 0, 5, 5, 5, 0, x + w - 5, y, TOP | LEFT, false);
            g.draw_region(popup, 0, 15, 5, 5, 0, x, y + h - 5, TOP | LEFT, false);
            g.draw_region(popup, 0, 10, 5, 5, 0, x + w - 5, y + h - 5, TOP | LEFT, false);
        }
        g.set_color(AV_COLOR_DIA[0]);
        g.fill_rect(x + 3, y, w - 6, 1, false);
        g.fill_rect(x, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[1]);
        g.fill_rect(x + 3, y + 1, w - 6, 1, false);
        g.fill_rect(x + 1, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[2]);
        g.fill_rect(x + 3, y + 2, w - 6, 1, false);
        g.fill_rect(x + 2, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[2]);
        g.fill_rect(x + 3, y + h - 1, w - 6, 1, false);
        g.fill_rect(x + w - 1, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[4]);
        g.fill_rect(x + 3, y + h - 2, w - 6, 1, false);
        g.fill_rect(x + w - 2, y + 3, 1, h - 6, false);
        g.set_color(AV_COLOR_DIA[0]);
        g.fill_rect(x + 3, y + h - 3, w - 6, 1, false);
        g.fill_rect(x + w - 3, y + 3, 1, h - 6, false);
    }

    pub fn paint_tab_new(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        w: i32,
        mut h: i32,
        paint_top_crest: bool,
        tab_idx: usize,
        low_graphic: bool,
    ) {
        if low_graphic {
            Self::paint_dialog(g, assets, x, y, w, h, tab_idx, true);
            return;
        }
        if h < 32 {
            h = 32;
        }
        let wimg = assets.wimg;
        g.set_color(AV_COLOR[0]);
        g.fill_rect(x + wimg - 2, y + 3, w - 2 * wimg + 4, h - 5, false);
        g.fill_rect(x + 4, y + wimg - 2, w - 8, h - 2 * wimg + 4, false);
        g.set_color(AV_COLOR[1]);
        g.fill_rect(x + wimg - 2, y + 4, w - 2 * wimg + 4, h - 7, false);
        g.fill_rect(x + 5, y + wimg - 2, w - 10, h - 2 * wimg + 4, false);
        g.set_color(AV_COLOR[0]);
        g.fill_rect(x + wimg - 2, y + 5, w - 2 * wimg + 4, h - 9, false);
        g.fill_rect(x + 6, y + wimg - 2, w - 12, h - 2 * wimg + 4, false);
        g.set_color(AV_COLOR[2]);
        g.fill_rect(x + 7, y + 6, w - 14, h - 12, false);

        if let Some(Some(ref tile)) = assets.img_tab.get(tab_idx) {
            let max_i = (w - 15) / 32;
            let max_j = (h - 11) / 32;
            for i in 0..=max_i {
                for j in 0..=max_j {
                    let dx = if i == max_i { x + w - 39 } else { x + 8 + i * 32 };
                    let dy = if j == max_j { y + h - 37 } else { y + 7 + j * 32 };
                    g.draw_image(tile, dx, dy, TOP | LEFT, false);
                }
            }
        }
        if let Some(ref t0) = assets.tab[0] {
            g.draw_image(t0, x, y, TOP | LEFT, false);
            g.draw_region(t0, 0, 0, wimg, wimg, TRANS_MIRROR, x + w - wimg, y, TOP | LEFT, false);
        }
        if let Some(ref t1) = assets.tab[1] {
            g.draw_image(t1, x + 2, y + h - wimg, TOP | LEFT, false);
            g.draw_region(t1, 0, 0, 30, 30, TRANS_MIRROR, x + w - 32, y + h - wimg, TOP | LEFT, false);
        }
        if paint_top_crest {
            if let Some(ref t2) = assets.tab[2] {
                g.draw_image(t2, x + w / 2, y + 2, HCENTER | VCENTER, false);
            }
        }
    }

    pub fn paint_rect_nice(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        w: i32,
        mut h: i32,
        mut tab_idx: usize,
        low_graphic: bool,
    ) {
        if h % 2 == 1 {
            h += 1;
        }
        if low_graphic {
            if tab_idx > 2 {
                tab_idx = if tab_idx == 8 || tab_idx == 12 { 4 } else { 3 };
            }
            Self::paint_rect_low_graphic(g, x, y, w, h, tab_idx);
            return;
        }
        if let Some(Some(ref tile)) = assets.img_tab.get(tab_idx) {
            let max_i = w / 32;
            let max_j = h / 32;
            for i in 0..=max_i {
                for j in 0..=max_j {
                    let dx = if i == max_i { x + w - 32 } else { x + i * 32 };
                    let dy = if j == max_j { y + h - 32 } else { y + j * 32 };
                    g.draw_image(tile, dx, dy, TOP | LEFT, false);
                }
            }
        }
    }

    pub fn paint_rect_text(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        focused: bool,
    ) {
        g.set_color(if focused { -132648 } else { -4155296 });
        let sy = if focused { 30 } else { 0 };
        if let Some(ref img) = assets.img_textfield {
            g.draw_region(img, 0, sy, 4, 15, 0, x, y, TOP | LEFT, true);
            g.draw_region(img, 0, sy + 15, 4, 15, 0, x + w - 4, y + h - 15, TOP | LEFT, true);
            g.draw_region(img, 0, sy + 11, 4, 4, 0, x, y + h - 4, TOP | LEFT, true);
            g.draw_region(img, 0, sy + 15, 4, 4, 0, x + w - 4, y, TOP | LEFT, true);
        }
        g.fill_rect(x + 4, y, w - 8, h, true);
        g.fill_rect(x, y + 4, w, h - 8, true);
    }

    pub fn paint_form_list(
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        title: &str,
        h_command: i32,
        low_graphic: bool,
    ) {
        Self::paint_dialog_new(g, assets, x - 6, y - 6, w + 12, h + 12, 0, low_graphic);
        Self::paint_rect_nice(g, assets, x, y + h_command, w, h - h_command, 2, low_graphic);
        Self::paint_name_item(g, fonts, x + w / 2, y + h_command / 4, w, title, 7);
    }

    pub fn paint_name_item(
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        x: i32,
        y: i32,
        _max_w: i32,
        s: &str,
        color_id: i32,
    ) {
        fonts
            .by_color_name(color_id)
            .draw_string(g, s, x, y, ALIGN_CENTER, true);
    }

    pub fn font_3d_white(g: &mut DoHoa, fonts: &BoPhongChu, s: &str, x: i32, y: i32, align: i32) {
        fonts.tahoma_7b_black.draw_string(g, s, x + 1, y + 1, align, true);
        fonts.tahoma_7b_white.draw_string(g, s, x, y, align, true);
    }

    pub fn font_3d_color(
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        s: &str,
        x: i32,
        y: i32,
        align: i32,
        color_id: i32,
    ) {
        fonts.tahoma_7b_black.draw_string(g, s, x + 1, y + 1, align, true);
        fonts.by_color_name(color_id).draw_string(g, s, x, y, align, true);
    }

    pub fn font_3d_color_and_color(
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        s: &str,
        x: i32,
        y: i32,
        align: i32,
        c1: i32,
        c2: i32,
    ) {
        fonts.by_color_name(c1).draw_string(g, s, x + 1, y + 1, align, true);
        fonts.by_color_name(c2).draw_string(g, s, x, y, align, true);
    }

    pub fn font_border_color(
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        s: &str,
        x: i32,
        y: i32,
        align: i32,
        color_id: i32,
    ) {
        fonts.tahoma_7b_black.draw_string(g, s, x - 1, y - 1, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x + 1, y - 1, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x - 1, y, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x + 1, y, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x - 1, y + 1, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x + 1, y + 1, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x, y - 1, align, false);
        fonts.tahoma_7b_black.draw_string(g, s, x, y + 1, align, false);
        fonts.by_color_name(color_id).draw_string(g, s, x, y, align, false);
    }
}
