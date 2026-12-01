use std::time::{Duration, Instant};

use knight_client::managed::{CauHinhFarm, FARM_MINES};

use crate::game_canvas::KhungGame;
use crate::model::item::{VatPham, LoaiCuaHang};
use crate::net::phase3_service::GoiLenhGame;

use super::{within_farm_radius, world_controls_available, zone_access::folded, BaiFarm};

const TOWN: i16 = 1;
const FOG_GATE: i16 = 135;
const FOG_TICKETS: &[&str] = &["ve dang ki ban do", "ve dang ky ban do", "ve phu suong"];
// Same order as FARM_MINES.
const MINE_TICKETS: [&str; 4] = [
    "hang dong",
    "doi cat",
    "thao nguyen",
    "doi co",
];

pub(super) enum KetQuaTacVu {
    TravelToTown,
    Waiting(&'static str),
}

#[derive(Default)]
pub(super) struct FarmVe {
    action: Option<(i16, i16, Instant, ThaoTac)>,
    retry_at: Option<Instant>,
}

#[derive(Clone, Copy)]
enum ThaoTac {
    Menu(i8),
    Shop,
    Purchased,
    WaitingForMap,
}

impl FarmVe {
    pub(super) fn active(&self) -> bool { self.action.is_some() }

    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some((_, _, until, _)) = &mut self.action {
            super::shift_instant(until, paused);
        }
        super::extend_deadline(&mut self.retry_at, paused);
    }
    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        spot: Option<&BaiFarm>,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        let mode = profile.number("farm_mode", 0);
        let map = canvas.load_map.id_map;
        let game = &canvas.game;
        if !profile.attack
            || !game.auto_combat_engaged
            || !matches!(mode, 2 | 3)
            || game.is_selling()
        {
            self.action = None;
            return None;
        }
        if mode == 2 && (map == 127 || spot.is_none_or(|spot| {
            spot.matches_map(map, &canvas.load_map.name_map)
        })) {
            self.action = None;
            return None;
        }
        let (destination, mine_ticket, option, currency) = if mode == 2 {
            (127, None, "fog", 1)
        } else {
            let index = profile.mine_choice();
            (FARM_MINES[index].0, Some(MINE_TICKETS[index]), "mine", 0)
        };
        if destination == map {
            self.action = None;
            return None;
        }
        if self
            .action
            .is_some_and(|(from, to, _, _)| from != map || to != destination)
        {
            self.action = None;
        }
        let ticket = game
            .inven
            .inventory
            .iter()
            .find(|item| matches_ticket(item, mine_ticket) && item.num_potion > 0);
        if let Some((_, _, until, action)) = self.action {
            if now >= until {
                self.action = None;
                self.retry_at = Some(now + Duration::from_secs(25));
            } else {
                match action {
                    ThaoTac::Menu(npc) => {
                        if let Some(menu) = game.pending_dynamic_menu.as_ref().filter(|menu| {
                            menu.npc_id == i16::from(npc) && canvas.menu2.is_show_menu
                        }) {
                            let index = menu
                                .options
                                .iter()
                                .position(|label| {
                                    let label = folded(label);
                                    if npc == -82 {
                                        label.starts_with("ve lang")
                                    } else {
                                        label.contains("mua ve") || label.starts_with("cua hang")
                                    }
                                })
                                .and_then(|index| i8::try_from(index).ok());
                            if let Some(index) = index {
                                let request = GoiLenhGame::build_dynamic_menu(
                                    menu.npc_id,
                                    menu.menu_id,
                                    index,
                                );
                                canvas.menu2.do_close_menu();
                                canvas.game.pending_dynamic_menu = None;
                                let next = if npc == -82 {
                                    ThaoTac::WaitingForMap
                                } else {
                                    ThaoTac::Shop
                                };
                                self.action =
                                    Some((map, destination, now + Duration::from_secs(8), next));
                                GoiLenhGame::send(&canvas.session, request);
                            }
                        } else if game.tab_screen.is_show
                            && game.inven.active_shop.as_ref().is_some_and(|shop| {
                                shop.kind == LoaiCuaHang::Normal
                                    && shop.items.iter().any(|item| matches_ticket(item, mine_ticket))
                            })
                        {
                            self.action = Some((map, destination, until, ThaoTac::Shop));
                        }
                    }
                    ThaoTac::Shop if game.tab_screen.is_show => {
                        if let Some(shop) = game
                            .inven
                            .active_shop
                            .as_ref()
                            .filter(|shop| shop.kind == LoaiCuaHang::Normal)
                        {
                            let balance = if currency == 1 {
                                i64::from(game.player.gold)
                            } else {
                                game.player.coin
                            };
                            let purchase = shop
                                .items
                                .iter()
                                .find(|item| {
                                    matches_ticket(item, mine_ticket)
                                        && item.price_type == currency
                                        && item.price_item > 0
                                })
                                .and_then(|item| {
                                    let quantity =
                                        profile.number(&format!("{option}_count"), 1).clamp(1, 99)
                                            as i64;
                                    let quantity = quantity.min(balance / item.price_item);
                                    (quantity > 0
                                        && canvas.wallet_ready
                                        && profile.enabled(&format!("{option}_ticket")))
                                    .then(|| {
                                        GoiLenhGame::build_buy_item(
                                            shop.id_tab,
                                            item.id as i16,
                                            quantity as i16,
                                        )
                                    })
                                });
                            canvas.game.inven.active_shop = None;
                            canvas.game.tab_screen.is_show = false;
                            if let Some(purchase) = purchase {
                                self.action = Some((
                                    map,
                                    destination,
                                    now + Duration::from_secs(10),
                                    ThaoTac::Purchased,
                                ));
                                GoiLenhGame::send(&canvas.session, purchase);
                            } else {
                                self.action = None;
                                self.retry_at = Some(now + Duration::from_secs(25));
                            }
                        }
                    }
                    ThaoTac::Purchased if ticket.is_some() => self.action = None,
                    _ => {}
                }
                return Some(KetQuaTacVu::Waiting("Farm · đang xử lý vé vào bãi"));
            }
        }
        if self.retry_at.is_some_and(|until| now < until) || !world_controls_available(canvas) {
            return Some(KetQuaTacVu::Waiting("Farm · chờ vé hoặc cổng vào bãi"));
        }
        if mode == 3 && !(88..=91).contains(&map) {
            if let Some(ticket) = ticket {
                GoiLenhGame::send(
                    &canvas.session,
                    GoiLenhGame::build_use_potion(ticket.id as i16),
                );
                self.action = Some((
                    map,
                    destination,
                    now + Duration::from_secs(12),
                    ThaoTac::WaitingForMap,
                ));
                return Some(KetQuaTacVu::Waiting("Farm · đã dùng vé mỏ ngọc"));
            }
        }
        let buy = profile.enabled(&format!("{option}_ticket")) && ticket.is_none();
        let entrance = if mode == 2 && map == FOG_GATE {
            Some((-104, 1))
        } else if mode == 2 && map == TOWN && !buy {
            Some((-81, 16))
        } else {
            None
        };
        if entrance.is_none() && !(mode == 3 && (88..=91).contains(&map)) {
            if !buy && mode == 3 {
                return Some(KetQuaTacVu::Waiting("Farm · thiếu vé đúng loại mỏ ngọc"));
            }
            if map != TOWN {
                return Some(KetQuaTacVu::TravelToTown);
            }
        }
        let npc = entrance
            .map(|(npc, _)| npc)
            .unwrap_or(if (88..=91).contains(&map) { -82 } else { -3 });
        let location = game
            .vec_players
            .iter()
            .find(|actor| {
                actor.is_npc_actor() && !actor.is_remove && actor.get_npc_wire_id() == npc
            })
            .map(|actor| (actor.x, actor.y));
        let Some(target) = location else {
            return Some(KetQuaTacVu::Waiting("Farm · chờ NPC bán vé hoặc đưa vào bãi"));
        };
        let here = (game.player.main.x, game.player.main.y);
        if !within_farm_radius(here, target, 55) {
            canvas
                .game
                .walk_to_managed_position(&canvas.load_map, target.0, target.1);
            return Some(KetQuaTacVu::Waiting("Farm · đang đi tới NPC vé"));
        }
        let (packet, action) = if let Some((npc, index)) = entrance {
            (
                GoiLenhGame::build_dynamic_menu(i16::from(npc), 0, index),
                ThaoTac::WaitingForMap,
            )
        } else {
            (
                GoiLenhGame::build_getlist_from_npc(npc),
                ThaoTac::Menu(npc),
            )
        };
        GoiLenhGame::send(&canvas.session, packet);
        self.action = Some((map, destination, now + Duration::from_secs(8), action));
        Some(KetQuaTacVu::Waiting("Farm · đang mở cổng vào bãi"))
    }
}

fn matches_ticket(item: &VatPham, mine_ticket: Option<&str>) -> bool {
    if item.item_category != 4 || item.id < 0 || i16::try_from(item.id).is_err() {
        return false;
    }
    let name = folded(&item.item_name);
    let Some(expected) = mine_ticket else {
        return FOG_TICKETS.iter().any(|expected| name.contains(expected));
    };
    let mut name = name.as_str();
    for _ in 0..2 {
        let Some(base) = [" khoa", " (khoa)", " x10", " x 10"]
            .iter().find_map(|suffix| name.strip_suffix(suffix)) else { break; };
        name = base.trim_end();
    }
    name.strip_prefix("ve vao ")
        .is_some_and(|name| name.strip_prefix("khu ").unwrap_or(name) == expected)
}
