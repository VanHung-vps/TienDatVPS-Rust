use std::time::{Duration, Instant};

use crate::clib::session_me::GoiTin;
use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::screen::social_screens::KetQuaMoLy;

#[derive(Clone, Copy, Debug)]
pub(crate) struct HopKetQua {
    world: (i16, i8),
    until: Instant,
    won: bool,
}

impl HopKetQua {
    fn new(canvas: &KhungGame, won: bool) -> Self {
        Self {
            world: (canvas.load_map.id_map, canvas.load_map.area),
            until: Instant::now() + Duration::from_secs(4),
            won,
        }
    }

    fn current(self, canvas: &KhungGame) -> bool {
        self.world == (canvas.load_map.id_map, canvas.load_map.area) && Instant::now() < self.until
    }
}

pub(crate) enum ThongBaoMoLy {
    Rejected(String),
    Wait,
}

impl KhungGame {
    pub(crate) fn mark_forge_result_popup(&mut self) {
        self.game.rebuild.managed_result_popup = Some(HopKetQua::new(self, false));
    }

    pub(crate) fn mark_lottery_result_popup(&mut self, won: bool) {
        self.game.lottery_screen.managed_result_popup = Some(HopKetQua::new(self, won));
        if self.current_dialog.as_ref().is_some_and(|dialog| {
            dialog.open_box.as_ref().is_some_and(|reward| {
                self.managed_lottery_reward_popup(
                    &dialog.name_dialog,
                    dialog.message(),
                    reward.lottery,
                )
            }) || (dialog.dlg_type == crate::ui::msg_dialog::DLG_NORMAL
                && !dialog.is_waiting
                && dialog.server_dialog_meta.is_none()
                && dialog.link.is_empty()
                && dialog.cmd_list.len() == 1
                && dialog.cmd_list[0].index_menu == -1
                && lottery_result(&words(dialog.message()), won))
        }) {
            self.current_dialog = None;
        }
    }

    pub(crate) fn managed_lottery_reward_popup(&self, title: &str, text: &str, flag: i8) -> bool {
        if self.current_screen != LoaiManHinh::Game || self.game.lottery_screen.is_show {
            return false;
        }
        let receipt = self
            .game
            .lottery_screen
            .managed_result_popup
            .filter(|popup| popup.current(self));
        let active = matches!(
            self.game.lottery_screen.managed_reply,
            Some(KetQuaMoLy::AwaitResult)
        );
        let title = words(title);
        let label = words(text);
        if title.contains("vong quay") || label.contains("vong quay") {
            return false;
        }
        ((active || receipt.is_some()) && (lottery_subject(&title) || lottery_subject(&label)))
            || (flag != 0
                && receipt.is_some_and(|popup| popup.won)
                && matches!(title.as_str(), "ban nhan duoc" | "phan thuong"))
    }

    pub(crate) fn capture_managed_task_notice(&mut self, raw: &str) -> bool {
        if self.current_screen != LoaiManHinh::Game {
            return false;
        }
        let text = words(raw);
        let forge = &self.game.rebuild;
        if forge_subject(&text) {
            let recent = !self.game.tab_screen.is_show
                && forge
                    .managed_result_popup
                    .is_some_and(|popup| popup.current(self));
            if (forge.managed_enhance || recent)
                && ["thanh cong", "that bai", "da tang cap"]
                    .iter()
                    .any(|part| text.contains(part))
            {
                return true;
            }
            if forge.managed_enhance && rejection(&text) {
                self.game.rebuild.managed_error = Some(raw.to_owned());
                return true;
            }
        }
        let lottery = &self.game.lottery_screen;
        let awaiting_result = matches!(
            lottery.managed_reply,
            Some(KetQuaMoLy::AwaitResult)
        );
        let recent = lottery
            .managed_result_popup
            .filter(|popup| !lottery.is_show && popup.current(self));
        if (awaiting_result || recent.is_some())
            && lottery_result(&text, recent.is_some_and(|popup| popup.won))
        {
            return true;
        }
        if lottery.managed_reply.is_some()
            && (lottery_subject(&text) && rejection(&text)
                || matches!(
                    text.as_str(),
                    "khong du ngoc"
                        | "ban khong du ngoc"
                        | "khong du vang"
                        | "ban khong du vang"
                        | "hanh trang day"
                        | "ban da het luot mo ly"
                ))
        {
            self.game.lottery_screen.managed_notice = Some(ThongBaoMoLy::Rejected(raw.to_owned()));
            return true;
        }
        if lottery.managed_reply.is_some()
            && (text == "xin cho"
                || text == "vui long cho"
                || lottery_subject(&text)
                    && (text.contains("qua nhanh") || text.contains("thu lai sau")))
        {
            if self.game.lottery_screen.managed_notice.is_none() {
                self.game.lottery_screen.managed_notice = Some(ThongBaoMoLy::Wait);
            }
            return true;
        }
        false
    }
}

pub(super) fn answer_once(
    canvas: &mut KhungGame,
    answered: &mut Option<(i16, i8)>,
    allow_payment: bool,
    matches: impl FnOnce(&str) -> bool,
) -> bool {
    let Some((key, text)) = canvas
        .current_dialog
        .as_ref()
        .and_then(|dialog| dialog.server_dialog_meta.map(|key| (key, dialog.message())))
    else {
        return false;
    };
    if !matches(text) || answered.is_some_and(|previous| previous != key) {
        return false;
    }
    if answered.is_none() {
        if !allow_payment || canvas.captcha_active() || canvas.game.input_dialog.is_show {
            return false;
        }
        let mut reply = GoiTin::new_out(-32);
        reply.write_short(key.0);
        reply.write_byte(key.1);
        reply.write_byte(1);
        if !canvas.session.try_send_message(reply) {
            return false;
        }
        *answered = Some(key);
    }
    canvas.current_dialog = None;
    true
}

pub(super) fn lottery_payment(raw: &str) -> bool {
    let text = words(raw);
    question(&text)
        && !text.contains("vong quay")
        && !text.contains("mua ")
        && (lottery_subject(&text) || direct_continue_payment(&text))
}

pub(super) fn forge_payment(raw: &str, price: i64) -> bool {
    let text = words(raw);
    if !question(&text)
        || !forge_subject(&text)
        || text.contains("ngoc")
        || text.contains("mua ")
        || text.contains("ban do")
    {
        return false;
    }
    let mut tokens = raw.split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '.' | ',')));
    let mut previous = "";
    tokens.any(|token| {
        let unit = words(token).trim_end_matches(['.', ',']).to_owned();
        let matches_price =
            matches!(unit.as_str(), "vang" | "xu") && gold_amount(previous) == Some(price);
        if !token.is_empty() {
            previous = token;
        }
        matches_price
    })
}

fn gold_amount(text: &str) -> Option<i64> {
    let separator = if text.contains('.') { '.' } else { ',' };
    let mut groups = text.split(separator);
    let first = groups.next()?;
    if first.is_empty() || !first.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let mut amount = first.parse::<i64>().ok()?;
    for group in groups {
        if group.len() != 3 || !group.bytes().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        amount = amount
            .checked_mul(1000)?
            .checked_add(group.parse::<i64>().ok()?)?;
    }
    Some(amount)
}

fn question(text: &str) -> bool {
    [
        "ban co muon ",
        "ban muon ",
        "mi muon ",
        "xac nhan ",
        "su dung ",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
}

fn direct_continue_payment(text: &str) -> bool {
    let Some(rest) = ["ban co muon ", "ban muon "]
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix))
    else {
        return false;
    };
    let Some(rest) = ["su dung ", "dung ", "tra ", "tieu hao "]
        .iter()
        .find_map(|prefix| rest.strip_prefix(prefix))
    else {
        return false;
    };
    let Some((amount, _)) = [
        " vang de choi tiep",
        " ngoc de choi tiep",
        " vang de tiep tuc",
        " ngoc de tiep tuc",
    ]
    .iter()
    .find_map(|suffix| rest.strip_suffix(suffix).map(|amount| (amount, suffix))) else {
        return false;
    };
    !amount.is_empty()
        && amount
            .split_whitespace()
            .all(|digits| digits.bytes().all(|digit| digit.is_ascii_digit()))
}

fn lottery_subject(text: &str) -> bool {
    let text = format!(" {text} ");
    [" mo ly ", " chon ly ", " luot mo ly ", " tong ly mo "]
        .iter()
        .any(|subject| text.contains(subject))
}

fn forge_subject(text: &str) -> bool {
    text.contains("cuong hoa") || text.contains("dap do") || text.contains("nang cap trang bi")
}

fn rejection(text: &str) -> bool {
    [
        "khong du",
        "thieu ",
        "khong the",
        "chua du",
        "het luot",
        "khong con luot",
        "hanh trang day",
    ]
    .iter()
    .any(|reason| text.contains(reason))
}

fn lottery_result(text: &str, confirmed_win: bool) -> bool {
    !text.contains("vong quay")
        && (text.starts_with("ban khong trung")
            || text.starts_with("tong ly mo")
            || text == "may man lan sau"
            || confirmed_win
                && (text.starts_with("ban da trung ")
                    || text.starts_with("chuc mung ban da trung "))
            || lottery_subject(text)
                && ["trung", "chuc mung", "may man lan sau"]
                    .iter()
                    .any(|part| text.contains(part)))
}

pub(super) fn words(text: &str) -> String {
    super::folded(text)
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
