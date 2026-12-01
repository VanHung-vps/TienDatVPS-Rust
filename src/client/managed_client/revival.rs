use std::time::{Duration, Instant};

use knight_client::managed::{CauHinhFarm, HoiSinhBuon};

use super::folded;
use super::npc_request::{YeuCauMenu, ViTriGame};
use crate::clib::session_me::GoiTin;
use crate::game_canvas::KhungGame;
use crate::net::phase3_service::GoiLenhGame;
use crate::net::server_events::SuKienMayChu;

const ITEM_MENU_NPC: i16 = -51;
const GOLD_DELAY: Duration = Duration::from_secs(10);
const RESPONSE_WINDOW: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Eq)]
enum HoiSinh {
    Home,
    Item,
    Gold,
    Gems,
}

impl HoiSinh {
    fn request(self) -> GoiTin {
        match self {
            Self::Home => GoiLenhGame::build_gohome(0),
            Self::Item => GoiLenhGame::build_dynamic_menu(ITEM_MENU_NPC, 0, 0),
            Self::Gold | Self::Gems => GoiLenhGame::build_gohome(1),
        }
    }

    fn matches_menu_item(self, npc: i16, title: &str, label: &str) -> bool {
        let label = words(label);
        match self {
            Self::Home => false,
            Self::Item => {
                npc == ITEM_MENU_NPC
                    && matches!(
                        label.as_str(),
                        "dung vat pham hoi sinh"
                            | "su dung vat pham hoi sinh"
                            | "vat pham hoi sinh"
                    )
            }
            Self::Gold => {
                has_currency(&label, "vang")
                    && (label.contains("hoi sinh")
                        || ((npc == ITEM_MENU_NPC || title.contains("hoi sinh"))
                            && matches!(label.as_str(), "vang" | "dung vang" | "su dung vang")))
            }
            Self::Gems => {
                npc == ITEM_MENU_NPC
                    && has_currency(&label, "ngoc")
                    && (label.starts_with("hoi sinh ")
                        || matches!(label.as_str(), "ngoc" | "dung ngoc" | "su dung ngoc"))
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ChoHoiSinh {
    method: HoiSinh,
    trade: Option<HoiSinhBuon>,
    response: YeuCauMenu,
}

pub(super) struct LanChet {
    since: Instant,
    request: Option<ChoHoiSinh>,
    selected_menu: bool,
    confirmed_generic: bool,
    confirmed_payment: bool,
}

impl LanChet {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            since: now,
            request: None,
            selected_menu: false,
            confirmed_generic: false,
            confirmed_payment: false,
        }
    }

    pub(super) fn elapsed(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.since)
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        trade: Option<HoiSinhBuon>,
        clear_screen: bool,
        now: Instant,
    ) -> &'static str {
        let mode = profile.number("revive_mode", 0);
        if let Some(request) = self.request {
            let same_site = request.response.site == ViTriGame::current(canvas);
            let may_respond = match request.method {
                HoiSinh::Home => false,
                HoiSinh::Item if request.trade.is_some() => same_site,
                HoiSinh::Item | HoiSinh::Gold => mode == 2,
                HoiSinh::Gems => same_site && canvas.wallet_ready && canvas.game.player.gold > 0,
            };
            if request.trade == trade && may_respond && now < request.response.until {
                self.handle_response(canvas, request);
            }
            return "Hồi sinh · chờ máy chủ";
        }
        let elapsed = self.elapsed(now);
        let revival = if let Some(trade) = trade {
            if elapsed < Duration::from_secs(profile.trade_revive_seconds(trade)) {
                return "Hồi sinh · đang đếm thời gian chờ";
            }
            match trade {
                HoiSinhBuon::Home => HoiSinh::Home,
                HoiSinhBuon::Item => HoiSinh::Item,
                HoiSinhBuon::Gems => {
                    if !canvas.wallet_ready {
                        return "Hồi sinh · chờ số dư ngọc";
                    }
                    if canvas.game.player.gold <= 0 {
                        return "Hồi sinh · hết ngọc";
                    }
                    HoiSinh::Gems
                }
            }
        } else {
            match mode {
                1 => HoiSinh::Home,
                2 if canvas.local_death_by_pk => {
                    if elapsed < GOLD_DELAY {
                        return "Hồi sinh · chờ 10 giây sau Đồ sát";
                    }
                    HoiSinh::Gold
                }
                2 => {
                    let delay = Duration::from_secs(profile.number("revive_delay", 1).min(300));
                    if elapsed < delay {
                        return "Hồi sinh · chờ dùng vật phẩm";
                    }
                    HoiSinh::Item
                }
                _ => return "",
            }
        };
        if revival == HoiSinh::Item
            && !canvas.game.inven.inventory.iter().any(|item| {
                item.num_potion > 0
                    && matches!(item.item_category, 4 | 7)
                    && [&item.item_name, &item.item_name_exclude_lv]
                        .into_iter()
                        .any(|name| {
                            matches!(
                                words(name).as_str(),
                                "hoi sinh tai cho" | "hoi sinh tai cho khoa"
                            )
                        })
            })
        {
            return "Hồi sinh · thiếu vật phẩm Hồi sinh tại chỗ";
        }
        let mut response = YeuCauMenu::new(canvas, now);
        response.until = now + RESPONSE_WINDOW;
        if clear_screen && canvas.session.try_send_message(revival.request()) {
            self.request = Some(ChoHoiSinh {
                method: revival,
                trade,
                response,
            });
        }
        "Hồi sinh · chờ máy chủ"
    }

    fn handle_response(&mut self, canvas: &mut KhungGame, request: ChoHoiSinh) {
        let revival = request.method;
        if let Some(dialog) = &canvas.current_dialog {
            let Some((id, kind)) = dialog.server_dialog_meta else {
                return;
            };
            if request.trade.is_some() && !canvas.server_events.since(request.response.cursor).any(|event| {
                matches!(event, SuKienMayChu::Confirm(seen_id, seen_kind) if (*seen_id, *seen_kind) == (id, kind))
            }) {
                return;
            }
            let question = words(dialog.message());
            let generic =
                revival != HoiSinh::Gems && question == "ban co muon hoi sinh tai cho khong";
            let payment = if revival == HoiSinh::Gems {
                (question.starts_with("ban co muon ") || question.starts_with("ban muon "))
                    && question.contains("hoi sinh")
                    && has_currency(&question, "ngoc")
            } else {
                (question.contains("hoi sinh tai cho") || question.contains("hoi sinh bang"))
                    && match revival {
                        HoiSinh::Gold => has_currency(&question, "vang"),
                        HoiSinh::Item => {
                            question.contains("vat pham")
                                && !question
                                    .split_whitespace()
                                    .any(|word| matches!(word, "vang" | "ngoc"))
                        }
                        HoiSinh::Home | HoiSinh::Gems => false,
                    }
            };
            let confirmed = if generic {
                &mut self.confirmed_generic
            } else {
                &mut self.confirmed_payment
            };
            if (generic || payment) && !*confirmed {
                let mut reply = GoiTin::new_out(-32);
                reply.write_short(id);
                reply.write_byte(kind);
                reply.write_byte(1);
                if canvas.session.try_send_message(reply) {
                    *confirmed = true;
                    canvas.current_dialog = None;
                }
            }
            return;
        }
        if self.selected_menu || !canvas.menu2.is_show_menu {
            return;
        }
        if request.trade.is_some() && !request.response.owns_menu(canvas, ITEM_MENU_NPC)
            || revival == HoiSinh::Gems && self.confirmed_payment
        {
            return;
        }
        if let Some(menu) = &canvas.game.pending_dynamic_menu {
            let title = words(&menu.title);
            let mut matches = menu
                .options
                .iter()
                .enumerate()
                .filter_map(|(index, label)| {
                    revival
                        .matches_menu_item(menu.npc_id, &title, label)
                        .then_some(index)
                });
            let Some(index) = matches.next().and_then(|index| i8::try_from(index).ok()) else {
                return;
            };
            if matches.next().is_none()
                && canvas
                    .session
                    .try_send_message(GoiLenhGame::build_dynamic_menu(
                        menu.npc_id,
                        menu.menu_id,
                        index,
                    ))
            {
                self.selected_menu = true;
                canvas.menu2.do_close_menu();
                canvas.game.pending_dynamic_menu = None;
            }
        }
    }
}

fn words(text: &str) -> String {
    folded(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn has_currency(text: &str, currency: &str) -> bool {
    text.split_whitespace().any(|word| word == currency)
        && !text
            .split_whitespace()
            .any(|word| matches!(word, "vang" | "ngoc") && word != currency)
}
