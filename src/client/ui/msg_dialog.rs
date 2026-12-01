use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT};
use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::social::ThanhVienNhom;
use crate::model::text_vn::ChuGiaoDien;
use crate::skill::BoKyNang;
use crate::ui::chat::MAIN_TAB_TEXT_COLORS;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};

pub const DLG_OPEN_BOX: i32 = 11;
pub const DLG_NORMAL: i32 = 0;
pub const DLG_QUEST: i32 = 1;
pub const DLG_PARTY: i32 = 2;
pub const DLG_AUTO_HP_MP: i32 = 4;
pub const DLG_SHOW_INFO: i32 = 6;
pub const DLG_AUTO_GET_ITEM: i32 = 7;
pub const DLG_AUTO_BUFF: i32 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NhapAutoHpMp {
    pub hp_pct: i32,
    pub mp_pct: i32,
    pub priority_large_first: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NhapAutoNhat {
    pub item_color_filter: usize, // 0..=5 -> [-1..3] mapping per Java MsgDialog (`5 => -1`)
    pub potion_mode: usize,       // 0..=3: all, HP only, MP only, none
    pub money_mode: usize,        // 0..=1: pick, none
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAutoBuff {
    pub skill_id: i16,
    pub icon_id: i16,
    pub learned: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThaoTacHopThoai {
    None,
    ToggleBuff { slot_idx: usize },
    SelectPartyMember { idx: usize },
}

#[derive(Clone)]
pub struct HopThongBao {
    pub open_box: Option<crate::ui::open_box::HopNhanDo>,
    pub dlg_type: i32,
    pub name_dialog: String,
    pub str_info: Vec<String>,
    pub link: String,
    pub is_waiting: bool,
    pub f_wait: i32,
    pub x_dia: i32,
    pub y_dia: i32,
    pub w_dia: i32,
    pub h_dia: i32,
    pub h_wait: i32,
    pub cmd_list: Vec<LenhGiaoDien>,
    pub id_command: usize,
    pub id_select: usize,
    pub h_item: i32,
    pub w_buff: i32,
    pub quest_meta: Option<(i16, i8, i8)>, // (id_quest, main_sub, nhantra)
    pub server_dialog_meta: Option<(i16, i8)>, // (id_dialog, type_dialog) for cmd -32
    pub auto_hpmp: Option<NhapAutoHpMp>,
    pub auto_get_item: Option<NhapAutoNhat>,
    pub auto_buff_slots: Vec<OAutoBuff>,
    pub party_rows: Vec<(String, ThanhVienNhom)>,
    pub party_leader: String,
    pub text_scroll: i32,
    text_drag_y: Option<i32>,
    text_source: String,
}

impl HopThongBao {
    pub const H_PLUS: i32 = 52;

    pub(crate) fn message(&self) -> &str {
        &self.text_source
    }

    /// MainRMS uses MsgDialog.setinfoSHOW for the one-time Auto summary.
    pub fn new_show_info(title: &str, text: &str, w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) -> Self {
        let close = LenhGiaoDien::new("Đóng", -1, 0, NoiNhanLenh::MsgDialog);
        let mut dialog = Self::new_ok(text, close, w, h, h_cmd, fonts);
        dialog.dlg_type = DLG_SHOW_INFO;
        dialog.name_dialog = title.into();
        dialog.h_dia = (dialog.str_info.len() as i32 * 15 + 70).min((h - h_cmd).max(90));
        dialog.y_dia = (h - dialog.h_dia) / 2;
        dialog.set_pos_cmd_new(0);
        dialog
    }

    pub fn new_open_box(title: &str, description: &str, items: Vec<crate::model::item::VatPham>, quantities: Vec<i32>, full_effect: i8, lottery: i8,
        w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) -> Self {
        let mut dialog = Self::new_ok(description, LenhGiaoDien::new("Đóng", -1, 0, NoiNhanLenh::MsgDialog), w, h, h_cmd, fonts);
        dialog.dlg_type = DLG_OPEN_BOX; dialog.name_dialog = title.into();
        dialog.w_dia = (w - 30).min(240); dialog.x_dia = (w - dialog.w_dia) / 2;
        dialog.str_info = fonts.tahoma_7_white.split_font_array(description, dialog.w_dia - 20);
        let spacing = 55;
        let cols = ((dialog.w_dia - 20) / spacing).max(1) as usize;
        let rows = items.len().div_ceil(cols);
        dialog.h_dia = (52 + dialog.str_info.len() as i32 * 12 + rows as i32 * 55).min(h - 12);
        dialog.y_dia = (h - dialog.h_dia) / 2;
        let positions = (0..items.len()).map(|index| {
            let row_count = (items.len() - index / cols * cols).min(cols);
            (dialog.x_dia + dialog.w_dia / 2 - (row_count as i32 - 1) * spacing / 2 + (index % cols) as i32 * spacing,
             dialog.y_dia + 46 + dialog.str_info.len() as i32 * 12 + (index / cols) as i32 * 55)
        }).collect();
        dialog.open_box = Some(crate::ui::open_box::HopNhanDo { items, quantities, full_effect, lottery, time: 0, shown: 0,
            effects: crate::effect::QuanLyHieuUng::default(), positions });
        dialog.cmd_list.clear(); dialog
    }

    pub fn scroll_text(&mut self, delta: i32) {
        if matches!(self.dlg_type, DLG_SHOW_INFO | DLG_OPEN_BOX | DLG_QUEST | DLG_NORMAL) {
            let maximum = if let Some(box_) = &self.open_box {
                box_.positions.last().map_or(0, |(_, y)| (y + 38 - (self.y_dia + self.h_dia - 44)).max(0))
            } else { (self.str_info.len() as i32 * 15 - self.text_body().3).max(0) };
            self.text_scroll = self.text_scroll.saturating_add(delta).clamp(0, maximum);
        }
    }

    pub fn handle_text_drag(&mut self, x: i32, y: i32, down: bool, moving: bool) {
        if down && self.contains_text_body(x, y) {
            if moving {
                if let Some(previous) = self.text_drag_y { self.scroll_text(previous - y); }
            }
            self.text_drag_y = Some(y);
        } else { self.text_drag_y = None; }
    }

    fn text_body(&self) -> (i32, i32, i32, i32) {
        let (top, reserved) = match self.dlg_type {
            DLG_QUEST => (39, 85),
            DLG_SHOW_INFO => (28, 70),
            DLG_OPEN_BOX => (24, 68),
            _ => (12, 52 + self.h_wait),
        };
        (self.x_dia + 8, self.y_dia + top, self.w_dia - 20, (self.h_dia - reserved).max(1))
    }

    pub fn contains_text_body(&self, x: i32, y: i32) -> bool {
        if !matches!(self.dlg_type, DLG_QUEST | DLG_SHOW_INFO | DLG_OPEN_BOX | DLG_NORMAL) { return false; }
        let (left, top, width, height) = self.text_body();
        (left..left + width).contains(&x) && (top..top + height).contains(&y)
    }

    pub fn sync_party(&mut self, party: &crate::model::social::NhomChoi, w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) {
        let selected = self.party_rows.get(self.id_select).map(|row| row.0.clone());
        self.party_leader = party.name_main.clone();
        self.party_rows = party.members.iter().filter(|member| !member.is_remove).map(|member| (member.name.clone(), member.clone())).collect();
        self.id_select = selected.and_then(|name| self.party_rows.iter().position(|row| row.0 == name))
            .unwrap_or_else(|| self.id_select.min(self.party_rows.len().saturating_sub(1)));
        self.resize(w, h, h_cmd, fonts);
    }

    pub fn resize(&mut self, w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) {
        let max_w = (w - 24).max(60);
        self.w_dia = match self.dlg_type {
            DLG_QUEST => (w * 4 / 5).min(200),
            DLG_PARTY => (w * 3 / 4).clamp(155, 200),
            DLG_OPEN_BOX => 240,
            DLG_AUTO_HP_MP | DLG_AUTO_GET_ITEM => 220,
            DLG_AUTO_BUFF => (self.auto_buff_slots.len().max(1) as i32 * 60).clamp(130, 220),
            _ => self.w_dia.max(200),
        }.min(max_w);
        if !self.text_source.is_empty() {
            self.str_info = fonts.tahoma_7_white.split_font_array(&self.text_source, self.w_dia - 20);
        }
        self.h_dia = match self.dlg_type {
            DLG_QUEST => (15 * (self.str_info.len() as i32 + 1) + Self::H_PLUS + 20).min(h / 2 + 10),
            DLG_SHOW_INFO => (self.str_info.len() as i32 * 15 + 70).min((h - h_cmd).max(90)),
            DLG_OPEN_BOX => {
                let count = self.open_box.as_ref().map_or(0, |box_| box_.items.len());
                let cols = ((self.w_dia - 20) / 55).max(1) as usize;
                52 + self.str_info.len() as i32 * 12 + count.div_ceil(cols) as i32 * 55
            }
            DLG_PARTY => self.h_item * self.party_rows.len().max(1) as i32 + Self::H_PLUS - 6 + h_cmd,
            DLG_AUTO_HP_MP | DLG_AUTO_GET_ITEM => self.h_item * 3 + Self::H_PLUS + h_cmd - 5,
            DLG_AUTO_BUFF => self.h_item * 2 + h_cmd,
            _ => self.str_info.len() as i32 * 15 + Self::H_PLUS + self.h_wait
                + if self.cmd_list.len() > 2 { 35 } else { 0 },
        }.min((h - 16).max(80));
        self.x_dia = (w - self.w_dia) / 2;
        self.y_dia = if self.dlg_type == DLG_QUEST { h / 2 - h_cmd - self.h_dia / 2 }
            else { (h - self.h_dia) / 2 };
        self.y_dia = self.y_dia.max(8).min((h - self.h_dia - 8).max(0));
        self.text_drag_y = None;
        if let Some(box_) = self.open_box.as_mut() {
            let cols = ((self.w_dia - 20) / 55).max(1) as usize;
            box_.positions = (0..box_.items.len()).map(|index| {
                let row_count = (box_.items.len() - index / cols * cols).min(cols);
                (self.x_dia + self.w_dia / 2 - (row_count as i32 - 1) * 55 / 2 + (index % cols) as i32 * 55,
                 self.y_dia + 46 + self.str_info.len() as i32 * 12 + (index / cols) as i32 * 55)
            }).collect();
            box_.effects = crate::effect::QuanLyHieuUng::default();
        }
        self.scroll_text(0);
        if self.dlg_type == DLG_AUTO_BUFF { self.w_buff = self.w_dia / self.auto_buff_slots.len().max(1) as i32; }
        let selected = self.id_command.min(self.cmd_list.len().saturating_sub(1));
        self.set_pos_cmd_new(if self.dlg_type == DLG_PARTY { 4 } else { 0 });
        self.id_command = selected;
        for (index, command) in self.cmd_list.iter_mut().enumerate() {
            command.is_select = index == selected;
            if command.index_menu == -1 && command.caption.is_empty() {
                command.set_pos(self.x_dia + self.w_dia - 12, self.y_dia + 10, true, "");
            } else if matches!(self.dlg_type, DLG_AUTO_HP_MP | DLG_AUTO_GET_ITEM) {
                command.x_cmd = self.x_dia + self.w_dia / 2;
                command.y_cmd = self.y_dia + self.h_dia - LenhGiaoDien::H_BUTTON_CMD + 5;
            }
        }
    }

    pub fn new_ok(msg: &str, ok_cmd: LenhGiaoDien, w: i32, h: i32, h_cmd: i32, fonts: &BoPhongChu) -> Self {
        let mut w_dia = (w - 30).min(200);
        let cmd_list = vec![ok_cmd];
        let min_w = cmd_list.len() as i32 * LenhGiaoDien::W_BUTTON_CMD
            + (cmd_list.len() as i32 - 1) * 10
            + 10;
        if w_dia < min_w {
            w_dia = min_w;
        }
        if w_dia > w {
            w_dia = w;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(msg, w_dia - 20);
        let h_dia = 15 * str_info.len() as i32 + Self::H_PLUS;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = h - h_cmd * 2 - h_dia - 5;
        let mut dlg = Self {
            dlg_type: DLG_NORMAL,
            name_dialog: String::new(),
            str_info,
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list,
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: msg.to_owned(),
        };
        dlg.set_pos_cmd_new(0);
        dlg
    }

    /// Exact port of `GameCanvas.start_Left_Dialog` (2-button Yes/Cancel confirm dialog).
    pub fn new_confirm(
        msg: &str,
        yes_cmd: LenhGiaoDien,
        cancel_label: &str,
        w: i32,
        h: i32,
        h_cmd: i32,
        fonts: &BoPhongChu,
    ) -> Self {
        let mut w_dia = (w - 30).min(210);
        let cmd_close = LenhGiaoDien::new(cancel_label, -1, 0, NoiNhanLenh::MsgDialog);
        let cmd_list = vec![yes_cmd, cmd_close];
        let min_w = 2 * LenhGiaoDien::W_BUTTON_CMD + 20;
        if w_dia < min_w {
            w_dia = min_w;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(msg, w_dia - 20);
        let h_dia = 15 * str_info.len() as i32 + Self::H_PLUS;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h - h_cmd * 2 - h_dia - 5).max(16);
        let mut dlg = Self {
            dlg_type: DLG_NORMAL,
            name_dialog: String::new(),
            str_info,
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list,
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: msg.to_owned(),
        };
        dlg.set_pos_cmd_new(0);
        dlg
    }

    /// Exact port of `ReadMessenge.Dialog_server` (`cmd -32`, `ReadMessenge.java:4515-4529`).
    pub fn new_server_confirm(
        msg: &str,
        id_dialog: i16,
        type_dialog: i8,
        cancel_label: &str,
        w: i32,
        h: i32,
        h_cmd: i32,
        fonts: &BoPhongChu,
    ) -> Self {
        let cmd_ok = LenhGiaoDien::new("Ok", 30, 1, NoiNhanLenh::MsgDialog);
        let cmd_cancel = LenhGiaoDien::new(cancel_label, 30, 0, NoiNhanLenh::MsgDialog);
        let mut w_dia = (w - 30).min(220).max(2 * LenhGiaoDien::W_BUTTON_CMD + 20);
        if w_dia > w {
            w_dia = w;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(msg, w_dia - 20);
        let h_dia = 15 * str_info.len() as i32 + Self::H_PLUS;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h - h_cmd * 2 - h_dia - 5).max(16);
        let mut dlg = Self {
            dlg_type: DLG_NORMAL,
            name_dialog: String::new(),
            str_info,
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list: vec![cmd_ok, cmd_cancel],
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: Some((id_dialog, type_dialog)),
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: msg.to_owned(),
        };
        dlg.set_pos_cmd_new(0);
        dlg
    }

    /// Exact port of `GameCanvas.start_Quest_Dialog` (`MsgDialog.setinfoQuest`).
    pub fn new_quest(
        detail_help: &str,
        quest_name: &str,
        id_quest: i16,
        nhantra: i8,
        main_sub: i8,
        w: i32,
        h: i32,
        h_cmd: i32,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) -> Self {
        let mut w_dia = (w * 4 / 5).min(200);
        let accept_lbl = if nhantra == 1 { "Trả NV" } else { "Nhận NV" };
        let cmd_accept = LenhGiaoDien::new(accept_lbl, 2, 0, NoiNhanLenh::MsgDialog);
        let cmd_close = LenhGiaoDien::new(text.close, -1, 0, NoiNhanLenh::MsgDialog);
        let cmd_list = vec![cmd_accept, cmd_close];
        let min_w = 2 * LenhGiaoDien::W_BUTTON_CMD + 24;
        if w_dia < min_w {
            w_dia = min_w;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(detail_help, w_dia - 20);
        let h_dia = 15 * (str_info.len() as i32 + 1) + Self::H_PLUS + 8;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h - h_cmd * 2 - h_dia - 5).max(16);
        let mut dlg = Self {
            dlg_type: DLG_QUEST,
            name_dialog: quest_name.to_string(),
            str_info,
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list,
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: Some((id_quest, main_sub, nhantra)),
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: detail_help.to_owned(),
        };
        dlg.resize(w, h, h_cmd, fonts);
        dlg
    }

    pub fn new_download(
        msg: &str,
        link: &str,
        w: i32,
        h: i32,
        h_cmd: i32,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
    ) -> Self {
        let mut w_dia = (w - 30).min(200);
        let cmd_yes = LenhGiaoDien::new(text.yes, 12, 0, NoiNhanLenh::MsgDialog);
        let cmd_close = LenhGiaoDien::new(text.close, -1, 0, NoiNhanLenh::MsgDialog);
        let cmd_list = vec![cmd_yes, cmd_close];
        let min_w = cmd_list.len() as i32 * LenhGiaoDien::W_BUTTON_CMD
            + (cmd_list.len() as i32 - 1) * 10
            + 10;
        if w_dia < min_w {
            w_dia = min_w;
        }
        if w_dia > w {
            w_dia = w;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(msg, w_dia - 20);
        let h_dia = 15 * str_info.len() as i32 + Self::H_PLUS;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = h - h_cmd * 2 - h_dia - 5;
        let mut dlg = Self {
            dlg_type: DLG_NORMAL,
            name_dialog: String::new(),
            str_info,
            link: link.to_string(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list,
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: msg.to_owned(),
        };
        dlg.set_pos_cmd_new(0);
        dlg
    }

    pub fn new_wait(
        msg: &str,
        cancel_cmd: Option<LenhGiaoDien>,
        w: i32,
        h: i32,
        h_cmd: i32,
        fonts: &BoPhongChu,
    ) -> Self {
        let w_dia = (w - 30).min(200);
        let mut cmd_list = Vec::new();
        let mut h_wait = 0;
        if let Some(c) = cancel_cmd {
            cmd_list.push(c);
            h_wait = LenhGiaoDien::H_BUTTON_CMD;
        }
        let str_info = fonts.tahoma_7_white.split_font_array(msg, w_dia - 20);
        let h_dia = 15 * str_info.len() as i32 + Self::H_PLUS + h_wait;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = h - h_cmd * 2 - h_dia - 5;
        let mut dlg = Self {
            dlg_type: DLG_NORMAL,
            name_dialog: String::new(),
            str_info,
            link: String::new(),
            is_waiting: true,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait,
            cmd_list,
            id_command: 0,
            id_select: 0,
            h_item: 22,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: msg.to_owned(),
        };
        dlg.set_pos_cmd_new(0);
        dlg
    }

    pub fn set_pos_cmd_new(&mut self, dy: i32) {
        self.id_command = 0;
        let n = self.cmd_list.len() as i32;
        if n <= 0 {
            return;
        }
        let (x_begin, w2) = if n == 1 {
            (self.x_dia + self.w_dia / 2, 0)
        } else {
            let w2 = 10;
            (self.x_dia + self.w_dia / 2 - w2 / 2 - LenhGiaoDien::W_BUTTON_CMD / 2, w2)
        };
        for (i, cmd) in self.cmd_list.iter_mut().enumerate() {
            let idx = i as i32;
            cmd.is_select = i == 0;
            let cx = if n == 3 && idx == 2 {
                self.x_dia + self.w_dia / 2
            } else {
                x_begin + (idx % 2) * (LenhGiaoDien::W_BUTTON_CMD + w2)
            };
            let cy = self.y_dia + self.h_dia - LenhGiaoDien::H_BUTTON_CMD
                - ((n - 1) / 2) * (LenhGiaoDien::H_BUTTON_CMD + 5)
                + 7
                + (idx / 2) * (LenhGiaoDien::H_BUTTON_CMD + 5)
                + dy;
            let cap = cmd.caption.clone();
            cmd.set_pos(cx, cy, true, &cap);
        }
    }

    pub fn update(&mut self) {
        if let Some(box_) = &mut self.open_box {
            box_.update();
            if box_.shown == box_.items.len() && self.cmd_list.is_empty() {
                self.cmd_list.push(LenhGiaoDien::new("Đóng", -1, 0, NoiNhanLenh::MsgDialog)); self.set_pos_cmd_new(0);
            }
        }
        if self.is_waiting {
            self.f_wait += 1;
        }
    }

    pub fn new_auto_hpmp(hp_pct: i32, mp_pct: i32, priority_large_first: bool, w: i32, h: i32, h_cmd: i32) -> Self {
        let h_item = h_cmd.max(20);
        let w_dia = w.min(220);
        let h_dia = h_item * 3 + Self::H_PLUS + h_cmd - 5;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h / 2 - h_cmd - h_dia / 2).max(16);
        let mut cmd_close = LenhGiaoDien::new("", -1, 0, NoiNhanLenh::MsgDialog);
        cmd_close.set_pos(x_dia + w_dia - 12, y_dia + 10, true, "");
        let mut cmd_ok = LenhGiaoDien::new("Ok", 5, 0, NoiNhanLenh::MsgDialog);
        cmd_ok.set_pos(x_dia + w_dia / 2, y_dia + h_dia - LenhGiaoDien::H_BUTTON_CMD + 7 - 2, true, "Ok");
        Self {
            dlg_type: DLG_AUTO_HP_MP,
            name_dialog: "Tự động".into(),
            str_info: Vec::new(),
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list: vec![cmd_close, cmd_ok],
            id_command: 1,
            id_select: 0,
            h_item,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: Some(NhapAutoHpMp {
                hp_pct: hp_pct.clamp(10, 90),
                mp_pct: mp_pct.clamp(10, 90),
                priority_large_first,
            }),
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: String::new(),
        }
    }

    pub fn new_auto_get_item(item_color: i8, potion_mode: i8, money_mode: i8, w: i32, h: i32, h_cmd: i32) -> Self {
        let h_item = h_cmd.max(20);
        let w_dia = w.min(220);
        let h_dia = h_item * 3 + Self::H_PLUS - 5 + h_cmd;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h / 2 - h_cmd - h_dia / 2).max(16);
        let mut cmd_close = LenhGiaoDien::new("", -1, 0, NoiNhanLenh::MsgDialog);
        cmd_close.set_pos(x_dia + w_dia - 12, y_dia + 10, true, "");
        let mut cmd_ok = LenhGiaoDien::new("Ok", 9, 0, NoiNhanLenh::MsgDialog);
        cmd_ok.set_pos(x_dia + w_dia / 2, y_dia + h_dia - LenhGiaoDien::H_BUTTON_CMD + 7 - 2, true, "Ok");
        let color_idx = if item_color < 0 { 5 } else { (item_color as usize).min(4) };
        Self {
            dlg_type: DLG_AUTO_GET_ITEM,
            name_dialog: "Tự động".into(),
            str_info: Vec::new(),
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list: vec![cmd_close, cmd_ok],
            id_command: 1,
            id_select: 0,
            h_item,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: Some(NhapAutoNhat {
                item_color_filter: color_idx,
                potion_mode: (potion_mode.max(0) as usize).min(3),
                money_mode: (money_mode.max(0) as usize).min(1),
            }),
            auto_buff_slots: Vec::new(),
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: String::new(),
        }
    }

    pub fn new_auto_buff(slots: Vec<OAutoBuff>, w: i32, h: i32, h_cmd: i32) -> Self {
        let h_item = h_cmd.max(20);
        let count = slots.len().max(1) as i32;
        let w_dia = (count * 60).clamp(130, 220).min(w.max(130));
        let w_buff = w_dia / count;
        let h_dia = h_item * 2 + h_cmd;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h / 2 - h_cmd - h_dia / 2).max(16);
        let mut cmd_close = LenhGiaoDien::new("", -1, 0, NoiNhanLenh::MsgDialog);
        cmd_close.set_pos(x_dia + w_dia - 12, y_dia + 10, true, "");
        Self {
            dlg_type: DLG_AUTO_BUFF,
            name_dialog: "Tự động".into(),
            str_info: Vec::new(),
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list: vec![cmd_close],
            id_command: 0,
            id_select: 0,
            h_item,
            w_buff,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: slots,
            party_rows: Vec::new(),
            party_leader: String::new(),
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: String::new(),
        }
    }

    pub fn new_party(leader: String, members: &[ThanhVienNhom], w: i32, h: i32, h_cmd: i32) -> Self {
        let h_item = h_cmd.max(24) + 5;
        let w_dia = ((w * 3) / 4).clamp(155, 200);
        let h_dia = h_item * (members.len().max(1) as i32) + Self::H_PLUS - 6 + h_cmd;
        let x_dia = w / 2 - w_dia / 2;
        let y_dia = (h / 2 - h_dia / 2).max(16);
        let cmd_fn = LenhGiaoDien::new("Chức năng", 8, 0, NoiNhanLenh::MsgDialog);
        let mut cmd_close = LenhGiaoDien::new("", -1, 0, NoiNhanLenh::MsgDialog);
        let mut dlg = Self {
            dlg_type: DLG_PARTY,
            name_dialog: "Nhóm".into(),
            str_info: Vec::new(),
            link: String::new(),
            is_waiting: false,
            f_wait: 0,
            x_dia,
            y_dia,
            w_dia,
            h_dia,
            h_wait: 0,
            cmd_list: vec![cmd_fn],
            id_command: 0,
            id_select: 0,
            h_item,
            w_buff: 44,
            quest_meta: None,
            server_dialog_meta: None,
            auto_hpmp: None,
            auto_get_item: None,
            auto_buff_slots: Vec::new(),
            party_rows: members.iter().map(|m| (m.name.clone(), m.clone())).collect(),
            party_leader: leader,
            text_scroll: 0,
            text_drag_y: None, open_box: None, text_source: String::new(),
        };
        dlg.set_pos_cmd_new(4);
        cmd_close.set_pos(x_dia + w_dia - 12, y_dia + 10, true, "");
        dlg.cmd_list.push(cmd_close);
        dlg
    }

    pub fn handle_key(&mut self, code: u32) -> ThaoTacHopThoai {
        if matches!(self.dlg_type, DLG_NORMAL | DLG_QUEST | DLG_SHOW_INFO) && matches!(code, 4 | 6) && !self.cmd_list.is_empty() {
            let count = self.cmd_list.len();
            self.id_command = if code == 4 { (self.id_command + count - 1) % count } else { (self.id_command + 1) % count };
            for (index, command) in self.cmd_list.iter_mut().enumerate() { command.is_select = index == self.id_command; }
            return ThaoTacHopThoai::None;
        }
        match self.dlg_type {
            DLG_SHOW_INFO | DLG_QUEST | DLG_NORMAL => match code {
                2 => self.scroll_text(-15),
                8 => self.scroll_text(15),
                _ => {},
            },
            DLG_AUTO_HP_MP => {
                if let Some(ref mut d) = self.auto_hpmp {
                    match code {
                        2 => self.id_select = (self.id_select + 2) % 3,
                        8 => self.id_select = (self.id_select + 1) % 3,
                        4 => match self.id_select {
                            0 if d.hp_pct > 10 => d.hp_pct -= 10,
                            1 if d.mp_pct > 10 => d.mp_pct -= 10,
                            2 => d.priority_large_first = false,
                            _ => {}
                        },
                        6 => match self.id_select {
                            0 if d.hp_pct < 90 => d.hp_pct += 10,
                            1 if d.mp_pct < 90 => d.mp_pct += 10,
                            2 => d.priority_large_first = true,
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
            DLG_AUTO_GET_ITEM => {
                if let Some(ref mut d) = self.auto_get_item {
                    let lens = [6usize, 4usize, 2usize];
                    match code {
                        2 => self.id_select = (self.id_select + 2) % 3,
                        8 => self.id_select = (self.id_select + 1) % 3,
                        4 => {
                            let l = lens[self.id_select];
                            let v = match self.id_select {
                                0 => &mut d.item_color_filter,
                                1 => &mut d.potion_mode,
                                _ => &mut d.money_mode,
                            };
                            *v = (*v + l - 1) % l;
                        }
                        6 => {
                            let l = lens[self.id_select];
                            let v = match self.id_select {
                                0 => &mut d.item_color_filter,
                                1 => &mut d.potion_mode,
                                _ => &mut d.money_mode,
                            };
                            *v = (*v + 1) % l;
                        }
                        _ => {}
                    }
                }
            }
            DLG_AUTO_BUFF if !self.auto_buff_slots.is_empty() => {
                let n = self.auto_buff_slots.len();
                match code {
                    4 => self.id_select = (self.id_select + n - 1) % n,
                    6 => self.id_select = (self.id_select + 1) % n,
                    5 => return ThaoTacHopThoai::ToggleBuff { slot_idx: self.id_select },
                    _ => {}
                }
            }
            DLG_PARTY if !self.party_rows.is_empty() => {
                let n = self.party_rows.len();
                match code {
                    2 => self.id_select = (self.id_select + n - 1) % n,
                    8 => self.id_select = (self.id_select + 1) % n,
                    _ => {}
                }
            }
            _ => {}
        }
        ThaoTacHopThoai::None
    }

    pub fn handle_pointer_select(&mut self, px: i32, py: i32, fonts: &BoPhongChu, h_cmd: i32) -> ThaoTacHopThoai {
        match self.dlg_type {
            DLG_AUTO_HP_MP => {
                if let Some(ref mut d) = self.auto_hpmp {
                    let row_y = self.y_dia + self.h_item + 11;
                    let label_x = self.x_dia + 20;
                    let val_x = label_x + fonts.tahoma_7_black.get_width("Sử dụng HP khi còn dưới ");
                    if py >= row_y - 5 && py <= row_y + 15 && px >= val_x && px <= val_x + 42 {
                        d.hp_pct = if d.hp_pct < 90 { d.hp_pct + 10 } else { 10 };
                    } else if py >= row_y + self.h_item - 5 && py <= row_y + self.h_item + 15 && px >= val_x && px <= val_x + 42 {
                        d.mp_pct = if d.mp_pct < 90 { d.mp_pct + 10 } else { 10 };
                    } else if py >= row_y + self.h_item * 2 - 4 && py <= row_y + self.h_item * 2 + 16 && px >= label_x && px <= label_x + 150 {
                        d.priority_large_first = !d.priority_large_first;
                    }
                }
            }
            DLG_AUTO_GET_ITEM => {
                if let Some(ref mut d) = self.auto_get_item {
                    let row_y = self.y_dia + self.h_item + 11;
                    if px >= self.x_dia && px <= self.x_dia + self.w_dia {
                        if py >= row_y - 4 && py <= row_y + 16 {
                            d.item_color_filter = (d.item_color_filter + 1) % 6;
                        } else if py >= row_y + self.h_item - 4 && py <= row_y + self.h_item + 16 {
                            d.potion_mode = (d.potion_mode + 1) % 4;
                        } else if py >= row_y + self.h_item * 2 - 4 && py <= row_y + self.h_item * 2 + 16 {
                            d.money_mode = (d.money_mode + 1) % 2;
                        }
                    }
                }
            }
            DLG_AUTO_BUFF => {
                let row_y = self.y_dia + h_cmd + self.h_item;
                let base_x = self.x_dia + self.w_buff / 2;
                for i in 0..self.auto_buff_slots.len() {
                    let cx = base_x + (i as i32) * self.w_buff;
                    if (px - cx).abs() <= 20 && (py - row_y).abs() <= 20 {
                        self.id_select = i;
                        return ThaoTacHopThoai::ToggleBuff { slot_idx: i };
                    }
                }
            }
            DLG_PARTY => {
                let row_y = self.y_dia + h_cmd + 3;
                if px >= self.x_dia && px <= self.x_dia + self.w_dia && py >= row_y && py <= self.y_dia + self.h_dia - h_cmd {
                    let idx = ((py - row_y) / self.h_item).max(0) as usize;
                    if idx < self.party_rows.len() {
                        self.id_select = idx;
                        return ThaoTacHopThoai::SelectPartyMember { idx };
                    }
                }
            }
            _ => {}
        }
        ThaoTacHopThoai::None
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        skills: &mut BoKyNang,
        inven: &mut crate::model::item::HanhTrang,
        w: i32,
        h_cmd: i32,
        low_graphic: bool,
        is_touch: bool,
        tick: u32,
    ) {
        g.reset_trans();
        match self.dlg_type {
            DLG_OPEN_BOX => {
                if let Some(box_) = &self.open_box { box_.paint(g, assets, fonts, inven, self.x_dia, self.y_dia, self.w_dia,
                    self.h_dia, &self.name_dialog, &self.str_info, self.text_scroll, tick, low_graphic); }
            }
            DLG_SHOW_INFO => {
                GiaoDienNen::paint_form_list(g, assets, fonts, self.x_dia, self.y_dia,
                    self.w_dia, self.h_dia, &self.name_dialog, 22, low_graphic);
                let (x, y, width, height) = (self.x_dia + 8, self.y_dia + 28, self.w_dia - 18, self.h_dia - 70);
                g.with_intersected_clip(x, y, width, height, |g| {
                    for (index, line) in self.str_info.iter().enumerate() {
                        fonts.tahoma_7_white.draw_string(g, line, x,
                            y + index as i32 * 15 - self.text_scroll, ALIGN_LEFT, false);
                    }
                });
                let content_h = self.str_info.len() as i32 * 15;
                if content_h > height {
                    let thumb_h = (height * height / content_h).max(8);
                    let thumb_y = y + self.text_scroll * (height - thumb_h) / (content_h - height);
                    g.set_color(0xB7A687);
                    g.fill_rect(self.x_dia + self.w_dia - 6, thumb_y, 2, thumb_h, false);
                }
            }
            DLG_QUEST => {
                GiaoDienNen::paint_tab_new(g, assets, self.x_dia, self.y_dia, self.w_dia, self.h_dia, true, 0, low_graphic);
                fonts.tahoma_7b_white.draw_string(g, "Nhiệm vụ", self.x_dia + self.w_dia / 2, self.y_dia + 12, ALIGN_CENTER, false);
                let title = fonts.tahoma_7b_black.fit_width(&self.name_dialog, self.w_dia - 20);
                fonts.tahoma_7b_black.draw_string(g, &title, self.x_dia + 10, self.y_dia + 27, ALIGN_LEFT, false);
                let (x, y, width, height) = self.text_body();
                g.with_intersected_clip(x, y, width, height, |g| {
                    for (index, line) in self.str_info.iter().enumerate() {
                        fonts.tahoma_7_black.draw_string(g, line, x + 2, y + index as i32 * 15 - self.text_scroll, ALIGN_LEFT, false);
                    }
                });
                let total = self.str_info.len() as i32 * 15;
                if total > height {
                    let thumb = (height * height / total).max(6);
                    g.set_color(0xB7A687);
                    g.fill_rect(self.x_dia + self.w_dia - 6, y + self.text_scroll * (height - thumb) / (total - height), 2, thumb, false);
                }
            }
            DLG_AUTO_HP_MP => {
                GiaoDienNen::paint_form_list(g, assets, fonts, self.x_dia, self.y_dia, self.w_dia, self.h_dia, &self.name_dialog, 22, low_graphic);
                if let Some(ref d) = self.auto_hpmp {
                    let mut ry = self.y_dia + self.h_item + 11;
                    let lx = self.x_dia + 20;
                    let box_x = lx + fonts.tahoma_7_black.get_width("Sử dụng HP khi còn dưới ");
                    let labels = [
                        ("Sử dụng HP khi còn dưới ", d.hp_pct),
                        ("Sử dụng MP khi còn dưới ", d.mp_pct),
                    ];
                    for (lbl, pct) in labels {
                        fonts.tahoma_7_white.draw_string(g, lbl, lx, ry, ALIGN_LEFT, true);
                        g.set_color(MAIN_TAB_TEXT_COLORS[0]);
                        g.fill_rect(box_x, ry - 3, 35, 18, false);
                        fonts.tahoma_7_white.draw_string(g, &format!("  {pct}%"), box_x + 3, ry, ALIGN_LEFT, true);
                        ry += self.h_item;
                    }
                    let prio = if d.priority_large_first {
                        "Ưu tiên: < lớn đến nhỏ >"
                    } else {
                        "Ưu tiên: < nhỏ đến lớn >"
                    };
                    fonts.tahoma_7_white.draw_string(g, prio, lx, ry, ALIGN_LEFT, true);
                }
            }
            DLG_AUTO_GET_ITEM => {
                GiaoDienNen::paint_form_list(g, assets, fonts, self.x_dia, self.y_dia, self.w_dia, self.h_dia, &self.name_dialog, 22, low_graphic);
                if let Some(ref d) = self.auto_get_item {
                    const ITEM_VALS: [&str; 6] = ["nhặt tất cả", "nhặt từ đồ xanh", "nhặt từ đồ vàng", "nhặt từ đồ tím", "nhặt từ đồ cam", "không nhặt"];
                    const POTION_VALS: [&str; 4] = ["nhặt tất cả", "chỉ nhặt HP", "chỉ nhặt MP", "không nhặt"];
                    const MONEY_VALS: [&str; 2] = ["nhặt", "không nhặt"];
                    let mut ry = self.y_dia + self.h_item + 11;
                    let lx = self.x_dia + 20;
                    let rows = [
                        ("Vật phẩm: ", ITEM_VALS[d.item_color_filter.min(5)]),
                        ("MP,HP: ", POTION_VALS[d.potion_mode.min(3)]),
                        ("Vàng: ", MONEY_VALS[d.money_mode.min(1)]),
                    ];
                    for (lbl, val) in rows {
                        fonts.tahoma_7b_white.draw_string(g, lbl, lx, ry, ALIGN_LEFT, true);
                        let lw = fonts.tahoma_7b_white.get_width(lbl);
                        fonts.tahoma_7_white.draw_string(g, &format!("< {val} >"), lx + 3 + lw, ry, ALIGN_LEFT, true);
                        ry += self.h_item;
                    }
                }
            }
            DLG_AUTO_BUFF => {
                GiaoDienNen::paint_form_list(g, assets, fonts, self.x_dia, self.y_dia, self.w_dia, self.h_dia, &self.name_dialog, 22, low_graphic);
                let ry = self.y_dia + h_cmd + self.h_item;
                let base_x = self.x_dia + self.w_buff / 2;
                for (i, slot) in self.auto_buff_slots.iter().enumerate() {
                    let cx = base_x + (i as i32) * self.w_buff;
                    if !is_touch && i == self.id_select {
                        g.set_color(-1054968);
                        g.fill_rect(cx - 12, ry - 12, 24, 24, false);
                    }
                    skills.paint_skill_icon(g, assets, slot.icon_id, cx, ry, tick);
                    if !slot.enabled {
                        if let Some(ref dimg) = assets.img_delay_skill {
                            g.draw_region(dimg, 0, 0, 20, 20, 0, cx, ry, HCENTER | VCENTER, false);
                        } else {
                            g.fill_rect_alpha(cx - 10, ry - 10, 20, 20, 0x8000_0000);
                        }
                    }
                }
            }
            DLG_PARTY => {
                GiaoDienNen::paint_form_list(g, assets, fonts, self.x_dia, self.y_dia, self.w_dia, self.h_dia, &self.name_dialog, 22, low_graphic);
                let mut ry = self.y_dia + h_cmd + 3;
                if self.party_rows.is_empty() {
                    fonts.tahoma_7_black.draw_string(g, "Chưa có nhóm", self.x_dia + self.w_dia / 2, ry, ALIGN_CENTER, false);
                } else {
                    for (i, (name, m)) in self.party_rows.iter().enumerate() {
                        if i == self.id_select {
                            g.set_color(-4873075);
                            g.fill_rect(self.x_dia + 9, ry - 2, self.w_dia - 17, self.h_item - 1, false);
                        }
                        let hdr = format!("{name} Lv.{}", m.lv);
                        if name == &self.party_leader {
                            GiaoDienNen::font_3d_color_and_color(g, fonts, &hdr, self.x_dia + 11, ry, ALIGN_LEFT, 7, 0);
                        } else {
                            fonts.tahoma_7b_white.draw_string(g, &hdr, self.x_dia + 11, ry, ALIGN_LEFT, false);
                        }
                        g.set_color(0);
                        g.fill_rect(self.x_dia + 11, ry + 12, 42, 4, false);
                        g.set_color(-8714722);
                        g.fill_rect(self.x_dia + 12, ry + 13, 40, 2, false);
                        g.set_color(-579511);
                        let hpw = ((40i64 * m.hp as i64) / m.max_hp.max(1) as i64).clamp(0, 40) as i32;
                        g.fill_rect(self.x_dia + 12, ry + 13, hpw, 2, false);
                        fonts.tahoma_7_white.draw_string(g, &format!("Map {} - Kv {}", m.id_map, m.id_area + 1), self.x_dia + 11, ry + 16, ALIGN_LEFT, false);
                        ry += self.h_item;
                    }
                }
            }
            _ => {
                GiaoDienNen::paint_dialog(g, assets, self.x_dia, self.y_dia, self.w_dia, self.h_dia, 12, low_graphic);
                let mut top_y = self.y_dia + 12;
                if self.dlg_type == DLG_QUEST && !self.name_dialog.is_empty() {
                    GiaoDienNen::font_3d_color(g, fonts, &self.name_dialog, w / 2, top_y - 2, ALIGN_CENTER, 2);
                    top_y += 18;
                }
                let (left, top, width, height) = self.text_body();
                g.with_intersected_clip(left, top, width, height, |g| {
                    for (i, line) in self.str_info.iter().enumerate() {
                        fonts.tahoma_7_white.draw_string(g, line, self.x_dia + self.w_dia / 2, top_y + (i as i32) * 15 - self.text_scroll, ALIGN_CENTER, true);
                    }
                });
                if self.is_waiting {
                    let nf = assets.fra_waiting.n_frame.max(1);
                    assets.fra_waiting.draw_frame(
                        self.f_wait % nf,
                        w / 2,
                        self.y_dia + 25 + ((self.str_info.len() as i32) * 15).min((self.h_dia - 52 - self.h_wait).max(0)),
                        0,
                        HCENTER | VCENTER,
                        g,
                    );
                }
            }
        }
        g.reset_trans();
        for cmd in &self.cmd_list {
            if self.dlg_type >= DLG_PARTY && cmd.index_menu == -1 && cmd.caption.is_empty() {
                assets.fra_close_menu.draw_frame(0, self.x_dia + self.w_dia - 12, self.y_dia + 10, 0, HCENTER | VCENTER, g);
            } else {
                cmd.paint(g, assets, fonts, low_graphic, is_touch);
            }
        }
    }
}
