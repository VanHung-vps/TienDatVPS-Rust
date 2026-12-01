use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use knight_client::managed::CauHinhFarm;
use knight_client::market::{
    self, MonTrongTui, AnhTuiDo, KhoaMon, MonTreo, HangGiuCho, TrangThaiHang, NoiBan,
    KetLuan,
};

use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::{AC_FIRE, CAT_PLAYER};
use crate::map::load_map::{BanDo, T_MAP_NORMAL, T_MAP_SLOW, W_TILE};
use crate::model::item::{HanhTrang, VatPham, MonBan, STORE_TICKET_TYPE};
use crate::net::phase4_service::GoiLenhPhu;
use crate::net::server_events::SuKienMayChu;

use super::{folded, within_farm_radius};

const ACTION_INTERVAL: Duration = Duration::from_millis(800);
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
const CLOSE_INTERVAL: Duration = Duration::from_secs(15);
const SPOT_RETRY: Duration = Duration::from_secs(25);
const SPOT_REACH: i32 = 15;
const SALE_NOTICE_WINDOW: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
struct ViTriGian {
    venue: NoiBan,
    area: i8,
    tiles: (Option<i32>, Option<i32>),
    clearance: Option<i32>,
}

impl ViTriGian {
    fn from_profile(profile: &CauHinhFarm) -> Self {
        let venue = NoiBan::from_profile(profile);
        let fields = venue.fields();
        let tile = |key| {
            profile
                .number(key, 1000)
                .try_into()
                .ok()
                .filter(|value| (0..=999).contains(value))
        };
        Self {
            venue,
            area: (profile.number(fields.area, 1).clamp(1, 64) - 1) as i8,
            tiles: (tile(fields.x), tile(fields.y)),
            clearance: profile
                .enabled(fields.find_spot)
                .then(|| profile.number(market::CLEARANCE, 300).clamp(100, 1000) as i32),
        }
    }
}

struct GianDangMo {
    venue: NoiBan,
    offers: Vec<MatHangTreo>,
    revision: u64,
    deadline: Instant,
}

#[derive(Clone)]
struct MatHangTreo {
    wire: MonBan,
    item: MonTrongTui,
    lot: u64,
}

struct TreoThem {
    offers: Vec<MatHangTreo>,
    until: Instant,
}

#[derive(Default)]
enum GianHang {
    #[default]
    Idle,
    Opening(GianDangMo),
    Selling(GianDangMo),
    Closing {
        open: GianDangMo,
        refill: bool,
        retry_at: Instant,
        sent_again: bool,
        confirmed: bool,
    },
}

#[derive(Default)]
pub(super) struct QuanLyGianHang {
    location: Option<ViTriGian>,
    world: Option<(i16, i8)>,
    area: i8,
    searched_areas: BTreeSet<i8>,
    rejected_spots: BTreeSet<(i32, i32)>,
    removed: BTreeMap<KhoaMon, HangGiuCho>,
    spot: Option<(i32, i32)>,
    next: Option<Instant>,
    area_deadline: Option<Instant>,
    stall: GianHang,
    refill: Option<TreoThem>,
    after_external_close: Option<bool>,
    next_lot: u64,
    recent: Vec<(Instant, NoiBan, MatHangTreo)>,
    confirmed_lots: BTreeSet<u64>,
    recent_receipts: BTreeMap<(String, i32), Instant>,
    cursor: u64,
    epoch: u64,
    pub(super) history: market::LichSuBan,
    notice: String,
}

pub(super) enum KetQuaTacVu {
    Travel(NoiBan),
    Area(i8),
    Status(String),
}

impl QuanLyGianHang {
    pub(super) fn has_stall(&self) -> bool {
        !matches!(self.stall, GianHang::Idle)
    }

    pub(super) fn travel_status(&mut self, notice: &str) -> String {
        self.notice = format!("Khu mua bán · {notice}");
        self.notice.clone()
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        clear: bool,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        let buyer = market::saved_name(profile, market::BUYER_NAME);
        let location = (profile.enabled(market::ENABLED) && buyer.is_empty())
            .then(|| ViTriGian::from_profile(profile));
        if self.location != location {
            if self.location.is_none() && !self.has_stall() {
                self.removed.clear();
            }
            self.refill = None;
            self.after_external_close = None;
            self.location = location;
            self.reset_search(location.map_or(0, |location| location.area));
            self.area_deadline = None;
            self.next = None;
            canvas.game.cancel_managed_walk();
            canvas.game.managed_farm_anchor = None;
            if location.is_none() && !self.has_stall() {
                canvas.game.managed_route_pending = false;
            }
        }
        if location.is_none() && !self.has_stall() {
            return None;
        }

        let world = (canvas.load_map.id_map, canvas.load_map.area);
        if self.world != Some(world) {
            self.world = Some(world);
            self.rejected_spots.clear();
            self.spot = None;
            self.area_deadline = None;
            self.next = None;
        }
        canvas.game.managed_route_pending = true;
        canvas.game.managed_farm_anchor = None;
        if let Some(work) = self.update_stall(canvas, profile, location, clear, now) {
            return Some(work);
        }
        let location = location?;
        if self
            .after_external_close
            .is_some_and(|sold_out| !sold_out || !profile.enabled(market::RESTOCK))
        {
            return Some(self.status("Gian hàng đã đóng. Bật lại Auto Khu mua bán để mở đợt mới"));
        }
        if canvas.game.is_selling() {
            return Some(self.status("Đang có gian hàng mở"));
        }
        if !clear || canvas.game.inven.store_request_pending() {
            return Some(self.status("Chờ thao tác trong game hoàn tất"));
        }

        if self.next.is_some_and(|next| now < next) {
            return Some(KetQuaTacVu::Status(self.notice.clone()));
        }
        self.next = Some(now + ACTION_INTERVAL);

        let rows = match market::parse_listings(location.venue, stock(profile, location.venue)) {
            Ok(rows) if !rows.is_empty() => rows,
            Ok(_) => return Some(self.status("Chờ danh sách bán")),
            Err(error) => return Some(self.status(&error)),
        };
        let inventory = &canvas.game.inven;
        let mut snapshot = self.snapshot(inventory);
        if snapshot.tickets == 0 {
            return Some(self.status("Thiếu vé đăng ký bán đồ"));
        }
        let mut retained = Vec::new();
        if let Some(refill) = &self.refill {
            for offer in &refill.offers {
                if self.removed.contains_key(&offer.item.key()) {
                    continue;
                }
                if snapshot.items.iter().any(|item| can_relist(offer, item)) {
                    snapshot.reserved.push(HangGiuCho {
                        item: offer.item.clone(),
                        state: TrangThaiHang::Listed,
                    });
                    retained.push(offer.clone());
                } else if now < refill.until {
                    return Some(self.status("Chờ món chưa bán trở lại hành trang"));
                }
            }
        }
        let selected = select_offers(&snapshot, location.venue, &rows);
        if retained.is_empty() && selected.is_empty() {
            return Some(self.status("Chờ vật phẩm khớp danh sách và đủ số lượng"));
        }
        if world.0 != location.venue.map() {
            return Some(KetQuaTacVu::Travel(location.venue));
        }
        if world.1 != self.area {
            let deadline = self.area_deadline.get_or_insert(now + SPOT_RETRY);
            if now < *deadline {
                return Some(KetQuaTacVu::Area(self.area));
            }
            self.area_deadline = None;
            if location.clearance.is_some() {
                return Some(self.search_next_area(&canvas.load_map, location, now));
            }
            self.next = Some(now + SPOT_RETRY);
            return Some(self.status("Chưa vào được khu đã chọn"));
        }

        let player = &canvas.game.player;
        let here = (player.main.x, player.main.y);
        if player.main.action == AC_FIRE
            || canvas.game.pending_attack.is_some()
            || canvas.game.pending_npc_walk.is_some()
        {
            return Some(self.status("Chờ nhân vật kết thúc thao tác"));
        }
        if !player.pos_trans_road.is_empty() || player.main.vx != 0 || player.main.vy != 0 {
            return Some(self.status("Đang đến chỗ treo bán"));
        }
        if let Some(clearance) = location.clearance {
            let occupied = occupied_spots(canvas);
            if !spot_is_clear(&canvas.load_map, &occupied, here, clearance)
                || self.rejected_spots.contains(&here)
            {
                let mut found = false;
                for spot in candidate_spots(
                    &canvas.load_map,
                    &occupied,
                    here,
                    clearance,
                    &self.rejected_spots,
                )
                .into_iter()
                .take(12)
                {
                    match canvas.game.walk_to_managed_farm_position(
                        &canvas.load_map,
                        spot,
                        SPOT_REACH,
                    ) {
                        Ok(()) => {
                            self.spot = Some(spot);
                            found = true;
                            break;
                        }
                        Err("no_walkable_route") => {
                            self.rejected_spots.insert(spot);
                        }
                        Err(_) => return Some(self.status("Chờ nhân vật dừng để tìm chỗ bán")),
                    }
                }
                return Some(if found {
                    self.status("Đang đến chỗ trống")
                } else {
                    self.search_next_area(&canvas.load_map, location, now)
                });
            }
        } else if let (Some(x), Some(y)) = location.tiles {
            let point = (x * W_TILE, y * W_TILE);
            if !within_farm_radius(here, point, SPOT_REACH) {
                let message = match canvas.game.walk_to_managed_farm_position(
                    &canvas.load_map,
                    point,
                    SPOT_REACH,
                ) {
                    Ok(()) => "Đang đến tọa độ treo bán",
                    Err("no_walkable_route") => "Chưa đi được đến tọa độ treo bán",
                    Err(_) => "Chờ nhân vật dừng để tới chỗ bán",
                };
                return Some(self.status(message));
            }
        } else if location.tiles != (None, None) {
            return Some(self.status("Nhập cả X ô và Y ô hoặc để cả hai ở −1"));
        }
        let name = market::saved_name(profile, market::STORE_NAME);
        if !market::valid_name(name) {
            return Some(self.status("Tên gian hàng không hợp lệ"));
        }
        let name = if name.is_empty() {
            market::DEFAULT_STORE_NAME
        } else {
            name
        };
        let wire: Vec<_> = retained
            .iter()
            .map(|offer| offer.wire)
            .chain(selected.iter().map(|(offer, _)| *offer))
            .collect();
        let message = GoiLenhPhu::build_store_open(&wire, name);
        if canvas.session.try_send_message(message) {
            retained.extend(selected.into_iter().map(|(wire, item)| {
                self.next_lot += 1;
                MatHangTreo {
                    wire,
                    item: item.clone(),
                    lot: self.next_lot,
                }
            }));
            self.refill = None;
            self.after_external_close = None;
            self.cursor = canvas.server_events.cursor();
            self.epoch = canvas.server_events.epoch();
            self.spot.get_or_insert(here);
            self.stall = GianHang::Opening(GianDangMo {
                venue: location.venue,
                offers: retained,
                revision: canvas.game.inven.store_items_revision,
                deadline: now + OPEN_TIMEOUT,
            });
            canvas.game.inven.begin_store_request();
            return Some(self.status("Đã gửi mở gian hàng, chờ máy chủ"));
        }
        Some(self.status("Chưa gửi được yêu cầu mở gian hàng"))
    }

    fn update_stall(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        location: Option<ViTriGian>,
        clear: bool,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        let stall = std::mem::take(&mut self.stall);
        match stall {
            GianHang::Idle => None,
            GianHang::Opening(open) if !canvas.game.inven.own_store_open => {
                if store_dialog_matches(canvas, &["vi tri nay khong", "khong the dat gian"]) {
                    let dialog = canvas.current_dialog.as_ref().unwrap();
                    if dialog.server_dialog_meta.is_none()
                        && !dialog.is_waiting
                        && dialog.cmd_list.len() == 1
                    {
                        canvas.current_dialog = None;
                    }
                }
                if store_dialog_matches(canvas, &["ban rieng"]) {
                    reply_to_store_dialog(canvas, false);
                }
                if now < open.deadline {
                    self.stall = GianHang::Opening(open);
                    return Some(self.status("Đã gửi mở gian hàng, chờ máy chủ"));
                }
                if location.is_none() {
                    canvas.game.managed_route_pending = false;
                    return None;
                }
                if let Some(spot) = self.spot.take() {
                    self.rejected_spots.insert(spot);
                    let player = &canvas.game.player.main;
                    self.rejected_spots.insert((player.x, player.y));
                }
                self.next = Some(
                    now + if location.is_some_and(|location| location.clearance.is_some()) {
                        ACTION_INTERVAL
                    } else {
                        SPOT_RETRY
                    },
                );
                Some(self.status("Máy chủ chưa xác nhận mở gian hàng"))
            }
            GianHang::Opening(open) | GianHang::Selling(open) if canvas.game.inven.own_store_open => {
                let inventory = &canvas.game.inven;
                let remaining = remember_removed_offers(&mut self.removed, &open, inventory);
                let change_location = location.is_none_or(|location| location.venue != open.venue);
                let low_stock =
                    remaining.is_some_and(|count| count <= open.venue.restock_remaining(profile));
                let mut restock = false;
                let mut waiting_for_ticket = false;
                if clear
                    && !change_location
                    && profile.enabled(market::RESTOCK)
                    && low_stock
                    && self.next.is_none_or(|next| now >= next)
                {
                    self.next = Some(now + ACTION_INTERVAL);
                    let reserved = self
                        .removed
                        .values()
                        .cloned()
                        .chain(listed_stock(&open, &self.removed))
                        .collect();
                    let snapshot = inventory_snapshot(inventory, reserved);
                    if let Ok(rows) = market::parse_listings(open.venue, stock(profile, open.venue))
                    {
                        if !select_offers(&snapshot, open.venue, &rows).is_empty() {
                            waiting_for_ticket = snapshot.tickets == 0;
                            restock = !waiting_for_ticket
                                && market::valid_name(market::saved_name(
                                    profile,
                                    market::STORE_NAME,
                                ));
                        }
                    }
                }
                if clear
                    && (change_location || restock)
                    && canvas
                        .session
                        .try_send_message(GoiLenhPhu::build_store_close())
                {
                    self.stall = GianHang::Closing {
                        open,
                        refill: restock,
                        retry_at: now + CLOSE_INTERVAL,
                        sent_again: false,
                        confirmed: false,
                    };
                    canvas.game.inven.begin_store_request();
                    return Some(self.status("Đã gửi đóng gian hàng, chờ máy chủ"));
                }
                let count = remaining.unwrap_or(open.offers.len());
                let capacity = open.venue.capacity();
                self.stall = GianHang::Selling(open);
                let ticket_note = if waiting_for_ticket {
                    " · thiếu vé treo lại"
                } else {
                    ""
                };
                Some(self.status(&format!(
                    "Đang treo bán · {count}/{capacity} ô{ticket_note}"
                )))
            }
            GianHang::Closing {
                open,
                refill,
                retry_at,
                sent_again,
                confirmed,
            } if canvas.game.is_selling() => {
                remember_removed_offers(&mut self.removed, &open, &canvas.game.inven);
                let confirmed = confirmed
                    || (store_dialog_matches(canvas, &["ngung ban", "thoi ban", "dong gian hang"])
                        && reply_to_store_dialog(canvas, true));
                let sent_again = sent_again
                    || (!confirmed
                        && clear
                        && now >= retry_at
                        && canvas
                            .session
                            .try_send_message(GoiLenhPhu::build_store_close()));
                self.stall = GianHang::Closing {
                    open,
                    refill,
                    retry_at,
                    sent_again,
                    confirmed,
                };
                Some(self.status("Chờ máy chủ xác nhận đóng gian hàng"))
            }
            GianHang::Selling(_) | GianHang::Closing { .. } => {
                let (open, requested_refill) = match stall {
                    GianHang::Selling(open) => (open, None),
                    GianHang::Closing { open, refill, .. } => (open, Some(refill)),
                    _ => unreachable!(),
                };
                let remaining =
                    remember_removed_offers(&mut self.removed, &open, &canvas.game.inven);
                if requested_refill == Some(true)
                    && location.is_some_and(|location| location.venue == open.venue)
                {
                    self.refill = Some(TreoThem {
                        offers: open
                            .offers
                            .iter()
                            .filter(|offer| !self.removed.contains_key(&offer.item.key()))
                            .cloned()
                            .collect(),
                        until: now + OPEN_TIMEOUT,
                    });
                } else if requested_refill.is_none() {
                    self.after_external_close = Some(
                        remaining == Some(0)
                            || open
                                .offers
                                .iter()
                                .all(|offer| self.confirmed_lots.contains(&offer.lot)),
                    );
                }
                let venue = open.venue;
                self.recent.extend(
                    open.offers
                        .into_iter()
                        .map(|offer| (now + SALE_NOTICE_WINDOW, venue, offer)),
                );
                self.next = Some(now + ACTION_INTERVAL);
                if location.is_none() {
                    canvas.game.managed_route_pending = false;
                    return None;
                }
                Some(self.status("Gian hàng đã đóng"))
            }
            GianHang::Opening(_) => unreachable!("opening is handled with or without an open stall"),
        }
    }

    pub(super) fn snapshot(&self, inventory: &HanhTrang) -> AnhTuiDo {
        let mut reserved: Vec<_> = self.removed.values().cloned().collect();
        if inventory.own_store_open {
            if let Some(open) = self.confirmed_stall(inventory) {
                reserved.extend(listed_stock(open, &self.removed));
            } else {
                reserved.extend(
                    inventory
                        .own_store_items
                        .iter()
                        .filter_map(market_item)
                        .map(|item| HangGiuCho {
                            item,
                            state: TrangThaiHang::Listed,
                        }),
                );
            }
        }
        inventory_snapshot(inventory, reserved)
    }

    fn confirmed_stall(&self, inventory: &HanhTrang) -> Option<&GianDangMo> {
        match &self.stall {
            GianHang::Opening(open) if inventory.own_store_open => Some(open),
            GianHang::Selling(open) | GianHang::Closing { open, .. } => Some(open),
            _ => None,
        }
    }

    pub(super) fn disconnect(&mut self) {
        let history = std::mem::take(&mut self.history);
        let recent_receipts = std::mem::take(&mut self.recent_receipts);
        *self = Self {
            history,
            recent_receipts,
            ..Self::default()
        };
    }

    pub(super) fn observe_sales(&mut self, canvas: &KhungGame, now: Instant) {
        let events = &canvas.server_events;
        if self.epoch != events.epoch() {
            self.epoch = events.epoch();
            self.cursor = events.cursor();
            self.recent.clear();
            return;
        }
        self.recent.retain(|(until, _, _)| now < *until);
        self.recent_receipts.retain(|_, until| now < *until);
        for event in events.since(self.cursor) {
            if let SuKienMayChu::Notice(text) = event {
                for (name, gold) in text.lines().filter_map(sale_notice) {
                    self.record_sale(&canvas.game.inven, name, gold, now);
                }
            }
        }
        self.cursor = events.cursor();
    }

    fn record_sale(&mut self, inventory: &HanhTrang, name: String, gold: i32, now: Instant) {
        let current = self.confirmed_stall(inventory);
        let offers = current
            .into_iter()
            .flat_map(|open| open.offers.iter().map(|offer| (open.venue, offer)))
            .chain(self.recent.iter().map(|(_, venue, offer)| (*venue, offer)));
        let matches: BTreeMap<_, _> = offers
            .filter(|(_, offer)| offer.wire.price == gold && folded(&offer.item.name) == name)
            .map(|(venue, offer)| (offer.lot, (venue, offer)))
            .collect();
        let receipt = (name, gold);
        let matched = if matches.len() == 1 && !self.recent_receipts.contains_key(&receipt) {
            matches.values().next().copied()
        } else {
            // A repeated notice must not sell another same-price item that is still on the shelf.
            let removed = |venue, offer: &MatHangTreo| {
                current.is_some_and(|open| {
                    open.venue == venue
                        && open.offers.iter().any(|active| active.lot == offer.lot)
                        && remaining_offers(open, inventory).is_some()
                        && !inventory.store_reported_items.contains(&offer.item.key())
                })
            };
            let mut resolved = matches
                .values()
                .copied()
                .filter(|(venue, offer)| removed(*venue, offer));
            resolved.next().filter(|_| resolved.next().is_none())
        };
        if let Some((venue, offer)) = matched {
            let lot = offer.lot;
            let stock = HangGiuCho {
                item: offer.item.clone(),
                state: TrangThaiHang::Sold,
            };
            let sale = market::LanBan {
                venue,
                name: offer.item.name.clone(),
                quantity: offer.wire.quantity,
                gold,
            };
            if self.confirmed_lots.insert(lot) {
                self.recent_receipts
                    .insert(receipt, now + SALE_NOTICE_WINDOW);
                self.removed.insert(stock.item.key(), stock);
                self.history.record(sale);
            }
        }
    }

    fn search_next_area(&mut self, map: &BanDo, location: ViTriGian, now: Instant) -> KetQuaTacVu {
        self.searched_areas.insert(self.area);
        let count = map.max_area.clamp(1, 64);
        if let Some(area) = (1..count)
            .map(|offset| (self.area + offset) % count)
            .find(|area| !self.searched_areas.contains(area))
        {
            self.area = area;
            self.area_deadline = Some(now + SPOT_RETRY);
            return KetQuaTacVu::Area(area);
        }
        self.reset_search(location.area);
        self.next = Some(now + SPOT_RETRY);
        self.status("Chưa tìm thấy chỗ trống, sẽ thử lại")
    }

    fn reset_search(&mut self, area: i8) {
        self.area = area;
        self.searched_areas.clear();
        self.rejected_spots.clear();
        self.spot = None;
    }

    fn status(&mut self, notice: &str) -> KetQuaTacVu {
        KetQuaTacVu::Status(self.travel_status(notice))
    }
}

fn stock(profile: &CauHinhFarm, venue: NoiBan) -> &str {
    profile.text(venue.fields().stock).unwrap_or_default()
}

fn store_dialog_matches(canvas: &KhungGame, fragments: &[&str]) -> bool {
    canvas.current_dialog.as_ref().is_some_and(|dialog| {
        let text = folded(dialog.message());
        fragments.iter().any(|fragment| text.contains(fragment))
    })
}

fn reply_to_store_dialog(canvas: &mut KhungGame, confirm: bool) -> bool {
    let command = canvas
        .current_dialog
        .as_ref()
        .filter(|dialog| dialog.server_dialog_meta.is_some())
        .and_then(|dialog| {
            dialog
                .cmd_list
                .iter()
                .find(|command| command.index_menu == 30 && command.sub_index == i32::from(confirm))
        })
        .cloned();
    if let Some(command) = command {
        canvas.perform_command(&command);
        return true;
    }
    false
}

fn inventory_snapshot(
    inventory: &HanhTrang,
    reserved: Vec<HangGiuCho>,
) -> AnhTuiDo {
    AnhTuiDo {
        items: inventory.inventory.iter().filter_map(market_item).collect(),
        reserved,
        automation_items: Vec::new(),
        tickets: inventory
            .inventory
            .iter()
            .filter(|item| {
                item.item_category == 4
                    && item.type_potion == STORE_TICKET_TYPE
                    && item.num_potion > 0
            })
            .map(|item| i32::from(item.num_potion))
            .sum(),
    }
}

fn market_item(item: &VatPham) -> Option<MonTrongTui> {
    if item.id_is_slot || !matches!(item.item_category, 3 | 7) {
        return None;
    }
    Some(MonTrongTui {
        id: i16::try_from(item.id).ok()?,
        category: item.item_category,
        name: market::item_label(&item.item_name),
        quantity: if item.item_category == 7 {
            item.num_potion
        } else {
            1
        },
        tier: item.tier,
        color: item.color_name_item,
        locked: item.is_lock != 0,
    })
}

fn can_relist(offer: &MatHangTreo, item: &MonTrongTui) -> bool {
    item.key() == offer.item.key()
        && item.name == offer.item.name
        && item.tier == offer.item.tier
        && item.color == offer.item.color
        && !item.locked
        && item.quantity >= offer.wire.quantity
}

fn remaining_offers(open: &GianDangMo, inventory: &HanhTrang) -> Option<usize> {
    let listed = &inventory.store_reported_items;
    (inventory.store_items_revision != open.revision
        && listed
            .iter()
            .all(|key| open.offers.iter().any(|offer| offer.item.key() == *key)))
    .then_some(listed.len())
}

fn remember_removed_offers(
    removed: &mut BTreeMap<KhoaMon, HangGiuCho>,
    open: &GianDangMo,
    inventory: &HanhTrang,
) -> Option<usize> {
    let count = remaining_offers(open, inventory)?;
    for offer in &open.offers {
        let key = offer.item.key();
        if !inventory.store_reported_items.contains(&key) {
            removed.entry(key).or_insert_with(|| HangGiuCho {
                item: offer.item.clone(),
                state: TrangThaiHang::Removed,
            });
        }
    }
    Some(count)
}

fn listed_stock<'a>(
    open: &'a GianDangMo,
    removed: &'a BTreeMap<KhoaMon, HangGiuCho>,
) -> impl Iterator<Item = HangGiuCho> + 'a {
    open.offers
        .iter()
        .filter(move |offer| !removed.contains_key(&offer.item.key()))
        .map(|offer| HangGiuCho {
            item: offer.item.clone(),
            state: TrangThaiHang::Listed,
        })
}

fn select_offers<'a>(
    snapshot: &'a AnhTuiDo,
    venue: NoiBan,
    rows: &[MonTreo<'_>],
) -> Vec<(MonBan, &'a MonTrongTui)> {
    rows.iter()
        .zip(market::review_listings(venue, rows, snapshot))
        .filter_map(|(row, review)| {
            let item = review.item.filter(|_| review.verdict == KetLuan::Ready)?;
            let offer = MonBan {
                item_id: item.id,
                category: item.category,
                price: row.price,
                quantity: row.quantity,
            };
            Some((offer, item))
        })
        .collect()
}

fn sale_notice(text: &str) -> Option<(String, i32)> {
    let normalized = folded(text);
    let sale = normalized.strip_prefix("ban thanh cong")?;
    if !sale.starts_with([' ', ':']) {
        return None;
    }
    let (name, price) = sale.rsplit_once(" voi gia")?;
    if !price.starts_with([' ', ':']) {
        return None;
    }
    let name = name.trim_matches(|ch: char| ch.is_whitespace() || "\"'[]():-".contains(ch));
    let price = price
        .trim_start_matches([' ', ':'])
        .trim_end()
        .trim_end_matches(['.', '!'])
        .trim_end();
    let price = price.strip_suffix(" vang").unwrap_or(price).trim();
    if name.is_empty()
        || !price.starts_with(|ch: char| ch.is_ascii_digit())
        || !price
            .bytes()
            .all(|ch| ch.is_ascii_digit() || b"., ".contains(&ch))
    {
        return None;
    }
    Some((name.to_owned(), market::parse_price(price)?))
}

fn occupied_spots(canvas: &KhungGame) -> Vec<(i32, i32)> {
    canvas
        .game
        .vec_players
        .iter()
        .filter_map(|actor| {
            if actor.is_remove
                || actor.id == canvas.game.player.main.id && actor.type_object == CAT_PLAYER
            {
                return None;
            }
            let stone = actor.is_npc_actor()
                && (matches!(actor.id.unsigned_abs(), 10 | 33 | 55)
                    || folded(&actor.name).contains("da dich chuyen"));
            (stone || actor.type_object == CAT_PLAYER && !actor.is_npc_actor())
                .then_some((actor.x, actor.y))
        })
        .collect()
}

fn spot_is_clear(
    map: &BanDo,
    occupied: &[(i32, i32)],
    point: (i32, i32),
    clearance: i32,
) -> bool {
    let ground_clear = (-1..=1).all(|dy| {
        (-1..=1).all(|dx| {
            matches!(
                map.get_tile(point.0 + dx * W_TILE, point.1 + dy * W_TILE),
                T_MAP_NORMAL | T_MAP_SLOW
            )
        })
    });
    ground_clear
        && !map.vec_point_change.iter().any(|exit| {
            within_farm_radius(
                (exit.x, if exit.dis == 2 { exit.y2 } else { exit.y }),
                point,
                2 * W_TILE,
            )
        })
        && !occupied
            .iter()
            .any(|&actor| within_farm_radius(actor, point, clearance))
}

fn candidate_spots(
    map: &BanDo,
    occupied: &[(i32, i32)],
    here: (i32, i32),
    clearance: i32,
    rejected: &BTreeSet<(i32, i32)>,
) -> Vec<(i32, i32)> {
    let mut candidates: Vec<_> = (2..map.map_h - 2)
        .step_by(2)
        .flat_map(|y| {
            (2..map.map_w - 2)
                .step_by(2)
                .map(move |x| (x * W_TILE + W_TILE / 2, y * W_TILE + W_TILE / 2))
        })
        .filter(|&point| {
            !rejected.contains(&point) && spot_is_clear(map, occupied, point, clearance)
        })
        .collect();
    candidates.sort_by_key(|&(x, y)| here.0.abs_diff(x) + here.1.abs_diff(y));
    candidates
}
