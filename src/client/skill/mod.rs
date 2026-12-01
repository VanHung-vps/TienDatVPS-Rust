pub(crate) mod monster;
use std::collections::HashMap;

use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::item::{MauThuocTinh, ChiTietThuocTinh, VatPham};
use crate::model::av_main::TaiNguyenGiaoDien;
use crate::model::cres;
use crate::net::phase3_service::load_rms_image;

pub const SKILL_ACTIVE: i8 = 0;
pub const SKILL_BUFF: i8 = 1;
pub const SKILL_PASSIVE: i8 = 2;

pub const BUFF_ALL: i8 = 0;
pub const BUFF_ME: i8 = 1;
pub const BUFF_TEAM: i8 = 2;
pub const BUFF_ENEMY: i8 = 3;

pub const HOTKEY_NULL: i8 = -1;
pub const HOTKEY_SKILL: i8 = 0;
pub const HOTKEY_POTION: i8 = 1;
pub const SERVER_HOTKEY_BYTES: usize = 3 * 5 * 4;

/// Exact table from `MainListSkill.mSkillAllClasses`
pub const M_SKILL_ALL_CLASSES: [&[i32]; 7] = [
    &[15, 23, 41, 21, 5, 42, 43, 42, 5, 0, 0, 0, 0, 45, 45, 0, 0, 54, 58, 64, 68],
    &[15, 44, 36, 22, 37, 27, 34, 27, 14, 0, 0, 0, 0, 45, 45, 0, 0, 55, 60, 65, 69],
    &[31, 46, 20, 39, 51, 6, 48, 47, 48, 0, 0, 0, 0, 45, 45, 0, 0, 56, 61, 62, 66],
    &[31, 19, 18, 24, 40, 49, 50, 52, 53, 0, 0, 0, 0, 45, 45, 0, 0, 57, 59, 63, 67],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 70, 70, 70, 70],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    &[45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45, 45],
];

/// Exact table from `MainListSkill.mBuffAllClasses`
pub const M_BUFF_ALL_CLASSES: [&[i32]; 7] = [
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 6, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 7, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 8, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 28, 29, 30, 31],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    &[10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10],
];

/// Exact ranges from `MainListSkill.mRange`
pub const M_RANGE: [i32; 70] = [
    200, 60, 200, 50, 200, 110, 110, 70, 100, 200, 200, 200, 200, 200, 110, 60, 30, 110,
    110, 110, 110, 110, 75, 60, 110, 100, 120, 110, 160, 140, 120, 70, 60, 100, 110, 50,
    60, 110, 110, 110, 110, 60, 110, 110, 60, 120, 110, 110, 110, 110, 110, 110, 110, 110,
    110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110, 110,
];

/// Exact plash animations from `MainListSkill.mPlash`
pub const M_PLASH: [i32; 70] = [
    0, 0, 0, 0, 0, 5, 7, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 16, 16, 1, 5, 1, 1, 11, 2, 5, 4,
    10, 7, 0, 0, 0, 12, 7, 14, 1, 5, 0, 5, 6, 1, 7, 7, 1, 9, 1, 7, 2, 13, 11, 5, 10, 10,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// Exact frame counts from `MainListSkill.mFramePlash`
pub const M_FRAME_PLASH: [i32; 70] = [
    5, 5, 5, 5, 5, 11, 15, 5, 5, 5, 5, 5, 5, 5, 15, 5, 5, 5, 9, 9, 9, 11, 9, 9, 11, 5, 5, 9,
    5, 5, 5, 5, 5, 5, 15, 5, 9, 11, 5, 11, 11, 9, 15, 15, 9, 5, 9, 15, 15, 11, 11, 11, 20, 20,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
];

pub fn m_effect_kill(skill_idx: i32) -> i32 {
    match skill_idx {
        5 => 11,
        6 => 12,
        14 => 20,
        15 => 21,
        18 => 22,
        19 => 23,
        20 => 25,
        21 => 26,
        22 => 27,
        23 => 28,
        24 => 31,
        27 => 34,
        31 => 38,
        34 => 40,
        35 => 38,
        36 => 46,
        37 => 47,
        39 => 49,
        40 => 51,
        41 => 52,
        42 => 53,
        43 => 54,
        44 => 55,
        45 => 57,
        46 => 59,
        47 => 60,
        48 => 61,
        49 => 62,
        50 => 82,
        51 => 64,
        52 => 65,
        53 => 66,
        54 => 110,
        55 => 112,
        56 => 109,
        57 => 111,
        58..=61 => 0,
        62 => 119,
        63 => 118,
        64 => 116,
        65 => 117,
        66 => 123,
        67 => 122,
        68 => 120,
        69 => 121,
        _ => 21,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PhimTat {
    pub id: i16,
    pub id_icon_potion: i16,
    pub kind: i8,
    pub type_potion: i8,
}

impl Default for PhimTat {
    fn default() -> Self {
        Self {
            id: 0,
            id_icon_potion: 0,
            kind: HOTKEY_NULL,
            type_potion: 0,
        }
    }
}

impl PhimTat {
    pub fn set_hotkey(&mut self, id: i16, kind: i8, type_potion: i8) {
        self.id = id;
        self.kind = kind;
        self.type_potion = type_potion;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HoiChieu {
    pub type_skill: i8,
    pub time_begin_ms: i64,
    pub value: i32,
    pub limit: i32,
    pub is_skill_attack: bool,
}

impl HoiChieu {
    pub fn start(&mut self, type_skill: i8, delay_ms: i32, now_ms: i64) {
        self.type_skill = type_skill;
        self.limit = delay_ms.max(1);
        self.value = delay_ms;
        self.time_begin_ms = now_ms;
    }

    pub fn update(&mut self, now_ms: i64) {
        if self.value > 0 {
            let elapsed = (now_ms - self.time_begin_ms).max(0) as i32;
            self.value = (self.limit - elapsed).max(0);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CapKyNang {
    pub mp_lost: i16,
    pub lv_re: i16,
    pub delay: i32,
    pub time_buff: i32,
    pub per_sub_eff: i8,
    pub time_sub_eff: i16,
    pub plus_hp: i16,
    pub plus_mp: i16,
    pub minfo: Vec<ChiTietThuocTinh>,
    pub n_target: i8,
    pub range_lan: i16,
}

#[derive(Clone, Debug, Default)]
pub struct KyNang {
    pub id: i32,
    pub name: String,
    pub detail: String,
    pub type_skill: i8,
    pub icon_id: i16,
    pub type_buff: i8,
    pub sub_eff: i8,
    pub range: i16,
    pub lv_min: i16,
    pub perform_dur: i16,
    pub type_paint: i8,
    pub levels: Vec<CapKyNang>,
}

impl KyNang {
    pub fn tooltip_lines(&self, player_lv: i32, cur_lv: i32, plus_lv: i32, attributes: &[MauThuocTinh]) -> Vec<String> {
        let mut lines = Vec::new();
        if plus_lv > 0 {
            lines.push(format!("Cấp đã học {cur_lv} / Cộng thêm +{plus_lv}"));
        }
        if player_lv < self.lv_min as i32 {
            lines.push(format!("Yêu cầu cấp {}", self.lv_min));
            lines.push(self.detail.clone());
            return lines;
        }
        let kind_str = match self.type_skill {
            SKILL_BUFF => "[Kỹ năng Hỗ trợ]",
            SKILL_PASSIVE => "[Kỹ năng Bị động]",
            _ => "[Kỹ năng Chủ động]",
        };
        lines.push(kind_str.to_string());
        let effective = if cur_lv > 0 { cur_lv + plus_lv } else { 1 };
        let index = (effective - 1).max(0) as usize;
        let level_data = self.levels.get(index).filter(|_| self.id != 0 && index < 15)
            .or_else(|| self.levels.first());
        if cur_lv == 0 {
            lines.push("Chưa học".to_string());
        } else if cur_lv < 10 && self.id != 0 {
            if let Some(lvl) = level_data {
                lines.push(format!("Nâng cấp yêu cầu Lv {}", lvl.lv_re));
            }
        }
        lines.push(self.detail.clone());
        if let Some(lvl) = level_data {
            if lvl.mp_lost > 0 {
                lines.push(format!("Năng lượng: {}", lvl.mp_lost));
            }
            if lvl.delay > 0 {
                lines.push(format!("Hồi chiêu: {}s", lvl.delay / 1000));
            }
            if lvl.time_buff > 0 {
                lines.push(format!("Thời gian buff: {}s", lvl.time_buff / 1000));
            }
            if lvl.per_sub_eff > 0 {
                lines.push(format!("Hiệu ứng: {}", lvl.per_sub_eff));
            }
            if lvl.time_sub_eff > 0 {
                lines.push(format!("Thời gian hiệu ứng: {}s", lvl.time_sub_eff / 1000));
            }
            if lvl.plus_hp > 0 {
                lines.push(format!("Tăng HP: {}%", lvl.plus_hp / 10));
            }
            if lvl.plus_mp > 0 {
                lines.push(format!("Tăng MP: {}%", lvl.plus_mp / 10));
            }
            if lvl.range_lan > 0 {
                lines.push(format!("Phạm vi lan: {}", lvl.range_lan));
            }
            for attribute in &lvl.minfo {
                if let Some(meta) = attributes.get(attribute.id).filter(|meta| !meta.name.is_empty()) {
                    lines.push(format!("{}: {}", meta.name, VatPham::percent_str(meta.is_percent, attribute.value)));
                }
            }
        }
        lines
    }
}

#[derive(Clone, Debug, Default)]
pub struct HieuUngNguoiRaDon {
    pub id: i16,
    pub tem: i8,
    pub hp_show: i32,
    pub hp_last: i32,
    pub hp_plus: i32,
    pub m_eff_type_plus: Vec<i8>,
    pub m_eff_hp_plus: Vec<i32>,
}

/// Faithful state machine from `Skill/SplashSkill.java`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DongTacRaDon {
    pub type_plash: i32,
    pub min: i32,
    pub is_sung: bool,
}

impl DongTacRaDon {
    pub fn set_plash(&mut self, plash_type: i32) {
        self.type_plash = plash_type;
        self.is_sung = false;
        self.min = match plash_type {
            0 => 4,
            1 => 6,
            6 => {
                self.is_sung = true;
                30
            }
            2 => 12,
            5 => 8,
            10 => {
                self.is_sung = true;
                22
            }
            7 => 16,
            8 => {
                10 // SplashSkill.setPlash(8); class-3 timing is already divided at the call site.
            }
            11 => {
                self.is_sung = true;
                11
            }
            16 => {
                self.is_sung = true;
                6
            }
            _ => 4,
        };
    }

    pub fn update(
        &self,
        fplash: &mut i32,
        action: &mut u8,
        frame: &mut usize,
        weapon_frame: &mut i32,
        eye: &mut i32,
        clazz: i8,
    ) {
        match self.type_plash {
            3 => {
                if *fplash < 2 {
                    *frame = 5;
                    *weapon_frame = 4;
                } else {
                    *eye = 1;
                    *weapon_frame = *fplash + 2;
                    if *fplash < 6 {
                        *frame = 4;
                    } else {
                        *action = 0;
                        *frame = 0;
                        *weapon_frame = 0;
                    }
                }
            }
            13 => {
                if *fplash < 12 {
                    *frame = 5;
                    *weapon_frame = 4;
                } else if *fplash < 30 {
                    if *fplash < 14 {
                        *weapon_frame = *fplash - 8;
                        *frame = 4;
                    } else if *fplash % 2 == 0 {
                        *eye = 1;
                        *weapon_frame = 4;
                        *frame = 5;
                    } else {
                        *weapon_frame = 7;
                        *frame = 4;
                    }
                } else {
                    *action = 0;
                    *frame = 0;
                    *weapon_frame = 0;
                }
            }
            15 => {
                if *fplash < 26 {
                    *frame = 5;
                    *weapon_frame = 4;
                    if *fplash >= 12 {
                        *eye = 1;
                    }
                } else if *fplash < 30 {
                    *weapon_frame = (*fplash - 22).min(7);
                    *frame = 4;
                } else {
                    *action = 0;
                    *frame = 0;
                    *weapon_frame = 0;
                }
            }
            4 => {
                if *fplash < 4 {
                    *frame = 4;
                    *weapon_frame = 4;
                } else {
                    *eye = 1;
                    *weapon_frame = *fplash;
                    if *fplash < 10 {
                        *frame = 5;
                    } else {
                        *action = 0;
                        *frame = 0;
                        *weapon_frame = 0;
                    }
                }
            }
            12 => {
                if *fplash >= 30 {
                    *action = 0;
                    *frame = 0;
                    *weapon_frame = 0;
                }
            }
            14 => {
                if clazz == 3 {
                    if *fplash < 2 {
                        *frame = 5;
                        *weapon_frame = 4;
                    } else {
                        *eye = 1;
                        *weapon_frame = *fplash + 2;
                        if *fplash < 6 {
                            *frame = 4;
                        } else {
                            *action = 0;
                            *frame = 0;
                            *weapon_frame = 0;
                        }
                    }
                } else if *fplash < 4 {
                    *frame = 4;
                    *weapon_frame = 4;
                } else {
                    *eye = 1;
                    *weapon_frame = *fplash;
                    if *fplash < 8 {
                        *frame = 5;
                    } else {
                        *action = 0;
                        *frame = 0;
                        *weapon_frame = 0;
                    }
                }
            }
            9 => {
                if *fplash < 30 {
                    *frame = if clazz == 3 { 5 } else { 4 };
                    *weapon_frame = 4;
                } else {
                    *action = 0;
                    *frame = 0;
                    *weapon_frame = 0;
                }
            }
            _ => {
                if *fplash < self.min {
                    *frame = if self.is_sung { 5 } else { 4 };
                    *weapon_frame = 4;
                } else {
                    *eye = 1;
                    *weapon_frame = *fplash - (self.min - 4);
                    if *fplash < self.min + 4 {
                        *frame = if self.is_sung { 4 } else { 5 };
                    } else {
                        *action = 0;
                        *frame = 0;
                        *weapon_frame = 0;
                    }
                }
            }
        }
        *fplash += 1;
    }
}

pub struct BoKyNang {
    pub skills: Vec<KyNang>,
    pub hotkeys: [[PhimTat; 5]; 3],
    pub level_tab: usize,
    pub cur_lv_skill: [i32; 21],
    pub plus_lv_skill: [i32; 21],
    pub delay_skill: [HoiChieu; 21],
    pub delay_potion: [HoiChieu; 3],
    pub skill_icons: HashMap<i16, Option<Anh>>,
    pub pending_skill_icons: Vec<i16>,
    pub global_cooldown: i16,
    pub last_time_ms: i64,
    pub last_time_attack_ms: i64,
    pub limit_time_att: i64,
    pub active_skill_default: i16,
}

impl Default for BoKyNang {
    fn default() -> Self {
        let mut hotkeys = [[PhimTat::default(); 5]; 3];
        for tab in &mut hotkeys {
            tab[2].set_hotkey(0, HOTKEY_SKILL, 0);
        }
        hotkeys[0][3].set_hotkey(1, HOTKEY_POTION, 1);
        hotkeys[0][4].set_hotkey(0, HOTKEY_POTION, 0);
        Self {
            skills: Vec::new(),
            hotkeys,
            level_tab: 0,
            cur_lv_skill: [0; 21],
            plus_lv_skill: [0; 21],
            delay_skill: [HoiChieu::default(); 21],
            delay_potion: [HoiChieu::default(); 3],
            skill_icons: HashMap::new(),
            pending_skill_icons: Vec::new(),
            global_cooldown: 0,
            last_time_ms: 0,
            last_time_attack_ms: 0,
            limit_time_att: 600,
            active_skill_default: 0,
        }
    }
}

impl BoKyNang {
    pub fn learned_level(&self, id: i32) -> i32 {
        self.cur_lv_skill.get(id as usize).copied().unwrap_or(0)
    }

    pub fn can_assign_skill(&self, id: i32) -> bool {
        self.learned_level(id) > 0 && self.get_skill(id).is_some_and(|skill| skill.type_skill != SKILL_PASSIVE)
    }

    pub fn can_cast_skill(&self, id: usize) -> bool {
        id == 0 || i32::try_from(id).is_ok_and(|id| self.can_assign_skill(id))
    }

    pub fn usable_hotkey(&self, slot: usize) -> PhimTat {
        let hotkey = self.hotkeys[self.level_tab][slot];
        if hotkey.kind == HOTKEY_SKILL && !self.can_cast_skill(hotkey.id as usize) {
            let mut fallback = PhimTat::default();
            if slot == 2 {
                fallback.set_hotkey(0, HOTKEY_SKILL, 0);
            }
            fallback
        } else {
            hotkey
        }
    }

    pub fn hotkey_bytes(&self) -> Vec<u8> {
        let mut bytes = self.server_hotkey_bytes();
        bytes.push(self.level_tab as u8);
        bytes
    }

    pub fn server_hotkey_bytes(&self) -> Vec<u8> {
        self.hotkeys.iter().flatten().flat_map(|key| {
            let [hi, lo] = key.id.to_be_bytes();
            [hi, lo, key.kind as u8, key.type_potion as u8]
        }).collect()
    }

    pub fn restore_hotkeys(&mut self, bytes: &[u8]) -> bool {
        const KEY_BYTES: usize = SERVER_HOTKEY_BYTES;
        if !(KEY_BYTES..=KEY_BYTES + 1).contains(&bytes.len()) {
            return false;
        }
        if let Some(page) = bytes.get(KEY_BYTES).copied().filter(|page| *page < 2) {
            self.level_tab = page as usize;
        }
        for (index, (key, raw)) in self.hotkeys.iter_mut().flatten().zip(bytes[..KEY_BYTES].chunks_exact(4)).enumerate() {
            let id = i16::from_be_bytes([raw[0], raw[1]]);
            let kind = raw[2] as i8;
            let potion = raw[3] as i8;
            if index % 5 == 2 && kind != HOTKEY_SKILL {
                key.set_hotkey(0, HOTKEY_SKILL, 0);
            } else if id >= 0 && (kind == HOTKEY_SKILL || kind == HOTKEY_POTION && potion >= 0) {
                key.set_hotkey(id, kind, potion);
            } else {
                *key = PhimTat::default();
            }
        }
        true
    }

    pub fn seed_demo_skills(&mut self) {
        if !self.skills.is_empty() {
            return;
        }
        self.cur_lv_skill[..3].copy_from_slice(&[1, 3, 2]);
        self.hotkeys[0][0].set_hotkey(1, HOTKEY_SKILL, 0);
        self.hotkeys[0][1].set_hotkey(2, HOTKEY_SKILL, 0);
        let mk_lvl = |mp, lv_re, delay| CapKyNang {
            mp_lost: mp,
            lv_re,
            delay,
            time_buff: 0,
            per_sub_eff: 0,
            time_sub_eff: 0,
            plus_hp: 0,
            plus_mp: 0,
            minfo: vec![ChiTietThuocTinh::new(0, 120)],
            n_target: 1,
            range_lan: 40,
        };
        self.skills = vec![
            KyNang {
                id: 0,
                name: "Chém thường".into(),
                detail: "Đòn đánh cơ bản bằng vũ khí đang mang".into(),
                type_skill: SKILL_ACTIVE,
                icon_id: 0,
                type_buff: 0,
                sub_eff: 0,
                range: 64,
                lv_min: 1,
                perform_dur: 600,
                type_paint: 0,
                levels: vec![mk_lvl(0, 1, 600)],
            },
            KyNang {
                id: 1,
                name: "Hỏa Long Trảm".into(),
                detail: "Chém luồng kiếm khí rực lửa gây sát thương diện rộng".into(),
                type_skill: SKILL_ACTIVE,
                icon_id: 1,
                type_buff: 0,
                sub_eff: 1,
                range: 100,
                lv_min: 3,
                perform_dur: 800,
                type_paint: 0,
                levels: vec![mk_lvl(15, 3, 2500), mk_lvl(20, 6, 2200), mk_lvl(25, 9, 2000)],
            },
            KyNang {
                id: 2,
                name: "Bão Kiếm".into(),
                detail: "Triệu hồi mưa thiên thạch nghiền nát kẻ địch".into(),
                type_skill: SKILL_ACTIVE,
                icon_id: 2,
                type_buff: 0,
                sub_eff: 2,
                range: 120,
                lv_min: 5,
                perform_dur: 900,
                type_paint: 0,
                levels: vec![mk_lvl(25, 5, 4000), mk_lvl(32, 8, 3600)],
            },
            KyNang {
                id: 3,
                name: "Xung Kích".into(),
                detail: "Lao tới đâm xuyên mục tiêu".into(),
                type_skill: SKILL_ACTIVE,
                icon_id: 3,
                type_buff: 0,
                sub_eff: 0,
                range: 110,
                lv_min: 10,
                perform_dur: 750,
                type_paint: 0,
                levels: vec![mk_lvl(30, 10, 5000)],
            },
            KyNang {
                id: 4,
                name: "Nộ Khí".into(),
                detail: "Tăng mạnh sát thương vật lý trong thời gian ngắn".into(),
                type_skill: SKILL_BUFF,
                icon_id: 13,
                type_buff: BUFF_ME,
                sub_eff: 0,
                range: 50,
                lv_min: 15,
                perform_dur: 600,
                type_paint: 0,
                levels: vec![CapKyNang {
                    mp_lost: 40,
                    lv_re: 15,
                    delay: 15000,
                    time_buff: 60000,
                    ..Default::default()
                }],
            },
        ];
    }

    pub fn update_delays(&mut self, now_ms: i64) {
        for d in &mut self.delay_skill {
            d.update(now_ms);
        }
        for p in &mut self.delay_potion {
            p.update(now_ms);
        }
    }

    pub fn get_skill(&self, id: i32) -> Option<&KyNang> {
        self.skills.iter().find(|s| s.id == id)
    }

    pub fn skill_class_idx(&self, clazz: i8, skill_id: usize) -> i32 {
        let c = (clazz as usize).min(M_SKILL_ALL_CLASSES.len() - 1);
        M_SKILL_ALL_CLASSES[c].get(skill_id).copied().unwrap_or(15)
    }

    pub fn range_for_skill(&self, clazz: i8, skill_id: usize) -> i32 {
        if let Some(sk) = self.get_skill(skill_id as i32) {
            if sk.range > 0 {
                return sk.range as i32;
            }
        }
        let cls_idx = self.skill_class_idx(clazz, skill_id) as usize;
        M_RANGE.get(cls_idx).copied().unwrap_or(64).max(36)
    }

    pub fn aoe_params(&self, skill_id: usize) -> (usize, i32) {
        let cur = self.cur_lv_skill.get(skill_id).copied().unwrap_or(1).max(1);
        let plus = self.plus_lv_skill.get(skill_id).copied().unwrap_or(0);
        let lvl_idx = (cur + plus - 1).max(0) as usize;
        if let Some(sk) = self.get_skill(skill_id as i32) {
            if let Some(lv) = sk.levels.get(lvl_idx).or_else(|| sk.levels.first()) {
                return (lv.n_target.max(1) as usize, lv.range_lan.max(0) as i32);
            }
        }
        (1, 0)
    }

    pub fn hit_frame(&self, clazz: i8, skill_id: usize) -> i32 {
        let cls_idx = self.skill_class_idx(clazz, skill_id) as usize;
        let base = M_FRAME_PLASH.get(cls_idx).copied().unwrap_or(5);
        if clazz == 3 {
            (base / 2).max(2)
        } else {
            base.max(2)
        }
    }

    pub fn mp_cost(&self, skill_id: usize) -> i32 {
        let cur = self.cur_lv_skill.get(skill_id).copied().unwrap_or(1).max(1);
        let plus = self.plus_lv_skill.get(skill_id).copied().unwrap_or(0);
        let lvl_idx = (cur + plus - 1).max(0) as usize;
        self.get_skill(skill_id as i32)
            .and_then(|s| s.levels.get(lvl_idx).or_else(|| s.levels.first()))
            .map(|l| l.mp_lost as i32)
            .unwrap_or(0)
    }

    fn shared_skill_wait_ms(&self, now_ms: i64) -> i32 {
        let limit = i64::from(self.global_cooldown.max(0));
        let elapsed = now_ms.saturating_sub(self.last_time_ms).max(0);
        (limit + 1 - elapsed).max(0) as i32
    }

    pub(crate) fn skill_send_ready(&self, now_ms: i64) -> bool {
        self.shared_skill_wait_ms(now_ms) == 0
    }

    pub(crate) fn displayed_skill_cooldown(&self, skill_id: usize, now_ms: i64) -> Option<(i32, i32)> {
        let own = self.delay_skill.get(skill_id)?;
        let shared_limit = i32::from(self.global_cooldown.max(0));
        let shared_left = self.shared_skill_wait_ms(now_ms);
        if shared_limit > 0 && shared_left > own.value {
            Some((shared_left, shared_limit))
        } else {
            (own.value > 0 && own.limit > 0).then_some((own.value, own.limit))
        }
    }

    /// ListSkill.updateEffSkill gates packets by the previous skill's performDur.
    pub fn begin_skill_send(&mut self, skill_id: usize, now_ms: i64) -> bool {
        if !self.skill_send_ready(now_ms) {
            return false;
        }
        self.global_cooldown = self.get_skill(skill_id as i32).map_or(0, |skill| skill.perform_dur.max(0));
        self.last_time_ms = now_ms;
        self.start_skill_cooldown(skill_id, now_ms);
        true
    }

    pub fn start_skill_cooldown(&mut self, skill_id: usize, now_ms: i64) {
        let cur = self.cur_lv_skill.get(skill_id).copied().unwrap_or(1).max(1);
        let plus = self.plus_lv_skill.get(skill_id).copied().unwrap_or(0);
        let lvl_idx = (cur + plus - 1).max(0) as usize;
        let delay_ms = self
            .get_skill(skill_id as i32)
            .and_then(|s| s.levels.get(lvl_idx).or_else(|| s.levels.first()))
            .map(|l| l.delay)
            .unwrap_or(600);
        if let Some(d) = self.delay_skill.get_mut(skill_id) {
            d.start(HOTKEY_SKILL, delay_ms, now_ms);
        }
        self.last_time_attack_ms = now_ms;
    }

    pub fn get_or_request_icon(&mut self, icon_id: i16) -> Option<&Anh> {
        if !self.skill_icons.contains_key(&icon_id) {
            let path = if icon_id < 10 {
                format!("/resLocal/skill/iconSkill_0{icon_id}.png")
            } else {
                format!("/resLocal/skill/iconSkill_{icon_id}.png")
            };
            let req = icon_id.saturating_add(6000);
            let img = Anh::create_image(&path).or_else(|| load_rms_image(req));
            if img.is_none() {
                self.pending_skill_icons.push(req);
            }
            self.skill_icons.insert(icon_id, img);
        }
        self.skill_icons.get(&icon_id).and_then(|o| o.as_ref())
    }

    pub fn store_loaded_image(&mut self, req_id: i16, img: Anh) {
        if req_id >= 6000 {
            self.skill_icons.insert(req_id - 6000, Some(img));
        }
    }

    pub fn paint_skill_icon(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        icon_id: i16,
        cx: i32,
        cy: i32,
        tick: u32,
    ) {
        if let Some(img) = self.get_or_request_icon(icon_id) {
            g.draw_image(img, cx, cy, VCENTER | HCENTER, false);
        } else if let Some(ref load_img) = assets.img_load_img {
            // Exact `Skill.java:52`: `AvMain.imgLoadImg` 12-frame loading spinner while icon streams from server
            g.draw_region(
                load_img,
                0,
                (tick as i32 % 12) * 16,
                16,
                16,
                0,
                cx,
                cy,
                VCENTER | HCENTER,
                false,
            );
        } else {
            let _ = cres::fix_angle(tick as i32);
        }
    }
}
