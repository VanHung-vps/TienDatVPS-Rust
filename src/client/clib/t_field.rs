use crate::clib::m_font::{BoPhongChu, ALIGN_LEFT};
use crate::clib::m_graphics::DoHoa;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use std::ops::Range;

pub const INPUT_TYPE_ANY: i32 = 0;
pub const INPUT_TYPE_NUMERIC: i32 = 1;
pub const INPUT_TYPE_PASSWORD: i32 = 2;
pub const INPUT_ALPHA_NUMBER_ONLY: i32 = 3;

/// Text input widget matching `CLib.TField` with native PC typing + J2ME visual parity.
#[derive(Clone)]
pub struct OVanBan {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub width_touch: i32,
    pub height: i32,
    pub is_focus: bool,
    pub lock_arrow: bool,
    pub paint_focus: bool,
    pub is_change_focus: bool,
    pub text: String,
    pub password_text: String,
    pub painted_text: String,
    pub caret_pos: usize,
    selection_anchor: Option<usize>,
    pub max_text_length: usize,
    pub offset_x: i32,
    pub input_type: i32,
    pub str_null: String,
    pub x_cam_text: i32,
    pub time_focus: i32,
}

impl OVanBan {
    pub fn new(x: i32, y: i32, width: i32, width_touch: i32, is_touch: bool) -> Self {
        Self {
            x,
            y,
            width,
            width_touch,
            height: if is_touch { 28 } else { 20 },
            is_focus: false,
            lock_arrow: false,
            paint_focus: true,
            is_change_focus: true,
            text: String::new(),
            password_text: String::new(),
            painted_text: String::new(),
            caret_pos: 0,
            selection_anchor: None,
            max_text_length: 500,
            offset_x: 0,
            input_type: INPUT_TYPE_ANY,
            str_null: String::new(),
            x_cam_text: 0,
            time_focus: 0,
        }
    }

    pub fn set_focus(&mut self, focus: bool) {
        self.is_focus = focus;
        if !focus {
            self.selection_anchor = None;
        }
    }

    pub fn set_string_null(&mut self, s: &str) {
        self.str_null = s.to_string();
    }

    pub fn set_input_type(&mut self, t: i32) {
        self.input_type = t;
        self.refresh_password_text();
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, s: &str) {
        self.text = s.to_string();
        self.painted_text = s.to_string();
        self.caret_pos = self.text.chars().count();
        self.selection_anchor = None;
        self.refresh_password_text();
        self.set_offset(0);
    }

    fn refresh_password_text(&mut self) {
        if self.input_type == INPUT_TYPE_PASSWORD {
            let count = self.text.chars().count();
            self.password_text = "*".repeat(count);
        }
    }

    pub fn clear(&mut self) {
        let range = self
            .selection()
            .unwrap_or(self.caret_pos.saturating_sub(1)..self.caret_pos);
        self.replace_range(range, "");
    }

    pub fn insert_char(&mut self, ch: char, fonts: &BoPhongChu) {
        self.insert_text(ch.encode_utf8(&mut [0; 4]), fonts);
    }

    pub fn insert_text(&mut self, text: &str, fonts: &BoPhongChu) {
        let range = self.selection().unwrap_or(self.caret_pos..self.caret_pos);
        let remaining = self
            .max_text_length
            .saturating_sub(self.text.chars().count() - range.len());
        let cleaned: String = text
            .chars()
            .filter(|&ch| match self.input_type {
                INPUT_TYPE_NUMERIC => ch.is_ascii_digit(),
                INPUT_ALPHA_NUMBER_ONLY => {
                    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '@' | '.')
                }
                _ => !ch.is_control(),
            })
            .take(remaining)
            .collect();
        if !cleaned.is_empty() {
            self.replace_range(range, &cleaned);
            self.update(fonts);
        }
    }

    pub fn move_left(&mut self) {
        self.move_horizontal(false, false);
    }

    pub fn move_right(&mut self) {
        self.move_horizontal(true, false);
    }

    pub fn move_horizontal(&mut self, right: bool, extend: bool) {
        let adjacent = if right {
            self.caret_pos + 1
        } else {
            self.caret_pos.saturating_sub(1)
        };
        let position = if !extend {
            self.selection().map_or(
                adjacent,
                |range| if right { range.end } else { range.start },
            )
        } else {
            adjacent
        };
        self.move_caret(position, extend);
    }

    pub fn move_caret(&mut self, position: usize, extend: bool) {
        self.selection_anchor = extend.then_some(self.selection_anchor.unwrap_or(self.caret_pos));
        self.caret_pos = position.min(self.text.chars().count());
    }

    pub fn select_all(&mut self) {
        self.selection_anchor = Some(0);
        self.caret_pos = self.text.chars().count();
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|range| {
            &self.text[byte_index(&self.text, range.start)..byte_index(&self.text, range.end)]
        })
    }

    pub fn delete_forward(&mut self) {
        let len = self.text.chars().count();
        let range = self
            .selection()
            .unwrap_or(self.caret_pos..(self.caret_pos + 1).min(len));
        self.replace_range(range, "");
    }

    fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.selection_anchor?;
        (anchor != self.caret_pos).then_some(anchor.min(self.caret_pos)..anchor.max(self.caret_pos))
    }

    fn replace_range(&mut self, range: Range<usize>, replacement: &str) {
        let start = byte_index(&self.text, range.start);
        let end = byte_index(&self.text, range.end);
        self.text.replace_range(start..end, replacement);
        self.caret_pos = range.start + replacement.chars().count();
        self.selection_anchor = None;
        self.refresh_password_text();
        self.set_offset(0);
    }

    pub fn set_offset(&mut self, _dir: i32) {
        self.painted_text = if self.input_type == INPUT_TYPE_PASSWORD {
            self.password_text.clone()
        } else {
            self.text.clone()
        };
    }

    pub fn set_offset_with_font(&mut self, _dir: i32, fonts: &BoPhongChu) {
        self.painted_text = if self.input_type == INPUT_TYPE_PASSWORD {
            self.password_text.clone()
        } else {
            self.text.clone()
        };
        let prefix: String = self.painted_text.chars().take(self.caret_pos).collect();
        let caret_px = fonts.tahoma_7_black.get_width(&prefix);
        self.offset_x = -(caret_px - (self.width - 12));
        if self.offset_x > 0 {
            self.offset_x = 0;
        } else {
            let max_w = fonts.tahoma_7_black.get_width(&self.painted_text) - (self.width - 12);
            if max_w > 0 && self.offset_x < -max_w {
                self.offset_x = -max_w;
            }
        }
    }

    pub fn update(&mut self, fonts: &BoPhongChu) {
        if self.is_focus {
            let s = if self.input_type == INPUT_TYPE_PASSWORD {
                &self.password_text
            } else {
                &self.text
            };
            let font = &fonts.tahoma_7_black;
            let caret_px = font.get_width(&s[..byte_index(s, self.caret_pos)]);
            let visible = (self.width - 9).max(1);
            let limit = (font.get_width(s) - visible).max(0);
            self.x_cam_text = self.x_cam_text.clamp((caret_px - visible).max(0), caret_px);
            self.x_cam_text = self.x_cam_text.min(limit);
        } else {
            self.x_cam_text = 0;
        }
    }

    pub fn handle_pointer_select(
        &mut self,
        px: i32,
        py: i32,
        is_pointer_select: bool,
        w: i32,
        h: i32,
        h_cmd: i32,
    ) {
        if !is_pointer_select {
            return;
        }
        if px >= 0 && px <= w && py >= 0 && py <= h - h_cmd / 2 {
            let hit = px >= self.x
                && px <= self.x + (self.width - self.width_touch)
                && py >= self.y - 6
                && py <= self.y - 6 + self.height + 12;
            if hit {
                self.set_focus(true);
            } else if self.is_change_focus {
                self.set_focus(false);
            }
        }
    }

    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        assets: &TaiNguyenGiaoDien,
        _screen_w: i32,
        _screen_h: i32,
    ) {
        let focused = self.is_focus;
        self.time_focus += 1;
        let (value, offset_y) = if self.input_type == INPUT_TYPE_PASSWORD {
            (&self.password_text, 3)
        } else {
            (&self.text, 0)
        };
        GiaoDienNen::paint_rect_text(
            g,
            assets,
            self.x,
            self.y,
            self.width,
            self.height + 2,
            focused,
        );
        let text_x = self.x + 4 - self.x_cam_text;
        let text_middle = self.y + self.height / 2;
        let font = &fonts.tahoma_7_black;
        let offset_at = |index| font.get_width(&value[..byte_index(value, index)]);
        g.with_intersected_clip(
            self.x + 2,
            self.y + 2,
            self.width - 4,
            self.height - 3,
            |g| {
                if let Some(range) = self.selection().filter(|_| focused) {
                    let from = offset_at(range.start);
                    g.set_color(0xD5AF67);
                    g.fill_rect(
                        text_x + from,
                        text_middle - 7,
                        offset_at(range.end) - from,
                        17,
                        false,
                    );
                }
                if value.is_empty() {
                    fonts.tahoma_7_white.draw_string(
                        g,
                        &self.str_null,
                        text_x,
                        text_middle - 5,
                        ALIGN_LEFT,
                        true,
                    );
                } else {
                    font.draw_string(
                        g,
                        value,
                        text_x,
                        text_middle - 5 + offset_y,
                        ALIGN_LEFT,
                        true,
                    );
                }
                if focused && self.time_focus % 16 > 12 {
                    g.set_color(0);
                    g.fill_rect(
                        text_x - 1 + offset_at(self.caret_pos),
                        text_middle - 7,
                        1,
                        14,
                        false,
                    );
                }
            },
        );
    }
}

fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_and_deletion_use_unicode_positions_and_mask_password() {
        let fonts = BoPhongChu::load_all();
        let mut field = OVanBan::new(0, 0, 100, 0, false);
        field.set_focus(true);
        field.set_input_type(INPUT_TYPE_PASSWORD);
        field.set_text("Độ-!");
        field.move_caret(1, false);
        field.move_horizontal(true, true);
        assert_eq!(field.selected_text(), Some("ộ"));
        field.delete_forward();
        assert_eq!(field.get_text(), "Đ-!");
        field.select_all();
        field.insert_text("mới-!\n", &fonts);
        assert_eq!(field.get_text(), "mới-!");
        assert_eq!(field.password_text, "*****");
    }
}
