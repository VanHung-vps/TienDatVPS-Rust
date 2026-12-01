use crate::clib::{m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT}, m_graphics::{DoHoa, HCENTER, VCENTER}};
use crate::model::{av_main::{GiaoDienNen, TaiNguyenGiaoDien}, item::{HanhTrang, VatPham}};
use crate::ui::chat::draw_colored_text;

/// A snapshot of the inspected offer. It never changes which item a trade sends.
pub struct ChiTietMon {
    pub item: VatPham,
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,
    pub scroll: i32,
    title: Vec<String>,
    lines: Vec<(String, i8)>,
    gems: Vec<Option<i16>>,
    gem_cols: usize,
}

impl ChiTietMon {
    pub fn new(item: &VatPham, inven: &HanhTrang, fonts: &BoPhongChu, class: i8,
        cell: (i32, i32), screen: (i32, i32)) -> Self {
        let w = (screen.0 - 8).min(180).max(1);
        let mut title = fonts.by_color_name(i32::from(item.color_name_item)).split_font_array(&item.display_name(), w - 14);
        if title.len() > 2 { title[1] = fonts.by_color_name(i32::from(item.color_name_item)).fit_width(&title[1..].join(" "), w - 14).into_owned(); title.truncate(2); }
        let mut attributes = item.tooltip_lines(inven, "Vàng", "Ngọc",
            &["Chiến Binh", "Sát thủ", "Pháp Sư", "Xạ Thủ"], class, "Lv yêu cầu: ", None);
        attributes.insert(0, (item.identity_caption(), 0));
        let lines = attributes.into_iter().flat_map(|(text, color)| {
            draw_colored_text(fonts, color).split_font_array(&text, w - 20).into_iter().map(move |line| (line, color))
        }).collect::<Vec<_>>();
        let gems: Vec<_> = item.minfo.iter().filter(|info| inven.attr_meta.get(info.id).is_some_and(|meta| meta.is_percent == 4))
            .map(|info| i16::try_from(info.value).ok().filter(|id| *id >= 0)).collect();
        let gem_cols = ((w - 20) / 18).max(1) as usize;
        let header = 8 + title.len() as i32 * 12;
        let total = header + lines.len() as i32 * 12 + gems.len().div_ceil(gem_cols) as i32 * 18 + 4;
        let h = total.min(154).min(screen.1 - 8);
        let x = (cell.0 - w / 2).clamp(4, (screen.0 - w - 4).max(4));
        let y = if cell.1 + 16 + h < screen.1 - 4 { cell.1 + 16 } else { (cell.1 - 16 - h).max(4) };
        Self { item: item.clone(), x, y, w, h, scroll: 0, title, lines, gems, gem_cols }
    }
    fn header(&self) -> i32 { 8 + self.title.len() as i32 * 12 }
    fn gems_height(&self) -> i32 { self.gems.len().div_ceil(self.gem_cols) as i32 * 18 }
    pub fn limit(&self) -> i32 { (self.gems_height() + self.lines.len() as i32 * 12 - (self.h - self.header() - 4)).max(0) }
    pub fn contains(&self, x: i32, y: i32) -> bool { (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y) }
    pub fn scroll_by(&mut self, delta: i32) { self.scroll = self.scroll.saturating_add(delta).clamp(0, self.limit()); }
    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, inven: &mut HanhTrang, low: bool) {
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        g.set_color(0x3f3930); g.fill_rect(x, y, w, h, false);
        g.with_intersected_clip(x + 1, y + 1, w - 2, h - 2, |g| GiaoDienNen::paint_rect_nice(g, assets, x + 1, y + 1, w - 2, h - 2, 12, low));
        g.set_color(0xe9c270); g.draw_rect(x, y, w - 1, h - 1, false);
        for (i, line) in self.title.iter().enumerate() {
            fonts.by_color_name(i32::from(self.item.color_name_item)).draw_string(g, line, x + w / 2, y + 4 + i as i32 * 12, ALIGN_CENTER, false);
        }
        let top = y + self.header(); let body = h - self.header() - 4;
        g.with_intersected_clip(x + 2, top, w - 9, body, |g| {
            for (i, gem) in self.gems.iter().enumerate() {
                let gx = x + 7 + (i % self.gem_cols) as i32 * 18;
                let gy = top + (i / self.gem_cols) as i32 * 18 - self.scroll;
                g.set_color(0xb0a080); g.draw_rect(gx, gy, 16, 16, false);
                if let Some(image) = gem.and_then(|id| inven.material_tem.get(&id).map(|it| it.image_id)) {
                    if let Some(icon) = inven.get_or_request_icon(7, image) { g.draw_image(icon, gx + 8, gy + 8, HCENTER | VCENTER, false); }
                }
            }
            for (i, (line, color)) in self.lines.iter().enumerate() {
                draw_colored_text(fonts, *color).draw_string(g, line, x + 7,
                    top + self.gems_height() + i as i32 * 12 - self.scroll, ALIGN_LEFT, false);
            }
        });
        if self.limit() > 0 {
            let thumb = (body * body / (body + self.limit())).max(8);
            g.set_color(0xb7996c); g.fill_rect(x + w - 5, top + (body - thumb) * self.scroll / self.limit(), 2, thumb, false);
        }
    }
}
