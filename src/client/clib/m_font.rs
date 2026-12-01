use std::collections::HashMap;
use std::io::Cursor;

use crate::clib::m_graphics::DoHoa;
use crate::clib::m_image::{read_jar_resource, Anh};

pub const ALIGN_LEFT: i32 = 0;
pub const ALIGN_RIGHT: i32 = 1;
pub const ALIGN_CENTER: i32 = 2;

/// Exact character table from `CLib.mFont.str`.
pub const VIETNAMESE_CHARS: &str = " 0123456789+-*='_?.,<>/[]{}!@#$%^&*():aáàảãạâấầẩẫậăắằẳẵặbcdđeéèẻẽẹêếềểễệfghiíìỉĩịjklmnoóòỏõọôốồổỗộơớờởỡợpqrstuúùủũụưứừửữựvxyýỳỷỹỵzwAÁÀẢÃẠĂẰẮẲẴẶÂẤẦẨẪẬBCDĐEÉÈẺẼẸÊẾỀỂỄỆFGHIÍÌỈĨỊJKLMNOÓÒỎÕỌÔỐỒỔỖỘƠỚỜỞỠỢPQRSTUÚÙỦŨỤƯỨỪỬỮỰVXYÝỲỶỸỴZW";
pub const NUMBER_CHARS: &str = " 0123456789+-";

#[derive(Clone)]
pub struct PhongChu {
    pub space: i32,
    pub height: i32,
    pub img_font: Option<Anh>,
    char_map: HashMap<char, usize>,
    glyphs: Vec<[i32; 4]>,
}

fn read_i16_be(cur: &mut Cursor<&[u8]>) -> Option<i32> {
    use std::io::Read;
    let mut b = [0u8; 2];
    cur.read_exact(&mut b).ok()?;
    Some(i16::from_be_bytes(b) as i32)
}

impl PhongChu {
    pub fn load(chars: &str, image_path: &str, data_path: &str, space: i32) -> Self {
        let img_font = Anh::create_image(image_path);
        let mut glyphs = Vec::new();
        let mut height = 10;
        if let Some(bytes) = read_jar_resource(data_path) {
            let mut cur = Cursor::new(bytes.as_slice());
            if let Some(count) = read_i16_be(&mut cur) {
                for _ in 0..count.max(0) {
                    let x = read_i16_be(&mut cur).unwrap_or(0);
                    let y = read_i16_be(&mut cur).unwrap_or(0);
                    let w = read_i16_be(&mut cur).unwrap_or(0);
                    let h = read_i16_be(&mut cur).unwrap_or(0);
                    glyphs.push([x, y, w, h]);
                }
                if let Some(last) = glyphs.last() {
                    height = last[3];
                }
            }
        }
        let mut char_map = HashMap::new();
        for (idx, ch) in chars.chars().enumerate() {
            char_map.insert(ch, idx);
        }
        Self {
            space,
            height,
            img_font,
            char_map,
            glyphs,
        }
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    fn glyph_idx(&self, ch: char) -> usize {
        if let Some(&idx) = self.char_map.get(&ch) {
            return idx;
        }
        // Fallback for typographic quotes/ellipsis not in `mFont.str`
        let mapped = match ch {
            '–' | '—' => '-',
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            _ => return 0,
        };
        *self.char_map.get(&mapped).unwrap_or(&0)
    }

    pub fn get_width(&self, s: &str) -> i32 {
        if self.glyphs.is_empty() {
            return 0;
        }
        let mut w = 0;
        for ch in s.chars() {
            if ch == '…' {
                if let Some(g) = self.glyphs.get(self.glyph_idx('.')) {
                    w += (g[2] + self.space) * 3;
                }
                continue;
            }
            let idx = self.glyph_idx(ch);
            if let Some(g) = self.glyphs.get(idx) {
                w += g[2] + self.space;
            }
        }
        w
    }

    pub fn draw_string(&self, g: &mut DoHoa, s: &str, x: i32, y: i32, align: i32, _use_scale: bool) {
        let Some(ref img) = self.img_font else {
            return;
        };
        let mut cx = match align {
            ALIGN_LEFT => x,
            ALIGN_RIGHT => x - self.get_width(s),
            _ => x - (self.get_width(s) >> 1),
        };
        for ch in s.chars() {
            if ch == '…' {
                if let Some(gl) = self.glyphs.get(self.glyph_idx('.')) {
                    for _ in 0..3 {
                        g.draw_glyph(img, *gl, cx, y);
                        cx += gl[2] + self.space;
                    }
                }
                continue;
            }
            let idx = self.glyph_idx(ch);
            if let Some(gl) = self.glyphs.get(idx) {
                g.draw_glyph(img, *gl, cx, y);
                cx += gl[2] + self.space;
            }
        }
    }

    pub fn draw_string_shadow(
        &self,
        g: &mut DoHoa,
        s: &str,
        x: i32,
        y: i32,
        align: i32,
        shadow: &PhongChu,
        _use_scale: bool,
    ) {
        let (Some(ref img), Some(ref simg)) = (&self.img_font, &shadow.img_font) else {
            return;
        };
        let mut cx = match align {
            ALIGN_LEFT => x,
            ALIGN_RIGHT => x - self.get_width(s),
            _ => x - (self.get_width(s) >> 1),
        };
        for ch in s.chars() {
            if ch == '…' {
                if let Some(gl) = self.glyphs.get(self.glyph_idx('.')) {
                    for _ in 0..3 {
                        g.draw_glyph(simg, *gl, cx + 1, y);
                        g.draw_glyph(simg, *gl, cx, y + 1);
                        g.draw_glyph(img, *gl, cx, y);
                        cx += gl[2] + self.space;
                    }
                }
                continue;
            }
            let idx = self.glyph_idx(ch);
            if let Some(gl) = self.glyphs.get(idx) {
                g.draw_glyph(simg, *gl, cx + 1, y);
                g.draw_glyph(simg, *gl, cx, y + 1);
                g.draw_glyph(img, *gl, cx, y);
                cx += gl[2] + self.space;
            }
        }
    }

    pub fn split_font_array(&self, s: &str, max_w: i32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in s.split_terminator('\n') {
            let mut current = String::new();
            for word in paragraph.split_whitespace() {
                if !current.is_empty() {
                    let joined = format!("{current} {word}");
                    if self.get_width(&joined) <= max_w {
                        current = joined;
                        continue;
                    }
                    lines.push(std::mem::take(&mut current));
                }
                for ch in word.chars() {
                    current.push(ch);
                    if self.get_width(&current) > max_w && current.len() > ch.len_utf8() {
                        current.pop();
                        lines.push(std::mem::take(&mut current));
                        current.push(ch);
                    }
                }
            }
            lines.push(current);
        }
        lines
    }

    pub fn fit_width<'a>(&self, text: &'a str, max_w: i32) -> std::borrow::Cow<'a, str> {
        if self.get_width(text) <= max_w {
            return text.into();
        }
        let ellipsis_w = self.get_width("…");
        if ellipsis_w > max_w {
            return "".into();
        }
        let mut used = 0;
        let mut end = 0;
        for (index, ch) in text.char_indices() {
            let mut scalar = [0; 4];
            used += self.get_width(ch.encode_utf8(&mut scalar));
            if used + ellipsis_w > max_w {
                break;
            }
            end = index + ch.len_utf8();
        }
        format!("{}…", text[..end].trim_end()).into()
    }
}

pub struct BoPhongChu {
    pub tahoma_7b_orange: PhongChu,
    pub tahoma_7b_blue: PhongChu,
    pub tahoma_7b_black: PhongChu,
    pub tahoma_7b_yellow: PhongChu,
    pub tahoma_7b_violet: PhongChu,
    pub tahoma_7b_white: PhongChu,
    pub tahoma_7b_green: PhongChu,
    pub tahoma_7b_brown: PhongChu,
    pub tahoma_7b_red: PhongChu,
    pub tahoma_7_black: PhongChu,
    pub tahoma_7_white: PhongChu,
    pub tahoma_7_yellow: PhongChu,
    pub tahoma_7_orange: PhongChu,
    pub tahoma_7_red: PhongChu,
    pub tahoma_7_blue: PhongChu,
    pub tahoma_7_green: PhongChu,
    pub tahoma_7_violet: PhongChu,
    pub tahoma_7_gray: PhongChu,
    pub number_yellow: PhongChu,
    pub number_red: PhongChu,
    pub number_green: PhongChu,
    pub number_white: PhongChu,
    pub number_orange: PhongChu,
}

impl BoPhongChu {
    pub fn load_all() -> Self {
        Self {
            tahoma_7b_orange: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_orange.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_blue: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_blue.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_black: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_black.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_yellow: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_yellow.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_violet: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_violet.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_white: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_white.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_green: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_green.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_brown: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_brown.png", "/mfont/tahoma_7b", 0),
            tahoma_7b_red: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7b_red.png", "/mfont/tahoma_7b", 0),
            tahoma_7_black: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_black.png", "/mfont/tahoma_7", 0),
            tahoma_7_white: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_white.png", "/mfont/tahoma_7", 0),
            tahoma_7_yellow: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_yellow.png", "/mfont/tahoma_7", 0),
            tahoma_7_orange: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_orange.png", "/mfont/tahoma_7", 0),
            tahoma_7_red: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_red.png", "/mfont/tahoma_7", 0),
            tahoma_7_blue: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_blue.png", "/mfont/tahoma_7", 0),
            tahoma_7_green: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_green.png", "/mfont/tahoma_7", 0),
            tahoma_7_violet: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_violet.png", "/mfont/tahoma_7", 0),
            tahoma_7_gray: PhongChu::load(VIETNAMESE_CHARS, "/mfont/tahoma_7_gray.png", "/mfont/tahoma_7", 0),
            number_yellow: PhongChu::load(NUMBER_CHARS, "/mfont/number_yellow.png", "/mfont/number", 0),
            number_red: PhongChu::load(NUMBER_CHARS, "/mfont/number_red.png", "/mfont/number", 0),
            number_green: PhongChu::load(NUMBER_CHARS, "/mfont/number_green.png", "/mfont/number", 0),
            number_white: PhongChu::load(NUMBER_CHARS, "/mfont/number_white.png", "/mfont/number", 0),
            number_orange: PhongChu::load(NUMBER_CHARS, "/mfont/number_orange.png", "/mfont/number", 0),
        }
    }

    pub fn by_color_name(&self, color_id: i32) -> &PhongChu {
        let mut n = color_id;
        if (20..30).contains(&n) {
            n -= 20;
        } else if (30..40).contains(&n) {
            n -= 30;
        } else if (40..50).contains(&n) {
            n -= 40;
        }
        match n {
            0 => &self.tahoma_7b_white,
            1 => &self.tahoma_7b_blue,
            2 => &self.tahoma_7b_yellow,
            3 => &self.tahoma_7b_violet,
            4 => &self.tahoma_7b_orange,
            5 => &self.tahoma_7b_green,
            7 => &self.tahoma_7b_black,
            8 => &self.tahoma_7_gray,
            _ => &self.tahoma_7b_white,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::rms::encoding;

    #[test]
    fn test_load_jar_fonts_and_vietnamese_metrics() {
        let fonts = BoPhongChu::load_all();
        assert!(fonts.tahoma_7b_white.img_font.is_some());
        assert!(fonts.tahoma_7_yellow.img_font.is_some());
        assert!(fonts.tahoma_7b_white.get_width("Chơi Mới") > 0);
        assert!(fonts.tahoma_7_yellow.get_width("version: 4.0.3") > 0);
    }

    #[test]
    fn test_rms_bitwise_not_roundtrip() {
        let orig = b"KnightOnline_v403".to_vec();
        let mut enc = orig.clone();
        encoding(&mut enc);
        assert_ne!(enc, orig);
        encoding(&mut enc);
        assert_eq!(enc, orig);
    }

    #[test]
    fn wrapping_preserves_vietnamese_at_a_word_split() {
        let fonts = BoPhongChu::load_all();
        let font = &fonts.tahoma_7b_white;
        let input = "ĐườngđếnBếnCảng";
        let width = font.get_width("Đường");
        let lines = font.split_font_array(input, width);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| font.get_width(line) <= width));
        assert_eq!(lines.concat(), input);
        assert!(font.get_width(&font.fit_width(input, width)) <= width);
    }
}
