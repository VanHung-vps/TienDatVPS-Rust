use serde::{Deserialize, Serialize};

use crate::{fold_vietnamese, managed::CauHinhFarm};

pub const DOUBAR_BOSSES: [&str; 11] = [
    "Dê Bạc",
    "Dê Vàng",
    "Xà nữ",
    "Quỷ đầu bò",
    "Kỵ sĩ địa ngục",
    "Nhện chúa",
    "Giant Skeleton",
    "Mèo mập",
    "Bọ cạp chúa",
    "Quỷ một mắt",
    "Phù thủy bóng đêm",
];

pub const MAIN: &str = "boss_main";
pub const DISCIPLE: &str = "boss_disciple";
pub const ZONES: std::ops::RangeInclusive<u8> = 1..=5;
pub const HUNT_ENABLED: &str = "vip_Săn Boss";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VaiTro {
    #[default]
    Main,
    Disciple,
}

impl VaiTro {
    pub const ALL: [Self; 2] = [Self::Main, Self::Disciple];

    pub fn from_player_name(name: &str) -> Option<Self> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        Some(if name.ends_with("_đt") || name.ends_with("_dt") {
            Self::Disciple
        } else {
            Self::Main
        })
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Main => MAIN,
            Self::Disciple => DISCIPLE,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Main => "Sư phụ",
            Self::Disciple => "Đệ tử",
        }
    }

    pub fn enabled(self, profile: &CauHinhFarm) -> bool {
        profile
            .options
            .get(self.key())
            .and_then(|value| value.as_bool())
            .unwrap_or(self == Self::Main)
    }

    pub fn selects_boss(self, profile: &CauHinhFarm, boss: usize) -> bool {
        self.enabled(profile) && selected(profile, self.key(), boss)
    }

    pub fn accepts(self, profile: &CauHinhFarm, boss: usize, zone: u8) -> bool {
        self.selects_boss(profile, boss)
            && ZONES.contains(&zone)
            && zone_selected(profile, self.key(), zone)
    }
}

pub fn selected(profile: &CauHinhFarm, role: &str, boss: usize) -> bool {
    profile
        .options
        .get(&format!("{role}_doubar_{boss}"))
        .and_then(|value| value.as_bool())
        .unwrap_or_else(|| profile.enabled(&format!("boss_doubar_{boss}")))
}

pub fn zone_selected(profile: &CauHinhFarm, role: &str, zone: u8) -> bool {
    profile
        .options
        .get(&format!("{role}_zone_{zone}"))
        .and_then(|value| value.as_bool())
        .or_else(|| {
            profile
                .options
                .get(&format!("boss_zone_{zone}"))
                .and_then(|value| value.as_bool())
        })
        .unwrap_or(true)
}

pub fn name_index(text: &str) -> Option<usize> {
    let text = fold_vietnamese(text);
    let name = text.strip_prefix("boss ").unwrap_or(&text);
    DOUBAR_BOSSES
        .iter()
        .position(|boss| fold_vietnamese(boss) == name)
        .or_else(|| (name == "ki si dia nguc").then_some(4))
}

pub fn fixed_map(boss: usize) -> Option<i16> {
    match boss {
        0 => Some(51),
        1 => Some(37),
        4 => Some(62),
        8 => Some(7),
        9 => Some(15),
        _ => None,
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct DongLichBoss {
    pub boss: usize,
    pub time: String,
    pub zone: u8,
    pub map: String,
}

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct LichBoss {
    pub rows: Vec<DongLichBoss>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone_checks: Vec<KiemTraKhuBoss>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct KiemTraKhuBoss {
    pub boss: usize,
    pub zone: u8,
    pub result: KetQuaDoBoss,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum KetQuaDoBoss {
    Alive,
    Defeated,
    NotSeen,
}

impl KetQuaDoBoss {
    pub fn label(self) -> &'static str {
        match self {
            Self::Alive => "Còn sống",
            Self::Defeated => "Đã chết",
            Self::NotSeen => "Chưa thấy",
        }
    }
}

pub fn parse_row(label: &str) -> Option<DongLichBoss> {
    let (name, detail) = label.split_once(':')?;
    let boss = name_index(name)?;
    let (clock, location) = detail.split_once('.')?;
    let (hour, rest) = clock.trim().split_once(':')?;
    let (minute, second) = rest.split_once(':')?;
    let (hour, minute, second) = (
        clock_part(hour, 24)?,
        clock_part(minute, 60)?,
        clock_part(second, 60)?,
    );
    let zone_position = location.rfind(['K', 'k'])?;
    let (map, zone) = location.split_at(zone_position);
    if !map.ends_with(char::is_whitespace) || map.trim().is_empty() || map.len() > 160 {
        return None;
    }
    let zone: u8 = zone[1..].trim().parse().ok()?;
    (1..=6).contains(&zone).then(|| DongLichBoss {
        boss,
        time: format!("{hour:02}:{minute:02}:{second:02}"),
        zone,
        map: map.trim().to_owned(),
    })
}

fn clock_part(text: &str, limit: u8) -> Option<u8> {
    if text.len() > 2 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value = text.parse().ok()?;
    (value < limit).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubar_rows_accept_server_clock_format_and_reject_invalid_rows() {
        assert_eq!(
            parse_row("Kị sĩ địa ngục: 9:05:2. Lâu đài bóng tối K 3"),
            Some(DongLichBoss {
                boss: 4,
                time: "09:05:02".into(),
                zone: 3,
                map: "Lâu đài bóng tối".into()
            })
        );
        for label in [
            "Dê Bạc",
            "Dê Bạc: 24:01:12. Map K1",
            "Dê Bạc: 10:60:12. Map K1",
            "Dê Bạc: 10:01:12. Map K8",
            "Boss khác: 10:01:12. Map K1",
        ] {
            assert_eq!(parse_row(label), None, "{label}");
        }
    }
}
