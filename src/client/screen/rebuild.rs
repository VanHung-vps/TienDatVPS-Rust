use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, TRANS_MIRROR, VCENTER};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::item::{HanhTrang, VatPham};
use crate::model::rebuild::{CheDoRen, TrangThaiRen};
use crate::ui::chat::draw_colored_text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacRen {
    None,
    Close,
    ShowInfo,
    StartUpgrade { fast: bool },
    ClearSlot,
    RequestReplaceConfirm,
}

pub struct BangRen {
    pub is_show: bool,
    pub w_screen: i32,
    pub h_screen: i32,
    pub x_begin: i32,
    pub y_begin: i32,
    pub w_box: i32,
    pub h_box: i32,
    pub x_info: i32,
    pub y_info: i32,
    pub w_info: i32,
    pub info_scroll: i32,
    pub selected_inven_idx: Option<usize>,
}

impl BangRen {
    pub fn new(w: i32, h: i32) -> Self {
        let mut panel = Self {
            is_show: false,
            w_screen: w,
            h_screen: h,
            x_begin: 0,
            y_begin: 0,
            w_box: 166,
            h_box: 186,
            x_info: 0,
            y_info: 0,
            w_info: 0,
            info_scroll: 0,
            selected_inven_idx: None,
        };
        panel.resize(w, h);
        panel
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w_screen = w;
        self.h_screen = h;
        self.w_info = if w >= 360 { 170 } else { 0 };
        self.x_begin = (w - self.w_box - if self.w_info > 0 { self.w_info + 8 } else { 0 }) / 2;
        self.y_begin = (h / 2 - self.h_box / 2 + 4).max(40);
        self.x_info = self.x_begin + self.w_box + 8;
        self.y_info = self.y_begin;
        self.info_scroll = 0;
    }

    pub fn title(&self, mode: CheDoRen) -> &'static str {
        match mode {
            CheDoRen::Rebuild => "Cường hóa",
            CheDoRen::ReplacePlus => "Chuyển hóa",
            CheDoRen::RebuildWing => "Chế tạo Cánh",
            CheDoRen::KhamNgoc => "Khảm ngọc",
            CheDoRen::GhepNgoc => "Ghép ngọc",
            CheDoRen::DucLo => "Đục lỗ",
            CheDoRen::Any => "Hợp nguyên liệu",
        }
    }

    /// TabRebuildItem uses a separate native layout for transfer and for wings.
    pub(crate) fn positions(mode: CheDoRen, x: i32, y: i32, w: i32, h: i32) -> Vec<[i32; 2]> {
        let (cx, cy) = (x + w / 2, y + h / 2);
        match mode {
            CheDoRen::RebuildWing => vec![
                [cx - 46, cy + 26],
                [cx, cy - 52],
                [cx + 46, cy + 26],
                [cx - 46, cy - 26],
                [cx, cy + 52],
                [cx + 46, cy - 26],
                [cx, cy],
            ],
            CheDoRen::ReplacePlus => vec![[cx - 52, cy - 16], [cx + 52, cy - 16]],
            _ => vec![
                [cx - 52, cy - 16],
                [cx + 32, cy + 45],
                [cx + 52, cy - 16],
                [cx - 32, cy + 45],
                [cx, cy - 52],
                [cx, cy],
            ],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn buttons(
        rebuild: &TrangThaiRen,
        sw: i32,
        sh: i32,
        ix: i32,
        iy: i32,
        iw: i32,
        ih: i32,
    ) -> Vec<(&'static str, ThaoTacRen, i32, i32)> {
        let label = match rebuild.mode {
            CheDoRen::ReplacePlus => "Chuyển",
            CheDoRen::KhamNgoc => "Khảm",
            CheDoRen::DucLo => "Đục lỗ",
            CheDoRen::GhepNgoc => "Ghép",
            CheDoRen::RebuildWing if rebuild.item_wing.is_some() => "Nâng cấp",
            CheDoRen::RebuildWing => "Tạo cánh",
            CheDoRen::Any => "Hợp",
            CheDoRen::Rebuild if rebuild.is_dap_nhanh => "Đập nhanh",
            CheDoRen::Rebuild => "Cường hóa",
        };
        let primary = if rebuild.mode == CheDoRen::ReplacePlus {
            ThaoTacRen::RequestReplaceConfirm
        } else {
            ThaoTacRen::StartUpgrade {
                fast: rebuild.mode == CheDoRen::Rebuild && rebuild.is_dap_nhanh,
            }
        };
        if iw > 0 {
            vec![(label, primary, ix + iw / 2, iy + ih - 15)]
        } else {
            vec![
                (label, primary, 42, sh - 17),
                ("Thông tin", ThaoTacRen::ShowInfo, sw - 42, sh - 17),
            ]
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_forge_box_click(
        px: i32,
        py: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        ix: i32,
        iy: i32,
        iw: i32,
        ih: i32,
        sw: i32,
        sh: i32,
        rebuild: &TrangThaiRen,
    ) -> ThaoTacRen {
        if rebuild.is_begin_eff > 0 {
            return ThaoTacRen::None;
        }
        for (_, action, bx, by) in Self::buttons(rebuild, sw, sh, ix, iy, iw, ih) {
            if (px - bx).abs() <= 40 && (py - by).abs() <= 14 {
                return action;
            }
        }
        if rebuild.mode != CheDoRen::RebuildWing && rebuild.mode != CheDoRen::ReplacePlus {
            let slots = Self::positions(rebuild.mode, x, y, w, h);
            if (px - slots[5][0]).abs() <= 11 && (py - slots[5][1]).abs() <= 11 {
                return ThaoTacRen::ClearSlot;
            }
        }
        ThaoTacRen::None
    }

    pub fn handle_click(&mut self, px: i32, py: i32, rebuild: &TrangThaiRen) -> ThaoTacRen {
        if !self.is_show {
            return ThaoTacRen::None;
        }
        let close_x = if self.w_info > 0 {
            self.x_info + self.w_info - 8
        } else {
            self.x_begin + self.w_box - 8
        };
        if (px - close_x).abs() <= 14 && (py - (self.y_begin - 18)).abs() <= 14 {
            self.is_show = false;
            return ThaoTacRen::Close;
        }
        Self::handle_forge_box_click(
            px,
            py,
            self.x_begin,
            self.y_begin,
            self.w_box,
            self.h_box,
            self.x_info,
            self.y_info,
            self.w_info,
            self.h_box,
            self.w_screen,
            self.h_screen,
            rebuild,
        )
    }

    pub fn handle_key(&mut self, code: u32) -> ThaoTacRen {
        if !self.is_show {
            return ThaoTacRen::None;
        }
        match code {
            13 => {
                self.is_show = false;
                ThaoTacRen::Close
            }
            5 => ThaoTacRen::StartUpgrade { fast: false },
            _ => ThaoTacRen::None,
        }
    }

    fn cached_material(inven: &HanhTrang, id: i16) -> Option<&VatPham> {
        inven
            .material_tem
            .get(&id)
            .or_else(|| inven.find_inventory(7, i32::from(id)))
    }

    fn material(inven: &mut HanhTrang, id: i16) -> Option<VatPham> {
        let item = Self::cached_material(inven, id).cloned();
        if !inven.material_tem.contains_key(&id) {
            inven.socket_icon_id(id);
        }
        item.map(|mut item| {
            item.item_category = 7;
            item.num_potion = 0;
            item
        })
    }

    fn count(inven: &HanhTrang, id: i16) -> i32 {
        inven
            .inventory
            .iter()
            .filter(|item| item.item_category == 7 && item.id == i32::from(id))
            .map(|item| i32::from(item.num_potion).max(0))
            .sum()
    }

    fn material_name(inven: &HanhTrang, id: i16) -> String {
        Self::cached_material(inven, id)
            .map(|item| item.item_name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Đang tải nguyên liệu...".into())
    }

    pub(crate) fn info_lines(rebuild: &TrangThaiRen, inven: &HanhTrang) -> Vec<(String, i8)> {
        let mut lines = Vec::new();
        let item = match rebuild.mode {
            CheDoRen::RebuildWing => rebuild.item_wing.as_ref(),
            CheDoRen::ReplacePlus => rebuild.item_plus.as_ref(),
            _ => rebuild.item_re.as_ref(),
        };
        if let Some(item) = item {
            lines.push((item.display_name(), item.color_name_item));
        }
        if rebuild.mode == CheDoRen::RebuildWing {
            if !rebuild.wing_name.is_empty() && item.is_none() {
                lines.push((rebuild.wing_name.clone(), 5));
            }
            lines.push((format!("Lv yêu cầu: {}", rebuild.wing_lv), 0));
            let time = rebuild.wing_time_use.max(0);
            lines.push((
                format!("Thời gian yêu cầu: {}h {}p", time / 3600, time % 3600 / 60),
                0,
            ));
            for (index, row) in rebuild.data_wing.iter().enumerate() {
                let have = rebuild
                    .num_wing_material_inven
                    .get(index)
                    .copied()
                    .unwrap_or_else(|| Self::count(inven, row.id));
                let color = if have < i32::from(row.value_wing) {
                    6
                } else {
                    0
                };
                lines.push((Self::material_name(inven, row.id), color));
                lines.push((format!("{}/{have}", row.value_wing), color));
            }
        } else if rebuild.mode == CheDoRen::Rebuild {
            if let Some(item) = item {
                if let Some(row) = rebuild.data_rebuild.get(item.tier.max(0) as usize) {
                    for (index, &need) in row.values.iter().enumerate() {
                        if need == 0 {
                            continue;
                        }
                        if let Some(&id) = rebuild.material_ids.get(index) {
                            let have = Self::count(inven, id);
                            lines.push((
                                format!("{}: {need}/{have}", Self::material_name(inven, id)),
                                if have < i32::from(need) { 6 } else { 0 },
                            ));
                        }
                    }
                    if !rebuild.ti_le_may_man.is_empty() {
                        lines.push((rebuild.ti_le_may_man.clone(), 5));
                    }
                    lines.push((
                        format!(
                            "Phí: {} Vàng | {} Ngọc",
                            VatPham::dot_number(row.price_coin as i64),
                            row.price_gold
                        ),
                        0,
                    ));
                }
            }
        } else {
            for (index, gem) in rebuild.vec_gem.iter().take(5).enumerate() {
                let material = Self::cached_material(inven, gem.id as i16).unwrap_or(gem);
                lines.push((material.item_name.clone(), material.color_name_item));
                if !rebuild.num_of_gem[index].is_empty() {
                    lines.push((
                        format!("Số lượng: {}", rebuild.num_of_gem[index]),
                        if rebuild.num_color[index] == 0 { 6 } else { 5 },
                    ));
                }
            }
            if !rebuild.ti_le_may_man.is_empty() {
                lines.push((rebuild.ti_le_may_man.clone(), 5));
            }
        }
        if !rebuild.content_show.is_empty() {
            lines.push((rebuild.content_show.clone(), 0));
        }
        lines
    }

    pub(crate) fn wrapped_info(
        rebuild: &TrangThaiRen,
        inven: &HanhTrang,
        fonts: &BoPhongChu,
        w: i32,
    ) -> Vec<(String, i8)> {
        Self::info_lines(rebuild, inven)
            .into_iter()
            .flat_map(|(text, color)| {
                draw_colored_text(fonts, color)
                    .split_font_array(&text, (w - 16).max(30))
                    .into_iter()
                    .map(move |line| (line, color))
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_forge_contents(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        rebuild: &TrangThaiRen,
        inven: &mut HanhTrang,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        ix: i32,
        iy: i32,
        iw: i32,
        ih: i32,
        tick: i32,
    ) {
        let (cx, cy) = (x + w / 2, y + h / 2);
        let star = if rebuild.mode == CheDoRen::RebuildWing {
            assets.img_star_rebuild2.as_ref()
        } else {
            assets.img_star_rebuild.as_ref()
        };
        if let Some(star) = star {
            let sw = star.width.min(54);
            let sh = star.height.min(105);
            g.draw_region(star, 0, 0, sw, sh, 0, cx - 54, cy - 52, LEFT | TOP, false);
            g.draw_region(
                star,
                0,
                0,
                sw,
                sh,
                TRANS_MIRROR,
                cx,
                cy - 52,
                LEFT | TOP,
                false,
            );
        }
        let positions = Self::positions(rebuild.mode, x, y, w, h);
        let center = positions.len() - 1;
        for (index, pos) in positions.iter().enumerate() {
            if rebuild.is_begin_eff >= 2 && index != center {
                continue;
            }
            if let Some(tab) = assets.img_tab[2].as_ref() {
                g.draw_region(
                    tab,
                    0,
                    0,
                    20,
                    20,
                    0,
                    pos[0],
                    pos[1],
                    HCENTER | VCENTER,
                    false,
                );
            }
            let mut quantity = None;
            let item = match rebuild.mode {
                CheDoRen::RebuildWing if index == center => rebuild.item_wing.clone(),
                CheDoRen::RebuildWing => rebuild.data_wing.get(index).and_then(|row| {
                    let have = rebuild
                        .num_wing_material_inven
                        .get(index)
                        .copied()
                        .unwrap_or_else(|| Self::count(inven, row.id));
                    quantity = Some((row.value_wing.to_string(), have < i32::from(row.value_wing)));
                    Self::material(inven, row.id)
                }),
                CheDoRen::ReplacePlus => {
                    if index == 0 {
                        rebuild.item_plus.clone()
                    } else {
                        rebuild.item_free.clone()
                    }
                }
                _ if index == center => rebuild.item_re.clone(),
                CheDoRen::Rebuild if rebuild.item_re.is_some() => {
                    let needed = rebuild
                        .item_re
                        .as_ref()
                        .and_then(|item| rebuild.data_rebuild.get(item.tier.max(0) as usize))
                        .and_then(|row| row.values.get(index))
                        .copied()
                        .unwrap_or(0);
                    if needed > 0 || index == 4 && rebuild.is_lucky {
                        rebuild.material_ids.get(index).and_then(|&id| {
                            if needed > 0 {
                                quantity = Some((
                                    needed.to_string(),
                                    Self::count(inven, id) < i32::from(needed),
                                ));
                            }
                            Self::material(inven, id)
                        })
                    } else {
                        None
                    }
                }
                _ => rebuild.vec_gem.get(index).and_then(|gem| {
                    if let Some(value) = rebuild
                        .num_of_gem
                        .get(index)
                        .filter(|value| !value.is_empty())
                    {
                        quantity = Some((value.clone(), rebuild.num_color[index] == 0));
                    }
                    Self::material(inven, gem.id as i16)
                }),
            };
            if let Some(mut item) = item {
                item.num_potion = 0;
                inven.paint_item_icon_ex(
                    g,
                    assets,
                    fonts,
                    &item,
                    pos[0],
                    pos[1],
                    tick as u32,
                    false,
                    22,
                );
                if index == center
                    && rebuild.mode != CheDoRen::ReplacePlus
                    && rebuild.is_begin_eff == 0
                {
                    fonts.tahoma_7_white.draw_string(
                        g,
                        &format!("Lv {}", item.tier),
                        pos[0],
                        pos[1] - 22,
                        ALIGN_CENTER,
                        false,
                    );
                }
            }
            if let Some(hotkey) = assets.img_hotkey.as_ref() {
                g.draw_image(hotkey, pos[0], pos[1], HCENTER | VCENTER, false);
            }
            if let Some((text, missing)) = quantity {
                let color = if missing {
                    6
                } else if rebuild.mode == CheDoRen::Any {
                    5
                } else {
                    0
                };
                draw_colored_text(fonts, color).draw_string(
                    g,
                    &text,
                    pos[0],
                    pos[1] + 11,
                    ALIGN_CENTER,
                    false,
                );
            }
        }
        if (1..=2).contains(&rebuild.is_begin_eff) {
            for p in &rebuild.particles {
                let (px, py) = (
                    p.x + (p.to_x - p.x) * p.progress / 16,
                    p.y + (p.to_y - p.y) * p.progress / 16,
                );
                g.set_color(-256);
                g.fill_round_rect(px - 3, py - 3, 6, 6, 3, 3, false);
            }
        }
        if iw > 0 {
            let rows = Self::wrapped_info(rebuild, inven, fonts, iw);
            let height = (ih - 38).max(1);
            let max = (rows.len() as i32 * 12 - height).max(0);
            let scroll = self.info_scroll.clamp(0, max);
            g.with_intersected_clip(ix + 4, iy + 4, iw - 8, height, |g| {
                for (i, (line, color)) in rows.iter().enumerate() {
                    draw_colored_text(fonts, *color).draw_string(
                        g,
                        line,
                        ix + 8,
                        iy + 5 + i as i32 * 12 - scroll,
                        ALIGN_LEFT,
                        false,
                    );
                }
            });
        }
        for (caption, _, bx, by) in
            Self::buttons(rebuild, self.w_screen, self.h_screen, ix, iy, iw, ih)
        {
            assets
                .fra_button2
                .draw_frame(0, bx, by, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, caption, bx, by - 6, ALIGN_CENTER);
        }
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        rebuild: &TrangThaiRen,
        inven: &mut HanhTrang,
        tick: i32,
        low: bool,
    ) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        let width = self.w_box
            + if self.w_info > 0 {
                self.w_info + 24
            } else {
                16
            };
        GiaoDienNen::paint_dialog(
            g,
            assets,
            self.x_begin - 8,
            self.y_begin - 34,
            width,
            self.h_box + 44,
            0,
            low,
        );
        GiaoDienNen::font_3d_white(
            g,
            fonts,
            self.title(rebuild.mode),
            self.x_begin - 8 + width / 2,
            self.y_begin - 26,
            ALIGN_CENTER,
        );
        let close_x = if self.w_info > 0 {
            self.x_info + self.w_info - 8
        } else {
            self.x_begin + self.w_box - 8
        };
        assets
            .fra_close_menu
            .draw_frame(0, close_x, self.y_begin - 18, 0, HCENTER | VCENTER, g);
        GiaoDienNen::paint_rect_nice(
            g,
            assets,
            self.x_begin,
            self.y_begin,
            self.w_box,
            self.h_box,
            12,
            low,
        );
        if self.w_info > 0 {
            GiaoDienNen::paint_rect_nice(
                g,
                assets,
                self.x_info,
                self.y_info,
                self.w_info,
                self.h_box,
                12,
                low,
            );
        }
        self.paint_forge_contents(
            g,
            assets,
            fonts,
            rebuild,
            inven,
            self.x_begin,
            self.y_begin,
            self.w_box,
            self.h_box,
            self.x_info,
            self.y_info,
            self.w_info,
            self.h_box,
            tick,
        );
    }
}
