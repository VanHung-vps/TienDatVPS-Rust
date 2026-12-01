use std::collections::BTreeMap;

use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, TRANS_NONE, VCENTER};
use crate::clib::session_me::PhienMang;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{DoiTuongGame, KhoAnhGame};
use crate::game_objects::pet_mount::pet_sheet_region;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::item::{HanhTrang, VatPham};
use crate::screen::tab_screen::item_cell_size;
use crate::ui::chat::{draw_colored_text, MAIN_TAB_TEXT_COLORS};

pub const VIEW_OTHER: i8 = 0;
pub const THACH_DAU_OTHER: i8 = 1;
const DETAIL_LINE_H: i32 = 14;
const DETAIL_HEADER_H: i32 = 22;
const DETAIL_FOOTER_H: i32 = 26;
const DETAIL_MAX_W: i32 = 200;
const DETAIL_GAP: i32 = 6;
const DETAIL_GEM_CELL: i32 = 18;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacXemNick {
    None,
    Closed,
    OpenInteractionMenu,
    BuyFashionItem { seller_id: i16, item_id: i16 },
    Challenge { target: String, accept: bool },
}

pub struct XemTruocPet {
    pub image_id: i16,
    pub kind: i16,
    pub frame_rows: i32,
}

pub struct DuLieuThuCuoi {
    pub experience: String,
    pub stats: Vec<String>,
}

impl XemTruocPet {
    fn frame_region(&self, width: i32, height: i32, tick: i32) -> Option<(i32, i32, i32, i32)> {
        let idle: &[i32] = match self.kind {
            0 | 3 => &[1],
            1 => &[2, 2, 2, 3, 3, 3, 4, 4, 3],
            _ => &[0, 0, 0, 0, 1, 1, 1, 1],
        };
        let frame = idle[tick.max(0) as usize % idle.len()];
        pet_sheet_region(width, height, self.frame_rows, frame)
    }
}

struct ChiTietTrangBi<'a> {
    item: &'a VatPham,
    title: Vec<String>,
    header_h: i32,
    lines: Vec<(String, i8)>,
    gems: Vec<Option<i16>>,
    gems_per_row: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl ChiTietTrangBi<'_> {
    fn body_height(&self) -> i32 {
        let bottom = if self.item.can_sell_for_other == 1 { DETAIL_FOOTER_H } else { 4 };
        self.h - self.header_h - bottom
    }

    fn gems_height(&self) -> i32 {
        self.gems.len().div_ceil(self.gems_per_row) as i32 * DETAIL_GEM_CELL
    }

    fn max_scroll(&self) -> i32 {
        (self.gems_height() + self.lines.len() as i32 * DETAIL_LINE_H - self.body_height()).max(0)
    }

    fn scrollbar(&self, limit: i32) -> Option<(i32, i32, i32)> {
        let body_h = self.body_height();
        if limit <= 0 || body_h < 4 {
            return None;
        }
        let thumb_h = (body_h * body_h / (body_h + limit)).clamp(4, body_h);
        Some((self.y + self.header_h, thumb_h, body_h - thumb_h))
    }

    fn buy_button(&self) -> Option<(i32, i32)> {
        (self.item.can_sell_for_other == 1).then_some((self.x + self.w - 32, self.y + self.h - 13))
    }
}

struct KeoChiTiet {
    start_y: i32,
    start_scroll: i32,
    limit: i32,
    thumb_travel: Option<i32>,
}

/// Character inspection with equipment and fashion pages.
pub struct ManXemNick {
    pub is_show: bool,
    pub target: DoiTuongGame,
    pub equips: BTreeMap<u8, VatPham>,
    pub pet_info: Option<XemTruocPet>,
    pub mount_profile: Option<DuLieuThuCuoi>,
    pub kind: i8,
    viewer_class: i8,
    pub index_tab: usize, // 0 = equips 0..11, 12 = fashion/extra 12..23
    pub id_select: Option<usize>,
    pub tooltip_scroll_y: i32,
    details_drag: Option<KeoChiTiet>,
    pub w_screen: i32,
    pub h_screen: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub x_equip: i32,
    pub y_equip: i32,
    pub w_size: i32,
}

impl ManXemNick {
    pub fn new(w_screen: i32, h_screen: i32, is_touch: bool) -> Self {
        let mut s = Self {
            is_show: false,
            target: DoiTuongGame::default(),
            equips: BTreeMap::new(),
            pet_info: None,
            mount_profile: None,
            kind: VIEW_OTHER,
            viewer_class: -1,
            index_tab: 0,
            id_select: None,
            tooltip_scroll_y: 0,
            details_drag: None,
            w_screen,
            h_screen,
            x: 0,
            y: 0,
            w: 180,
            x_equip: 0,
            y_equip: 0,
            w_size: 26,
        };
        s.resize(w_screen, h_screen, is_touch);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32, is_touch: bool) {
        self.details_drag = None;
        self.w_screen = w_screen;
        self.h_screen = h_screen;
        self.w = if w_screen < 200 || h_screen < 200 { 160 } else { 180 };
        self.w_size = item_cell_size(w_screen, h_screen, is_touch);
        self.x = (w_screen - self.w) / 2;
        self.y = (h_screen / 2 - self.w / 2 - if is_touch { 0 } else { 12 }).max(0);
        self.x_equip = self.x + self.w / 2 - 6 * self.w_size / 2;
        self.y_equip = self.y + self.w / 3 * 2;
    }

    fn equipment_cell(&self, slot: usize) -> (i32, i32) {
        let x = self.x_equip + (slot % 6) as i32 * self.w_size;
        let y = self.y_equip + (slot / 6) as i32 * self.w_size;
        (x, y)
    }

    pub fn open(
        &mut self,
        target: DoiTuongGame,
        equips: BTreeMap<u8, VatPham>,
        pet_info: Option<XemTruocPet>,
        kind: i8,
        viewer_class: i8,
    ) {
        self.details_drag = None;
        self.target = target;
        self.equips = equips;
        self.pet_info = pet_info;
        self.mount_profile = None;
        self.kind = kind;
        self.viewer_class = viewer_class;
        self.index_tab = 0;
        self.id_select = None;
        self.tooltip_scroll_y = 0;
        self.is_show = true;
    }

    pub fn open_mount(&mut self, target: DoiTuongGame, equips: BTreeMap<u8, VatPham>, profile: DuLieuThuCuoi) {
        let viewer_class = target.clazz;
        self.open(target, equips, None, VIEW_OTHER, viewer_class);
        self.mount_profile = Some(profile);
    }

    pub fn handle_key(&mut self, code: u32) -> ThaoTacXemNick {
        if !self.is_show {
            return ThaoTacXemNick::None;
        }
        if matches!(code, 2 | 4 | 5 | 6 | 8 | 13) {
            self.details_drag = None;
        }
        match code {
            13 => {
                if self.id_select.is_some() {
                    self.id_select = None;
                    return ThaoTacXemNick::None;
                }
                self.is_show = false;
                ThaoTacXemNick::Closed
            }
            4 => {
                let cur = self.id_select.unwrap_or(0);
                self.id_select = Some(cur.saturating_sub(1));
                self.tooltip_scroll_y = 0;
                ThaoTacXemNick::None
            }
            6 => {
                let cur = self.id_select.map(|c| (c + 1).min(11)).unwrap_or(0);
                self.id_select = Some(cur);
                self.tooltip_scroll_y = 0;
                ThaoTacXemNick::None
            }
            2 => {
                let cur = self.id_select.unwrap_or(0);
                self.id_select = Some(if cur >= 6 { cur - 6 } else { cur });
                self.tooltip_scroll_y = 0;
                ThaoTacXemNick::None
            }
            8 => {
                let cur = self.id_select.unwrap_or(0);
                self.id_select = Some(if cur < 6 { cur + 6 } else { cur });
                self.tooltip_scroll_y = 0;
                ThaoTacXemNick::None
            }
            5 if self.mount_profile.is_none() => {
                self.index_tab = if self.index_tab == 0 { 12 } else { 0 };
                self.id_select = None;
                self.tooltip_scroll_y = 0;
                ThaoTacXemNick::None
            }
            _ => ThaoTacXemNick::None,
        }
    }

    pub fn handle_click(&mut self, px: i32, py: i32, fonts: &BoPhongChu, inven: &HanhTrang) -> ThaoTacXemNick {
        if !self.is_show {
            return ThaoTacXemNick::None;
        }
        if (px - (self.x + self.w - 12)).abs() <= 14 && (py - (self.y + 10)).abs() <= 14 {
            self.is_show = false;
            return ThaoTacXemNick::Closed;
        }
        if let Some(details) = self.equipment_details(fonts, inven) {
            if px >= details.x && px < details.x + details.w && py >= details.y && py < details.y + details.h {
                if let Some((bx, by)) = details.buy_button() {
                    if (px - bx).abs() <= 28 && (py - by).abs() <= 10 {
                        return ThaoTacXemNick::BuyFashionItem {
                            seller_id: self.target.id as i16,
                            item_id: details.item.id as i16,
                        };
                    }
                }
                return ThaoTacXemNick::None;
            }
        }

        // `cmdnext` / `cmdback` (`Trang bị 2` / `Trang bị 1`, `Info_Other_Player.java:102-103`: `xbegin + 40, yEquip - 15`)
        let toggle_cx = self.x + 40;
        let toggle_cy = self.y_equip - 15;
        if self.mount_profile.is_none() && (px - toggle_cx).abs() <= 34 && (py - toggle_cy).abs() <= 12 {
            self.index_tab = if self.index_tab == 0 { 12 } else { 0 };
            self.id_select = None;
            self.tooltip_scroll_y = 0;
            return ThaoTacXemNick::None;
        }

        // Challenge accept button (`cmdOkThachDau`, `Info_Other_Player.java:95`: `xbegin + wScreen/2, ybegin + wScreen + 15`)
        if self.kind == THACH_DAU_OTHER {
            let bx = self.x + self.w / 2;
            let by = self.y + self.w + 15;
            if (px - bx).abs() <= 42 && (py - by).abs() <= 15 {
                self.is_show = false;
                return ThaoTacXemNick::Challenge {
                    target: self.target.name.clone(),
                    accept: true,
                };
            }
        }

        // 6x2 equipment grid (`Info_Other_Player.java:444-456`)
        for slot in 0..12 {
            let (sx, sy) = self.equipment_cell(slot);
            if px >= sx && px < sx + self.w_size && py >= sy && py < sy + self.w_size {
                if self.id_select != Some(slot) {
                    self.id_select = Some(slot);
                    self.tooltip_scroll_y = 0;
                }
                return ThaoTacXemNick::None;
            }
        }

        let avatar_x = self.x + self.w / 2 - 25;
        let avatar_y = self.y + 30;
        if self.mount_profile.is_none() && (avatar_x..avatar_x + 50).contains(&px) && (avatar_y..avatar_y + 70).contains(&py) {
            return ThaoTacXemNick::OpenInteractionMenu;
        }

        // Tapping outside dialog closes tooltip first, then closes dialog
        if px < self.x || px > self.x + self.w || py < self.y || py > self.y + self.w {
            if self.id_select.is_some() {
                self.id_select = None;
            } else {
                self.is_show = false;
                return ThaoTacXemNick::Closed;
            }
        } else {
            self.id_select = None;
        }
        ThaoTacXemNick::None
    }

    fn equipment_details(&self, fonts: &BoPhongChu, inven: &HanhTrang) -> Option<ChiTietTrangBi<'_>> {
        let sel = self.id_select?;
        let item = self.equips.get(&((sel + self.index_tab) as u8))?;
        let mut attributes = item.tooltip_lines(
            inven, "Vàng", "Ngọc", &["Chiến Binh", "Sát thủ", "Pháp Sư", "Xạ Thủ"],
            self.viewer_class, "Lv yêu cầu: ", None,
        );
        attributes.insert(0, (item.identity_caption(), 0));
        let name = item.display_name();
        let title_font = fonts.by_color_name(i32::from(item.color_name_item));
        let preferred_w = attributes.iter()
            .flat_map(|(text, color)| text.lines().map(move |line| (line, *color)))
            .map(|(line, color)| draw_colored_text(fonts, color).get_width(line))
            .fold(title_font.get_width(&name), i32::max);
        let w = (preferred_w + 20).clamp(110, DETAIL_MAX_W).min(self.w_screen - 8).max(1);
        let title_width = (w - 14).max(1);
        let mut title = title_font.split_font_array(&name, title_width);
        if title.len() > 2 {
            title[1] = title_font.fit_width(&title[1..].join(" "), title_width).into_owned();
            title.truncate(2);
        }
        let header_h = DETAIL_HEADER_H + (title.len().saturating_sub(1) as i32) * DETAIL_LINE_H;
        let mut lines = Vec::new();
        for (line, color) in attributes {
            let font = draw_colored_text(fonts, color);
            lines.extend(font.split_font_array(&line, (w - 20).max(1)).into_iter().map(|line| (line, color)));
        }
        let bottom = if item.can_sell_for_other == 1 { DETAIL_FOOTER_H } else { 4 };
        let gems: Vec<_> = item.minfo.iter()
            .filter(|info| inven.attr_meta.get(info.id).is_some_and(|meta| meta.is_percent == 4))
            .map(|info| i16::try_from(info.value).ok().filter(|id| *id >= 0))
            .collect();
        let gems_per_row = ((w - 20) / DETAIL_GEM_CELL).max(1) as usize;
        let gem_height = gems.len().div_ceil(gems_per_row) as i32 * DETAIL_GEM_CELL;
        let total_height = header_h + bottom + (gem_height + lines.len() as i32 * DETAIL_LINE_H).max(DETAIL_LINE_H);
        let (cell_x, cell_y) = self.equipment_cell(sel);
        let x = (cell_x + (self.w_size - w) / 2).clamp(4, (self.w_screen - w - 4).max(4));
        let bottom_y = cell_y + self.w_size + DETAIL_GAP;
        let available_below = self.h_screen - bottom_y - 4;
        let min_height = header_h + bottom + DETAIL_LINE_H;
        let use_below = available_below >= total_height.min(min_height + DETAIL_LINE_H);
        let space = if use_below { available_below } else { cell_y - DETAIL_GAP - 4 };
        let h = total_height.min(154).min(space.max(min_height));
        let y = if use_below { bottom_y } else { (cell_y - h - DETAIL_GAP).max(4) };
        Some(ChiTietTrangBi { item, title, header_h, lines, gems, gems_per_row, x, y, w, h })
    }

    pub fn scroll_details(&mut self, delta: i32, fonts: &BoPhongChu, inven: &HanhTrang) {
        let limit = self.equipment_details(fonts, inven).map(|d| d.max_scroll()).unwrap_or(0);
        self.tooltip_scroll_y = self.tooltip_scroll_y.saturating_add(delta).clamp(0, limit);
    }

    pub(crate) fn begin_details_drag(&mut self, x: i32, y: i32, fonts: &BoPhongChu, inven: &HanhTrang) {
        self.details_drag = None;
        if !self.is_show {
            return;
        }
        let Some(details) = self.equipment_details(fonts, inven) else { return };
        let limit = details.max_scroll();
        let Some((body_y, thumb_h, thumb_travel)) = details.scrollbar(limit) else { return };
        if !(details.x..details.x + details.w).contains(&x)
            || !(body_y..body_y + details.body_height()).contains(&y)
        {
            return;
        }
        let start_scroll = self.tooltip_scroll_y.clamp(0, limit);
        let thumb_y = body_y + thumb_travel * start_scroll / limit;
        let on_thumb = x >= details.x + details.w - 9
            && (thumb_y..thumb_y + thumb_h).contains(&y);
        self.details_drag = Some(KeoChiTiet {
            start_y: y,
            start_scroll,
            limit,
            thumb_travel: (on_thumb && thumb_travel > 0).then_some(thumb_travel),
        });
    }

    pub(crate) fn drag_details_to(&mut self, y: i32, is_pointer_move: bool) -> bool {
        let Some(drag) = &self.details_drag else { return false };
        let delta = y - drag.start_y;
        if !is_pointer_move && delta.abs() < 4 {
            return false;
        }
        let offset = match drag.thumb_travel {
            Some(travel) => (i64::from(delta) * i64::from(drag.limit) / i64::from(travel))
                .clamp(-i64::from(drag.limit), i64::from(drag.limit)) as i32,
            None => -delta,
        };
        self.tooltip_scroll_y = drag.start_scroll.saturating_add(offset).clamp(0, drag.limit);
        true
    }

    pub(crate) fn end_details_drag(&mut self) {
        self.details_drag = None;
    }

    fn paint_pet(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        tick: i32,
    ) {
        let Some(pet) = &self.pet_info else { return };
        if world_imgs.get_pet_img(pet.image_id, session).is_none() {
            return;
        }
        let Some(image) = world_imgs.pet.get(&pet.image_id).and_then(|slot| slot.img.as_ref()) else {
            return;
        };
        let x = self.x + self.w / 2 + 30;
        let y = self.y + 95 - self.w_size / 2;
        let paint_shadow = |g: &mut DoHoa| {
            if let Some(shadow) = &assets.img_shadow {
                g.draw_image(shadow, x, y + 10, HCENTER | VCENTER, false);
            }
        };

        if let Some(animation) = world_imgs.pet_animations.get(&pet.image_id) {
            if let Some(animation) = animation {
                paint_shadow(g);
                animation.paint(g, image, x, y + if animation.flies { 15 } else { 0 }, tick);
            }
        } else if let Some((sx, sy, w, h)) = pet.frame_region(image.width, image.height, tick) {
            let mut bottom = y + self.w_size / 2;
            if pet.kind != 2 {
                paint_shadow(g);
                bottom -= 10;
            }
            g.draw_region(image, sx, sy, w, h, TRANS_NONE, x, bottom, HCENTER | BOTTOM, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        inven: &mut HanhTrang,
        session: Option<&PhienMang>,
        game_tick: i32,
        low_graphic: bool,
        show_item_details: bool,
    ) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        let title = fonts.tahoma_7b_white.fit_width(&self.target.name, self.w - 50);
        GiaoDienNen::paint_form_list(
            g,
            assets,
            fonts,
            self.x,
            self.y,
            self.w,
            self.w,
            &title,
            25,
            low_graphic,
        );

        if let Some(profile) = &self.mount_profile {
            let x = self.x + 9;
            let y = self.y + 27;
            let text_width = self.w - 76;
            let font = &fonts.tahoma_7_white;
            let summary = format!("Cấp {} + {}", self.target.lv, profile.experience);
            font.draw_string(g, &font.fit_width(&summary, self.w - 18), x, y, ALIGN_LEFT, false);
            let body_y = y + 14;
            let body_h = (self.y_equip - body_y - 4).max(0);
            g.with_intersected_clip(x, body_y, text_width, body_h, |g| {
                let lines = profile.stats.iter().flat_map(|stat| font.split_font_array(stat, text_width));
                for (i, line) in lines.take(body_h.div_euclid(12) as usize).enumerate() {
                    font.draw_string(g, &line, x, body_y + i as i32 * 12, ALIGN_LEFT, false);
                }
            });
            g.with_intersected_clip(self.x + self.w - 72, body_y, 69, body_h, |g| {
                self.target.paint_mount_preview(g, parts, world_imgs, session, self.x + self.w - 36, self.y_equip - 8, game_tick);
            });
        } else {
            self.paint_character_summary(g, assets, fonts, parts, world_imgs, session, game_tick);
        }

        // 12 equipment / fashion slots (`Info_Other_Player.java:244-259`)
        for slot in 0..12usize {
            let (sx, sy) = self.equipment_cell(slot);
            let key = (slot + self.index_tab) as u8;
            if let Some(item) = self.equips.get(&key) {
                g.with_intersected_clip(sx + 1, sy + 1, self.w_size - 1, self.w_size - 1, |g| {
                    inven.paint_item_icon_ex(
                        g,
                        assets,
                        fonts,
                        item,
                        sx + self.w_size / 2,
                        sy + self.w_size / 2,
                        game_tick as u32,
                        true,
                        self.w_size,
                    );
                });
            } else if self.index_tab < 12 && self.mount_profile.is_none() {
                if let Some(Some(ref icon_strip)) = assets.img_tab.get(6) {
                    g.draw_region(
                        icon_strip,
                        0,
                        slot as i32 * 20,
                        20,
                        20,
                        0,
                        sx + self.w_size / 2,
                        sy + self.w_size / 2,
                        HCENTER | VCENTER,
                        false,
                    );
                }
            }
            g.set_color(MAIN_TAB_TEXT_COLORS[4]);
            g.draw_rect(sx, sy, self.w_size, self.w_size, false);
        }

        if let Some(sel) = self.id_select {
            let (sel_x, sel_y) = self.equipment_cell(sel);
            g.set_color(MAIN_TAB_TEXT_COLORS[3]);
            g.draw_rect(sel_x, sel_y, self.w_size, self.w_size, false);
            g.set_color(MAIN_TAB_TEXT_COLORS[2]);
            g.draw_rect(sel_x + 1, sel_y + 1, self.w_size - 2, self.w_size - 2, false);
        }

        if self.kind == THACH_DAU_OTHER {
            let bx = self.x + self.w / 2;
            let by = self.y + self.w + 15;
            assets.fra_button.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, "Chấp nhận", bx, by - 6, ALIGN_CENTER);
        }

        // Authentic `fraButton2` page toggle (`Trang bị 2` / `Trang bị 1`, `Info_Other_Player.java:268-274`)
        if self.mount_profile.is_none() {
            let page_lbl = if self.index_tab == 0 { "Trang bị 2" } else { "Trang bị 1" };
            let toggle_cx = self.x + 40;
            let toggle_cy = self.y_equip - 15;
            assets.fra_button2.draw_frame(0, toggle_cx, toggle_cy, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, page_lbl, toggle_cx, toggle_cy - 6, ALIGN_CENTER);
        }


        let details = show_item_details.then(|| self.equipment_details(fonts, inven)).flatten();
        if let Some(details) = details {
            let ChiTietTrangBi { item, x, y, w, h, .. } = details;
            g.set_color(0x3f3930);
            g.fill_rect(x, y, w, h, false);
            g.with_intersected_clip(x + 1, y + 1, w - 2, h - 2, |g| {
                GiaoDienNen::paint_rect_nice(g, assets, x + 1, y + 1, w - 2, h - 2, 12, low_graphic);
            });
            g.set_color(MAIN_TAB_TEXT_COLORS[10]);
            g.draw_rect(x, y, w - 1, h - 1, false);
            let font = fonts.by_color_name(i32::from(item.color_name_item));
            for (row, title) in details.title.iter().enumerate() {
                font.draw_string(g, title, x + w / 2, y + 4 + row as i32 * DETAIL_LINE_H, ALIGN_CENTER, false);
            }

            let body_h = details.body_height();
            let body_y = y + details.header_h;
            let limit = details.max_scroll();
            let scroll = self.tooltip_scroll_y.min(limit);
            g.with_intersected_clip(x + 2, body_y, w - 9, body_h, |g| {
                for (index, gem) in details.gems.iter().enumerate() {
                    let gx = x + 7 + (index % details.gems_per_row) as i32 * DETAIL_GEM_CELL;
                    let gy = body_y + (index / details.gems_per_row) as i32 * DETAIL_GEM_CELL - scroll;
                    if gy >= body_y + body_h { break; }
                    if gy + DETAIL_GEM_CELL <= body_y { continue; }
                    g.set_color(MAIN_TAB_TEXT_COLORS[4]);
                    g.draw_rect(gx, gy, DETAIL_GEM_CELL - 2, DETAIL_GEM_CELL - 2, false);
                    if let Some(image_id) = gem.and_then(|id| inven.material_tem.get(&id).map(|item| item.image_id)) {
                        if let Some(icon) = inven.get_or_request_icon(7, image_id) {
                            g.draw_image(icon, gx + 8, gy + 8, HCENTER | VCENTER, false);
                        }
                    }
                }

                let stats_y = body_y + details.gems_height() - scroll;
                let first = ((body_y - stats_y).max(0) / DETAIL_LINE_H) as usize;
                for (index, (line, color)) in details.lines.iter().enumerate().skip(first) {
                    let row_y = stats_y + index as i32 * DETAIL_LINE_H;
                    if row_y >= body_y + body_h { break; }
                    draw_colored_text(fonts, *color).draw_string(g, line, x + 7, row_y, ALIGN_LEFT, false);
                }
            });
            if let Some((body_y, thumb_h, thumb_travel)) = details.scrollbar(limit) {
                let thumb_y = body_y + thumb_travel * scroll / limit;
                g.set_color(0xB7996C);
                g.fill_rect(x + w - 5, thumb_y, 2, thumb_h, false);
            }
            if let Some((bx, by)) = details.buy_button() {
                assets.fra_button2.draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
                GiaoDienNen::font_3d_white(g, fonts, "Mua", bx, by - 6, ALIGN_CENTER);
            }
        }

        assets
            .fra_close_menu
            .draw_frame(0, self.x + self.w - 12, self.y + 10, 0, HCENTER | VCENTER, g);
    }

    fn paint_character_summary(
        &self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan, world_imgs: &mut KhoAnhGame, session: Option<&PhienMang>,
        game_tick: i32,
    ) {
        let nx = self.x + 10;
        let mut ny = self.y + 27;
        if let Some(ref cl) = self.target.my_clan {
            let cx = self.x + self.w / 2;
            let short_w = (fonts.tahoma_7_yellow.get_width(&cl.short_name) + 14) / 2;
            if let Some(cimg) = world_imgs.get_clan_icon(cl.id_icon, session).cloned() {
                let ix = cx - short_w + 6;
                if cimg.height / 18 == 3 {
                    let cf = [0, 1, 2, 1][((game_tick.max(0) / 6) % 4) as usize];
                    g.draw_region(&cimg, 0, cf * 18, 18, 18, 0, ix, ny + 6, HCENTER | VCENTER, false);
                } else {
                    g.draw_image(&cimg, ix, ny + 6, HCENTER | VCENTER, false);
                }
                fonts.tahoma_7_yellow.draw_string(g, &cl.short_name, ix + 10, ny, ALIGN_LEFT, false);
            } else {
                fonts.tahoma_7_yellow.draw_string(
                    g,
                    &format!("[{}]", cl.short_name),
                    cx,
                    ny,
                    ALIGN_CENTER,
                    false,
                );
            }
            ny += 12;
        }
        fonts.tahoma_7_white.draw_string(
            g,
            &format!("Cấp: {}", self.target.lv),
            nx,
            ny,
            ALIGN_LEFT,
            false,
        );
        ny += 12;
        fonts.tahoma_7_white.draw_string(
            g,
            &fonts.tahoma_7_white.fit_width(&format!("HP: {}/{}", self.target.hp, self.target.max_hp), self.w - 20),
            nx,
            ny,
            ALIGN_LEFT,
            false,
        );

        self.paint_pet(g, assets, world_imgs, session, game_tick);

        // Character avatar preview (`Info_Other_Player.java:243`: `showObject.paintShowPlayer`)
        self.target.paint_show_player(
            g,
            assets,
            parts,
            session,
            self.x + self.w / 2,
            self.y + 90,
            0,
            game_tick,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspection_tooltip_covers_page_button_and_owns_clicks_in_the_overlap() {
        use crate::clib::m_image::Anh;
        use crate::model::frame_image::KhungAnh;
        let fonts = BoPhongChu::load_all();
        let mut inven = HanhTrang::default();
        let mut assets = TaiNguyenGiaoDien::load();
        let mut button = Anh::create_blank(64, 20);
        button.pixels.fill(0xffff00ff);
        assets.fra_button2 = KhungAnh::from_image(Some(button), 64, 20);
        for (w, h) in [(300, 300), (320, 230), (420, 300)] {
            let mut screen = ManXemNick::new(w, h, true);
            let item = VatPham {
                id: 31, item_name: "Danh hiệu Top 1 Chiến Binh mạnh nhất [Khóa]".into(),
                content: "2025-11-09 12:14:39\nSát thương: 10%\n".repeat(10),
                color_name_item: 2, ..Default::default()
            };
            screen.open(DoiTuongGame::default(), BTreeMap::from([(18, item)]), None, VIEW_OTHER, 0);
            screen.index_tab = 12; screen.id_select = Some(6);
            let details = screen.equipment_details(&fonts, &inven).unwrap();
            let (x, y) = (screen.x + 40, screen.y_equip - 15);
            assert!((details.x..details.x + details.w).contains(&x));
            assert!((details.y..details.y + details.h).contains(&y),
                "Fixture misses overlap at {w}x{h}: tooltip y={} h={}, button y={y}, header={} lines={}",
                details.y, details.h, details.header_h, details.lines.len());
            let mut frame = DoHoa::new(w, h);
            let mut parts = KhoAnhBoPhan::new();
            let mut images = KhoAnhGame::new();
            if let Ok(dir) = std::env::var("KNIGHT_INSPECTION_OVERLAY_QA_DIR") {
                let mut preview = DoHoa::new(w, h);
                screen.paint(&mut preview, &TaiNguyenGiaoDien::load(), &fonts, &mut parts, &mut images, &mut inven, None, 0, false, true);
                let path = std::path::Path::new(&dir).join(format!("inspection-{w}x{h}.png"));
                let file = std::fs::File::create(path).unwrap();
                let mut encoder = png::Encoder::new(file, w as u32, h as u32);
                encoder.set_color(png::ColorType::Rgb);
                let pixels: Vec<u8> = preview.buffer.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8]).collect();
                encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
            }
            screen.paint(&mut frame, &assets, &fonts, &mut parts, &mut images, &mut inven, None, 0, false, true);
            let overlap = (x - 25..x + 25).flat_map(|px| (y - 7..y + 7).map(move |py| (py * w + px) as usize));
            assert!(overlap.clone().all(|i| frame.buffer[i] != 0xff00ff), "Page button painted over tooltip at {w}x{h}");
            assert_eq!(screen.handle_click(x, y, &fonts, &inven), ThaoTacXemNick::None);
            assert_eq!((screen.index_tab, screen.id_select), (12, Some(6)), "Covered button changed equipment page");
            screen.scroll_details(i32::MAX, &fonts, &inven);
            assert!(screen.tooltip_scroll_y > 0);
            screen.handle_key(13);
            screen.handle_click(x, y, &fonts, &inven);
            assert_eq!((screen.index_tab, screen.id_select), (0, None));
        }
    }

    #[test]
    fn preview_paints_only_a_loaded_pet_with_usable_frames() {
        use crate::clib::m_image::Anh;
        use crate::game_objects::main_object::OAnh;
        use crate::game_objects::pet_mount::DongHinhPet;

        let mut screen = ManXemNick::new(320, 240, true);
        let id = i16::MAX - 10200;
        screen.pet_info = Some(XemTruocPet { image_id: id, kind: 0, frame_rows: 0 });
        let mut images = KhoAnhGame::new();
        images.pet.insert(id, OAnh::default());
        let mut assets = TaiNguyenGiaoDien::load();
        let mut shadow = Anh::create_blank(4, 2);
        shadow.pixels.fill(0xff333333);
        assets.img_shadow = Some(shadow);
        let mut g = DoHoa::new(320, 240);
        let baseline = g.buffer.clone();
        screen.paint_pet(&mut g, &assets, &mut images, None, 0);
        assert_eq!(g.buffer, baseline);

        let mut sheet = Anh::create_blank(8, 4);
        sheet.pixels.fill(0xff008822);
        images.pet.get_mut(&id).unwrap().img = Some(sheet);
        screen.paint_pet(&mut g, &assets, &mut images, None, 0);
        assert_eq!(g.buffer, baseline);

        // A custom sheet uses this region even when it has no regular sprite rows.
        let data = vec![
            1, 0, 3, 1, 2, 2,          // One source region.
            0, 1, 1, 0, 0, 0, 0, 0, 0, 0, // One frame with one part.
            0, 0, 1, 0,                // Empty sequence and idle frame zero.
        ];
        let animation = DongHinhPet::read(data).expect("valid pet animation");
        images.pet_animations.insert(id, Some(animation));
        screen.paint_pet(&mut g, &assets, &mut images, None, 0);
        let x = screen.x + screen.w / 2 + 30;
        let y = screen.y + 95 - screen.w_size / 2;
        assert_eq!(g.buffer[(y * g.width + x) as usize], 0x008822);
    }

    #[test]
    fn inspection_uses_the_same_cells_for_painting_and_tooltips_on_both_pages() {
        let fonts = BoPhongChu::load_all();
        let inven = HanhTrang::default();
        let mut screen = ManXemNick::new(320, 240, true);
        let armor = VatPham { id: 18, item_name: "Áo".into(), ..Default::default() };
        let pet = VatPham { id: 5, item_name: "Pet".into(), item_category: 9, ..Default::default() };
        screen.open(DoiTuongGame::default(), BTreeMap::from([(5, pet), (18, armor)]), None, VIEW_OTHER, 0);

        for (w, h, touch, expected_size) in [(320, 240, true, 26), (320, 230, true, 24), (220, 300, false, 20)] {
            screen.resize(w, h, touch);
            assert_eq!(screen.w_size, expected_size);
            screen.index_tab = 0;
            screen.id_select = None;
            let (x, y) = screen.equipment_cell(5);
            screen.handle_click(x + expected_size / 2, y + expected_size / 2, &fonts, &inven);
            assert_eq!(screen.equipment_details(&fonts, &inven).unwrap().item.id, 5);

            screen.handle_key(5);
            assert!(screen.id_select.is_none());
            let (x, y) = screen.equipment_cell(6);
            screen.handle_click(x + expected_size / 2, y + expected_size / 2, &fonts, &inven);
            assert_eq!(screen.equipment_details(&fonts, &inven).unwrap().item.id, 18);
        }
    }

    #[test]
    fn item_details_use_viewers_class_and_show_pet_damage_range() {
        use crate::model::item::{MauThuocTinh, ChiTietThuocTinh};

        let fonts = BoPhongChu::load_all();
        let mut inven = HanhTrang::default();
        inven.attr_meta[..4].clone_from_slice(&[
            MauThuocTinh { name: "Sát thương".into(), color: 1, is_percent: 0 },
            MauThuocTinh { name: "Ô ngọc".into(), color: 0, is_percent: 4 },
            MauThuocTinh { name: "Thời gian".into(), color: 1, is_percent: 2 },
            MauThuocTinh { name: "Ẩn".into(), color: 0, is_percent: 6 },
        ]);
        inven.hidden_attr_formats = vec![6];
        let mut screen = ManXemNick::new(320, 300, true);
        let armor = VatPham {
            id: 0,
            item_name: "Áo".into(),
            item_category: 3,
            class_char_item: 1,
            ..Default::default()
        };
        let pet = VatPham {
            id: 5,
            item_name: "Pet".into(),
            item_category: 9,
            type_only_item: 14,
            minfo: vec![
                ChiTietThuocTinh::new(3, 20),
                ChiTietThuocTinh::with_max_dam(0, 600, 800),
                ChiTietThuocTinh::new(2, 1500),
                ChiTietThuocTinh::new(1, 23),
                ChiTietThuocTinh::new(1, -1),
            ],
            ..Default::default()
        };
        let target = DoiTuongGame { clazz: 1, ..Default::default() };
        screen.open(target, BTreeMap::from([(0, armor), (5, pet)]), None, VIEW_OTHER, 0);
        screen.id_select = Some(0);
        assert_eq!(screen.equipment_details(&fonts, &inven).unwrap().lines[1], ("[Sát thủ]".into(), 6));

        screen.id_select = Some(5);
        let details = screen.equipment_details(&fonts, &inven).unwrap();
        assert_eq!(details.gems, [Some(23), None]);
        assert_eq!(details.lines[1..], [("Sát thương: 600-800".into(), 1), ("Thời gian: 1,5s".into(), 1)]);
    }

    #[test]
    fn dragging_the_thumb_reaches_the_last_stat_and_returns_to_the_first() {
        let fonts = BoPhongChu::load_all();
        let inven = HanhTrang::default();
        let mut screen = ManXemNick::new(423, 383, true);
        let item = VatPham {
            item_name: "Trang bị".into(),
            content: "Chỉ số của trang bị.\n".repeat(30),
            ..Default::default()
        };
        screen.open(DoiTuongGame::default(), BTreeMap::from([(0, item)]), None, VIEW_OTHER, 0);
        screen.id_select = Some(0);

        let details = screen.equipment_details(&fonts, &inven).unwrap();
        let limit = details.max_scroll();
        let (track_y, thumb_h, travel) = details.scrollbar(limit).unwrap();
        let x = details.x + details.w - 4;
        let y = track_y + thumb_h / 2;
        screen.begin_details_drag(x, y, &fonts, &inven);
        assert!(!screen.drag_details_to(y + 2, false));
        assert!(screen.drag_details_to(y + travel, false));
        assert_eq!(screen.tooltip_scroll_y, limit);
        assert!(screen.drag_details_to(y, true));
        assert_eq!(screen.tooltip_scroll_y, 0);
        screen.end_details_drag();
        assert!(!screen.drag_details_to(y + travel, true));
    }

    #[test]
    fn long_stats_scroll_and_purchase_uses_the_visible_button() {
        let fonts = BoPhongChu::load_all();
        let inven = HanhTrang::default();
        let mut screen = ManXemNick::new(423, 383, true);
        let item = VatPham {
            id: 19,
            item_name: "Áo vải".into(),
            content: "Phòng thủ khi chiến đấu.\n".repeat(22),
            can_sell_for_other: 1,
            ..Default::default()
        };
        screen.open(DoiTuongGame { id: 42, ..Default::default() }, BTreeMap::from([(0, item)]), None, VIEW_OTHER, 0);
        screen.id_select = Some(0);
        let details = screen.equipment_details(&fonts, &inven).unwrap();
        let limit = details.max_scroll();
        let (bx, by) = details.buy_button().unwrap();
        assert!(limit > 0);
        assert_eq!(screen.x, (screen.w_screen - screen.w) / 2);
        assert_eq!(details.y, screen.y_equip + screen.w_size + DETAIL_GAP);
        assert!(details.y + details.h <= screen.h_screen - 4);
        screen.scroll_details(i32::MAX, &fonts, &inven);
        assert_eq!(screen.tooltip_scroll_y, limit);
        assert_eq!(screen.handle_click(bx, by, &fonts, &inven),
            ThaoTacXemNick::BuyFashionItem { seller_id: 42, item_id: 19 });
        assert_eq!(screen.handle_key(13), ThaoTacXemNick::None);
        assert!(screen.is_show && screen.id_select.is_none());
    }
}
