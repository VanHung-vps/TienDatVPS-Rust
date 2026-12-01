use crate::clib::m_image::Anh;

pub const HCENTER: i32 = 1;
pub const VCENTER: i32 = 2;
pub const LEFT: i32 = 4;
pub const RIGHT: i32 = 8;
pub const TOP: i32 = 16;
pub const BOTTOM: i32 = 32;
pub const BASELINE: i32 = 64;

pub const TRANS_NONE: i32 = 0;
pub const TRANS_MIRROR_ROT180: i32 = 1;
pub const TRANS_MIRROR: i32 = 2;
pub const TRANS_ROT180: i32 = 3;
pub const TRANS_MIRROR_ROT270: i32 = 4;
pub const TRANS_ROT90: i32 = 5;
pub const TRANS_ROT270: i32 = 6;
pub const TRANS_MIRROR_ROT90: i32 = 7;

/// Pixel-exact MIDP 2.0 software `Graphics` framebuffer matching `CLib.mGraphics`.
pub struct DoHoa {
    pub width: i32,
    pub height: i32,
    /// `0x00RRGGBB` pixels for `softbuffer` presentation (top byte unused by `softbuffer`).
    pub buffer: Vec<u32>,
    logical_width: i32,
    logical_height: i32,
    translate_x: i32,
    translate_y: i32,
    clip_x: i32,
    clip_y: i32,
    clip_w: i32,
    clip_h: i32,
    color: u32,
    saved_clip: Option<(i32, i32, i32, i32)>,
}

impl DoHoa {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            buffer: vec![0; (width.max(0) * height.max(0)) as usize],
            logical_width: width.max(1),
            logical_height: height.max(1),
            translate_x: 0,
            translate_y: 0,
            clip_x: 0,
            clip_y: 0,
            clip_w: width,
            clip_h: height,
            color: 0,
            saved_clip: None,
        }
    }

    pub fn resize_view(&mut self, width: i32, height: i32, logical_width: i32, logical_height: i32) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.buffer.resize((width.max(0) * height.max(0)) as usize, 0);
        }
        self.logical_width = logical_width.max(1);
        self.logical_height = logical_height.max(1);
        self.reset_trans();
        self.saved_clip = None;
    }

    // A pixel belongs to the logical interval containing its midpoint. Use the same
    // boundary rule for drawing and hit testing, including negative map offsets.
    fn edge(value: i32, physical: i32, logical: i32) -> i32 {
        if physical == logical {
            return value;
        }
        let logical = i64::from(logical);
        (i64::from(value) * i64::from(physical) * 2 + logical - 1).div_euclid(2 * logical) as i32
    }

    fn point(&self, x: i32, y: i32) -> (i32, i32) {
        (
            Self::edge(x + self.translate_x, self.width, self.logical_width),
            Self::edge(y + self.translate_y, self.height, self.logical_height),
        )
    }

    fn bounds(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let (left, top) = self.point(x, y);
        let (right, bottom) = self.point(x + w, y + h);
        (left, top, right, bottom)
    }

    pub fn reset_trans(&mut self) {
        self.translate_x = 0;
        self.translate_y = 0;
        self.clip_x = 0;
        self.clip_y = 0;
        self.clip_w = self.width;
        self.clip_h = self.height;
    }

    pub fn set_color(&mut self, rgb: i32) {
        self.color = (rgb as u32) & 0x00FF_FFFF;
    }

    pub fn set_color_alpha(&mut self, rgb: i32, _alpha: f32) {
        // J2ME `CLib.mGraphics.setColor(int, float)` calls `g.setColor(int)` directly.
        self.color = (rgb as u32) & 0x00FF_FFFF;
    }

    pub fn translate(&mut self, x: i32, y: i32) {
        self.translate_x += x;
        self.translate_y += y;
    }

    pub fn get_translate_x(&self) -> i32 {
        self.translate_x
    }

    pub fn get_translate_y(&self) -> i32 {
        self.translate_y
    }

    pub fn set_clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (left, top, right, bottom) = self.bounds(x, y, w, h);
        let x1 = left.max(0);
        let y1 = top.max(0);
        let x2 = right.min(self.width);
        let y2 = bottom.min(self.height);
        self.clip_x = x1;
        self.clip_y = y1;
        self.clip_w = (x2 - x1).max(0);
        self.clip_h = (y2 - y1).max(0);
    }

    pub fn with_intersected_clip(&mut self, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(&mut Self)) {
        let previous = (self.clip_x, self.clip_y, self.clip_w, self.clip_h);
        self.set_clip(x, y, w, h);
        let (x1, y1) = (self.clip_x.max(previous.0), self.clip_y.max(previous.1));
        let x2 = (self.clip_x + self.clip_w).min(previous.0 + previous.2);
        let y2 = (self.clip_y + self.clip_h).min(previous.1 + previous.3);
        (self.clip_x, self.clip_y, self.clip_w, self.clip_h) = (x1, y1, (x2 - x1).max(0), (y2 - y1).max(0));
        draw(self);
        (self.clip_x, self.clip_y, self.clip_w, self.clip_h) = previous;
    }

    pub fn save_canvas(&mut self) {
        self.saved_clip = Some((self.clip_x, self.clip_y, self.clip_w, self.clip_h));
    }

    pub fn restore_canvas(&mut self) {
        if let Some((x, y, w, h)) = self.saved_clip.take() {
            self.clip_x = x;
            self.clip_y = y;
            self.clip_w = w;
            self.clip_h = h;
        }
    }

    pub fn end_clip(&mut self) {
        self.clip_x = 0;
        self.clip_y = 0;
        self.clip_w = self.width;
        self.clip_h = self.height;
    }

    #[inline]
    fn put_pixel(&mut self, x: i32, y: i32, rgb: u32) {
        if x < self.clip_x
            || y < self.clip_y
            || x >= self.clip_x + self.clip_w
            || y >= self.clip_y + self.clip_h
        {
            return;
        }
        let idx = (y * self.width + x) as usize;
        self.buffer[idx] = rgb & 0x00FF_FFFF;
    }

    #[inline]
    fn blend_pixel(&mut self, x: i32, y: i32, argb: u32) {
        let a = (argb >> 24) & 0xFF;
        if a == 0 {
            return;
        }
        if x < self.clip_x
            || y < self.clip_y
            || x >= self.clip_x + self.clip_w
            || y >= self.clip_y + self.clip_h
        {
            return;
        }
        let idx = (y * self.width + x) as usize;
        if a == 255 {
            self.buffer[idx] = argb & 0x00FF_FFFF;
            return;
        }
        let dst = self.buffer[idx];
        let sr = (argb >> 16) & 0xFF;
        let sg = (argb >> 8) & 0xFF;
        let sb = argb & 0xFF;
        let dr = (dst >> 16) & 0xFF;
        let dg = (dst >> 8) & 0xFF;
        let db = dst & 0xFF;
        let inv = 255 - a;
        let r = (sr * a + dr * inv) / 255;
        let g = (sg * a + dg * inv) / 255;
        let b = (sb * a + db * inv) / 255;
        self.buffer[idx] = (r << 16) | (g << 8) | b;
    }

    fn apply_anchor(x: i32, y: i32, w: i32, h: i32, anchor: i32) -> (i32, i32) {
        let a = if anchor == 0 { TOP | LEFT } else { anchor };
        let dx = if (a & HCENTER) != 0 {
            x - w / 2
        } else if (a & RIGHT) != 0 {
            x - w
        } else {
            x
        };
        let dy = if (a & VCENTER) != 0 {
            y - h / 2
        } else if (a & BOTTOM) != 0 {
            y - h
        } else {
            y
        };
        (dx, dy)
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, _use_scale: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (left, top, right, bottom) = self.bounds(x, y, w, h);
        self.fill_physical_rect(left, top, right, bottom, self.color);
    }

    fn fill_physical_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32, color: u32) {
        let x0 = left.max(self.clip_x);
        let y0 = top.max(self.clip_y);
        let x1 = right.min(self.clip_x + self.clip_w);
        let y1 = bottom.min(self.clip_y + self.clip_h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for py in y0..y1 {
            let row = (py * self.width) as usize;
            self.buffer[row + x0 as usize..row + x1 as usize].fill(color);
        }
    }

    /// Tiled fill matching `CLib.mGraphics.fillRect(x, y, w, h, _, _, _)`.
    pub fn fill_rect_tiled(&mut self, img: &Anh, x: i32, y: i32, w: i32, h: i32) {
        let w_img = img.width.max(1);
        let h_img = img.height.max(1);
        self.set_clip(x, y, w, h);
        let mut i = x % w_img;
        while i < w + w_img {
            let mut j = y % h_img;
            while j < h + h_img {
                self.draw_image(img, x + w - i, y + h - j, TOP | LEFT, true);
                j += h_img;
            }
            i += w_img;
        }
        self.end_clip();
    }

    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, _use_scale: bool) {
        if w < 0 || h < 0 {
            return;
        }
        let (left, top, right, bottom) = self.bounds(x, y, w, h);
        let c = self.color;
        for px in left..=right {
            self.put_pixel(px, top, c);
            self.put_pixel(px, bottom, c);
        }
        for py in top..=bottom {
            self.put_pixel(left, py, c);
            self.put_pixel(right, py, c);
        }
    }

    pub fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, _use_scale: bool) {
        let (mut x0, mut y0) = self.point(x1, y1);
        let (x1, y1) = self.point(x2, y2);
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let c = self.color;
        loop {
            self.put_pixel(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_ring(&mut self, x: i32, y: i32, radius: i32, dotted: bool) {
        let steps = if dotted { 24 } else { 96 };
        let mut previous = (x + radius, y);
        for step in 1..=steps {
            let angle = f64::from(step) * std::f64::consts::TAU / f64::from(steps);
            let next = (x + (angle.cos() * f64::from(radius)).round() as i32,
                        y + (angle.sin() * f64::from(radius)).round() as i32);
            if !dotted || step % 2 == 1 {
                self.draw_line(previous.0, previous.1, next.0, next.1, false);
            }
            previous = next;
        }
    }

    pub fn fill_round_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        arc_w: i32,
        arc_h: i32,
        _use_scale: bool,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (ax, ay, right, bottom) = self.bounds(x, y, w, h);
        let (w, h) = (right - ax, bottom - ay);
        let rx = Self::edge(arc_w / 2, self.width, self.logical_width).clamp(0, w / 2);
        let ry = Self::edge(arc_h / 2, self.height, self.logical_height).clamp(0, h / 2);
        if rx == 0 || ry == 0 {
            self.fill_physical_rect(ax, ay, right, bottom, self.color);
            return;
        }
        let c = self.color;
        for py in 0..h {
            let dy = if py < ry {
                ry - py
            } else if py >= h - ry {
                py - (h - ry - 1)
            } else {
                0
            };
            let inset = if dy > 0 {
                let norm = (dy as f32) / (ry as f32);
                let dx = (rx as f32) * (1.0 - norm * norm).max(0.0).sqrt();
                rx - dx.round() as i32
            } else {
                0
            };
            for px in inset..(w - inset) {
                self.put_pixel(ax + px, ay + py, c);
            }
        }
    }

    pub fn draw_round_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        arc_w: i32,
        arc_h: i32,
        _use_scale: bool,
    ) {
        if w < 0 || h < 0 {
            return;
        }
        let (ax, ay, right, bottom) = self.bounds(x, y, w, h);
        let (pixel_w, pixel_h) = (right - ax, bottom - ay);
        let rx = Self::edge(arc_w / 2, self.width, self.logical_width).clamp(0, pixel_w / 2);
        let ry = Self::edge(arc_h / 2, self.height, self.logical_height).clamp(0, pixel_h / 2);
        if rx == 0 || ry == 0 {
            self.draw_rect(x, y, w, h, false);
            return;
        }
        let c = self.color;
        for px in rx..=(pixel_w - rx) {
            self.put_pixel(ax + px, ay, c);
            self.put_pixel(ax + px, bottom, c);
        }
        for py in ry..=(pixel_h - ry) {
            self.put_pixel(ax, ay + py, c);
            self.put_pixel(right, ay + py, c);
        }
    }

    pub fn draw_image(&mut self, img: &Anh, x: i32, y: i32, anchor: i32, _use_scale: bool) {
        self.draw_region(img, 0, 0, img.width, img.height, TRANS_NONE, x, y, anchor, false);
    }

    pub fn draw_region(
        &mut self,
        img: &Anh,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        transform: i32,
        x_dst: i32,
        y_dst: i32,
        anchor: i32,
        _use_scale: bool,
    ) {
        if w_src <= 0 || h_src <= 0 || img.width <= 0 || img.height <= 0 {
            return;
        }
        let swapped = matches!(
            transform,
            TRANS_MIRROR_ROT270 | TRANS_ROT90 | TRANS_ROT270 | TRANS_MIRROR_ROT90
        );
        let dst_w = if swapped { h_src } else { w_src };
        let dst_h = if swapped { w_src } else { h_src };
        let (x, y) = Self::apply_anchor(x_dst, y_dst, dst_w, dst_h, anchor);
        let bounds = self.bounds(x, y, dst_w, dst_h);
        self.blit_region(img, [x_src, y_src, w_src, h_src], transform, bounds);
    }

    pub fn draw_glyph(&mut self, img: &Anh, glyph: [i32; 4], x: i32, y: i32) {
        let [_, _, w, h] = glyph;
        if w <= 0 || h <= 0 {
            return;
        }
        let (left, top) = self.point(x, y);
        // The size of a letter stays constant when its placement moves across the viewport.
        let width = Self::edge(w, self.width, self.logical_width);
        let height = Self::edge(h, self.height, self.logical_height);
        self.blit_region(img, glyph, TRANS_NONE, (left, top, left + width, top + height));
    }

    fn blit_region(&mut self, img: &Anh, source: [i32; 4], transform: i32, bounds: (i32, i32, i32, i32)) {
        let [x_src, y_src, w_src, h_src] = source;
        let (ox, oy, right, bottom) = bounds;
        let x0 = ox.max(self.clip_x);
        let y0 = oy.max(self.clip_y);
        let x1 = right.min(self.clip_x + self.clip_w);
        let y1 = bottom.min(self.clip_y + self.clip_h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let (src_w, src_h) = match transform {
            TRANS_MIRROR_ROT270 | TRANS_ROT90 | TRANS_ROT270 | TRANS_MIRROR_ROT90 => (h_src, w_src),
            _ => (w_src, h_src),
        };
        let sample = |offset, source, target| {
            if source == target { offset } else { (2 * offset + 1) * source / (2 * target) }
        };

        for py in y0..y1 {
            let dy = sample(py - oy, src_h, bottom - oy);
            for px in x0..x1 {
                let dx = sample(px - ox, src_w, right - ox);
                let (sx, sy) = match transform {
                    TRANS_NONE => (dx, dy),
                    TRANS_MIRROR_ROT180 => (dx, h_src - 1 - dy),
                    TRANS_MIRROR => (w_src - 1 - dx, dy),
                    TRANS_ROT180 => (w_src - 1 - dx, h_src - 1 - dy),
                    TRANS_MIRROR_ROT270 => (dy, dx),
                    TRANS_ROT90 => (dy, h_src - 1 - dx),
                    TRANS_ROT270 => (w_src - 1 - dy, dx),
                    TRANS_MIRROR_ROT90 => (w_src - 1 - dy, h_src - 1 - dx),
                    _ => (dx, dy),
                };
                let ix = x_src + sx;
                let iy = y_src + sy;
                if ix < 0 || iy < 0 || ix >= img.width || iy >= img.height {
                    continue;
                }
                let argb = img.pixels[(iy * img.width + ix) as usize];
                self.blend_pixel(px, py, argb);
            }
        }
    }

    /// Semi-transparent ARGB rectangle fill (`alpha` in `0..=255`).
    pub fn fill_rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (left, top, right, bottom) = self.bounds(x, y, w, h);
        let x0 = left.max(self.clip_x);
        let y0 = top.max(self.clip_y);
        let x1 = right.min(self.clip_x + self.clip_w);
        let y1 = bottom.min(self.clip_y + self.clip_h);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px, py, argb);
            }
        }
    }

    /// Rasterizes a solid filled triangle using current `color` (`g.fillTriangle` in J2ME).
    pub fn fill_triangle(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32) {
        let mut pts = [self.point(x0, y0), self.point(x1, y1), self.point(x2, y2)];
        pts.sort_by_key(|p| p.1);
        let [(ax, ay), (bx, by), (cx, cy)] = pts;
        if ay == cy {
            return;
        }
        let c = self.color;
        let interp = |y: i32, p0: (i32, i32), p1: (i32, i32)| -> i32 {
            if p1.1 == p0.1 {
                p0.0
            } else {
                p0.0 + (p1.0 - p0.0) * (y - p0.1) / (p1.1 - p0.1)
            }
        };
        for py in ay..=cy {
            let mut sx = interp(py, (ax, ay), (cx, cy));
            let mut ex = if py < by {
                interp(py, (ax, ay), (bx, by))
            } else {
                interp(py, (bx, by), (cx, cy))
            };
            if sx > ex {
                std::mem::swap(&mut sx, &mut ex);
            }
            for px in sx..=ex {
                self.put_pixel(px, py, c);
            }
        }
    }
}
