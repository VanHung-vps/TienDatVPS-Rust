use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, RIGHT, TRANS_NONE, VCENTER};
use crate::clib::m_image::Anh;
use crate::game_objects::pet_mount::{pet_sheet_region, DongHinhPet};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien, AV_COLOR};
use crate::model::item::{HanhTrang, ChiSoPet};
use crate::model::text_vn::ChuGiaoDien;
use crate::ui::chat::draw_colored_text;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};

/// Exact port of `InterfaceComponents/RunWord.java` typewriter dialogue renderer.
#[derive(Clone, Debug, Default)]
pub struct ChuChay {
    pub show_dlg: bool,
    pub dlg_chain_info: Vec<String>,
    pub(crate) line_colors: Vec<i8>,
    pub dlg_focus_x: i32,
    pub dlg_focus_y: i32,
    pub dlg_run_x: usize,
    pub dlg_run_y: usize,
    pub dlg_w: i32,
}

impl ChuChay {
    pub fn start_dialog_chain(&mut self, text: &str, x: i32, y: i32, w: i32, fonts: &BoPhongChu) {
        self.dlg_focus_x = x;
        self.dlg_focus_y = y;
        self.dlg_w = w.max(40);
        self.dlg_chain_info = fonts.tahoma_7_white.split_font_array(text, self.dlg_w);
        self.line_colors.clear();
        self.show_dlg = true;
        self.dlg_run_x = 0;
        self.dlg_run_y = 0;
    }

    /// Returns `false` and completes the current typewriter immediately if still typing;
    /// returns `true` when already finished so the caller can advance to the next step.
    pub fn next_dlg_step(&mut self) -> bool {
        if self.dlg_run_y < self.dlg_chain_info.len() {
            self.dlg_run_y = self.dlg_chain_info.len();
            self.dlg_run_x = 0;
            return false;
        }
        true
    }

    pub fn update_dlg(&mut self) {
        if self.show_dlg && self.dlg_run_y < self.dlg_chain_info.len() {
            let char_len = self.dlg_chain_info[self.dlg_run_y].chars().count();
            self.dlg_run_x += 2;
            if self.dlg_run_x >= char_len {
                self.dlg_run_x = 0;
                self.dlg_run_y += 1;
            }
        }
    }

    pub fn paint_text(&self, g: &mut DoHoa, fonts: &BoPhongChu, anchor: i32) {
        let (x, align) = if anchor == 2 {
            (self.dlg_focus_x + self.dlg_w / 2, ALIGN_CENTER)
        } else {
            (self.dlg_focus_x, ALIGN_LEFT)
        };
        let mut draw_line = |i: usize, line: &str| {
            let font = draw_colored_text(fonts, self.line_colors.get(i).copied().unwrap_or(0));
            font.draw_string(g, line, x, self.dlg_focus_y + i as i32 * TALK_LINE_H, align, false);
        };
        for i in 0..self.dlg_run_y.min(self.dlg_chain_info.len()) {
            draw_line(i, &self.dlg_chain_info[i]);
        }
        if let Some(cur) = self.dlg_chain_info.get(self.dlg_run_y) {
            let sub: String = cur.chars().take(self.dlg_run_x).collect();
            draw_line(self.dlg_run_y, &sub);
        }
    }
}

pub const MENU_NORMAL: u8 = 0;
pub const MENU_NPC: u8 = 1;
const TALK_TEXT_Y: i32 = 26;
const TALK_LINE_H: i32 = 14;
const SOCKET_CELL: i32 = 18;

pub struct HoSoPet {
    pub stats: ChiSoPet,
    pub level: i16,
    pub damage: Option<(String, i8)>,
    pub attributes: Vec<(String, i8)>,
}

const TALK_ROW_STEP: i32 = LenhGiaoDien::H_BUTTON_CMD + 7;
const TALK_BUTTON_W: i32 = 86;
const TALK_BUTTON_GAP: i32 = 16;
const PLAYER_HEADER_H: i32 = 30;

pub struct MenuGame {
    pub is_show_menu: bool,
    pub is_npc_menu: u8,
    pub menu_items: Vec<LenhGiaoDien>,
    pub menu_selected_item: i32,
    pub menu_x: i32,
    pub menu_y: i32,
    pub w: i32,
    pub menu_w: i32,
    pub menu_h: i32,
    pub menu_tem_y: i32,
    pub h_plus: i32,
    pub cmx: i32,
    pub cmto_x: i32,
    pub cmx_lim: i32,
    pub size_menu: i32,
    pub name_menu: String,
    pub left_aligned_items: bool,
    pub is_sv: bool,
    pub close_cmd: Option<LenhGiaoDien>,
    pub player_header: Option<(i32, String)>,
    // NPC portrait dialogue state (`Menu2.startAt_NPC` & `Menu2.paint_NPC_MENU`)
    pub id_npc: i32,
    pub npc_speaker_name: String,
    pub npc_big_avatar: i16,
    pub npc_type_obj: i8,
    pub disable_close: bool,
    pub anchor_run_text: i32,
    pub run_text: Option<ChuChay>,
    pub pet_profile: Option<HoSoPet>,
    item_sockets: Vec<Option<i16>>,
    npc_text_h: i32,
}

impl MenuGame {
    pub fn resize(&mut self, w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) {
        if !self.is_show_menu { return; }
        self.w = self.w.min((w - 12).max(60));
        let selected = self.menu_selected_item;
        let scroll = self.cmx;
        if self.is_npc_menu == MENU_NPC {
            let socket_rows = self.item_sockets.len().div_ceil(((self.w - 20) / SOCKET_CELL).max(1) as usize) as i32 * 2;
            if let Some(text) = &mut self.run_text {
                let complete = text.dlg_run_y >= text.dlg_chain_info.len();
                let mut consumed = text.dlg_chain_info.iter().take(text.dlg_run_y).map(|line| line.chars().count()).sum::<usize>() + text.dlg_run_x;
                let mut lines = Vec::new();
                let mut colors = Vec::new();
                for (index, line) in text.dlg_chain_info.iter().enumerate() {
                    let color = text.line_colors.get(index).copied().unwrap_or(0);
                    for part in draw_colored_text(fonts, color).split_font_array(line, self.w - 20) {
                        lines.push(part); colors.push(color);
                    }
                }
                text.dlg_chain_info = lines; text.line_colors = colors; text.dlg_w = self.w - 20;
                text.dlg_run_y = 0; text.dlg_run_x = 0;
                if complete { text.dlg_run_y = text.dlg_chain_info.len(); }
                else {
                    for line in &text.dlg_chain_info {
                        if consumed < line.chars().count() { text.dlg_run_x = consumed; break; }
                        consumed = consumed.saturating_sub(line.chars().count()); text.dlg_run_y += 1;
                    }
                }
            }
            if let Some(profile) = &mut self.pet_profile {
                profile.attributes = profile.attributes.iter().flat_map(|(line, color)| {
                    draw_colored_text(fonts, *color).split_font_array(line, self.w - 26).into_iter().map(move |part| (part, *color))
                }).collect();
            }
            let lines = self.pet_profile.as_ref().map_or_else(|| self.run_text.as_ref()
                .map_or(1, |text| text.dlg_chain_info.len().max(1) as i32) + socket_rows,
                |profile| 8 + profile.attributes.len() as i32);
            self.layout_npc(w, h, lines);
            if let Some(text) = &mut self.run_text {
                text.dlg_focus_x = self.menu_x + 10;
                text.dlg_focus_y = self.menu_y + TALK_TEXT_Y + socket_rows * TALK_LINE_H;
            }
        } else {
            self.size_menu = ((h * 3 / 4) / self.menu_w.max(1) - i32::from(self.menu_w != 32 && self.menu_w != 24)).max(1);
            let count = self.menu_items.len() as i32;
            self.menu_h = count.min(self.size_menu) * self.menu_w + 8;
            self.cmx_lim = (count - self.size_menu).max(0) * self.menu_w;
            self.menu_x = (w - self.w) / 2;
            self.menu_y = h / 2 - self.menu_h / 2 - 2 + self.menu_w / 2 + 6;
            self.menu_y = self.menu_y.max(self.h_plus + 2).min((h - self.menu_h - 4).max(0));
            self.menu_tem_y = self.menu_y;
            if let Some(close) = self.close_cmd.as_mut().filter(|cmd| cmd.is_pos_cmd()) {
                close.x_cmd = self.menu_x + self.w - 11;
                close.y_cmd = self.menu_y - self.h_plus + h_cmd / 2 - 2;
            }
        }
        self.menu_selected_item = selected;
        self.cmx = scroll.clamp(0, self.cmx_lim);
        if self.is_npc_menu == MENU_NORMAL && selected >= 0 && (selected as usize) < self.menu_items.len() {
            let top = selected * self.menu_w;
            let visible_height = self.menu_h - 8;
            if top < self.cmx { self.cmx = top; }
            else if top + self.menu_w > self.cmx + visible_height { self.cmx = top + self.menu_w - visible_height; }
            self.cmx = self.cmx.clamp(0, self.cmx_lim);
        }
        self.cmto_x = self.cmx;
    }

    pub fn new() -> Self {
        Self {
            is_show_menu: false,
            is_npc_menu: MENU_NORMAL,
            menu_items: Vec::new(),
            menu_selected_item: -1,
            menu_x: 0,
            menu_y: 0,
            w: 120,
            menu_w: 32,
            menu_h: 64,
            menu_tem_y: 0,
            h_plus: 25,
            cmx: 0,
            cmto_x: 0,
            cmx_lim: 0,
            size_menu: 5,
            name_menu: String::new(),
            left_aligned_items: false,
            is_sv: false,
            close_cmd: None,
            player_header: None,
            id_npc: -1,
            npc_speaker_name: String::new(),
            npc_big_avatar: -1,
            npc_type_obj: 2,
            disable_close: false,
            anchor_run_text: 0,
            run_text: None,
            pet_profile: None,
            item_sockets: Vec::new(),
            npc_text_h: 0,
        }
    }

    pub fn start_at(
        &mut self,
        items: Vec<LenhGiaoDien>,
        title: &str,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        is_touch: bool,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) {
        self.start_list(items, title, w_screen, h_screen, h_cmd, is_touch, fonts, text, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_compact_list(
        &mut self,
        items: Vec<LenhGiaoDien>,
        title: &str,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        is_touch: bool,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) {
        self.start_list(items, title, w_screen, h_screen, h_cmd, is_touch, fonts, text, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn start_list(
        &mut self,
        items: Vec<LenhGiaoDien>,
        title: &str,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        is_touch: bool,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
        compact: bool,
    ) {
        if items.is_empty() {
            return;
        }
        self.is_sv = false;
        self.is_npc_menu = MENU_NORMAL;
        self.disable_close = false;
        self.run_text = None;
        self.pet_profile = None;
        self.item_sockets.clear();
        self.player_header = None;
        self.name_menu = title.to_string();
        self.left_aligned_items = false;
        self.menu_items = items;
        self.is_show_menu = true;
        self.menu_w = if compact { 24 } else if is_touch { 32 } else { h_cmd.max(1) };
        self.size_menu = ((h_screen * 3 / 4) / self.menu_w - i32::from(!is_touch)).max(1);
        let title_pad = if is_touch { 52 } else { 30 };
        let mut w = (w_screen / 3).max(fonts.tahoma_7b_white.get_width(title) + title_pad).max(120);
        for item in &self.menu_items {
            let extra = if item.fra_caption.is_some() { 48 } else { 30 };
            let iw = fonts.tahoma_7b_white.get_width(&item.caption) + extra;
            if iw > w {
                w = iw;
            }
        }
        self.w = w.min((w_screen - 12).max(1));
        if compact {
            self.w = self.w.min(180);
        }
        self.h_plus = h_cmd;
        if self.menu_items.len() as i32 > self.size_menu {
            self.menu_h = self.size_menu * self.menu_w + 8;
            self.cmx_lim = (self.menu_items.len() as i32 - self.size_menu) * self.menu_w;
        } else {
            self.menu_h = (self.menu_items.len() as i32) * self.menu_w + 8;
            self.cmx_lim = 0;
        }
        self.menu_x = w_screen / 2 - self.w / 2;
        self.menu_y = h_screen / 2 - self.menu_h / 2 - 2 + self.menu_w / 2 + 6;
        self.menu_tem_y = self.menu_y;
        self.cmx = 0;
        self.cmto_x = 0;
        self.menu_selected_item = if is_touch { -1 } else { 0 };

        let mut c = LenhGiaoDien::new(text.close, 1, 0, NoiNhanLenh::Menu2);
        if is_touch {
            c.use_close_icon = true;
            c.set_pos(
                self.menu_x + self.w - 11,
                self.menu_y - self.h_plus + h_cmd / 2 - 2,
                false,
                "",
            );
        }
        self.close_cmd = Some(c);
    }

    pub fn set_player_header(&mut self, id: i32, name: &str) {
        self.player_header = Some((id, name.to_owned()));
        self.h_plus += PLAYER_HEADER_H;
        self.menu_y += PLAYER_HEADER_H / 2;
        self.menu_tem_y = self.menu_y;
        if let Some(close) = self.close_cmd.as_mut().filter(|cmd| cmd.is_pos_cmd()) {
            close.y_cmd -= PLAYER_HEADER_H / 2;
        }
    }

    pub fn player_portrait_rect(&self) -> (i32, i32, i32, i32) {
        (self.menu_x + 9, self.menu_y - PLAYER_HEADER_H + 2, 24, 25)
    }

    /// Exact port of `Menu2.startAt_NPC` + `Menu2.setPosNPC` (`Menu2.java:525-574, 669-691`).
    #[allow(clippy::too_many_arguments)]
    pub fn start_at_npc(
        &mut self,
        mut items: Vec<LenhGiaoDien>,
        talk_text: &str,
        speaker_name: &str,
        id_npc: i32,
        big_avatar: i16,
        type_obj: i8,
        disable_close: bool,
        anchor_run_text: i32,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        is_touch: bool,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) {
        self.is_sv = false;
        self.pet_profile = None;
        self.item_sockets.clear();
        self.close_cmd = None;
        self.player_header = None;
        self.is_npc_menu = MENU_NPC;
        self.disable_close = disable_close;
        self.id_npc = id_npc;
        self.npc_speaker_name = speaker_name.to_string();
        self.npc_big_avatar = big_avatar;
        self.npc_type_obj = type_obj;
        self.anchor_run_text = anchor_run_text;
        self.name_menu = talk_text.to_string();
        if !disable_close {
            items.push(LenhGiaoDien::new(text.close, 1, 0, NoiNhanLenh::Menu2));
        }
        self.menu_items = items;
        self.is_show_menu = true;
        self.menu_w = if is_touch { 32 } else { h_cmd };
        self.h_plus = h_cmd;
        self.w = (w_screen - 10).min(300);
        let mut rw = ChuChay::default();
        rw.start_dialog_chain(talk_text, 0, 0, self.w - 20, fonts);
        let mut n_lines = rw.dlg_chain_info.len().max(1) as i32;
        if disable_close && n_lines == 1 {
            n_lines = 2;
        }
        self.layout_npc(w_screen, h_screen, n_lines);
        rw.dlg_focus_x = self.menu_x + 10;
        rw.dlg_focus_y = self.menu_y + TALK_TEXT_Y;
        self.run_text = Some(rw);
        self.menu_selected_item = if is_touch { -1 } else { 0 };
    }

    fn layout_npc(&mut self, w_screen: i32, h_screen: i32, n_lines: i32) {
        let n_btns = self.menu_items.len() as i32;
        let btn_rows = (n_btns + 1) / 2;
        let fixed_h = TALK_TEXT_Y + 10 + btn_rows * TALK_ROW_STEP;
        let text_h = n_lines * TALK_LINE_H;
        self.npc_text_h = text_h.min((h_screen - fixed_h - 20).max(TALK_LINE_H));
        self.menu_h = fixed_h + self.npc_text_h;
        self.cmx = 0;
        self.cmto_x = 0;
        self.cmx_lim = (text_h - self.npc_text_h).max(0);
        self.menu_x = w_screen / 2 - self.w / 2;
        self.menu_y = (h_screen - self.menu_h - 10).max(4);
        self.menu_tem_y = self.menu_y;

        self.set_pos_npc();
    }

    pub fn show_pet_profile(&mut self, mut profile: HoSoPet, w_screen: i32, h_screen: i32, fonts: &BoPhongChu) {
        self.w = self.w.min(226);
        profile.attributes = profile.attributes.into_iter().flat_map(|(line, color)| {
            draw_colored_text(fonts, color).split_font_array(&line, self.w - 26)
                .into_iter().map(move |part| (part, color))
        }).collect();
        self.layout_npc(w_screen, h_screen, 8 + profile.attributes.len() as i32);
        self.menu_y = ((h_screen - self.menu_h) / 2).max(4);
        self.menu_tem_y = self.menu_y;
        self.set_pos_npc();
        self.run_text = None;
        self.pet_profile = Some(profile);
    }

    pub fn show_readout(
        &mut self, rows: &[(String, i8)], sockets: Vec<Option<i16>>, compact: bool,
        w_screen: i32, h_screen: i32, fonts: &BoPhongChu,
    ) {
        if compact {
            let width = rows.iter().flat_map(|(text, color)| {
                text.lines().map(move |line| draw_colored_text(fonts, *color).get_width(line))
            }).max().unwrap_or(0) + 20;
            let title_width = fonts.tahoma_7b_white.get_width(&self.npc_speaker_name) + 30;
            self.w = self.w.min(width.max(title_width).clamp(138, 200));
        }
        let mut text = ChuChay { dlg_w: (self.w - 20).max(40), ..ChuChay::default() };
        for (row, color) in rows {
            for line in draw_colored_text(fonts, *color).split_font_array(row, text.dlg_w) {
                text.dlg_chain_info.push(line);
                text.line_colors.push(*color);
            }
        }
        let per_row = ((self.w - 20) / SOCKET_CELL).max(1) as usize;
        let socket_lines = sockets.len().div_ceil(per_row) as i32 * 2;
        let height = if compact { h_screen.min(245) } else { h_screen };
        self.layout_npc(w_screen, height, text.dlg_chain_info.len().max(1) as i32 + socket_lines);
        if compact {
            self.menu_y = (h_screen - self.menu_h) / 2;
            self.menu_tem_y = self.menu_y;
            self.set_pos_npc();
        }
        text.dlg_focus_x = self.menu_x + 10;
        text.dlg_focus_y = self.menu_y + TALK_TEXT_Y + socket_lines * TALK_LINE_H;
        text.next_dlg_step();
        self.run_text = Some(text);
        self.item_sockets = sockets;
    }

    pub fn paint_item_sockets(&self, g: &mut DoHoa, inventory: &mut HanhTrang) {
        if self.item_sockets.is_empty() {
            return;
        }
        let per_row = ((self.w - 20) / SOCKET_CELL).max(1) as usize;
        let body_y = self.menu_y + TALK_TEXT_Y;
        g.with_intersected_clip(self.menu_x + 8, body_y, self.w - 16, self.npc_text_h, |g| {
            for (index, gem) in self.item_sockets.iter().enumerate() {
                let x = self.menu_x + 10 + (index % per_row) as i32 * SOCKET_CELL;
                let y = body_y - self.cmx + 3 + (index / per_row) as i32 * 2 * TALK_LINE_H;
                if y + SOCKET_CELL <= body_y || y >= body_y + self.npc_text_h {
                    continue;
                }
                g.set_color(0xAA9678);
                g.draw_rect(x, y, SOCKET_CELL - 2, SOCKET_CELL - 2, false);
                if let Some(icon) = gem.and_then(|id| inventory.socket_icon_id(id))
                    .and_then(|id| inventory.get_or_request_icon(7, id))
                {
                    g.draw_image(icon, x + 8, y + 8, HCENTER | VCENTER, false);
                }
            }
        });
    }

    fn set_pos_npc(&mut self) {
        let n = self.menu_items.len() as i32;
        if n <= 0 {
            return;
        }
        let btn_w = TALK_BUTTON_W.min((self.w - TALK_BUTTON_GAP - 12) / 2).max(1);
        for (i, item) in self.menu_items.iter_mut().enumerate() {
            let idx = i as i32;
            let cx = if n % 2 == 1 && idx == n - 1 {
                self.menu_x + self.w / 2
            } else {
                self.menu_x + self.w / 2 + (2 * (idx % 2) - 1) * (btn_w + TALK_BUTTON_GAP) / 2
            };
            let top = self.menu_y + TALK_TEXT_Y + self.npc_text_h + 6 + (idx / 2) * TALK_ROW_STEP;
            let caption = item.caption.clone();
            item.set_pos_box_text(cx - btn_w / 2, top, &caption, btn_w, LenhGiaoDien::H_BUTTON_CMD);
            item.is_select = i == 0;
        }
    }

    pub fn contains_list(&self, x: i32, y: i32) -> bool {
        x >= self.menu_x && x < self.menu_x + self.w
            && y >= self.menu_y && y < self.menu_y + self.menu_h
    }

    pub fn normal_item_at(&self, x: i32, y: i32) -> Option<usize> {
        let row_y = y - self.menu_y - 3;
        if x < self.menu_x + 3 || x >= self.menu_x + self.w - 3
            || !(0..self.menu_h - 6).contains(&row_y)
        {
            return None;
        }
        let index = ((row_y + self.cmx) / self.menu_w) as usize;
        (index < self.menu_items.len()).then_some(index)
    }

    pub fn scroll(&mut self, delta: i32) {
        self.cmx = self.cmx.saturating_add(delta).clamp(0, self.cmx_lim);
    }

    pub fn contains_npc_text(&self, x: i32, y: i32) -> bool {
        self.contains_list(x, y)
            && (self.menu_y + TALK_TEXT_Y..self.menu_y + TALK_TEXT_Y + self.npc_text_h)
                .contains(&y)
    }

    pub fn contains_scroll_body(&self, x: i32, y: i32) -> bool {
        if self.is_npc_menu == MENU_NPC {
            self.contains_npc_text(x, y)
        } else {
            self.contains_list(x, y)
        }
    }

    pub fn update(&mut self) {
        if self.is_show_menu && self.is_npc_menu == MENU_NPC {
            if let Some(ref mut rw) = self.run_text {
                rw.update_dlg();
            }
        }
    }

    pub fn do_close_menu(&mut self) {
        self.is_show_menu = false;
        self.is_sv = false;
        self.pet_profile = None;
        self.item_sockets.clear();
    }

    fn paint_pet_profile(&self, g: &mut DoHoa, fonts: &BoPhongChu, profile: &HoSoPet) {
        let x = self.menu_x + 14;
        let y = self.menu_y + TALK_TEXT_Y;
        let stats = &profile.stats;
        let font = &fonts.tahoma_7_white;
        let exp = stats.experience.max(0);
        let age = stats.age_hours.max(0);
        font.draw_string(g, &format!("Cấp {} + {},{}%", profile.level, exp / 10, exp % 10),
            x + 46, y, ALIGN_LEFT, false);
        font.draw_string(g, &format!("Tuổi {}d {}h", age / 24, age % 24),
            x + 46, y + TALK_LINE_H, ALIGN_LEFT, false);
        if let Some((damage, color)) = &profile.damage {
            let font = draw_colored_text(fonts, *color);
            let damage = font.fit_width(damage, self.w - 73);
            font.draw_string(g, &damage, x + 46, y + TALK_LINE_H * 2, ALIGN_LEFT, false);
        }

        let groups = ["Nhóm SM", "Nhóm KL", "Nhóm TL", "Nhóm TT"].into_iter()
            .zip(stats.groups).map(|(label, value)| (label, value, stats.group_max));
        let bar_x = x + 58;
        let bar_w = (self.w - 92).max(1);
        for (index, (label, value, max)) in std::iter::once(("Cho ăn", stats.food, stats.food_max))
            .chain(groups).enumerate() {
            let row_y = y + (index as i32 + 3) * TALK_LINE_H;
            font.draw_string(g, label, x, row_y, ALIGN_LEFT, false);
            g.set_color(0x353735);
            g.fill_rect(bar_x, row_y + 2, bar_w, 10, false);
            if max > 0 {
                let fill = bar_w * i32::from(value.clamp(0, max)) / i32::from(max);
                g.set_color(0x9ebe4a);
                g.fill_rect(bar_x, row_y + 2, fill, 10, false);
            }
            fonts.tahoma_7b_white.draw_string(g, &value.to_string(), bar_x + bar_w / 2,
                row_y, ALIGN_CENTER, false);
        }
        for (index, (line, color)) in profile.attributes.iter().enumerate() {
            draw_colored_text(fonts, *color).draw_string(
                g, line, x, y + (index as i32 + 8) * TALK_LINE_H, ALIGN_LEFT, false,
            );
        }
    }

    pub fn paint_pet_profile_sprite(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        image: &Anh,
        animation: Option<&DongHinhPet>,
        tick: i32,
    ) {
        let Some(profile) = &self.pet_profile else { return };
        let x = self.menu_x + 33;
        let body_y = self.menu_y + TALK_TEXT_Y;
        let y = body_y + 28 - self.cmx;
        g.with_intersected_clip(self.menu_x + 8, body_y, 50, self.npc_text_h.min(42 - self.cmx).max(0), |g| {
            if let Some(shadow) = &assets.img_shadow {
                g.draw_image(shadow, x, y + 6, HCENTER | VCENTER, false);
            }
            if let Some(animation) = animation {
                animation.paint(g, image, x, y + if animation.flies { 3 } else { 0 }, tick);
            } else if let Some((sx, sy, w, h)) = pet_sheet_region(image.width, image.height, profile.stats.sprite_rows, 0) {
                g.draw_region(image, sx, sy, w, h, TRANS_NONE, x, y, HCENTER | BOTTOM, false);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        big_avatar_img: Option<&Anh>,
        h_cmd: i32,
        low_graphic: bool,
        is_touch: bool,
    ) {
        if !self.is_show_menu {
            return;
        }
        g.reset_trans();
        if self.is_npc_menu == MENU_NPC {
            // Exact `Menu2.paint_NPC_MENU` (`Menu2.java:1368-1386`)
            GiaoDienNen::paint_dialog(
                g,
                assets,
                self.menu_x,
                self.menu_tem_y,
                self.w,
                self.menu_h,
                12,
                low_graphic,
            );
            // `mainObject.paintBigAvatar(g, menuX + w - 10, menuY)` with anchor `40 = BOTTOM | RIGHT`
            if let Some(ava) = big_avatar_img {
                g.draw_image(ava, self.menu_x + self.w - 10, self.menu_y, BOTTOM | RIGHT, false);
            }
            GiaoDienNen::font_3d_white(
                g,
                fonts,
                &fonts.tahoma_7b_white.fit_width(&self.npc_speaker_name, self.w - 30),
                self.menu_x + 16,
                self.menu_y + 8,
                ALIGN_LEFT,
            );
            if self.run_text.is_some() || self.pet_profile.is_some() {
                let text_y = self.menu_y + TALK_TEXT_Y;
                g.save_canvas();
                g.set_clip(self.menu_x + 8, text_y, self.w - 16, self.npc_text_h);
                g.translate(0, -self.cmx);
                if let Some(profile) = &self.pet_profile {
                    self.paint_pet_profile(g, fonts, profile);
                } else if let Some(rw) = &self.run_text {
                    rw.paint_text(g, fonts, self.anchor_run_text);
                }
                g.reset_trans();
                g.restore_canvas();
                if self.cmx_lim > 0 {
                    let thumb_h = (self.npc_text_h * self.npc_text_h / (self.npc_text_h + self.cmx_lim)).max(6);
                    let thumb_y = text_y + (self.npc_text_h - thumb_h) * self.cmx / self.cmx_lim;
                    g.set_color(0xC7AE83);
                    g.fill_rect(self.menu_x + self.w - 6, thumb_y, 2, thumb_h, false);
                }
            }
            g.reset_trans();
            for item in &self.menu_items {
                let font = &fonts.tahoma_7b_white;
                let width = (item.w_img_cmd - 10).max(1);
                if font.get_width(&item.caption) <= width {
                    item.paint(g, assets, fonts, low_graphic, is_touch);
                    continue;
                }
                let lines = font.split_font_array(&item.caption, width);
                item.paint_button(g, assets, item.x_cmd, item.y_cmd, low_graphic, is_touch);
                let center_x = item.x_cmd + item.w_img_cmd / 2;
                let top = item.y_cmd + (item.h_img_cmd - 22) / 2;
                if let Some(first) = lines.first() {
                    font.draw_string(g, first, center_x, top, ALIGN_CENTER, false);
                }
                let rest = lines.get(1..).unwrap_or_default().join(" ");
                let second = font.fit_width(&rest, width);
                font.draw_string(g, &second, center_x, top + 11, ALIGN_CENTER, false);
            }
            return;
        }

        GiaoDienNen::paint_dialog(
            g,
            assets,
            self.menu_x - 6,
            self.menu_tem_y - self.h_plus - 6,
            self.w + 12,
            self.menu_h + self.h_plus + 12,
            0,
            low_graphic,
        );
        GiaoDienNen::paint_rect_nice(
            g,
            assets,
            self.menu_x,
            self.menu_tem_y,
            self.w,
            self.menu_h,
            2,
            low_graphic,
        );
        fonts.tahoma_7b_black.draw_string(
            g,
            &fonts.tahoma_7b_black.fit_width(&self.name_menu, self.w - if is_touch { 42 } else { 12 }),
            self.menu_x + self.w / 2,
            self.menu_tem_y - self.h_plus + h_cmd / 4,
            ALIGN_CENTER,
            true,
        );
        if let Some((_, name)) = &self.player_header {
            let row_y = self.menu_y - PLAYER_HEADER_H;
            g.set_color(0x51443A);
            g.fill_rect(self.menu_x, row_y, self.w, PLAYER_HEADER_H - 2, false);
            let (px, py, pw, ph) = self.player_portrait_rect();
            g.set_color(0x352A28);
            g.fill_rect(px, py, pw, ph, false);
            let font = &fonts.tahoma_7b_yellow;
            font.draw_string(g, &font.fit_width(name, self.w - 49), self.menu_x + 41, row_y + 7, ALIGN_LEFT, false);
        }
        g.set_clip(self.menu_x + 3, self.menu_y + 3, self.w - 6, self.menu_h - 6);
        g.translate(0, -self.cmx);
        for i in 0..self.menu_items.len().saturating_sub(1) {
            g.set_color(AV_COLOR[4]);
            g.fill_rect(
                self.menu_x + 8,
                self.menu_y + 3 + self.menu_w + (i as i32) * self.menu_w,
                self.w - 16,
                1,
                true,
            );
        }
        if self.menu_selected_item >= 0 {
            g.set_color(-6517641);
            g.fill_rect(
                self.menu_x + 3,
                self.menu_y + 3 + self.menu_selected_item * self.menu_w,
                self.w - 6,
                self.menu_w + 1,
                false,
            );
        }
        for (idx, item) in self.menu_items.iter().enumerate() {
            item.paint_caption_image_menu(
                g,
                fonts,
                if self.left_aligned_items { self.menu_x + 8 } else { self.menu_x + self.w / 2 },
                self.menu_y + 6 + self.menu_w / 4 + (idx as i32) * self.menu_w,
                if self.left_aligned_items { ALIGN_LEFT } else { ALIGN_CENTER },
            );
        }
        g.end_clip();
        g.reset_trans();
        if let Some(ref c) = self.close_cmd {
            if is_touch {
                c.paint(g, assets, fonts, low_graphic, is_touch);
            }
        }
    }
}
