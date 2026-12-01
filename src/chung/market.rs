use crate::fold_vietnamese as fold_text;
use crate::managed::CauHinhFarm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const ENABLED: &str = "market_enabled";
pub const VENUE: &str = "market_venue";
pub const RESTOCK: &str = "market_restock";
pub const RESTOCK_REMAINING: &str = "market_restock_remaining";
pub const CLEARANCE: &str = "market_clearance";
pub const STORE_NAME: &str = "market_store_name";
pub const BUYER_NAME: &str = "market_buyer_name";
pub const DEFAULT_STORE_NAME: &str = "KhuMuaBan";
pub const NAME_LIMIT: usize = 80;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum NoiBan {
    Equipment,
    Materials,
}

pub struct TruongNoiBan {
    pub stock: &'static str,
    pub area: &'static str,
    pub x: &'static str,
    pub y: &'static str,
    pub find_spot: &'static str,
}

impl NoiBan {
    pub const LABELS: [&str; 2] = ["Khu mua bán - Trang bị", "Chợ nguyên liệu"];

    pub fn from_profile(profile: &CauHinhFarm) -> Self {
        if profile.number(VENUE, 0) == 1 {
            Self::Materials
        } else {
            Self::Equipment
        }
    }

    pub fn map(self) -> i16 {
        match self {
            Self::Equipment => 82,
            Self::Materials => 136,
        }
    }

    pub fn category(self) -> i8 {
        match self {
            Self::Equipment => 3,
            Self::Materials => 7,
        }
    }

    pub fn capacity(self) -> usize {
        match self {
            Self::Equipment => 12,
            Self::Materials => 10,
        }
    }

    pub fn restock_remaining(self, profile: &CauHinhFarm) -> usize {
        profile
            .number(RESTOCK_REMAINING, 0)
            .min(self.capacity() as u64 - 1) as usize
    }

    pub fn fields(self) -> TruongNoiBan {
        match self {
            Self::Equipment => TruongNoiBan {
                stock: "market_stock",
                area: "market_area",
                x: "market_x",
                y: "market_y",
                find_spot: "market_find_spot",
            },
            Self::Materials => TruongNoiBan {
                stock: "market_material_stock",
                area: "market_material_area",
                x: "market_material_x",
                y: "market_material_y",
                find_spot: "market_material_find_spot",
            },
        }
    }
}

pub enum TenMon<'a> {
    Id(i16),
    Name(&'a str),
}

pub struct MonTreo<'a> {
    pub item: TenMon<'a>,
    pub label: Option<&'a str>,
    pub price: i32,
    pub quantity: i16,
    pub tier: Option<i8>,
    pub color: Option<i8>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MonTrongTui {
    pub id: i16,
    pub category: i8,
    pub name: String,
    pub quantity: i16,
    pub tier: i8,
    pub color: i8,
    pub locked: bool,
}

pub type KhoaMon = (i8, i16);

impl MonTrongTui {
    pub fn key(&self) -> KhoaMon {
        (self.category, self.id)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum TrangThaiHang {
    Listed,
    Removed,
    Sold,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct HangGiuCho {
    pub item: MonTrongTui,
    pub state: TrangThaiHang,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct AnhTuiDo {
    pub items: Vec<MonTrongTui>,
    pub reserved: Vec<HangGiuCho>,
    pub tickets: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation_items: Vec<MonTuDong>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct QuyTacVatPham {
    pub name: String,
    pub category: i8,
    pub level: i16,
    pub color: i8,
    pub tier: i8,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MonTuDong {
    pub rule: QuyTacVatPham,
    pub quantity: i32,
    pub usable: bool,
    pub discardable: bool,
}

#[derive(Deserialize, Serialize)]
pub struct PhanHoiHanhTrang {
    pub version: u32,
    pub inventory_request: u64,
    pub inventory: Result<AnhTuiDo, String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct LanBan {
    pub venue: NoiBan,
    pub name: String,
    pub quantity: i16,
    pub gold: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct LichSuBan {
    pub gold: i64,
    pub lots: u64,
    pub recent: Vec<LanBan>,
}

impl LichSuBan {
    pub const LIMIT: usize = 50;

    pub fn record(&mut self, sale: LanBan) {
        self.gold += i64::from(sale.gold);
        self.lots += 1;
        self.recent.insert(0, sale);
        self.recent.truncate(Self::LIMIT);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KetLuan {
    Ready,
    Queued,
    Listed,
    Removed,
    Sold,
    Missing,
    Locked,
    Ambiguous,
    Duplicate,
    Insufficient,
}

#[derive(Debug)]
pub struct MonDaDuyet<'a> {
    pub verdict: KetLuan,
    pub item: Option<&'a MonTrongTui>,
}

pub fn review_listings<'a>(
    venue: NoiBan,
    rows: &[MonTreo<'_>],
    snapshot: &'a AnhTuiDo,
) -> Vec<MonDaDuyet<'a>> {
    let reserved = snapshot
        .reserved
        .iter()
        .filter(|stock| stock.item.category == venue.category());
    let mut free = venue.capacity().saturating_sub(
        reserved
            .clone()
            .filter(|stock| stock.state == TrangThaiHang::Listed)
            .count(),
    );
    let reserved_keys: BTreeSet<_> = reserved.clone().map(|stock| stock.item.key()).collect();
    let items: Vec<_> = reserved
        .map(|stock| (&stock.item, Some(stock.state)))
        .chain(
            snapshot
                .items
                .iter()
                .filter(|item| {
                    item.category == venue.category() && !reserved_keys.contains(&item.key())
                })
                .map(|item| (item, None)),
        )
        .map(|(item, state)| (item, state, fold_text(&item_label(&item.name))))
        .collect();
    let mut used = BTreeSet::new();
    rows.iter()
        .map(|row| {
            let label = row.label.map(fold_text);
            let mut candidates = items.iter().filter(|(item, _, name)| {
                row.tier.is_none_or(|tier| tier == item.tier)
                    && row.color.is_none_or(|color| color == item.color)
                    && label.as_ref().is_none_or(|label| label == name)
            });
            let match_item = match row.item {
                TenMon::Id(id) => unique(candidates.filter(|(item, _, _)| item.id == id)),
                TenMon::Name(name) => {
                    let name = fold_text(name);
                    let exact = unique(
                        candidates
                            .clone()
                            .filter(|(_, _, candidate)| *candidate == name),
                    );
                    if matches!(exact, Err(KetLuan::Missing)) && !name.is_empty() {
                        unique(candidates.by_ref().filter(|(_, _, candidate)| {
                            !candidate.is_empty()
                                && (candidate.contains(&name) || name.contains(candidate))
                        }))
                    } else {
                        exact
                    }
                }
            };
            let (item, state, _) = match match_item {
                Ok(item) => item,
                Err(verdict) => {
                    return MonDaDuyet {
                        verdict,
                        item: None,
                    }
                }
            };
            let verdict = match state {
                _ if used.contains(&item.key()) => KetLuan::Duplicate,
                Some(TrangThaiHang::Listed) => KetLuan::Listed,
                Some(TrangThaiHang::Removed) => KetLuan::Removed,
                Some(TrangThaiHang::Sold) => KetLuan::Sold,
                None if item.locked => KetLuan::Locked,
                None if row.quantity > item.quantity => KetLuan::Insufficient,
                None if free == 0 => KetLuan::Queued,
                None => {
                    free -= 1;
                    KetLuan::Ready
                }
            };
            if !matches!(verdict, KetLuan::Locked | KetLuan::Insufficient) {
                used.insert(item.key());
            }
            MonDaDuyet {
                verdict,
                item: Some(item),
            }
        })
        .collect()
}

fn unique<T>(mut matches: impl Iterator<Item = T>) -> Result<T, KetLuan> {
    let item = matches.next().ok_or(KetLuan::Missing)?;
    if matches.next().is_some() {
        Err(KetLuan::Ambiguous)
    } else {
        Ok(item)
    }
}

pub fn saved_name<'a>(profile: &'a CauHinhFarm, key: &str) -> &'a str {
    profile.text(key).unwrap_or_default().trim()
}

pub fn valid_name(name: &str) -> bool {
    name.chars().count() <= NAME_LIMIT && !name.chars().any(char::is_control)
}

pub fn item_label(name: &str) -> String {
    name.trim()
        .replace(['|', '\r', '\n'], " ")
        .chars()
        .take(NAME_LIMIT)
        .collect()
}

pub fn parse_price(text: &str) -> Option<i32> {
    text.replace(['.', ',', ' ', '_'], "")
        .parse::<i32>()
        .ok()
        .filter(|n| *n > 0)
}

pub fn parse_listings(venue: NoiBan, text: &str) -> Result<Vec<MonTreo<'_>>, String> {
    if text.lines().count() > 200 {
        return Err("Danh sách tối đa 200 dòng.".into());
    }
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            parse_listing(venue, line)
                .map_err(|error| format!("Dòng {} chưa hợp lệ. {error}", index + 1))
        })
        .collect()
}

pub fn parse_listing(venue: NoiBan, line: &str) -> Result<MonTreo<'_>, &'static str> {
    let fields: Vec<_> = line.split('|').map(str::trim).collect();
    let optional_field = |index: usize| {
        fields
            .get(index)
            .copied()
            .filter(|s| !s.is_empty() && *s != "-")
    };
    if fields[0].is_empty() || fields[0].chars().count() > 80 {
        return Err("Nhập ID hoặc tên vật phẩm hợp lệ.");
    }
    match venue {
        NoiBan::Equipment if (2..=5).contains(&fields.len()) => {
            let id = fields[0].strip_prefix('#').or_else(|| {
                fields[0]
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then_some(fields[0])
            });
            let item = if let Some(id) = id {
                TenMon::Id(id.parse().map_err(|_| "ID trang bị ngoài phạm vi.")?)
            } else {
                TenMon::Name(fields[0])
            };
            let price = parse_price(fields[1]).ok_or("Giá bán phải là số nguyên dương.")?;
            let tier = optional_field(2)
                .map(|value| {
                    value
                        .trim_start_matches('+')
                        .parse::<i8>()
                        .ok()
                        .filter(|n| (0..=15).contains(n))
                        .ok_or("Cấp cường hóa phải từ 0 đến 15.")
                })
                .transpose()?;
            let color = optional_field(3)
                .map(|value| match value.to_lowercase().as_str() {
                    "0" | "trắng" | "trang" => Ok(0),
                    "1" | "xanh" => Ok(1),
                    "2" | "vàng" | "vang" => Ok(2),
                    "3" | "tím" | "tim" => Ok(3),
                    "4" | "cam" => Ok(4),
                    _ => Err("Màu phải là Trắng, Xanh, Vàng, Tím hoặc Cam."),
                })
                .transpose()?;
            Ok(MonTreo {
                item,
                label: optional_field(4),
                price,
                quantity: 1,
                tier,
                color,
            })
        }
        NoiBan::Materials
            if fields.len() == 3 || fields.len() == 4 && fields[0].starts_with('#') =>
        {
            let item = if fields.len() == 4 {
                let id = fields[0][1..]
                    .parse()
                    .map_err(|_| "ID nguyên liệu ngoài phạm vi.")?;
                TenMon::Id(id)
            } else {
                TenMon::Name(fields[0])
            };
            let quantity = parse_price(fields[1])
                .and_then(|n| i16::try_from(n).ok())
                .ok_or("Số lượng phải từ 1 đến 32767.")?;
            let price = parse_price(fields[2]).ok_or("Giá bán phải là số nguyên dương.")?;
            Ok(MonTreo {
                item,
                label: optional_field(3),
                price,
                quantity,
                tier: None,
                color: None,
            })
        }
        NoiBan::Equipment => Err("Dùng mẫu ID hoặc Tên|Giá|Cấp|Màu."),
        NoiBan::Materials => Err("Dùng mẫu Tên|Số lượng|Giá."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_preview_resolves_rows_in_queue_order_and_reports_why_they_wait() {
        let material = |id, name: &str, quantity, locked| MonTrongTui {
            id,
            category: 7,
            name: name.into(),
            quantity,
            tier: 0,
            color: 0,
            locked,
        };
        let mut snapshot = AnhTuiDo {
            items: (1..=11)
                .map(|id| material(id, &format!("Món {id}"), 5, false))
                .collect(),
            ..Default::default()
        };
        snapshot.items.extend([
            material(12, "Giữ lại", 5, true),
            material(13, "Cùng tên", 9, false),
            material(14, "Cùng tên", 9, false),
        ]);
        snapshot.reserved.extend([
            HangGiuCho {
                item: material(1, "Món 1", 5, false),
                state: TrangThaiHang::Listed,
            },
            HangGiuCho {
                item: material(98, "Đã bán", 4, false),
                state: TrangThaiHang::Sold,
            },
            HangGiuCho {
                item: material(99, "Rời gian", 3, false),
                state: TrangThaiHang::Removed,
            },
        ]);
        let mut stock = "#1|3|100|Món 1\n#12|3|100|Giữ lại\nCùng tên|1|100\n#2|7|100|Món 2\n#2|3|100|Sai tên\n#98|4|100|Đã bán\n#99|3|100|Rời gian\n".to_owned();
        for id in 2..=11 {
            stock.push_str(&format!("#{id}|4|5.000|Món {id}\n"));
        }
        stock.push_str("#2|4|100|Món 2");
        let rows = parse_listings(NoiBan::Materials, &stock).unwrap();
        let preview = review_listings(NoiBan::Materials, &rows, &snapshot);
        let verdicts: Vec<_> = preview.iter().map(|row| row.verdict).collect();
        assert_eq!(
            &verdicts[..7],
            &[
                KetLuan::Listed,
                KetLuan::Locked,
                KetLuan::Ambiguous,
                KetLuan::Insufficient,
                KetLuan::Missing,
                KetLuan::Sold,
                KetLuan::Removed
            ]
        );
        assert_eq!(&verdicts[7..16], &[KetLuan::Ready; 9]);
        assert_eq!(&verdicts[16..], &[KetLuan::Queued, KetLuan::Duplicate]);
        assert_eq!(
            (
                preview[3].item.unwrap().quantity,
                rows[7].quantity,
                rows[7].price
            ),
            (5, 4, 5000)
        );
    }
}
