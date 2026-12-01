use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, TRANS_MIRROR, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::{GiaoDienNen, TaiNguyenGiaoDien};

/// User additions, followed by the unchanged Java T.mQuickChat list.
pub const QUICK_CHAT_PHRASES: &[&str] = &[
    "Cướp CMM",
    "Cút",
    "muahahaha!!!",
    "Đợi một chút!",
    "Gà quá!",
    "Pro quá!",
    "Lag quá!",
    "Party không?",
    "Anh em tập trung",
    "Đi nào anh em!",
    "Chiếm mỏ thôi mọi người",
    "Săn boss mọi người ơi!",
    "Đứa nào dám đồ sát ta!",
    "Đông quá vậy",
    "PK không thằng kia?",
    "Ai cho vào bang với!",
    "Bang tuyển thành viên chăn onl!",
    "Đi ngủ đi",
    "Nguy hiểm chạy lẹ!!!",
    "Cứu tôi với HELP!!",
];

pub const MAIN_TAB_TEXT_COLORS: [i32; 11] = [
    -5727870, -4543854, -477112, -1315861, -5859456, -3689060, -4807282, -9411756, -1845826,
    -5267575, -460632,
];

pub fn draw_colored_text<'a>(fonts: &'a BoPhongChu, color_id: i8) -> &'a crate::clib::m_font::PhongChu {
    let color_id = match color_id {
        20..=49 => color_id % 10,
        _ => color_id,
    };
    match color_id {
        0 => &fonts.tahoma_7_white,
        1 => &fonts.tahoma_7_blue,
        2 => &fonts.tahoma_7_yellow,
        3 => &fonts.tahoma_7_violet,
        4 => &fonts.tahoma_7_orange,
        5 => &fonts.tahoma_7_green,
        6 => &fonts.tahoma_7_red,
        7 => &fonts.tahoma_7_black,
        8 => &fonts.tahoma_7_gray,
        _ => &fonts.tahoma_7_white,
    }
}

#[derive(Clone, Debug)]
pub struct DongTinNhan {
    pub text: String,
    pub color: i8,
}

#[derive(Clone, Debug)]
pub struct ChiTietChat {
    pub name: String,
    pub friend: String,
    pub is_new: bool,
    pub type_chat: u8, // 0 chat, 1 server/read-only, 2 friend request
    pub lines: Vec<DongTinNhan>,
    pub reply_text: String,
    source_paragraphs: Vec<DongTinNhan>,
    color_index: u64,
    wire_channel: Option<String>,
}

impl ChiTietChat {
    pub fn new(name: impl Into<String>, type_chat: u8) -> Self {
        let name = name.into();
        Self {
            friend: if type_chat == 2 { name.clone() } else { String::new() },
            name,
            is_new: false,
            type_chat,
            lines: Vec::new(),
            reply_text: String::new(),
            source_paragraphs: Vec::new(),
            color_index: 0,
            wire_channel: None,
        }
    }

    pub fn push_line(&mut self, msg: &str, color: i8, fonts: &BoPhongChu, wrap_w: i32) {
        if msg.is_empty() {
            return;
        }
        self.import_existing_lines();
        self.source_paragraphs.extend(msg.split_terminator('\n').map(|text| DongTinNhan { text: text.into(), color }));
        self.reflow(fonts, wrap_w);
    }

    fn next_java_color(&mut self, from_self: bool) -> i8 {
        if matches!(self.name.as_str(), "Tin đến" | "Thủ lĩnh" | "Bang hội") {
            let color = if self.color_index % 2 == 0 { 0 } else { 5 };
            self.color_index = self.color_index.wrapping_add(1);
            color
        } else if from_self { 5 } else { 0 }
    }

    fn import_existing_lines(&mut self) {
        if self.source_paragraphs.is_empty() && !self.lines.is_empty() {
            self.source_paragraphs = self.lines.clone();
        }
    }

    fn reflow(&mut self, fonts: &BoPhongChu, wrap_w: i32) {
        self.import_existing_lines();
        let width = wrap_w.max(80);
        let wrapped: Vec<_> = self.source_paragraphs.iter().flat_map(|source| {
            fonts.tahoma_7_white.split_font_array(&source.text, width).into_iter()
                .map(move |text| DongTinNhan { text, color: source.color })
        }).collect();
        let excess = wrapped.len().saturating_sub(80);
        let mut remove = excess;
        while remove > 0 && !self.source_paragraphs.is_empty() {
            let first = &mut self.source_paragraphs[0];
            let lines = fonts.tahoma_7_white.split_font_array(&first.text, width);
            if lines.len() <= remove {
                remove -= lines.len();
                self.source_paragraphs.remove(0);
            } else {
                let chars = lines[..remove].iter().flat_map(|line| line.chars()).filter(|ch| !ch.is_whitespace()).count();
                let byte = first.text.char_indices().filter(|(_, ch)| !ch.is_whitespace()).nth(chars)
                    .map_or(first.text.len(), |(index, _)| index);
                first.text = first.text[byte..].to_owned();
                remove = 0;
            }
        }
        self.lines = wrapped.into_iter().skip(excess).collect();
    }
}

/// Both chat inputs keep the insertion point at the end, inside the field.
fn paint_input_text(g: &mut DoHoa, fonts: &BoPhongChu, text: &str,
    x: i32, y: i32, w: i32, h: i32, tick: u32) {
    let width = fonts.tahoma_7_black.get_width(text);
    let offset = (width - (w - 14)).max(0);
    g.with_intersected_clip(x + 2, y + 2, w - 4, h - 3, |g| {
        fonts.tahoma_7_black.draw_string(g, text, x + 5 - offset, y + 5, ALIGN_LEFT, false);
        if tick / 8 % 2 == 0 {
            g.set_color(0);
            g.fill_rect(x + 6 + width - offset, y + 4, 1, h - 8, false);
        }
    });
}

/// Bottom map-chat bar (`InterfaceComponents/ChatTextField.java`).
#[derive(Clone, Debug)]
pub struct ONhapChat {
    pub is_show: bool,
    pub text: String,
    pub max_len: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub placeholder: String,
}

impl Default for ONhapChat {
    fn default() -> Self {
        Self {
            is_show: false,
            text: String::new(),
            max_len: 70,
            x: 15,
            y: 330,
            w: 393,
            h: 22,
            placeholder: "Chat...".into(),
        }
    }
}

impl ONhapChat {
    pub fn update_layout(&mut self, w_screen: i32, h_screen: i32) {
        self.h = 22;
        self.w = (w_screen - 28).max(160);
        self.x = (w_screen - self.w) / 2;
        self.y = h_screen - 32 - self.h;
    }

    pub fn toggle(&mut self) {
        self.is_show = !self.is_show;
    }

    pub fn push_char(&mut self, ch: char) {
        if self.is_show && !ch.is_control() && self.text.chars().count() < self.max_len {
            self.text.push(ch);
        }
    }

    pub fn backspace(&mut self) {
        if self.is_show {
            self.text.pop();
        }
    }

    pub fn take_submit(&mut self) -> Option<String> {
        let trimmed = self.text.trim().to_string();
        self.text.clear();
        self.is_show = false;
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    pub fn hit_send_or_close(&mut self, px: i32, py: i32, w_screen: i32) -> BamBongChat {
        if !self.is_show {
            return BamBongChat::None;
        }
        // Small Chat & Đóng buttons above bar right side
        let btn_y = self.y - 22;
        let close_x = w_screen - 64;
        let send_x = close_x - 62;
        if py >= btn_y && py <= btn_y + 19 {
            if px >= send_x && px <= send_x + 56 {
                return BamBongChat::Send;
            }
            if px >= close_x && px <= close_x + 56 {
                self.is_show = false;
                self.text.clear();
                return BamBongChat::Closed;
            }
        }
        if px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h {
            return BamBongChat::FocusInput;
        }
        BamBongChat::None
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, w_screen: i32, tick: u32) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        // Send & Close buttons using Java `fra_button2` style
        let btn_y = self.y - 22;
        let close_x = w_screen - 64;
        let send_x = close_x - 62;
        for (bx, label) in [(send_x, "Chat"), (close_x, "Đóng")] {
            if assets.fra_button2.img_frame.is_some() {
                assets.fra_button2.draw_frame(0, bx + 28, btn_y + 9, 0, HCENTER | VCENTER, g);
            } else {
                g.set_color(-9740972);
                g.fill_rect(bx, btn_y, 56, 18, false);
            }
            fonts.tahoma_7b_white.draw_string(g, label, bx + 28, btn_y + 3, ALIGN_CENTER, false);
        }

        // Java `TField` border & white fill
        g.set_color(-13554646);
        g.fill_rect(self.x - 1, self.y - 1, self.w + 2, self.h + 2, false);
        g.set_color(-8902126);
        g.draw_rect(self.x, self.y, self.w - 1, self.h - 1, false);
        g.set_color(-1);
        g.fill_rect(self.x + 1, self.y + 1, self.w - 2, self.h - 2, false);
        if self.text.is_empty() {
            fonts
                .tahoma_7_gray
                .draw_string(g, &self.placeholder, self.x + 6, self.y + 6, ALIGN_LEFT, false);
        }
        paint_input_text(g, fonts, &self.text, self.x, self.y, self.w, self.h, tick);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BamBongChat {
    None,
    Send,
    Closed,
    FocusInput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacChat {
    None,
    Close,
    SendTabChat { channel: String, message: String },
    OpenMenu(String),
}

pub(crate) fn chat_channel_name(name: &str) -> &str {
    match name {
        "Bang Hội" => "Bang hội",
        _ => name,
    }
}

/// Multi-tab message window matching `InterfaceComponents/MsgChat.java`.
pub struct KhungChat {
    pub is_show: bool,
    pub tabs: Vec<ChiTietChat>,
    pub id_select: usize,
    pub x_dia: i32,
    pub y_dia: i32,
    pub w_dia: i32,
    pub h_dia: i32,
    pub scroll_line: usize,
    pub(crate) inbox_preview: String,
    tab_size: i32,
    img_tab13: Option<Anh>,
}

impl Default for KhungChat {
    fn default() -> Self {
        let mut s = Self {
            is_show: false,
            tabs: vec![
                ChiTietChat::new("Tin đến", 1),
                ChiTietChat::new("Thủ lĩnh", 1),
                ChiTietChat::new("Bang hội", 0),
                ChiTietChat::new("Nhóm", 0),
            ],
            id_select: 0,
            x_dia: 90,
            y_dia: 50,
            w_dia: 240,
            h_dia: 240,
            scroll_line: 0,
            inbox_preview: "Thông báo từ server".into(),
            tab_size: 26,
            img_tab13: Anh::create_image("/interface/screentab13.img"),
        };
        s.tabs[0].lines.push(DongTinNhan {
            text: "Hệ thống: Chào mừng đến Làng Sói!".into(),
            color: 2,
        });
        s
    }
}

impl KhungChat {
    /// Open the requested conversation without adding an empty message or losing drafts.
    pub fn open_channel(&mut self, name: &str) {
        let index = self.tabs.iter().position(|tab| tab.name == name).unwrap_or_else(|| {
            self.tabs.push(ChiTietChat::new(name, 0));
            self.tabs.len() - 1
        });
        self.select_tab(index);
        self.is_show = true;
    }

    pub fn update_layout(&mut self, w_screen: i32, h_screen: i32, is_touch: bool) {
        self.tab_size = crate::screen::tab_screen::item_cell_size(w_screen, h_screen, is_touch);
        self.w_dia = (w_screen / 4 * 3).clamp(160, 240);
        self.h_dia = (h_screen - if is_touch { 76 } else { 64 }).clamp(84, 240);
        self.x_dia = w_screen / 2 - self.w_dia / 2;
        self.y_dia = h_screen / 2 - self.h_dia / 2;
    }

    pub fn reflow_history(&mut self, fonts: &BoPhongChu) {
        for tab in &mut self.tabs { tab.reflow(fonts, self.w_dia - 20); }
        self.scroll_line = self.scroll_line.min(self.max_scroll());
    }

    pub(crate) fn visible_tabs(&self) -> Vec<(usize, i32, i32)> {
        if self.tabs.is_empty() { return Vec::new(); }
        let main_tab = (self.tab_size * 3).min(70);
        let step = self.tab_size - 1;
        let capacity = 1 + ((self.w_dia - main_tab - 20) / step).max(0) as usize;
        let count = capacity.min(self.tabs.len());
        let start = self.id_select.saturating_sub(count / 2).min(self.tabs.len() - count);
        let mut x = self.x_dia + (self.w_dia - (capacity as i32 - 1) * step - main_tab) / 2;
        (start..start + count).map(|index| {
            let width = if index == self.id_select { main_tab } else { self.tab_size };
            let position = (index, x, width); x += width - 1; position
        }).collect()
    }

    fn body_height(&self) -> i32 {
        let input = self.tabs.get(self.id_select).is_some_and(|tab| tab.type_chat == 0);
        self.h_dia - self.tab_size - if input { 24 } else { 7 }
    }

    fn visible_lines(&self) -> usize {
        (self.body_height() / 14).max(1) as usize
    }

    pub(crate) fn max_scroll(&self) -> usize {
        self.tabs.get(self.id_select).map_or(0, |tab| tab.lines.len().saturating_sub(self.visible_lines()))
    }

    pub fn contains_body(&self, x: i32, y: i32) -> bool {
        let body_y = self.y_dia + self.tab_size;
        self.is_show && (self.x_dia..self.x_dia + self.w_dia).contains(&x)
            && (body_y..body_y + self.body_height()).contains(&y)
    }

    pub fn scroll_by(&mut self, delta: i32) {
        let rows = (i64::from(delta).abs() + 13) / 14 * i64::from(delta.signum());
        self.scroll_line = (self.scroll_line as i64 - rows).clamp(0, self.max_scroll() as i64) as usize;
    }

    fn select_tab(&mut self, index: usize) {
        self.id_select = index.min(self.tabs.len().saturating_sub(1));
        self.scroll_line = 0;
        if let Some(tab) = self.tabs.get_mut(self.id_select) { tab.is_new = false; }
    }

    pub fn delete_tab(&mut self, name: &str) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.name == name).filter(|index| *index > 0) else { return false; };
        self.tabs.remove(index);
        let next = if self.id_select >= index { self.id_select.saturating_sub(1) } else { self.id_select };
        self.select_tab(next);
        true
    }

    pub fn add_new_chat(
        &mut self,
        tab_name: &str,
        prefix: &str,
        msg: &str,
        color: i8,
        set_focus: bool,
        fonts: &BoPhongChu,
    ) {
        let wrap_w = (self.w_dia - 20).max(120);
        let full = if prefix.is_empty() {
            msg.to_string()
        } else {
            format!("{prefix}{msg}")
        };
        if let Some(pos) = self.tabs.iter().position(|t| t.name == tab_name) {
            self.tabs[pos].push_line(&full, color, fonts, wrap_w);
            if pos != self.id_select && tab_name != "Tin đến" {
                self.tabs[pos].is_new = true;
            }
            if set_focus {
                self.id_select = pos;
                self.tabs[pos].is_new = false;
            }
        } else {
            let mut detail = ChiTietChat::new(tab_name, 0);
            detail.push_line(&full, color, fonts, wrap_w);
            detail.is_new = !set_focus;
            self.tabs.push(detail);
            if set_focus {
                self.id_select = self.tabs.len() - 1;
            }
        }
    }

    /// Live Java chat colors advance once per message, including wrapped paragraphs.
    pub fn add_java_chat(&mut self, tab_name: &str, prefix: &str, msg: &str, set_focus: bool, fonts: &BoPhongChu) {
        if msg.is_empty() { return; }
        let wire_channel = tab_name;
        let tab_name = chat_channel_name(wire_channel);
        if tab_name == "Tin đến" {
            self.inbox_preview = msg.lines().next().unwrap_or_default().to_owned();
        }
        let index = self.tabs.iter().position(|tab| tab.name == tab_name).unwrap_or_else(|| {
            self.tabs.push(ChiTietChat::new(tab_name, if matches!(tab_name, "Tin đến" | "Thủ lĩnh") { 1 } else { 0 }));
            self.tabs.len() - 1
        });
        if wire_channel != tab_name {
            self.tabs[index].wire_channel = Some(wire_channel.into());
        }
        let color = self.tabs[index].next_java_color(false);
        self.add_new_chat(tab_name, prefix, msg, color, set_focus, fonts);
    }

    pub fn seed_demo_messages(&mut self, fonts: &BoPhongChu) {
        if self.tabs[0].lines.len() > 1 {
            return;
        }
        self.add_new_chat(
            "Tin đến",
            "Lisa: ",
            "Hãy cẩn thận bầy Sói Xám ngoài cổng làng nhé!",
            5,
            false,
            fonts,
        );
        self.add_new_chat(
            "Tin đến",
            "Thần Tài: ",
            "Sự kiện x2 Kinh Nghiệm cuối tuần đã mở.",
            2,
            false,
            fonts,
        );
        self.add_new_chat(
            "Bang hội",
            "ChiếnThần: ",
            "Tối nay 20h tập trung săn Boss hang động!",
            1,
            false,
            fonts,
        );
    }

    pub fn push_char(&mut self, ch: char) {
        if let Some(tab) = self.tabs.get_mut(self.id_select) {
            if tab.type_chat == 0 && !ch.is_control() && tab.reply_text.chars().count() < 70 {
                tab.reply_text.push(ch);
            }
        }
    }

    pub fn backspace(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.id_select) {
            if tab.type_chat == 0 {
                tab.reply_text.pop();
            }
        }
    }

    pub fn handle_key(&mut self, code: u32, fonts: &BoPhongChu) -> ThaoTacChat {
        match code {
            // Left / Right tab switch
            4 => {
                if self.id_select > 0 {
                    self.id_select -= 1;
                } else if !self.tabs.is_empty() {
                    self.id_select = self.tabs.len() - 1;
                }
                self.scroll_line = 0;
                if let Some(t) = self.tabs.get_mut(self.id_select) {
                    t.is_new = false;
                }
                ThaoTacChat::None
            }
            6 => {
                if !self.tabs.is_empty() {
                    self.id_select = (self.id_select + 1) % self.tabs.len();
                }
                self.scroll_line = 0;
                if let Some(t) = self.tabs.get_mut(self.id_select) {
                    t.is_new = false;
                }
                ThaoTacChat::None
            }
            2 => {
                self.scroll_by(-14);
                ThaoTacChat::None
            }
            8 => {
                self.scroll_by(14);
                ThaoTacChat::None
            }
            // Enter -> send reply if tab supports typing
            5 => self.submit_active_tab(fonts),
            13 => {
                self.is_show = false;
                ThaoTacChat::Close
            }
            _ => ThaoTacChat::None,
        }
    }

    pub fn submit_active_tab(&mut self, fonts: &BoPhongChu) -> ThaoTacChat {
        let wrap_w = (self.w_dia - 20).max(120);
        if let Some(tab) = self.tabs.get_mut(self.id_select) {
            if tab.type_chat == 0 {
                let txt = tab.reply_text.trim().to_string();
                tab.reply_text.clear();
                if !txt.is_empty() {
                    let ch = tab.wire_channel.as_ref().unwrap_or(&tab.name).clone();
                    let color = tab.next_java_color(true);
                    tab.push_line(&format!("Tôi: {txt}"), color, fonts, wrap_w);
                    return ThaoTacChat::SendTabChat {
                        channel: ch,
                        message: txt,
                    };
                }
            }
        }
        ThaoTacChat::None
    }

    pub fn handle_click(&mut self, px: i32, py: i32, fonts: &BoPhongChu) -> ThaoTacChat {
        if !self.is_show {
            return ThaoTacChat::None;
        }
        // Java uses this icon for the conversation menu when several tabs exist.
        let close_x = self.x_dia + self.w_dia - 12;
        let close_y = self.y_dia - 14;
        if (px - close_x).abs() <= 14 && (py - close_y).abs() <= 14 {
            if self.tabs.len() > 1 {
                if let Some(tab) = self.tabs.get(self.id_select) { return ThaoTacChat::OpenMenu(tab.name.clone()); }
            }
            self.is_show = false;
            return ThaoTacChat::Close;
        }
        // Click outside dialog closes
        if px < self.x_dia - 10
            || px > self.x_dia + self.w_dia + 10
            || py < self.y_dia - 31
            || py > self.y_dia + self.h_dia + 6
        {
            self.is_show = false;
            return ThaoTacChat::Close;
        }
        let tab_y = self.y_dia + self.tab_size / 5;
        let tabs = self.visible_tabs();
        if (tab_y - 1..tab_y + self.tab_size).contains(&py) {
            if let (Some(&(_, left, _)), Some(&(_, right, width))) = (tabs.first(), tabs.last()) {
                if px < left && self.id_select > 0 { self.select_tab(self.id_select.saturating_sub(tabs.len())); return ThaoTacChat::None; }
                if px >= right + width && self.id_select + 1 < self.tabs.len() { self.select_tab((self.id_select + tabs.len()).min(self.tabs.len()-1)); return ThaoTacChat::None; }
            }
            for (index, x, width) in tabs {
                if (x..x + width).contains(&px) { self.select_tab(index); return ThaoTacChat::None; }
            }
        }
        // Bottom Send button inside writable tab
        if let Some(tab) = self.tabs.get(self.id_select) {
            if tab.type_chat == 0 {
                let inp_y = self.y_dia + self.h_dia - 24;
                let send_x = self.x_dia + self.w_dia - 63;
                if px >= send_x && px <= send_x + 58 && py >= inp_y && py <= inp_y + 20 {
                    return self.submit_active_tab(fonts);
                }
            }
        }
        ThaoTacChat::None
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        low_graphic: bool,
        tick: u32,
    ) {
        if !self.is_show {
            return;
        }
        g.reset_trans();
        GiaoDienNen::paint_dialog_new(
            g,
            assets,
            self.x_dia - 10,
            self.y_dia - 31,
            self.w_dia + 20,
            self.h_dia + 37,
            0,
            low_graphic,
        );
        GiaoDienNen::font_border_color(
            g,
            fonts,
            "TRÒ CHUYỆN",
            self.x_dia + self.w_dia / 2,
            self.y_dia - 19,
            ALIGN_CENTER,
            0,
        );
        // Java `MsgChat` close button (`PaintInfoGameScreen.fraCloseMenu`)
        assets.fra_close_menu.draw_frame(
            0,
            self.x_dia + self.w_dia - 12,
            self.y_dia - 14,
            0,
            HCENTER | VCENTER,
            g,
        );

        let tab_h = self.tab_size;
        let inset = tab_h / 5;
        let ty = self.y_dia + inset;
        let body_y = self.y_dia + tab_h;
        let body_h = self.body_height();
        let bx = self.x_dia;
        let bw = self.w_dia;
        let bottom = self.y_dia + self.h_dia;
        if low_graphic {
            GiaoDienNen::paint_rect_low_graphic(g, bx, body_y, bw, bottom - body_y, 2);
        } else if let Some(ref tab2) = assets.img_tab[2] {
            g.set_clip(bx, body_y, bw, bottom - body_y);
            let tw = tab2.width.max(1);
            let th = tab2.height.max(1);
            let mut cy = body_y;
            while cy < bottom {
                let mut cx = bx;
                while cx < bx + bw {
                    g.draw_image(tab2, cx.min(bx + bw - tw), cy.min(bottom - th), TOP | LEFT, false);
                    cx += tw;
                }
                cy += th;
            }
            g.end_clip();
        } else {
            g.set_color(-9348268);
            g.fill_rect(bx, body_y, bw, bottom - body_y, false);
        }

        // Java `MsgChat.paintTabFocus` & `paintRectNew` (`screentab9` mirrored + `screentab2`, open-bottom inactive tabs)
        let tabs = self.visible_tabs();
        for &(i, tx, width) in tabs.iter().filter(|tab| tab.0 != self.id_select)
            .chain(tabs.iter().filter(|tab| tab.0 == self.id_select))
        {
            let tab = &self.tabs[i];
            if i == self.id_select {
                let ay = ty - 1;
                if low_graphic {
                    GiaoDienNen::paint_rect_low_graphic(g, tx, ay, width, 32, 2);
                } else if let (Some(ref tab2), Some(ref tab9)) = (&assets.img_tab[2], &assets.img_tab[9]) {
                    g.draw_image(tab9, tx, ay, TOP | LEFT, false);
                    g.draw_image(tab2, tx + 32, ay, TOP | LEFT, false);
                    g.draw_region(tab9, 0, 0, 32, 32, TRANS_MIRROR, tx + width - 32, ay, TOP | LEFT, false);
                } else {
                    GiaoDienNen::paint_rect_nice(g, assets, tx, ay, width, 32, 1, low_graphic);
                }
                let title = if fonts.tahoma_7b_white.get_width(&tab.name) >= width - 4 {
                    let mut title = tab.name.chars().take(8).collect::<String>();
                    while fonts.tahoma_7b_white.get_width(&title) + fonts.tahoma_7b_white.get_width("..") > width - 4 {
                        title.pop();
                    }
                    title + ".."
                } else {
                    tab.name.clone()
                };
                fonts.tahoma_7b_white.draw_string(g, &title, tx + width / 2, ty + tab_h / 2 - 7, ALIGN_CENTER, false);
            } else {
                if tab.is_new && (tick / 6) % 2 == 0 {
                    if low_graphic {
                        GiaoDienNen::paint_rect_low_graphic(g, tx + 1, ty + 1, width - 2, tab_h - inset - 1, 3);
                    } else if let Some(ref tab10) = assets.img_tab[10] {
                        g.draw_region(tab10, 0, 0, width - 2, tab_h - inset - 1, 0, tx + 1, ty + 1, TOP | LEFT, false);
                    }
                }
                // `MsgChat.paintRectNew`: left, top, right borders only (`TAB_COLOR[7]`), connecting cleanly into `body_y`
                g.set_color(-9411756);
                g.fill_rect(tx, ty + 1, 1, tab_h - 1, false);
                g.fill_rect(tx + 1, ty, width - 2, 1, false);
                g.fill_rect(tx + width - 1, ty + 1, 1, tab_h - 1, false);
                let short: String = tab.name.chars().take(4).collect();
                fonts.tahoma_7_black.draw_string(g, short.trim_end(), tx + width / 2, ty + tab_h / 2 - 7, ALIGN_CENTER, false);
            }
        }
        if let Some(arrows) = &self.img_tab13 {
            if let Some(&(first, x, _)) = tabs.first().filter(|tab| tab.0 > 0) {
                let unread = tick % 6 < 3 && self.tabs[..first].iter().any(|tab| tab.is_new);
                g.draw_region(arrows, 0, if unread { 16 } else { 0 }, 13, 8, 6, x - 6, ty + inset * 2, HCENTER | VCENTER, false);
            }
            if let Some(&(last, x, width)) = tabs.last().filter(|tab| tab.0 + 1 < self.tabs.len()) {
                let unread = tick % 6 < 3 && self.tabs[last + 1..].iter().any(|tab| tab.is_new);
                g.draw_region(arrows, 0, if unread { 24 } else { 8 }, 13, 8, 6, x + width + 6, ty + inset * 2, HCENTER | VCENTER, false);
            }
        }

        if let Some(tab) = self.tabs.get(self.id_select) {
            let line_h = 14;
            let text_y = ty + tab_h;
            let max_vis = self.visible_lines();
            let total = tab.lines.len();
            let start = total.saturating_sub(max_vis + self.scroll_line.min(self.max_scroll()));
            let end = (start + max_vis).min(total);
            g.with_intersected_clip(bx, text_y, bw - 7, body_h - inset, |g| {
                for (row, entry) in tab.lines[start..end].iter().enumerate() {
                    draw_colored_text(fonts, entry.color).draw_string(
                        g, &entry.text, bx + inset, text_y + 2 + row as i32 * line_h, ALIGN_LEFT, false,
                    );
                }
            });
            let maximum = self.max_scroll();
            if maximum > 0 {
                let track = (body_h - 8).max(1);
                let thumb = (track * max_vis as i32 / total.max(1) as i32).clamp(8.min(track), track);
                let thumb_y = body_y + 4 + (track - thumb) * (maximum - self.scroll_line.min(maximum)) as i32 / maximum as i32;
                g.set_color(-9411756);
                g.fill_rect(bx + bw - 4, body_y + 4, 2, track, false);
                g.set_color(-2175053);
                g.fill_rect(bx + bw - 4, thumb_y, 2, thumb, false);
            }
            if tab.type_chat == 0 {
                let inp_y = self.y_dia + self.h_dia - 24;
                let inp_w = self.w_dia - 70;
                g.set_color(-8824001);
                g.draw_rect(self.x_dia + 5, inp_y, inp_w, 20, false);
                g.set_color(-1);
                g.fill_rect(self.x_dia + 6, inp_y + 1, inp_w - 2, 18, false);
                paint_input_text(g, fonts, &tab.reply_text, self.x_dia + 5, inp_y, inp_w, 20, tick);
                let sx = self.x_dia + self.w_dia - 63;
                if assets.fra_button2.img_frame.is_some() {
                    assets.fra_button2.draw_frame(0, sx + 30, inp_y + 10, 0, HCENTER | VCENTER, g);
                } else {
                    g.set_color(-9740972);
                    g.fill_round_rect(sx, inp_y + 1, 56, 18, 3, 3, false);
                }
                fonts.tahoma_7b_white.draw_string(g, "Gửi", sx + 30, inp_y + 4, ALIGN_CENTER, false);
            }
        }
    }
}

