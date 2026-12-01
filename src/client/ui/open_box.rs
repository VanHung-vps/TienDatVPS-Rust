use crate::clib::{m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT}, m_graphics::{DoHoa, HCENTER, VCENTER}};
use crate::model::{av_main::{GiaoDienNen, TaiNguyenGiaoDien}, item::{HanhTrang, VatPham}};

#[derive(Clone)]
pub struct HopNhanDo {
    pub items: Vec<VatPham>,
    pub quantities: Vec<i32>,
    pub full_effect: i8,
    pub lottery: i8,
    pub time: usize,
    pub shown: usize,
    pub effects: crate::effect::QuanLyHieuUng,
    pub positions: Vec<(i32, i32)>,
}

impl HopNhanDo {
    pub fn update(&mut self) {
        self.time += 1;
        if self.time % 5 == 1 {
            if let Some(&(x, y)) = self.positions.get(self.time / 5) { self.effects.add_end_effect(34, x, y); }
            if self.time > 5 && self.shown < self.items.len() {
                if self.full_effect == 0 {
                    let (x, y) = self.positions[self.shown]; self.effects.add_end_effect(33, x, y);
                }
                self.shown += 1;
            }
        }
        self.effects.update();
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, inven: &mut HanhTrang,
        x: i32, y: i32, w: i32, h: i32, title: &str, description: &[String], scroll: i32, tick: u32, low: bool) {
        GiaoDienNen::paint_form_list(g, assets, fonts, x, y, w, h, title, 22, low);
        g.save_canvas();
        g.set_clip(x + 4, y + 24, w - 8, h - 68);
        g.translate(0, -scroll);
        for (index, line) in description.iter().enumerate() {
            fonts.tahoma_7_white.draw_string(g, line, x + 8, y + 26 + index as i32 * 12, ALIGN_LEFT, false);
        }
        for (index, (item, &(px, py))) in self.items.iter().zip(&self.positions).enumerate() {
            if index <= self.time / 5 {
                if let Some(icon) = &assets.img_hotkey { g.draw_image(icon, px, py, HCENTER | VCENTER, false); }
            }
            if index < self.shown {
                inven.paint_item_icon(g, assets, fonts, item, px, py, tick);
                if let Some(quantity) = self.quantities.get(index).filter(|n| **n > 1) {
                    fonts.tahoma_7_yellow.draw_string(g, &quantity.to_string(), px + 10, py + 3,
                        crate::clib::m_font::ALIGN_RIGHT, false);
                }
                if self.lottery == 0 && item.item_category == 3 || self.lottery != 0 && index == 1 {
                    let font = crate::ui::chat::draw_colored_text(fonts, item.color_name_item);
                    let mut name = font.split_font_array(&item.display_name(), 51);
                    if name.len() > 2 {
                        name[1] = font.fit_width(&name[1..].join(" "), 51).into_owned(); name.truncate(2);
                    }
                    for (row, line) in name.iter().enumerate() {
                        font.draw_string(g, line, px, py + 14 + row as i32 * 12, ALIGN_CENTER, false);
                    }
                }
            }
        }
        self.effects.paint(g, fonts);
        g.restore_canvas();
    }
}
