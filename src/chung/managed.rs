use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::proxy::MayChuProxy;

pub const VERSION: u32 = 1;
pub const BATTLE_REGISTRATION_FEE: i32 = 10;
pub const BATTLE_ENABLED: &str = "vip_Chiến Trường";
pub const BATTLE_HOUSE: &str = "battle_attack_house";
pub const BATTLE_XA_NU: &str = "battle_prioritize_xa_nu";
pub const BATTLE_RANGE: &str = "battle_attack_range";
pub const BATTLE_ZONE_MODE: &str = "battle_zone_mode";
pub const BATTLE_ZONE: &str = "battle_zone";
pub const BATTLE_MATERIALS: [&str; 20] = [
    "Da rắn", "Mặt nạ quỷ", "Mỏ đại bàng", "Đuôi rắn", "Đá nham thạch",
    "Bọ pha lê", "Hắc san hô", "Chân rồng", "Cánh chim", "Chân kì đà",
    "Đuôi thằn lằn", "Mặt nạ hiệp sĩ", "Lông thỏ trắng", "Vuốt sói", "Vỏ cây",
    "Chân gấu", "Tay gấu", "Cánh dơi", "Vảy rồng", "Xương rồng",
];
pub const SHOW_WINDOW_ON_CAPTCHA: &str = "show_window_on_captcha";
pub const DEFAULT_LEVEL_FARM_ROUTE: &str = include_str!("farm_routes.txt");
pub const FARM_RANGED_DISTANCE: i32 = 1_000;
pub const FARM_DISCIPLE: &str = "farm_disciple";
pub const TRADE_ENABLED: &str = "vip_Buôn";
pub const TRADE_REVIVE_MODE: &str = "trade_revive_mode";
pub const TRADE_REVIVE_MAX_SECONDS: i32 = 3_600;
pub const MINE_DESTINATION: &str = "mine_destination";
pub const FARM_MINES: [(i16, &str); 4] = [
    (88, "Hang động"),
    (89, "Đồi cát"),
    (90, "Thảo nguyên"),
    (91, "Đồi cỏ"),
];
pub const LEVEL_HOLD: &str = "level_hold";
pub const MAX_LEVEL: u16 = i16::MAX as u16;
pub const MAX_EXP_TENTHS: u16 = 1_000;
pub const AUTO_CREATE_CHARACTER: &str = "auto_create_character";
pub const NEW_CHARACTER_NAME: &str = "new_character_name";
pub const NEW_CHARACTER_CLASS: &str = "new_character_class";
pub const ATTENDANCE_LOG_FILE: &str = "attendance.jsonl";
pub const CHARACTER_CLASSES: [&str; 4] = ["Chiến Binh", "Sát thủ", "Pháp Sư", "Xạ Thủ"];
pub const FARM_MOUNTS: [&str; 8] = [
    "Ngựa trắng", "Ngựa nâu", "Ngựa đen", "Ngựa xích thố", "Heo rừng", "Hỏa kỳ lân", "Sói xám", "Khác",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HoiSinhBuon {
    Home = 1,
    Gems = 2,
    Item = 3,
}

impl HoiSinhBuon {
    pub fn seconds_key(self) -> Option<&'static str> {
        match self {
            Self::Home => None,
            Self::Gems => Some("trade_revive_gems_seconds"),
            Self::Item => Some("trade_revive_item_seconds"),
        }
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct CauHinhFarm {
    pub attack: bool,
    pub attack_range: u16,
    pub heal: bool,
    pub hp: u8,
    pub mp: u8,
    pub loot: bool,
    pub loot_color: i8,
    pub buffs: [bool; 3],
    pub options: BTreeMap<String, Value>,
}

impl Default for CauHinhFarm {
    fn default() -> Self {
        Self {
            attack: false,
            attack_range: 180,
            heal: false,
            hp: 50,
            mp: 50,
            loot: false,
            loot_color: 0,
            buffs: [false; 3],
            options: BTreeMap::new(),
        }
    }
}

impl CauHinhFarm {
    pub fn trade_revival(&self) -> Option<HoiSinhBuon> {
        match self.number(TRADE_REVIVE_MODE, 0) {
            1 => Some(HoiSinhBuon::Home),
            2 => Some(HoiSinhBuon::Gems),
            3 => Some(HoiSinhBuon::Item),
            _ => None,
        }
    }

    pub fn trade_revive_seconds(&self, mode: HoiSinhBuon) -> u64 {
        let Some(key) = mode.seconds_key() else { return 0; };
        // Per-mode delays inherit the previous shared value until edited.
        let preset = match self.number("trade_revive", 0) {
            1 => 5,
            2 => 10,
            _ => 1,
        };
        self.number(key, self.number("trade_revive_seconds", preset))
            .clamp(1, TRADE_REVIVE_MAX_SECONDS as u64)
    }

    pub fn farms_as_disciple(&self) -> bool {
        self.attack && self.enabled(FARM_DISCIPLE) && matches!(self.number("farm_mode", 0), 0 | 1)
    }

    pub fn new_character_name(&self) -> Option<&str> {
        self.text(NEW_CHARACTER_NAME).map(str::trim).filter(|name| valid_character_name(name))
    }

    pub fn level_hold(&self) -> GiuCap {
        self.options.get(LEVEL_HOLD)
            .and_then(|value| GiuCap::deserialize(value).ok())
            .filter(|hold| hold.level <= MAX_LEVEL && hold.exp_tenths <= MAX_EXP_TENTHS)
            .unwrap_or_default()
    }

    pub fn effective_attack_range(&self) -> i32 {
        if self.enabled("ranged_attack") { FARM_RANGED_DISTANCE } else { i32::from(self.attack_range.clamp(30, 500)) }
    }

    pub fn battle_registration_minute(&self) -> Option<u16> {
        let value = self.text("battle_hour").map(str::trim).filter(|value| !value.is_empty()).unwrap_or("20:45");
        parse_battle_time(value)
    }

    pub fn battle_day_allowed(&self, weekday: u64) -> bool {
        if !(1..=7).contains(&weekday) { return false; }
        match self.options.get("battle_days") {
            None => matches!(weekday, 2 | 4 | 6),
            Some(Value::Array(days)) => days.iter().any(|day| day.as_u64() == Some(weekday)),
            Some(Value::String(mask)) if mask.len() == 7 && mask.bytes().all(|b| matches!(b, b'0' | b'1')) => {
                mask.as_bytes()[weekday as usize - 1] == b'1'
            }
            _ => false,
        }
    }

    pub fn enabled(&self, key: &str) -> bool {
        self.options.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn show_window_on_captcha(&self) -> bool {
        self.options
            .get(SHOW_WINDOW_ON_CAPTCHA)
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    pub fn number(&self, key: &str, default: u64) -> u64 {
        self.options.get(key).and_then(Value::as_u64).unwrap_or(default)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(Value::as_str)
    }

    pub fn inventory_rules(&self, key: &str) -> Vec<crate::market::QuyTacVatPham> {
        self.options.get(key)
            .and_then(|value| Vec::deserialize(value).ok())
            .unwrap_or_default()
    }

    pub fn level_route(&self) -> &str {
        self.text("route").unwrap_or(DEFAULT_LEVEL_FARM_ROUTE)
    }

    pub fn fixed_farm_area(&self) -> Option<i8> {
        let area = self.number("zone_fixed", 0);
        (1..=127).contains(&area).then(|| (area - 1) as i8)
    }

    pub fn farm_zone_choice(&self) -> usize {
        self.options.get("zone_choice").and_then(Value::as_u64)
            .filter(|&choice| choice <= 2).map(|choice| choice as usize)
            .unwrap_or_else(|| {
                if self.fixed_farm_area().is_some() { 2 } else { self.number("zone_mode", 0).min(1) as usize }
            })
    }

    pub fn zone2_limit(&self) -> u16 {
        self.number("zone2_count", 1).clamp(1, 99) as u16
    }

    pub fn avoided_farm_areas(&self) -> BTreeSet<i8> {
        self.text("zone_avoid").unwrap_or_default()
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
            .filter_map(|part| part.parse::<u8>().ok())
            .filter(|area| (1..=127).contains(area))
            .map(|area| (area - 1) as i8)
            .collect()
    }

    pub fn mount_choice(&self) -> usize {
        let custom = FARM_MOUNTS.len() - 1;
        self.number("mount_kind", custom as u64).min(custom as u64) as usize
    }

    pub fn mine_choice(&self) -> usize {
        self.options.get(MINE_DESTINATION).and_then(Value::as_i64)
            .and_then(mine_choice_from_id)
            .or_else(|| self.saved_mine_choice())
            .unwrap_or_default()
    }

    pub fn saved_mine_choice(&self) -> Option<usize> {
        if let Some(id) = self.options.get("mine_map_id").and_then(Value::as_i64).filter(|&id| id >= 0) {
            return mine_choice_from_id(id);
        }
        let (name, _) = self.text("mine_position")?.split_once('|')?;
        let name = crate::fold_vietnamese(name);
        if let Some(id) = name.strip_prefix("map ").and_then(|id| id.parse().ok()) {
            return mine_choice_from_id(id);
        }
        // Older saves without an ID used the Khu prefix for the ticketed Đồi Cát.
        if name == "doi cat" { return None; }
        let name = name.strip_prefix("khu ").unwrap_or(&name);
        FARM_MINES.iter().position(|&(_, label)| crate::fold_vietnamese(label) == name)
    }

    pub fn potential_stat_index(&self) -> usize {
        self.options.get("potential_stat").and_then(Value::as_u64)
            .filter(|&index| index < 4).map(|index| index as usize)
            .unwrap_or_else(|| {
                ["spi", "str", "vit", "dex"].iter().enumerate()
                    .filter_map(|(index, key)| {
                        let value = self.options.get(*key)?.as_i64()?;
                        (value > 0).then_some((index, value))
                    })
                    .max_by_key(|&(_, value)| value).map_or(0, |(index, _)| index)
            })
    }
}

fn mine_choice_from_id(id: i64) -> Option<usize> {
    FARM_MINES.iter().position(|&(map, _)| i64::from(map) == id)
}

pub fn valid_character_name(name: &str) -> bool {
    (6..=12).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[derive(Clone, Deserialize, Serialize)]
pub struct DongDiemDanh {
    pub day: u32,
    pub minute: u16,
    pub character: String,
    pub result: String,
    pub rank: Option<i32>,
}

pub fn parse_battle_time(value: &str) -> Option<u16> {
    let value: String = value.chars().filter(|ch| !ch.is_whitespace() && *ch != '_').collect();
    if !value.is_ascii() { return None; }
    let (hour, minute) = if let Some((hour, minute)) = value.split_once(':') {
        (hour.parse::<u16>().ok()?, minute.parse::<u16>().ok()?)
    } else if value.len() <= 2 {
        (value.parse::<u16>().ok()?, 0)
    } else if value.len() == 4 {
        (value[..2].parse::<u16>().ok()?, value[2..].parse::<u16>().ok()?)
    } else { return None; };
    (hour < 24 && minute < 60).then(|| hour * 60 + minute)
}

#[derive(Clone, Deserialize, Serialize)]
pub struct CauHinhMoGame {
    pub version: u32,
    pub username: String,
    pub password: String,
    pub server: String,
    pub slot: u8,
    pub proxy: Option<MayChuProxy>,
    pub hidden: bool,
    pub compact: bool,
    #[serde(default)]
    pub black: bool,
    pub width: u32,
    pub height: u32,
    pub farm: CauHinhFarm,
}

#[derive(Deserialize, Serialize)]
pub enum LenhClient {
    Apply(Box<CauHinhFarm>),
    MoveToMap(String),
    ScanMarketInventory(u64),
    InviteMarketBuyer,
    Stop,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum TrangThaiPhien {
    Opening,
    LoggingIn,
    Selecting,
    Entering,
    Online,
    Reconnecting,
    NeedsAttention,
    LevelHeld,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum TacVuDangChay {
    Farm,
    DiscipleFarm,
    BossHunt,
    Battlefield,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum LoiKetNoi {
    InvalidCredentials,
    LoginRejected,
    ServerConnection,
    ProxyUnavailable,
    ProxyAuthentication,
    ProxyDestination,
}

impl LoiKetNoi {
    pub fn login_rejection(message: &str) -> Self {
        let normalized = crate::fold_vietnamese(message);
        let normalized = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
        if [
            "tai khoan hoac mat khau khong hop le",
            "tai khoan hoac mat khau khong dung",
            "sai tai khoan hoac mat khau",
            "mat khau khong chinh xac",
            "mat khau khong dung",
            "sai mat khau",
            "tai khoan khong ton tai",
            "invalid username or password",
            "incorrect password",
            "invalid credentials",
        ].iter().any(|phrase| normalized.contains(phrase)) {
            Self::InvalidCredentials
        } else {
            Self::LoginRejected
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GiuCap {
    pub enabled: bool,
    pub level: u16,
    pub exp_tenths: u16,
}

impl Default for GiuCap {
    fn default() -> Self {
        Self { enabled: false, level: 0, exp_tenths: 990 }
    }
}

impl GiuCap {
    pub fn reached(self, level: u16, exp_tenths: Option<u16>) -> bool {
        self.enabled && self.level > 0 && (level > self.level
            || (level == self.level && (self.exp_tenths == 0
                || exp_tenths.is_some_and(|exp| exp >= self.exp_tenths))))
    }
}

pub fn format_exp(exp_tenths: u16) -> String {
    format!("{},{}%", exp_tenths / 10, exp_tenths % 10)
}

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct NhanVat {
    pub name: String,
    pub level: i32,
    #[serde(default)]
    pub exp_tenths: Option<u16>,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub gold: i64,
    pub gems: i32,
    #[serde(default)]
    pub wallet_ready: bool,
    pub map: String,
    #[serde(default)]
    pub map_id: Option<i16>,
    #[serde(default)]
    pub map_exits: Vec<String>,
    #[serde(default)]
    pub area: Option<u8>,
    #[serde(default)]
    pub zone2_entered: u16,
    #[serde(default)]
    pub dungeon_entered: u16,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BaoCao {
    pub version: u32,
    pub phase: TrangThaiPhien,
    pub detail: String,
    pub character: Option<NhanVat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<TacVuDangChay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_problem: Option<LoiKetNoi>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proxy_connected: bool,
    #[serde(default)]
    pub captcha_pending: bool,
    #[serde(default)]
    pub battlefield_verification_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_sales: Option<crate::market::LichSuBan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss_schedule: Option<crate::boss::LichBoss>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhance_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lottery_status: Option<String>,
}

pub fn write_line(mut output: impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut output, value)?;
    output.write_all(b"\n")?;
    output.flush()
}

#[cfg(test)]
mod battle_schedule_tests {
    use super::*;

    #[test]
    fn battle_time_accepts_the_pasted_formats_and_rejects_invalid_hours() {
        for (text, minute) in [("20:45", 1245), ("2045", 1245), ("21", 1260), (" 2_1 : 3_0 ", 1290)] {
            assert_eq!(parse_battle_time(text), Some(minute));
        }
        for text in ["", ":", "24:00", "2360", "21:30:00", "213", "á234", "abc"] {
            assert_eq!(parse_battle_time(text), None, "{text}");
        }
        assert_eq!(CauHinhFarm::default().battle_registration_minute(), Some(1245));
    }

    #[test]
    fn battle_days_support_both_masks_and_account_arrays_without_defaulting_invalid_days() {
        let mut profile = CauHinhFarm::default();
        for day in 0..=8 { assert_eq!(profile.battle_day_allowed(day), matches!(day, 2 | 4 | 6)); }
        profile.options.insert("battle_days".into(), "0101010".into());
        for day in 1..=7 { assert_eq!(profile.battle_day_allowed(day), matches!(day, 2 | 4 | 6)); }
        profile.options.insert("battle_days".into(), serde_json::json!([1, 7]));
        for day in 1..=7 { assert_eq!(profile.battle_day_allowed(day), matches!(day, 1 | 7)); }
        for invalid in [serde_json::json!([]), "badmask".into(), true.into()] {
            profile.options.insert("battle_days".into(), invalid);
            assert!((1..=7).all(|day| !profile.battle_day_allowed(day)));
        }
    }
}
pub const LOTTERY_NORMAL_REWARDS: [&str; 6] = [
    "Đá ba màu", "Trứng Sói Ngàn Năm", "Cánh thiên thanh thời trang",
    "Cánh ngũ sắc thời trang", "Cánh hỏa tinh thời trang", "Cánh cầu vồng thời trang",
];
pub const LOTTERY_EVENT_REWARDS: [&str; 4] = [
    "Bong bóng heo vĩnh viễn", "Mặt nạ Cáo", "Mặt nạ Thỏ", "Thẻ kim cương",
];

pub fn lottery_reward_index(rewards: &[&str], name: &str) -> Option<usize> {
    let name = crate::fold_vietnamese(name);
    let name = name.trim_end_matches(" thoi trang");
    rewards.iter().position(|reward| {
        crate::fold_vietnamese(reward).trim_end_matches(" thoi trang") == name
    })
}

/// Recognizes the account-scoped inventory ID, optionally bound to its name.
/// Existing files can also contain a bare ID or a plain equipment name.
pub fn forge_queue_entry(entry: &str) -> (Option<i16>, &str) {
    let entry = entry.trim();
    if let Some((id, name)) = entry.split_once('|') {
        if let Ok(id) = id.trim().parse() {
            return (Some(id), name.trim());
        }
    }
    match entry.parse() {
        Ok(id) => (Some(id), ""),
        Err(_) => (None, entry),
    }
}

pub fn forge_item_name(name: &str) -> String {
    crate::fold_vietnamese(&name.replace(['\n', '\r', '|'], " "))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

