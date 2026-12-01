use std::time::{Duration, Instant};

use knight_client::managed::{CauHinhFarm, FARM_MOUNTS};
use knight_client::market::{MonTuDong, QuyTacVatPham};

use crate::game_canvas::KhungGame;
use crate::model::item::{HanhTrang, CachDungMon, VatPham, MonChoPetAn, ChiSoPet, LoaiCuaHang, STORE_TICKET_TYPE};
use crate::net::{phase3_service::GoiLenhGame, phase4_service::GoiLenhPhu};
use crate::screen::{game_screen::ManChoi, tab_screen::ThaoTacTab};
use crate::skill::{PhimTat, HOTKEY_SKILL};

use super::{name_list, within_farm_radius, world_controls_available, zone_access::folded};
use super::equipment::{self, TuMacDo};
use super::item_popup::{ThaoTacVatPham, HopThoaiVatPham, ThongBaoVatPham};

const LISA: i8 = -3;
pub(super) const PHARMACY_MAP: i16 = 1;
const PHARMACY_POSITION: (i32, i32) = (720, 144);
const PHARMACY_REPLY_WAIT: Duration = Duration::from_secs(8);
const POTIONS: [(&str, &str, i16); 2] = [("buy_hp_left", "buy_hp", 2), ("buy_mp_left", "buy_mp", 5)];
const PET_COLORS: [&str; 4] = ["pet_blue", "pet_yellow", "pet_purple", "pet_orange"];
const PET_GROUPS: [(&str, &str); 4] = [
    ("suc manh", "pet_str"), ("tinh than", "pet_spi"), ("the luc", "pet_vit"), ("kheo leo", "pet_dex"),
];
const PET_CANDIES: [(&str, &str); 4] = [
    ("the", "pet_candy_the"), ("cam", "pet_candy_orange"), ("bac ha", "pet_mint"), ("sua", "pet_milk"),
];

pub(crate) enum YeuCauDiTau {
    Menu(i8),
    Confirm,
    Departing,
}

impl KhungGame {
    pub(crate) fn awaiting_farm_shop(&self, now: Instant) -> bool {
        self.farm_shop_until.is_some_and(|until| now < until)
    }
}

pub(super) fn walk_to_boat(canvas: &mut KhungGame, now: Instant) -> bool {
    if canvas.farm_boat.as_ref().is_some_and(|(until, _)| now < *until) {
        return true;
    }
    let game = &mut canvas.game;
    let player = (game.player.main.x, game.player.main.y);
    let Some(npc) = game.vec_players.iter()
        .filter(|npc| npc.is_npc_actor() && !npc.is_remove
            && (npc.name.to_lowercase().contains("haku") || npc.name_giaotiep.to_lowercase().contains("haku")))
        .min_by_key(|npc| crate::game_objects::main_object::distance(player.0, player.1, npc.x, npc.y)) else {
        return false;
    };
    if !within_farm_radius(player, (npc.x, npc.y), 70) {
        return game.walk_to_managed_position(&canvas.load_map, npc.x, npc.y) || !game.player.pos_trans_road.is_empty();
    }
    let id = npc.get_npc_wire_id();
    canvas.farm_boat = Some((now + Duration::from_secs(5), YeuCauDiTau::Menu(id)));
    GoiLenhGame::send(&canvas.session, GoiLenhGame::build_getlist_from_npc(id));
    true
}

#[derive(Default)]
pub(super) struct TuDongFarm {
    next_update: Option<Instant>,
    next_use: Option<Instant>,
    use_cursor: usize,
    next_drop: Option<Instant>,
    next_sell: Option<Instant>,
    pending_inventory: Option<ThayDoiHanhTrang>,
    pending_item: Option<YeuCauVatPham>,
    equipment: TuMacDo,
    next_mount: Option<Instant>,
    next_pet_feed: Option<Instant>,
    pending_pet_feed: Option<ChoChoPetAn>,
    pet_feed_stops: Vec<DungChoPetAn>,
    exp_again: [Option<Instant>; 3],
    next_buy: [Option<Instant>; 2],
    shop_requested: Option<Instant>,
    pending_points: Option<(i8, i8, i16, i32)>,
    next_points: Option<Instant>,
    stalled_at: Option<(Instant, (i32, i32), i64)>,
    rest_until: Option<Instant>,
    next_gear: Option<Instant>,
    guild_gear_requested: Option<Instant>,
}

pub(super) enum ViecTrangBi { Travel, Active(&'static str) }

struct ThayDoiHanhTrang {
    category: i8,
    id: i32,
    quantity: i16,
    retry_at: Instant,
}

struct YeuCauVatPham {
    action: ThaoTacVatPham,
    item: VatPham,
    popup: HopThoaiVatPham,
    deadline: Instant,
}

struct ChoChoPetAn {
    target: MonChoPetAn,
    food: (i8, i32),
    previous_food: i16,
    deadline: Instant,
    receipt_seen: bool,
}

struct DungChoPetAn {
    target: MonChoPetAn,
    resume_after_food_change: Option<i16>,
}

enum PhanHoiPetAn {
    Fed,
    Full,
    Refused,
}

fn due(at: Option<Instant>, now: Instant) -> bool { at.is_none_or(|at| now >= at) }

fn named(item: &VatPham, names: &[String]) -> bool {
    names.iter().any(|name| name == &item.display_name().trim().to_lowercase()
        || name == &item.item_name.trim().to_lowercase())
}

fn usable(item: &VatPham) -> bool {
    item.num_potion > 0 && i16::try_from(item.id).is_ok() && item.id >= 0
        && ((item.item_category == 4 && item.type_potion != STORE_TICKET_TYPE) || item.item_category == 7)
}

fn auto_usable(item: &VatPham) -> bool {
    !item.id_is_slot && (usable(item) && (item.item_category != 4 || item.type_potion > 1)
        || item.item_category == 3 && (0..=i32::from(i8::MAX)).contains(&item.id)
            && matches!(item.inventory_use(), CachDungMon::Open | CachDungMon::Use))
}

fn discardable(item: &VatPham) -> bool {
    !item.id_is_slot && item.is_lock == 0 && item.id >= 0 && i16::try_from(item.id).is_ok()
        && matches!(item.item_category, 3 | 4 | 7)
        && (item.item_category == 3 || item.num_potion > 0)
}

fn inventory_rule(item: &VatPham) -> QuyTacVatPham {
    let equipment = item.item_category == 3;
    QuyTacVatPham {
        name: item.display_name().trim().to_owned(),
        category: item.item_category,
        level: if equipment { item.lv_item } else { 0 },
        color: if equipment { item.color_name_item } else { 0 },
        tier: if equipment { item.tier } else { 0 },
    }
}

pub(super) fn automation_items(inventory: &HanhTrang) -> Vec<MonTuDong> {
    let mut entries = std::collections::BTreeMap::<QuyTacVatPham, MonTuDong>::new();
    for item in &inventory.inventory {
        let (usable, discardable) = (auto_usable(item), discardable(item));
        if !usable && !discardable { continue; }
        let rule = inventory_rule(item);
        if rule.name.is_empty() || rule.name.starts_with("Vật phẩm #") { continue; }
        let entry = entries.entry(rule.clone()).or_insert(MonTuDong {
            rule, quantity: 0, usable: false, discardable: false,
        });
        entry.quantity += i32::from(if item.item_category == 3 { 1 } else { item.num_potion });
        entry.usable |= usable;
        entry.discardable |= discardable;
    }
    entries.into_values().collect()
}

fn used_item_names(profile: &CauHinhFarm) -> Vec<String> {
    profile.text("use_list").unwrap_or_default().lines()
        .map(|line| folded(line.split_once('|').map_or(line, |(name, _)| name)))
        .filter(|name| !name.is_empty()).collect()
}

fn stall_clock(now: Instant, elapsed: u64) -> Instant { now + Duration::from_secs(elapsed) }

impl TuDongFarm {
    pub(super) fn advance_item_actions(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) -> bool {
        if self.equipment.active() && self.equipment.advance(canvas, &equipment::QuyTacMacDo::new(profile), now) {
            return true;
        }
        let Some(request) = &mut self.pending_item else { return false };
        let key = if request.action == ThaoTacVatPham::Use { "use" } else { "drop" };
        if !profile.enabled(key) || !request.popup.current(canvas) || now >= request.deadline {
            self.pending_item = None;
            return false;
        }
        let original = inventory_rule(&request.item);
        let unchanged = canvas.game.inven.inventory.iter().any(|item| item.id == request.item.id
            && item.item_category == original.category && item.num_potion == request.item.num_potion
            && item.is_lock == request.item.is_lock && item.image_id == request.item.image_id
            && item.type_only_item == request.item.type_only_item
            && item.class_char_item == request.item.class_char_item && inventory_rule(item) == original);
        match request.popup.handle(canvas, &request.item, request.action, unchanged) {
            Some(ThongBaoVatPham::Confirmed | ThongBaoVatPham::RewardAnimating) => true,
            Some(ThongBaoVatPham::Finished) => {
                self.pending_item = None;
                true
            }
            None if unchanged => true,
            None => {
                self.pending_item = None;
                false
            }
        }
    }

    pub(super) fn item_action_active(&self) -> bool {
        self.equipment.active() || self.pending_item.is_some()
    }

    pub(super) fn cancel_item_actions(&mut self) {
        self.equipment = TuMacDo::default();
        self.pending_item = None;
    }

    pub(super) fn update(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, clear: bool, now: Instant) {
        if self.advance_item_actions(canvas, profile, now)
            || canvas.game.is_selling() || !canvas.wallet_ready || !due(self.next_update, now) { return; }
        self.next_update = Some(now + Duration::from_millis(250));
        if profile.enabled("hotkeys") && clear { assign_hotkeys(canvas); }
        if let Some(pending) = self.pending_inventory.take() {
            let unchanged = canvas.game.inven.inventory.iter().any(|item| item.item_category == pending.category
                && item.id == pending.id && item.num_potion == pending.quantity);
            if unchanged && now < pending.retry_at {
                self.pending_inventory = Some(pending);
                return;
            }
        }
        let equipment = equipment::QuyTacMacDo::new(profile);
        if !clear || !world_controls_available(canvas) || self.equipment.update(canvas, &equipment, now) { return; }
        self.update_points(canvas, profile, now);
        if self.update_consumables(canvas, profile, now) { return; }
        if self.update_mount(canvas, profile, now) { return; }
        self.update_inventory(canvas, profile, &equipment, now);
    }

    pub(super) fn restock_needed(&self, canvas: &KhungGame, profile: &CauHinhFarm, now: Instant) -> bool {
        profile.enabled("auto_buy") && canvas.wallet_ready && canvas.game.player.coin > 0
            && self.potion_slot(canvas, profile, now).is_some()
    }

    fn potion_slot(&self, canvas: &KhungGame, profile: &CauHinhFarm, now: Instant) -> Option<usize> {
        POTIONS.iter().enumerate().position(|(kind, (left, _, _))| {
            let stock: i32 = canvas.game.inven.inventory.iter()
                .filter(|item| item.item_category == 4 && item.type_potion == kind as i8
                    && !item.item_name.starts_with("Vật phẩm #"))
                .map(|item| i32::from(item.num_potion.max(0))).sum();
            stock < profile.number(left, 10).min(999) as i32 && due(self.next_buy[kind], now)
        })
    }

    pub(super) fn restock(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) -> bool {
        if canvas.load_map.id_map != PHARMACY_MAP || !self.restock_needed(canvas, profile, now) { return false; }
        let Some(kind) = self.potion_slot(canvas, profile, now) else { return false };
        let game = &canvas.game;
        let player = &game.player.main;
        let vendor = game.vec_players.iter().find(|npc| npc.is_npc_actor() && !npc.is_remove && npc.get_npc_wire_id() == LISA);
        let target = vendor.map_or(PHARMACY_POSITION, |npc| (npc.x, npc.y));
        if !within_farm_radius((player.x, player.y), target, 40) {
            return canvas.game.walk_to_managed_position(&canvas.load_map, target.0, target.1)
                || !canvas.game.player.pos_trans_road.is_empty();
        }
        let (_, quantity, item_id) = POTIONS[kind];
        if let Some(shop) = &canvas.farm_potion_shop {
            self.next_buy[kind] = Some(stall_clock(now, 30));
            let Some(item) = shop.items.iter().find(|item| item.id == i32::from(item_id)
                && item.item_category == 4 && item.type_potion == kind as i8 && item.price_type == 0 && item.price_item > 0) else { return false; };
            let amount = profile.number(quantity, 100).clamp(1, 999).min((game.player.coin / item.price_item).max(0) as u64);
            if amount == 0 { return false; }
            GoiLenhGame::send(&canvas.session, GoiLenhGame::build_buy_item(shop.id_tab, item_id, amount as i16));
            return true;
        }
        if vendor.is_some() && !canvas.awaiting_farm_shop(now)
            && self.shop_requested.is_none_or(|at| now.duration_since(at) >= PHARMACY_REPLY_WAIT)
            && canvas.session.try_send_message(GoiLenhGame::build_getlist_from_npc(LISA))
        {
            self.shop_requested = Some(now);
            canvas.farm_shop_until = Some(now + PHARMACY_REPLY_WAIT);
            return true;
        }
        canvas.awaiting_farm_shop(now)
    }

    pub(super) fn waiting_after_stall(&mut self, game: &ManChoi, enabled: bool, now: Instant) -> bool {
        if !enabled {
            self.stalled_at = None;
            self.rest_until = None;
            return false;
        }
        if let Some(deadline) = self.rest_until {
            if now < deadline { return true; }
            self.rest_until = None;
        }
        let actor = &game.player.main;
        let here = (actor.x, actor.y);
        let last_attack = game.skills.last_time_attack_ms;
        let marker = (now, here, last_attack);
        let Some((since, previous, attack)) = self.stalled_at else {
            self.stalled_at = Some(marker);
            return false;
        };
        if !within_farm_radius(here, previous, 200) || attack != last_attack {
            self.stalled_at = Some(marker);
        } else if now.duration_since(since) >= Duration::from_secs(10) && game.player.pos_trans_road.is_empty() {
            let resume = stall_clock(now, 12);
            self.stalled_at = Some((resume, here, last_attack));
            self.rest_until = Some(resume);
            return true;
        }
        false
    }

    pub(super) fn world_changed(&mut self) {
        self.cancel_item_actions();
        self.shop_requested = None;
        self.stalled_at = None;
        self.rest_until = None;
    }

    pub(super) fn resume_after_captcha(&mut self, paused: Duration) {
        self.stalled_at = None;
        self.rest_until = None;
        super::extend_deadline(&mut self.guild_gear_requested, paused);
        super::extend_deadline(&mut self.shop_requested, paused);
        if let Some(pending) = &mut self.pending_inventory {
            super::shift_instant(&mut pending.retry_at, paused);
        }
        self.equipment.resume_after_captcha(paused);
        if let Some(request) = &mut self.pending_item {
            super::shift_instant(&mut request.deadline, paused);
        }
        if let Some(pending) = &mut self.pending_pet_feed {
            super::shift_instant(&mut pending.deadline, paused);
        }
    }

    pub(super) fn disconnected(&mut self) {
        self.guild_gear_requested = None;
        self.pending_inventory = None;
        self.cancel_item_actions();
        self.use_cursor = 0;
        self.next_use = None;
        self.pending_pet_feed = None;
        self.next_pet_feed = None;
        self.pet_feed_stops.clear();
    }

    pub(super) fn settings_changed(&mut self, previous: &CauHinhFarm, next: &CauHinhFarm) {
        let changed = |keys: &[&str]| keys.iter().any(|key| previous.options.get(*key) != next.options.get(*key));
        if changed(&["use", "use_list", "use_items"]) {
            self.use_cursor = 0;
            self.next_use = None;
            if self.pending_item.as_ref().is_some_and(|request| request.action == ThaoTacVatPham::Use) {
                self.pending_item = None;
            }
        }
        if changed(&["drop", "drop_list", "drop_items"]) {
            self.next_drop = None;
            if self.pending_item.as_ref().is_some_and(|request| request.action == ThaoTacVatPham::Drop) {
                self.pending_item = None;
            }
        }
    }

    pub(super) fn update_gear(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) -> Option<ViecTrangBi> {
        let actor = &canvas.game.player.main;
        let wing = profile.enabled("wing") && actor.id_wing < 0 && actor.id_part_fashion.get(4).copied().unwrap_or(-1) < 0;
        let wolf = profile.enabled("wolf") && actor.id_horse < 0 && actor.type_mount < 0;
        let gear = |item: &VatPham| {
            let name = folded(&item.item_name);
            item.num_potion > 0 && item.item_category == 4 && item.id >= 0 && i16::try_from(item.id).is_ok()
                && (wing && name.contains("canh sam set") || wolf && name.contains("soi xam"))
        };
        if !profile.attack || !canvas.game.auto_combat_engaged || !(wing || wolf) || canvas.game.is_selling() {
            self.guild_gear_requested = None;
            return None;
        }
        if let Some(until) = self.guild_gear_requested {
            if canvas.load_map.id_map != PHARMACY_MAP || now >= until {
                self.guild_gear_requested = None;
                self.next_gear = Some(now + Duration::from_secs(60));
                return None;
            }
            let ready = canvas.game.tab_screen.is_show && canvas.game.inven.active_shop.as_ref()
                .filter(|shop| shop.kind == LoaiCuaHang::ClanInventory).is_some();
            if ready {
                let id = canvas.game.inven.active_shop.as_ref().and_then(|shop| shop.items.iter().find(|item| gear(item)))
                    .map(|item| item.id as i16);
                canvas.game.tab_screen.is_show = false;
                canvas.game.inven.active_shop = None;
                self.guild_gear_requested = None;
                if let Some(id) = id {
                    GoiLenhGame::send(&canvas.session, GoiLenhGame::build_use_potion(id));
                }
                self.next_gear = Some(now + Duration::from_secs(if id.is_some() { 15 } else { 60 }));
                return Some(ViecTrangBi::Active("Farm · đã kiểm tra kho bang"));
            }
            return Some(ViecTrangBi::Active("Farm · chờ kho bang"));
        }
        if !due(self.next_gear, now) || !world_controls_available(canvas) { return None; }
        if let Some(item) = canvas.game.inven.inventory.iter().find(|item| gear(item)) {
            GoiLenhGame::send(&canvas.session, GoiLenhGame::build_use_potion(item.id as i16));
            self.next_gear = Some(now + Duration::from_secs(15));
            return None;
        }
        actor.my_clan.as_ref()?;
        if canvas.load_map.id_map != PHARMACY_MAP { return Some(ViecTrangBi::Travel); }
        if !within_farm_radius((actor.x, actor.y), (672, 552), 50) {
            canvas.game.walk_to_managed_position(&canvas.load_map, 672, 552);
            return Some(ViecTrangBi::Active("Farm · đang tới kho bang"));
        }
        canvas.game.prepare_managed_travel();
        GoiLenhPhu::send(&canvas.session, GoiLenhPhu::build_clan_sub(21));
        self.guild_gear_requested = Some(now + Duration::from_secs(8));
        Some(ViecTrangBi::Active("Farm · chờ kho bang"))
    }

    fn update_points(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) {
        if !due(self.next_points, now) { return; }
        let game = &mut canvas.game;
        let stat_ids = [3, 0, 2, 1];
        let stat = stat_ids[profile.potential_stat_index()];
        let available = game.point_limit(0, stat);
        let plan = if profile.enabled("potential") && available > 0 {
            Some((0, stat, available, game.player.tiem_nang[0][stat as usize]))
        } else if profile.enabled("skills") && game.player.diem_ky_nang > 0 {
            find_skill_plan(game, profile)
        } else {
            None
        };
        if let Some(order @ (kind, id, amount, _)) = plan {
            if self.pending_points != Some(order) {
                game.spend_confirmed_points(kind, id, amount, Some(&canvas.session));
                self.pending_points = Some(order);
                self.next_points = Some(stall_clock(now, 3));
            }
        } else {
            self.pending_points = None;
        }
    }

    fn update_consumables(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) -> bool {
        let game = &canvas.game;
        if profile.attack && !game.managed_route_pending {
            for (i, (option, name)) in [("fire", "lửa thiêng"), ("oil", "bình dầu"), ("book", "sách tri thức")].into_iter().enumerate() {
                if profile.enabled(option) && due(self.exp_again[i], now) {
                    let active_fire = i == 0 && game.vec_players.iter().any(|actor| !actor.is_remove && actor.name.trim().to_lowercase() == name);
                    if active_fire { continue; }
                    if let Some(idx) = game.inven.inventory.iter().position(|item| usable(item) && item.display_name().trim().to_lowercase() == name) {
                        self.exp_again[i] = Some(stall_clock(now, if i == 2 { 7200 } else { 60 }));
                        perform(canvas, ThaoTacTab::UseInventoryItem { idx });
                        return true;
                    }
                }
            }
        }
        if profile.enabled("use") && due(self.next_use, now) {
            let names = used_item_names(profile);
            let rules = profile.inventory_rules("use_items");
            let count = rules.len() + names.len();
            for offset in 0..count {
                let index = (self.use_cursor + offset) % count;
                let item = game.inven.inventory.iter().find(|item| {
                    auto_usable(item) && if let Some(rule) = rules.get(index) {
                        inventory_rule(item) == *rule
                    } else {
                        let name = &names[index - rules.len()];
                        folded(&item.item_name) == *name || folded(&item.display_name()) == *name
                    }
                });
                let Some(item) = item else { continue };
                let message = match item.item_category {
                    4 => GoiLenhGame::build_use_potion(item.id as i16),
                    7 => GoiLenhPhu::build_use_material(item.id as i16),
                    _ => GoiLenhGame::build_use_item(item.id as i8, 0),
                };
                if canvas.session.try_send_message(message) {
                    self.pending_item = Some(YeuCauVatPham {
                        action: ThaoTacVatPham::Use, item: item.clone(), popup: HopThoaiVatPham::new(canvas),
                        deadline: stall_clock(now, 6),
                    });
                    self.use_cursor = (index + 1) % count;
                    self.next_use = Some(now + Duration::from_millis(profile.number("use_delay", 3000).clamp(100, 600_000)));
                    return true;
                }
                break;
            }
        }
        false
    }

    fn update_inventory(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, equipment: &equipment::QuyTacMacDo, now: Instant) {
        let game = &canvas.game;
        if profile.enabled("drop") && due(self.next_drop, now) {
            let names = name_list(profile, "drop_list");
            let rules = profile.inventory_rules("drop_items");
            let item = game.inven.inventory.iter().find(|item| discardable(item)
                && (named(item, &names) || !rules.is_empty() && rules.contains(&inventory_rule(item)))
                && !equipment.reserved(canvas, item));
            if let Some(item) = item {
                let packet = GoiLenhGame::build_delete_item(item.item_category, item.id as i16, 0);
                if canvas.session.try_send_message(packet) {
                    self.next_drop = Some(delay(profile, "drop_delay", 3000, now));
                    self.pending_item = Some(YeuCauVatPham {
                        action: ThaoTacVatPham::Drop, item: item.clone(), popup: HopThoaiVatPham::new(canvas),
                        deadline: stall_clock(now, 6),
                    });
                    return;
                }
            }
        }
        let empty_slots = i32::from(game.inven.max_inven) - game.inven.inventory.len() as i32;
        if !profile.enabled("sell") || !due(self.next_sell, now) || game.inven.max_inven <= 0
            || empty_slots >= profile.number("bag_space", 5).min(100) as i32 { return; }
        let keep = name_list(profile, "sell_keep");
        let max_tier = profile.number("sell_level", 2).min(20) as i8;
        let mode = profile.number("sell_lock", 0);
        let candidate = game.inven.inventory.iter().enumerate()
            .filter(|(_, item)| item.item_category == 3 && item.can_sell > 0 && item.tier <= max_tier
                && item.id >= 0 && i16::try_from(item.id).is_ok()
                && !equipment.reserved(canvas, item)
                && !named(item, &keep) && (mode == 2 || (mode == 1) == (item.is_lock != 0)))
            .min_by_key(|(_, item)| (item.color_name_item, item.tier, item.lv_item))
            .map(|(idx, _)| idx);
        if let Some(idx) = candidate {
            self.next_sell = Some(delay(profile, "sell_delay", 1000, now));
            self.track_inventory_change(&game.inven.inventory[idx], now);
            perform(canvas, ThaoTacTab::SellInventoryItem { idx });
        }
    }

    fn track_inventory_change(&mut self, item: &VatPham, now: Instant) {
        self.pending_inventory = Some(ThayDoiHanhTrang {
            category: item.item_category,
            id: item.id,
            quantity: item.num_potion,
            retry_at: now + Duration::from_secs(5),
        });
    }

    fn update_mount(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) -> bool {
        let game = &canvas.game;
        if profile.enabled("mount") && due(self.next_mount, now)
            && game.player.main.id_horse < 0 && game.player.main.type_mount < 0 {
            let choice = profile.mount_choice();
            let names = name_list(profile, "mount_names");
            if let Some(idx) = game.inven.inventory.iter().position(|item| mount_allowed(item, choice, &names)) {
                self.next_mount = Some(stall_clock(now, 30));
                perform(canvas, ThaoTacTab::UseInventoryItem { idx });
                return true;
            }
        }
        false
    }

    pub(super) fn update_pet_feed(&mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant) {
        if let Some(mut pending) = self.pending_pet_feed.take() {
            let receipt = canvas.current_dialog.as_ref().filter(|dialog| !dialog.is_waiting
                && dialog.server_dialog_meta.is_none() && dialog.quest_meta.is_none()
                && dialog.cmd_list.len() == 1)
                .and_then(|dialog| pet_feed_reply(dialog.message()));
            if let Some(receipt) = receipt {
                canvas.current_dialog = None;
                match receipt {
                    PhanHoiPetAn::Fed => pending.receipt_seen = true,
                    PhanHoiPetAn::Full => {
                        self.pet_feed_stops.push(DungChoPetAn {
                            target: pending.target,
                            resume_after_food_change: Some(pending.previous_food),
                        });
                        self.next_pet_feed = Some(stall_clock(now, 30));
                        return;
                    }
                    PhanHoiPetAn::Refused => {
                        let (category, id) = pending.food;
                        crate::clib::diagnostics::record(format_args!("pet feed refused category={category} item={id}"));
                        self.pet_feed_stops.push(DungChoPetAn {
                            target: pending.target,
                            resume_after_food_change: None,
                        });
                        self.next_pet_feed = Some(now + Duration::from_millis(1600));
                        return;
                    }
                }
            }
            let advanced = pet_stats(&canvas.game.inven, &pending.target)
                .is_some_and(|stats| stats.food > pending.previous_food);
            if !advanced || (!pending.receipt_seen && !due(self.next_pet_feed, now)) {
                if now < pending.deadline {
                    self.pending_pet_feed = Some(pending);
                    return;
                }
                self.next_pet_feed = Some(stall_clock(now, 5));
            }
        }
        if !profile.enabled("pet") {
            return;
        }
        if !due(self.next_pet_feed, now) || canvas.game.is_selling()
            || canvas.current_dialog.is_some() || canvas.menu2.is_show_menu
            || canvas.game.msg_chat.is_show || canvas.game.any_phase4_overlay_open()
            || canvas.game.tab_screen.pet_food_target().is_some()
            || canvas.game.tab_screen.is_show && !canvas.game.viewing_inventory()
        {
            return;
        }
        let inventory = &canvas.game.inven;
        let threshold = 50 + 10 * profile.number("pet_threshold", 0).min(4) as i32;
        self.pet_feed_stops.retain(|stop| stop.resume_after_food_change.is_none_or(|previous| {
            pet_stats(inventory, &stop.target).is_none_or(|stats| stats.food == previous)
        }));
        let target = |target: MonChoPetAn| {
            if self.pet_feed_stops.iter().any(|stop| stop.target == target) {
                return None;
            }
            let stats = pet_stats(inventory, &target)?;
            (stats.food_max > 0 && stats.food >= 0 && stats.food < stats.food_max
                && i32::from(stats.food) * 100 <= i32::from(stats.food_max) * threshold)
                .then_some((target, stats.food))
        };
        let pet = inventory.equip_player.iter().filter_map(|(&slot, item)| MonChoPetAn::for_equipped(slot, item))
            .chain(inventory.pet_container.iter().filter(|item| item.item_category == 9)
                .map(|item| MonChoPetAn::InKeeper(item.id)))
            .find_map(target);
        let Some((pet, previous_food)) = pet else { return };
        let Some(target) = pet.wire_target(inventory) else { return };
        let preferred = name_list(profile, "pet_items");
        let equipment = equipment::QuyTacMacDo::new(profile);
        let food = inventory.inventory.iter().filter(|item| !equipment.reserved(canvas, item)
            && pet_food_allowed(item, inventory, profile, &preferred))
            .min_by_key(|item| (!preferred.is_empty() && !named(item, &preferred), item.item_category != 3));
        if let Some(item) = food {
            let message = GoiLenhPhu::build_pet_feed(target, item.id as i16, item.item_category);
            if canvas.session.try_send_message(message) {
                self.next_pet_feed = Some(now + Duration::from_millis(1600));
                self.pending_pet_feed = Some(ChoChoPetAn {
                    target: pet, food: (item.item_category, item.id), previous_food,
                    deadline: stall_clock(now, 8), receipt_seen: false,
                });
            }
        }
    }
}

fn pet_stats<'a>(inventory: &'a HanhTrang, target: &MonChoPetAn) -> Option<&'a ChiSoPet> {
    target.wire_target(inventory)?;
    match target {
        MonChoPetAn::Equipped { slot, .. } => inventory.equip_player.get(slot)?.pet_stats.as_ref(),
        MonChoPetAn::InKeeper(id) => inventory.pet_container.iter()
            .find(|item| item.item_category == 9 && item.id == *id)?.pet_stats.as_ref(),
    }
}

fn pet_feed_reply(message: &str) -> Option<PhanHoiPetAn> {
    let text = folded(message);
    if ["da an qua nhieu", "da an qua no", "pet da no", "thu cung da no"].iter().any(|word| text.contains(word)) {
        Some(PhanHoiPetAn::Full)
    } else if text.trim_end_matches(['.', '!']) == "khong the cho an" {
        Some(PhanHoiPetAn::Refused)
    } else if text.contains("diem cho an") && text.contains("diem vao nhom") {
        Some(PhanHoiPetAn::Fed)
    } else {
        let (feeding_points, bonus) = text.split_once(',')?;
        let feeding_points = feeding_points.trim_end().strip_suffix(" diem cho an")?;
        let bonus = bonus.trim().trim_end_matches(['.', '!']);
        let is_gain = |text: &str| text.strip_prefix('+').is_some_and(|points| points.parse::<u32>().is_ok());
        (is_gain(feeding_points) && is_gain(bonus)).then_some(PhanHoiPetAn::Fed)
    }
}

fn split_lock_label(name: &str) -> (&str, bool) {
    for marker in [" (khoa)", " [khoa]"] {
        if let Some(name) = name.strip_suffix(marker) {
            return (name.trim_end(), true);
        }
    }
    (name, false)
}

fn mount_allowed(item: &VatPham, choice: usize, names: &[String]) -> bool {
    if !usable(item) || item.item_category != 4 || (item.type_potion <= 1 && !(62..=66).contains(&item.id)) {
        return false;
    }
    if choice == FARM_MOUNTS.len() - 1 {
        return named(item, names);
    }
    let preferred = folded(FARM_MOUNTS[choice]);
    let name = folded(&item.display_name());
    let (name, _) = split_lock_label(&name);
    name == preferred || (choice == 3 && name == "ngua xich")
}

fn pet_food_allowed(item: &VatPham, inventory: &HanhTrang, profile: &CauHinhFarm, legacy_names: &[String]) -> bool {
    if item.id < 0 || i16::try_from(item.id).is_err() {
        return false;
    }
    let name = folded(&item.display_name());
    let (name, labeled_lock) = split_lock_label(&name);
    let locked = item.is_lock != 0 || labeled_lock;
    let lock_allowed = match profile.number("pet_lock", 0) {
        1 => locked,
        2 => true,
        _ => !locked,
    };
    if !lock_allowed {
        return false;
    }
    if item.item_category == 3 {
        if item.tier != 0 || !matches!(item.type_only_item, 0..=6 | 8..=11)
            || name.rsplit_once('+').is_some_and(|(_, upgrade)| upgrade.trim().parse::<u8>().is_ok())
        {
            return false;
        }
        let color = usize::try_from(i16::from(item.color_name_item) - 1).ok()
            .and_then(|index| PET_COLORS.get(index));
        if !color.is_some_and(|key| profile.enabled(key)) {
            return false;
        }
        let enabled_groups = PET_GROUPS.iter().filter(|&&(_, key)| profile.enabled(key)).count();
        if enabled_groups == 0 || enabled_groups == PET_GROUPS.len() {
            return true;
        }
        let group = match item.type_only_item {
            0..=2 => Some("pet_vit"),
            4 | 5 => Some("pet_dex"),
            8 | 9 if !name.contains("gay") && !name.contains("sung") => Some("pet_str"),
            8..=11 if name.contains("guom") || name.contains("kiem") => Some("pet_str"),
            8..=11 => Some("pet_spi"),
            _ => None,
        };
        return group.or_else(|| item.minfo.iter()
            .filter(|info| info.value > 0)
            .filter_map(|info| {
                let stat = folded(&inventory.attr_meta.get(info.id)?.name);
                let (_, key) = PET_GROUPS.iter().find(|&&(label, _)| label == stat.trim_start_matches('+').trim())?;
                Some((info.value, *key))
            })
            .max_by_key(|&(value, _)| value).map(|(_, key)| key))
            .is_some_and(|key| profile.enabled(key));
    }
    if !usable(item) {
        return false;
    }
    let flavor = name.strip_prefix("keo vi ").or_else(|| name.strip_prefix("keo huong "))
        .or_else(|| name.strip_prefix("keo "));
    let Some((_, key)) = PET_CANDIES.iter().find(|&&(flavor_name, _)| flavor == Some(flavor_name)) else {
        return false;
    };
    if PET_CANDIES.iter().any(|&(_, key)| profile.options.contains_key(key)) {
        profile.enabled(key)
    } else {
        named(item, legacy_names)
    }
}

fn delay(profile: &CauHinhFarm, key: &str, default: u64, now: Instant) -> Instant {
    now + Duration::from_millis(profile.number(key, default).clamp(500, 60_000))
}

fn perform(canvas: &mut KhungGame, action: ThaoTacTab) {
    canvas.game.apply_tab_action(action, Some(&canvas.session), &mut canvas.is_touch);
}

fn find_skill_plan(game: &ManChoi, profile: &CauHinhFarm) -> Option<(i8, i8, i16, i32)> {
    let mut slots = [0; 2];
    for skill in game.skills.skills.iter().filter(|skill| skill.id > 0) {
        let branch = usize::from(skill.type_paint != 0);
        let label = ["left", "right"][branch];
        slots[branch] += 1;
        let Ok(id) = i8::try_from(skill.id) else { continue };
        if slots[branch] > 10 { continue; }
        let level = game.skills.learned_level(skill.id);
        let target = profile.number(&format!("skill_{label}_{}", slots[branch]), 0).min(10) as i32;
        let available = skill.levels.iter().skip(level.max(0) as usize)
            .take_while(|next| next.lv_re <= game.player.main.lv).count() as i32;
        let limit = available.min(i32::from(game.point_limit(1, id)));
        let count = (target - level).clamp(0, limit) as i16;
        if count > 0 { return Some((1, id, count, level)); }
    }
    None
}

fn assign_hotkeys(canvas: &mut KhungGame) {
    let skills = &mut canvas.game.skills;
    if skills.skills.is_empty() {
        return;
    }

    let mut available = vec![0];
    available.extend(skills.skills.iter()
        .filter(|skill| skill.id > 0 && skills.can_assign_skill(skill.id))
        .filter_map(|skill| i16::try_from(skill.id).ok()));
    available.sort_unstable();
    available.dedup();

    let mut desired = [PhimTat::default(); 5];
    // Keep the center action usable even when the character has fewer than three skills.
    let start = 3_usize.saturating_sub(available.len());
    for (key, id) in desired[start..].iter_mut().zip(available) {
        key.set_hotkey(id, HOTKEY_SKILL, 0);
    }

    let mut changed = false;
    for tab in &mut skills.hotkeys {
        for (key, desired) in tab.iter_mut().zip(desired) {
            if (key.kind, key.id, key.type_potion) != (desired.kind, desired.id, desired.type_potion) {
                *key = desired;
                changed = true;
            }
        }
    }
    if changed { canvas.save_hotkey_assignment(); }
}
