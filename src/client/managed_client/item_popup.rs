use crate::game_canvas::KhungGame;
use crate::model::item::{CachDungMon, VatPham};
use crate::net::server_events::SuKienMayChu;
use crate::ui::{i_command::NoiNhanLenh, msg_dialog::DLG_NORMAL};

use super::task_popup::{answer_once, words};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ThaoTacVatPham {
    Equip,
    Use,
    Drop,
}

pub(super) enum ThongBaoVatPham {
    Confirmed,
    RewardAnimating,
    Finished,
}

pub(super) struct HopThoaiVatPham {
    context: (u64, i32, i16, i8),
    cursor: u64,
    answered: Option<(i16, i8)>,
}

impl HopThoaiVatPham {
    pub(super) fn new(canvas: &KhungGame) -> Self {
        Self {
            context: context(canvas),
            cursor: canvas.server_events.cursor(),
            answered: None,
        }
    }

    pub(super) fn current(&self, canvas: &KhungGame) -> bool {
        self.context == context(canvas) && canvas.session.is_connected()
    }

    pub(super) fn handle(
        &mut self,
        canvas: &mut KhungGame,
        item: &VatPham,
        action: ThaoTacVatPham,
        unchanged: bool,
    ) -> Option<ThongBaoVatPham> {
        let game = &canvas.game;
        if game.tab_screen.is_show || game.msg_chat.is_show || game.any_phase4_overlay_open()
            || canvas.menu2.is_show_menu || canvas.captcha_active()
        {
            return None;
        }
        let dialog = canvas.current_dialog.as_ref()?;
        if let Some(key) = dialog.server_dialog_meta {
            if !unchanged || !canvas.server_events.since(self.cursor)
                .any(|event| matches!(event, SuKienMayChu::Confirm(id, kind) if (*id, *kind) == key))
            {
                return None;
            }
            return answer_once(canvas, &mut self.answered, true, |raw| {
                matches_confirmation(raw, item, action)
            }).then_some(ThongBaoVatPham::Confirmed);
        }
        let text = words(dialog.message());
        let item_name = words(&item.item_name);
        if let Some(reward) = &dialog.open_box {
            let title = words(&dialog.name_dialog);
            let from_box = item.inventory_use() == CachDungMon::Open || item_name.starts_with("tui qua ");
            if action != ThaoTacVatPham::Use || unchanged || !from_box
                || reward.lottery != 0 || !matches!(title.as_str(), "ban nhan duoc" | "phan thuong")
            {
                return None;
            }
            if dialog.cmd_list.is_empty() {
                return Some(ThongBaoVatPham::RewardAnimating);
            }
        } else if dialog.dlg_type != DLG_NORMAL
            || !canvas.server_events.since(self.cursor)
                .any(|event| matches!(event, SuKienMayChu::Notice(raw) if raw == dialog.message()))
            || !matches_result(&text, &item_name, action)
        {
            return None;
        }
        if let [cmd] = dialog.cmd_list.as_slice() {
            if cmd.owner == NoiNhanLenh::MsgDialog && cmd.index_menu == -1 {
                canvas.current_dialog = None;
                return Some(ThongBaoVatPham::Finished);
            }
        }
        None
    }
}

fn context(canvas: &KhungGame) -> (u64, i32, i16, i8) {
    (canvas.server_events.epoch(), canvas.game.player.main.id, canvas.load_map.id_map, canvas.load_map.area)
}

fn matches_confirmation(raw: &str, item: &VatPham, action: ThaoTacVatPham) -> bool {
    let text = words(raw);
    let name = words(&item.item_name);
    let display = words(&item.display_name());
    let question = ["ban co muon ", "ban muon "].iter()
        .find_map(|prefix| text.strip_prefix(prefix))
        .map(|question| question.strip_suffix(" khong").unwrap_or(question));
    let names_item = |value: &str| !value.is_empty() && (value == name || value == display);
    if action == ThaoTacVatPham::Drop {
        return question.and_then(|question| ["vut bo ", "bo "].iter().find_map(|prefix| question.strip_prefix(prefix)))
            .is_some_and(|value| names_item(value) || value.strip_prefix("vat pham ").is_some_and(names_item));
    }
    let direct = question.and_then(|question| question.strip_prefix("su dung ")).is_some_and(|value| {
        names_item(value) || value == "vat pham nay" || value.strip_prefix("vat pham ").is_some_and(names_item)
    });
    direct || (text.contains("ban co muon") && text.contains("vat pham") && text.contains("bi khoa") && text.contains("su dung")
        && ["mua ", "thanh toan", "tieu hao", "ton ", "mat "].iter().all(|part| !text.contains(part)))
}

fn matches_result(text: &str, name: &str, action: ThaoTacVatPham) -> bool {
    let text = text.strip_prefix("ban ").unwrap_or(text);
    let prefixes: &[&str] = match action {
        ThaoTacVatPham::Equip => &["da mac ", "khong the mac ", "khong the su dung "],
        ThaoTacVatPham::Use => &["da su dung ", "su dung thanh cong ", "khong the su dung "],
        ThaoTacVatPham::Drop => &["da vut bo ", "khong the vut bo ", "da bo ", "khong the bo "],
    };
    prefixes.iter().filter_map(|prefix| text.strip_prefix(prefix))
        .any(|value| value == "vat pham nay" || (!name.is_empty() && value == name))
        || action == ThaoTacVatPham::Use && (matches!(text, "su dung thanh cong" | "su dung vat pham thanh cong"
            | "khong the su dung vat pham" | "vat pham nay khong the su dung")
            || !name.is_empty() && text.strip_prefix("su dung ")
                .and_then(|text| text.strip_suffix(" thanh cong")) == Some(name))
}
