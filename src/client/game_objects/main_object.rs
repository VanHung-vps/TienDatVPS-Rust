use std::collections::HashMap;

use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, TRANS_MIRROR, TRANS_NONE, VCENTER, BOTTOM};
use crate::clib::m_image::Anh;
use crate::clib::m_system::current_time_millis;
use crate::clib::rms::{load_rms, save_rms};
use crate::clib::session_me::PhienMang;
use crate::effect::{paint_upgrade_effect, DuLieuHieuUngSkill, HieuUngTuDong, HieuUngTrangBi, BongChat};
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::pet_mount::{BangMauThuCuoi, ThuDongHanh, DongHinhPet};
use crate::map::load_map::{BanDo, T_MAP_NORMAL, T_MAP_NULL, T_MAP_SLOW, T_MAP_STAND, W_TILE};
use crate::model::av_main::TaiNguyenGiaoDien;
use crate::model::cres::{cos_deg, random_int, random_range, set_dis, sin_deg};
use crate::net::global_service::DichVuMang;
use crate::skill::DongTacRaDon;

pub const DIR_DOWN: i32 = 0;
pub const DIR_UP: i32 = 1;
pub const DIR_LEFT: i32 = 2;
pub const DIR_RIGHT: i32 = 3;

pub const AC_STAND: i32 = 0;
pub const AC_MOVE: i32 = 1;
pub const AC_FIRE: i32 = 2;
pub const AC_HIT: i32 = 3;
pub const AC_DIE: i32 = 4;

pub const CAT_PLAYER: i8 = 0;
pub const CAT_MONSTER: i8 = 1;
pub const CAT_NPC: i8 = 2;

#[derive(Clone, Debug)]
pub struct QuaiRaSkill {
    pub range: i32,
    pub deadline_ms: i64,
    pub skill_id: u8,
    pub targets: Vec<crate::effect::AnhNhanVat>,
}

/// Exact `MainObject.mTypePartPaintPlayer`.
pub const TYPE_PART_PAINT_PLAYER: [[i8; 8]; 4] = [
    [6, 0, 1, 2, 5, 4, 3, 6],
    [6, 0, 1, 2, 5, 4, 3, 6],
    [6, 0, 1, 2, 5, 4, 3, 6],
    [6, 0, 1, 2, 5, 4, 3, 6],
];

pub const A_STAND: [usize; 12] = [0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1];
pub const A_MOVE: [usize; 10] = [2, 2, 2, 0, 0, 3, 3, 3, 0, 0];
pub const HORSE_MOVE: [usize; 8] = [2, 2, 2, 3, 3, 4, 4, 4];

// Monster animation tables from `MonsterWalk.java`
const MON_012: [[[usize; 6]; 3]; 5] = [
    [[0; 6], [0; 6], [0; 6]],
    [[0, 0, 1, 1, 2, 2], [1, 1, 0, 0, 2, 2], [2, 2, 0, 0, 1, 1]],
    [[2, 2, 2, 3, 3, 3], [2, 2, 2, 3, 3, 3], [2, 2, 2, 3, 3, 3]],
    [[4; 6], [4; 6], [4; 6]],
    [[4; 6], [4; 6], [4; 6]],
];

const MON_01: [[[usize; 6]; 3]; 5] = [
    [[0; 6], [0; 6], [0; 6]],
    [[1, 1, 1, 0, 0, 0], [1, 1, 1, 0, 0, 0], [1, 1, 1, 0, 0, 0]],
    [[2, 2, 2, 3, 3, 3], [2, 2, 2, 3, 3, 3], [2, 2, 2, 3, 3, 3]],
    [[4; 6], [4; 6], [4; 6]],
    [[4; 6], [4; 6], [4; 6]],
];

const MON_0102: [[[usize; 8]; 3]; 5] = [
    [[0; 8], [0; 8], [0; 8]],
    [[0, 0, 1, 1, 0, 0, 2, 2], [1, 1, 0, 0, 2, 2, 0, 0], [2, 2, 0, 0, 1, 1, 0, 0]],
    [[2, 2, 2, 3, 3, 3, 3, 3], [2, 2, 2, 3, 3, 3, 3, 3], [2, 2, 2, 3, 3, 3, 3, 3]],
    [[4; 8], [4; 8], [4; 8]],
    [[4; 8], [4; 8], [4; 8]],
];

#[derive(Clone, Debug)]
pub struct MauQuai {
    pub id: i16,
    pub lv: i16,
    pub max_hp: i32,
    pub type_move: i8,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct BangCuaNhanVat {
    pub id: i32,
    pub id_icon: i16,
    pub short_name: String,
    pub chuc_vu: i8,
}

impl BangCuaNhanVat {
    pub fn paint_label(
        &self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        images: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        x: i32,
        y: i32,
        tick: i32,
    ) {
        let text_x = x - (fonts.tahoma_7_white.get_width(&self.short_name) + 12) / 2;
        let icon_x = text_x + 6;
        if let Some(img) = images.get_clan_icon(self.id_icon, session) {
            if img.width >= 18 && img.height / 18 == 3 {
                let frame = [0, 1, 2, 1][tick.div_euclid(6).rem_euclid(4) as usize];
                g.draw_region(img, 0, frame * 18, 18, 18, TRANS_NONE, icon_x, y, HCENTER | VCENTER, false);
            } else {
                g.draw_image(img, icon_x, y, HCENTER | VCENTER, false);
            }

            let rank_effect = match self.chuc_vu {
                127 => 13,
                126 => 7,
                _ => 0,
            };
            if rank_effect > 0 {
                paint_upgrade_effect(g, icon_x, y - 1, rank_effect, 14, tick, 0);
            }
        }
        fonts.tahoma_7_white.draw_string(
            g, &self.short_name, text_x + 15, y - 6, crate::clib::m_font::ALIGN_LEFT, false,
        );
    }
}

#[derive(Clone, Debug, Default)]
pub struct OAnh {
    pub img: Option<Anh>,
    pub time_null: i32,
}

pub struct KhoAnhGame {
    pub npc: HashMap<i16, OAnh>,
    pub monster: HashMap<i16, OAnh>,
    pub clan_icon: HashMap<i16, OAnh>,
    pub clan_achievement: HashMap<i16, OAnh>,
    pub mount: HashMap<i16, OAnh>,
    pub pet: HashMap<i16, OAnh>,
    pub pet_animations: HashMap<i16, Option<DongHinhPet>>,
    pub pet_move_types: Vec<i8>,
    pub catalogy_monster: Vec<MauQuai>,
    pub mount_templates: BangMauThuCuoi,
}

impl KhoAnhGame {
    pub fn new() -> Self {
        Self {
            npc: HashMap::new(),
            monster: HashMap::new(),
            clan_icon: HashMap::new(),
            clan_achievement: HashMap::new(),
            mount: HashMap::new(),
            pet: HashMap::new(),
            pet_animations: HashMap::new(),
            pet_move_types: vec![2, 1, 0, 2, 0, 1],
            catalogy_monster: Vec::new(),
            mount_templates: BangMauThuCuoi::default(),
        }
    }

    pub fn get_catalogy(&self, id: i16) -> Option<&MauQuai> {
        self.catalogy_monster.iter().find(|c| c.id == id)
    }

    pub fn get_npc_img(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        let entry = self.npc.entry(id).or_insert_with(|| {
            let path = if id >= 500 {
                format!("/resLocal/npc/icon/{}.png", id - 500)
            } else {
                format!("/resLocal/npc/{id}.png")
            };
            let local = Anh::create_image(&path)
                .or_else(|| load_rms(&format!("image{}", id + 3000)).and_then(|b| Anh::from_png_bytes(&b)));
            let mut t = 200;
            if local.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 3000);
                    t = 0;
                }
            }
            OAnh { img: local, time_null: t }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 3000);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn get_monster_img(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        let entry = self.monster.entry(id).or_insert_with(|| {
            let local = Anh::create_image(&format!("/resLocal/mons/{id}.png"))
                .or_else(|| load_rms(&format!("image{}", id + 1000)).and_then(|b| Anh::from_png_bytes(&b)));
            let mut t = 200;
            if local.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 1000);
                    t = 0;
                }
            }
            OAnh { img: local, time_null: t }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 1000);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn get_clan_icon(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        if id < 0 {
            return None;
        }
        let entry = self.clan_icon.entry(id).or_insert_with(|| {
            let local = Anh::create_image(&format!("/resLocal/iconclan/{id}.png"))
                .or_else(|| load_rms(&format!("image{}", id + 7000)).and_then(|b| Anh::from_png_bytes(&b)));
            let mut t = 200;
            if local.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 7000);
                    t = 0;
                }
            }
            OAnh { img: local, time_null: t }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 7000);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn get_clan_achievement(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        if !(0..700).contains(&id) { return None; }
        let entry = self.clan_achievement.entry(id).or_insert_with(|| OAnh {
            img: Anh::create_image(&format!("/resLocal/iconclan/huyhieu/{id}.png"))
                .or_else(|| load_rms(&format!("image{}", id + 9500)).and_then(|b| Anh::from_png_bytes(&b))), time_null: 200,
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(session) = session { DichVuMang::load_image(session, id + 9500); }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn get_mount_img(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        if id < 0 {
            return None;
        }
        let entry = self.mount.entry(id).or_insert_with(|| {
            let local = Anh::create_image(&format!("/resLocal/mount/{id}.png"))
                .or_else(|| load_rms(&format!("image{}", id + 10700)).and_then(|b| Anh::from_png_bytes(&b)));
            let mut t = 200;
            if local.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 10700);
                    t = 0;
                }
            }
            OAnh { img: local, time_null: t }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 10700);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn get_pet_img(&mut self, id: i16, session: Option<&PhienMang>) -> Option<&Anh> {
        if id < 0 {
            return None;
        }
        let entry = self.pet.entry(id).or_insert_with(|| {
            let local = Anh::create_image(&format!("/resLocal/pet/{id}.png"))
                .or_else(|| load_rms(&format!("image{}", id + 10200)).and_then(|b| Anh::from_png_bytes(&b)));
            let mut t = 200;
            if local.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 10200);
                    t = 0;
                }
            }
            OAnh { img: local, time_null: t }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id + 10200);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn on_receive_image(&mut self, id: i16, png_bytes: &[u8]) {
        if (1000..2000).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.monster.insert(id - 1000, OAnh { img: Some(img), time_null: 0 });
            }
        } else if (3000..4000).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.npc.insert(id - 3000, OAnh { img: Some(img), time_null: 0 });
            }
        } else if (7000..9500).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.clan_icon.insert(id - 7000, OAnh { img: Some(img), time_null: 0 });
            }
        } else if (9500..10200).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.clan_achievement.insert(id - 9500, OAnh { img: Some(img), time_null: 0 });
            }
        } else if (10200..10400).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.pet.insert(id - 10200, OAnh { img: Some(img), time_null: 0 });
            }
        } else if (10700..11000).contains(&id) {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.mount.insert(id - 10700, OAnh { img: Some(img), time_null: 0 });
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuffDangCo {
    pub kind: i32,
    pub effect: i8,
    pub expires_at: i64,
    pub icon: Option<u8>,
    pub attributes: Vec<crate::model::item::ChiTietThuocTinh>,
}

impl BuffDangCo {
    pub fn sprite_id(&self) -> i32 {
        match self.kind {
            0 | 2 | 5 | 7 => 88,
            1 | 3 | 6 | 8 => 89,
            4 if self.effect == 3 => 81,
            4 => 80,
            11 => 149,
            12 => 147,
            13 => 146,
            14 => 148,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DoiTuongGame {
    pub id: i32,
    pub type_object: i8,
    pub name: String,
    pub name_giaotiep: String,
    pub store_slogan: Option<String>,
    pub store_popup: Option<BongChat>,
    pub info_object: String,
    pub x: i32,
    pub y: i32,
    pub to_x: i32,
    pub to_y: i32,
    pub vx: i32,
    pub vy: i32,
    pub x_anchor: i32,
    pub y_anchor: i32,
    pub x_stand: i32,
    pub y_stand: i32,
    pub v_max: i32,
    pub direction: i32,
    pub prev_dir: i32,
    pub action: i32,
    pub f: usize,
    pub frame: usize,
    pub frame_die: i32,
    pub weapon_frame: usize,
    pub clazz: i8,
    pub lv: i16,
    pub phantram_lv: i16,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub head: i16,
    pub eye: i16,
    pub eye_main: i16,
    pub hair: i16,
    pub body: i16,
    pub leg: i16,
    pub hat: i16,
    pub wing: i16,
    pub weapon_type: i16,
    pub id_part_fashion: Vec<i16>,
    pub id_image_henshin: i16,
    pub id_matna: i16,
    pub paint_matna_truoc_non: bool,
    pub id_phi_phong: i16,
    pub id_horse: i16,
    pub companion: Option<ThuDongHanh>,
    pub id_name: i16,
    pub id_bienhinh: i16,
    pub id_body: i16,
    pub id_leg: i16,
    pub id_hair: i16,
    pub id_wing: i16,
    pub id_weapon: i16,
    pub f_horse: usize,
    pub f_fire_horse: usize,
    pub eff_char_wearing: Vec<HieuUngTrangBi>,
    pub vec_data_eff: Vec<DuLieuHieuUngSkill>,
    pub buffs: Vec<BuffDangCo>,
    pub buff_visuals: HashMap<(i32, i8), crate::effect::HinhBuff>,
    pub vec_eff_auto: Vec<HieuUngTuDong>,
    pub vec_low_eff_auto: Vec<HieuUngTuDong>,
    pub has_char_info: bool,
    pub reinfo_cooldown: i32,
    pub w_one: i32,
    pub h_one: i32,
    pub ysai: i32,
    pub dy: i32,
    pub dy_water: i32,
    pub y_jum: i32,
    pub(crate) jump_velocity: i32,
    pub(crate) jump_acceleration: i32,
    pub dy_mount: i32,
    pub x_mount: i32,
    pub y_mount: i32,
    pub f_mount: usize,
    pub frame_mount: i8,
    pub type_mount: i8,
    pub type_pk: i8,
    pub point_pk: i16,
    pub color_name: i8,
    pub type_npc: usize,
    pub is_water: bool,
    pub foot_snow: bool,
    pub is_stop: bool,
    pub time_stop: i32,
    pub is_remove: bool,
    pub is_die: bool,
    pub is_show_hp: bool,
    pub is_party_member: bool,
    pub type_focus: i8,
    pub type_fire: i8,
    pub is_bot: i8,
    pub is_person: i8,
    pub is_object_npc: bool,
    pub is_npc_server: bool,
    pub npc_server_sub_img: Option<Anh>,
    pub npc_server_frames: Vec<u8>,
    pub npc_server_dx: i32,
    pub npc_server_dy: i32,
    pub w_block: i32,
    pub h_block: i32,
    // NPC & Monster metadata
    pub id_image: i16,
    pub id_big_avatar: i16,
    pub n_frame: i32,
    pub catalogy_monster: i16,
    pub type_monster: i32,
    pub type_boss: i8,
    pub monster_revive_seconds: i32,
    pub monster_died_at_ms: Option<i64>,
    pub(crate) quest_kill_credited: bool,
    pub is_server_control: bool,
    pub is_move: bool,
    pub detonate_at_destination: bool,
    pub arena_no: bool,
    pub pending_monster_cast: Option<QuaiRaSkill>,
    pub time_auto_action: i32,
    pub time_tick: i32,
    pub time_stand: i32,
    pub limit_move: i32,
    pub y_sort: i32,
    pub my_clan: Option<BangCuaNhanVat>,
    pub chat_popup: Option<String>,
    pub popup_chat: Option<BongChat>,
    pub chat_timer: i32,
    pub is_tan_hinh: bool,
    pub splash_timer: i32,
    pub buff_cast_hold_ticks: i32,
    pub fplash: i32,
    pub plash_now: DongTacRaDon,
}

impl Default for DoiTuongGame {
    fn default() -> Self {
        Self {
            id: 0,
            type_object: CAT_PLAYER,
            name: String::new(),
            name_giaotiep: String::new(),
            store_slogan: None,
            store_popup: None,
            info_object: String::new(),
            x: 0,
            y: 0,
            to_x: 0,
            to_y: 0,
            vx: 0,
            vy: 0,
            x_anchor: 0,
            y_anchor: 0,
            x_stand: 0,
            y_stand: 0,
            v_max: 5,
            direction: DIR_DOWN,
            prev_dir: DIR_DOWN,
            action: AC_STAND,
            f: 0,
            frame: 0,
            frame_die: 0,
            weapon_frame: 0,
            clazz: 0,
            lv: 1,
            phantram_lv: 0,
            hp: 100,
            max_hp: 100,
            mp: 100,
            max_mp: 100,
            head: 0,
            eye: 8,
            eye_main: 8,
            hair: 0,
            body: -1,
            leg: -1,
            hat: -1,
            wing: -1,
            weapon_type: -1,
            id_part_fashion: vec![-1; 7],
            id_image_henshin: -1,
            id_matna: -1,
            paint_matna_truoc_non: true,
            id_phi_phong: -1,
            id_horse: -1,
            companion: None,
            id_name: -1,
            id_bienhinh: -1,
            id_body: -1,
            id_leg: -1,
            id_hair: -1,
            id_wing: -1,
            id_weapon: -1,
            f_horse: 0,
            f_fire_horse: 0,
            eff_char_wearing: Vec::new(),
            vec_data_eff: Vec::new(),
            buffs: Vec::new(),
            buff_visuals: HashMap::new(),
            vec_eff_auto: Vec::new(),
            vec_low_eff_auto: Vec::new(),
            has_char_info: true,
            reinfo_cooldown: 0,
            w_one: 40,
            h_one: 52,
            ysai: 0,
            dy: 0,
            dy_water: 0,
            y_jum: 0, jump_velocity: 0, jump_acceleration: 0,
            dy_mount: 0,
            x_mount: 0,
            y_mount: 0,
            f_mount: 0,
            frame_mount: 0,
            type_mount: -1,
            type_pk: -1,
            point_pk: 0,
            color_name: 0,
            type_npc: 0,
            is_water: false,
            foot_snow: false,
            is_stop: false,
            time_stop: 0,
            is_remove: false,
            is_die: false,
            is_show_hp: false,
            is_party_member: false,
            type_focus: 1,
            type_fire: 1,
            is_bot: 0,
            is_person: 0,
            is_object_npc: false,
            is_npc_server: false,
            npc_server_sub_img: None,
            npc_server_frames: Vec::new(),
            npc_server_dx: 0,
            npc_server_dy: 0,
            w_block: 0,
            h_block: 0,
            id_image: -1,
            id_big_avatar: -1,
            n_frame: 5,
            catalogy_monster: 0,
            type_monster: 0,
            type_boss: 0,
            monster_revive_seconds: 1500,
            monster_died_at_ms: None,
            quest_kill_credited: false,
            is_server_control: false,
            is_move: false,
            detonate_at_destination: false,
            arena_no: false,
            pending_monster_cast: None,
            time_auto_action: 60,
            time_tick: 0,
            time_stand: 0,
            limit_move: 60,
            y_sort: 0,
            my_clan: None,
            chat_popup: None,
            popup_chat: None,
            chat_timer: 0,
            is_tan_hinh: false,
            splash_timer: 0,
            buff_cast_hold_ticks: 0,
            fplash: 0,
            plash_now: DongTacRaDon::default(),
        }
    }
}

impl DoiTuongGame {
    pub fn set_store_slogan(&mut self, slogan: Option<String>, fonts: &BoPhongChu) {
        self.store_popup = slogan.as_ref().filter(|s| !s.trim().is_empty()).map(|text| {
            BongChat::new(text, self.x, self.overhead_y() - 30, false, fonts, 14)
        });
        self.store_slogan = slogan;
    }

    pub fn update_store_popup(&mut self) {
        let y = self.overhead_y() - 30;
        if let Some(popup) = &mut self.store_popup {
            popup.x = self.x;
            popup.y = y;
            popup.dy = (popup.dy - 2).max(0);
            // Java updates the store position without calling PopupChat.setOff().
        }
    }

    pub fn new_player(id: i32, type_object: i8, name: &str, x: i32, y: i32) -> Self {
        Self {
            id,
            type_object,
            name: name.to_string(),
            x,
            y,
            to_x: x,
            to_y: y,
            x_stand: x,
            y_stand: y,
            v_max: 5,
            h_one: 52,
            ..Default::default()
        }
    }

    pub fn new_npc(
        name: String,
        name_giaotiep: String,
        id: i32,
        id_image: i16,
        x: i16,
        y: i16,
        n_frame: i32,
    ) -> Self {
        Self {
            id,
            type_object: CAT_NPC,
            name,
            name_giaotiep,
            id_image,
            x: x as i32 + 12,
            y: y as i32,
            to_x: x as i32 + 12,
            to_y: y as i32,
            n_frame: n_frame.max(1),
            w_one: 0,
            h_one: 50,
            hp: 100,
            max_hp: 100,
            ..Default::default()
        }
    }

    /// Exact port of `NPC.isNPC()` + `Other_Players.isNPC()` + `NPCserver.isNPC()`:
    /// identifies all interactive NPCs (town `-50` NPCs, `-44` object NPCs, `cmd 5` bot NPCs with `is_bot` in `-100..-3`, and `-96` server NPCs).
    pub fn is_npc_actor(&self) -> bool {
        if self.is_npc_server {
            return self.id_image != 127;
        }
        if self.type_object == CAT_NPC {
            return true;
        }
        self.type_object == CAT_PLAYER && self.is_bot >= -100 && self.is_bot < -2
    }

    pub fn visible_in_world(&self, hide_players: bool) -> bool {
        let hidden_player = hide_players && self.type_object == CAT_PLAYER && !self.is_npc_actor();
        !self.is_stop && !self.is_remove && !self.is_tan_hinh && !hidden_player
    }

    /// Exact port of `getIDnpc()` across `NPC.java` (`ID`), `Other_Players.java` (`isBot`), and `NPCserver.java` (`idImage`).
    pub fn get_npc_wire_id(&self) -> i8 {
        if self.is_npc_server {
            self.id_image as i8
        } else if self.type_object == CAT_PLAYER && self.is_bot >= -100 && self.is_bot < -2 {
            self.is_bot
        } else {
            self.id as i8
        }
    }

    pub fn new_monster(
        id: i32,
        catalogy: i16,
        type_monster: i32,
        name: String,
        x: i32,
        y: i32,
        max_hp: i32,
        lv: i16,
    ) -> Self {
        Self {
            id,
            type_object: CAT_MONSTER,
            catalogy_monster: catalogy,
            type_monster,
            name,
            x,
            y,
            to_x: x,
            to_y: y,
            x_anchor: x,
            y_anchor: y,
            max_hp: max_hp.max(1),
            hp: max_hp.max(1),
            lv,
            n_frame: if matches!(type_monster, 12 | 16 | 18) { 1 } else { 5 },
            w_one: -1,
            h_one: -1,
            v_max: 3,
            limit_move: 60,
            time_auto_action: random_range(50, 70),
            ysai: -2,
            ..Default::default()
        }
    }

    pub fn set_info(&mut self, head: i16, mut eye: i16, hair: i16) {
        if eye >= 0 && eye < 8 {
            eye += 8;
        }
        self.head = head;
        self.eye = eye;
        self.hair = hair;
        self.eye_main = eye;
    }

    pub fn set_wearing_list_char(&mut self, arr: &[i8]) {
        if arr.len() < 12 {
            self.body = -1;
            self.leg = -1;
            self.hat = -1;
            self.wing = -1;
            self.hair = -1;
            self.eye = -1;
            self.head = -1;
            self.weapon_type = -1;
            return;
        }
        self.body = arr[0] as i16;
        self.leg = arr[1] as i16;
        self.hat = arr[2] as i16;
        self.wing = arr[7] as i16;
        let mut n = self.clazz as usize;
        if n == 3 {
            n = 2;
        } else if n == 2 {
            n = 3;
        }
        self.weapon_type = arr[8 + n] as i16;
    }

    pub fn set_wearing_equip(&mut self, arr: &[i8]) {
        if arr.len() < 11 {
            return;
        }
        self.body = arr[1] as i16;
        self.leg = arr[7] as i16;
        self.hat = arr[6] as i16;
        self.wing = arr[10] as i16;
        self.weapon_type = arr[0] as i16;
    }

    pub fn get_type_part(&self, layer_idx: usize) -> i16 {
        let dir = self.direction.clamp(0, 3) as usize;
        let part = TYPE_PART_PAINT_PLAYER[dir][layer_idx];
        let fashion = |idx: usize, fallback: i16| -> i16 {
            self.id_part_fashion
                .get(idx)
                .copied()
                .filter(|&v| v != -1)
                .unwrap_or(fallback)
        };
        let default_cls = (self.clazz.clamp(0, 3)) as i16;
        match part {
            0 => {
                let v = fashion(1, self.leg);
                if v >= 0 { v } else { default_cls }
            }
            1 => {
                let v = fashion(0, self.body);
                if v >= 0 { v } else { default_cls }
            }
            2 => {
                let v = fashion(6, self.head);
                if v >= 0 { v } else { 0 }
            }
            3 => fashion(2, self.hat),
            4 => if self.eye >= 0 { self.eye } else { 8 + default_cls },
            5 => {
                let v = fashion(5, self.hair);
                if v >= 0 { v } else { default_cls }
            }
            6 => fashion(4, self.wing),
            _ => -1,
        }
    }

    pub fn reset_action(&mut self) {
        self.buff_cast_hold_ticks = 0;
        self.vx = 0;
        self.vy = 0;
        self.to_x = self.x;
        self.to_y = self.y;
        if self.action != AC_DIE {
            self.action = AC_STAND;
            self.weapon_frame = 0;
            self.f = 0;
        }
    }

    pub fn clear_eff_char_wearing(&mut self) {
        self.eff_char_wearing.clear();
    }

    pub fn add_eff_char_wearing(&mut self, wear_type: u8, id_image: i32) {
        if id_image <= 0 {
            return;
        }
        self.eff_char_wearing
            .retain(|e| e.wear_type != wear_type);
        self.eff_char_wearing
            .push(HieuUngTrangBi::new(wear_type, id_image, current_time_millis()));
    }

    pub fn set_buff(&mut self, buff: BuffDangCo) {
        if let Some(existing) = self.buffs.iter_mut().find(|b| (b.kind, b.effect) == (buff.kind, buff.effect)) {
            *existing = buff;
        } else {
            self.buff_visuals.insert((buff.kind, buff.effect), crate::effect::HinhBuff::new(buff.kind, buff.effect));
            self.buffs.push(buff);
        }
    }

    pub fn start_jump(&mut self) { self.y_jum = 0; self.jump_velocity = 10; self.jump_acceleration = 5; }

    pub fn update_effects(&mut self, game_tick: i32, now_ms: i64) {
        if self.jump_velocity != 0 || self.y_jum > 0 {
            self.y_jum += self.jump_velocity; self.jump_velocity += self.jump_acceleration;
            if self.y_jum > 72 { self.y_jum = 72; self.jump_velocity = -5; self.jump_acceleration = -2; }
            if self.y_jum <= 0 { self.y_jum = 0; self.jump_velocity = 0; self.jump_acceleration = 0; }
        }
        self.buffs.retain(|buff| buff.expires_at > now_ms);
        self.buff_visuals.retain(|key, _| self.buffs.iter().any(|buff| (buff.kind, buff.effect) == *key));
        for visual in self.buff_visuals.values_mut() { visual.update(game_tick, self.x, self.y + self.ysai); }
        for ew in &mut self.eff_char_wearing {
            ew.update(game_tick, now_ms);
        }
        for ea in &mut self.vec_eff_auto {
            ea.update(now_ms);
        }
        self.vec_eff_auto.retain(|e| !e.want_destroy);
        for ea in &mut self.vec_low_eff_auto {
            ea.update(now_ms);
        }
        self.vec_low_eff_auto.retain(|e| !e.want_destroy);
        for de in &mut self.vec_data_eff {
            if !de.sequence.is_empty() {
                let idx = (game_tick.max(0) as usize) % de.sequence.len();
                de.frame = de.sequence[idx].max(0) as usize;
            }
        }
    }

    fn dir_frame_18(&self, sub_cycle: usize) -> usize {
        let base = match self.direction {
            0 => self.frame,
            1 => 6 + self.frame,
            _ => 12 + self.frame,
        };
        base + sub_cycle * 18
    }

    fn frame_horse_21(&self, sub_cycle: usize) -> usize {
        let fh = if self.action == AC_FIRE && self.id_horse != -1 {
            (self.frame + 1).min(6)
        } else {
            self.f_horse.min(6)
        };
        let base = match self.direction {
            0 => fh,
            1 => 7 + fh,
            _ => 14 + fh,
        };
        base + sub_cycle * 21
    }

    pub fn update_action_person(&mut self) {
        self.update_action_person_with_road(false);
    }

    pub fn update_action_person_with_road(&mut self, has_road_path: bool) {
        if self.action != AC_FIRE { self.buff_cast_hold_ticks = 0; }
        if self.action == AC_DIE {
            self.type_mount = -1;
            if self.frame_die == 0 {
                if random_int(20) == 0 {
                    self.frame_die = 1;
                }
            } else if random_int(3) == 0 {
                self.frame_die = 0;
            }
            return;
        }
        match self.action {
            AC_STAND => {
                self.f += 1;
                if self.f >= A_STAND.len() {
                    self.f = 0;
                }
                self.frame = A_STAND[self.f];
                self.f_horse = self.frame;
            }
            AC_MOVE => {
                self.f += 1;
                if self.id_horse != -1 {
                    if self.f >= HORSE_MOVE.len() {
                        self.f = 0;
                    }
                } else if self.f >= A_MOVE.len() {
                    self.f = 0;
                }
                if self.vx == 0 && self.vy == 0 && !has_road_path {
                    self.action = AC_STAND;
                    self.f = 0;
                    self.frame = 0;
                    self.f_horse = 0;
                } else if self.id_horse != -1 {
                    self.f_horse = HORSE_MOVE[self.f % HORSE_MOVE.len()];
                    self.frame = 3;
                } else if self.type_mount != -1 {
                    // Exact `MainObject.java:758` (`ArrMount = {3}`): rider torso holds saddle pose 3!
                    self.frame = 3;
                    self.f_horse = 3;
                } else {
                    self.frame = A_MOVE[self.f % A_MOVE.len()];
                    self.f_horse = self.frame;
                }
            }
            AC_FIRE => {
                self.splash_timer += 1;
                self.buff_cast_hold_ticks = (self.buff_cast_hold_ticks - 1).max(0);
                let mut act = self.action as u8;
                let mut wf = self.weapon_frame as i32;
                let mut eye = self.eye as i32;
                self.plash_now.update(
                    &mut self.fplash,
                    &mut act,
                    &mut self.frame,
                    &mut wf,
                    &mut eye,
                    self.clazz,
                );
                // SplashSkill owns the actor pose. The 1250 ms effect lifetime
                // must not extend it after the animation has returned to idle.
                if act != AC_FIRE as u8 { self.buff_cast_hold_ticks = 0; }
                self.action = act as i32;
                self.weapon_frame = wf.max(0) as usize;
                self.eye = eye as i16;
                self.f_fire_horse = (self.f_fire_horse + 1) % A_STAND.len();
                self.f_horse = A_STAND[self.f_fire_horse];
                if self.action == AC_STAND {
                    self.splash_timer = 0;
                    self.fplash = 0;
                }
            }
            _ => {}
        }
    }

    pub fn effective_v_max(&self, templates: &BangMauThuCuoi) -> i32 {
        if self.type_mount >= 0 {
            self.v_max + templates.speed_of(self.type_mount)
        } else if self.id_horse >= 0 {
            self.v_max + 3
        } else {
            self.v_max
        }
    }

    /// Exact port of `MainObject.updateMount()` (`MainObject.java:2827-2918`).
    /// Returns single primary dust coord for compatibility; use `update_mount_puffs` for full Java directional dust puffs.
    pub fn update_mount(&mut self, templates: &BangMauThuCuoi) -> Option<(i32, i32)> {
        self.update_mount_puffs(templates).into_iter().next().map(|(x, y, _)| (x, y))
    }

    /// Returns directional `(dust_x, dust_y, eff_dir)` puffs when a ground mount hits stride frame 4 (`EffectEnd 55`).
    pub fn update_mount_puffs(&mut self, templates: &BangMauThuCuoi) -> Vec<(i32, i32, i32)> {
        if self.type_mount < 0 || self.action == AC_DIE {
            self.dy_mount = 0;
            self.x_mount = 0;
            self.y_mount = 0;
            self.f_mount = 0;
            return Vec::new();
        }
        let tm = self.type_mount;
        if self.action == AC_MOVE {
            self.frame = 3;
            self.f_mount += 1;
            let seq = templates.move_seq(tm, self.direction);
            if self.f_mount >= seq.len() {
                self.f_mount = 0;
            }
            self.frame_mount = seq[self.f_mount];
            match self.direction {
                DIR_LEFT => {
                    self.x_mount = templates.dx_at(tm, 1);
                    self.y_mount = templates.dy_at(tm, 1);
                    let idx = if self.frame_mount == 3 {
                        0
                    } else if self.frame_mount == 2 {
                        1
                    } else {
                        2
                    };
                    self.dy_mount = templates.dy_move(tm, idx);
                }
                DIR_RIGHT => {
                    self.x_mount = templates.dx_at(tm, 3);
                    self.y_mount = templates.dy_at(tm, 3);
                    let idx = if self.frame_mount == 3 {
                        3
                    } else if self.frame_mount == 2 {
                        4
                    } else {
                        5
                    };
                    self.dy_mount = templates.dy_move(tm, idx);
                }
                DIR_UP => {
                    self.x_mount = templates.dx_at(tm, 5);
                    self.y_mount = templates.dy_at(tm, 5);
                    let idx = if self.frame_mount == 13 {
                        6
                    } else if self.frame_mount == 12 {
                        7
                    } else {
                        8
                    };
                    self.dy_mount = templates.dy_move(tm, idx);
                }
                _ => {
                    self.x_mount = templates.dx_at(tm, 7);
                    self.y_mount = templates.dy_at(tm, 7);
                    let idx = if self.frame_mount == 8 {
                        9
                    } else if self.frame_mount == 7 {
                        10
                    } else {
                        11
                    };
                    self.dy_mount = templates.dy_move(tm, idx);
                }
            }
            if self.id_horse < 0 && self.f_mount == 4 && !templates.is_fly(tm) && !self.is_water {
                return match self.direction {
                    DIR_LEFT => vec![(self.x + 19, self.y - 5, DIR_LEFT)],
                    DIR_RIGHT => vec![(self.x - 11, self.y - 5, DIR_RIGHT)],
                    DIR_UP => vec![(self.x - 14, self.y - 7, 3), (self.x + 16, self.y - 7, 2)],
                    _ => vec![(self.x - 15, self.y - 10, 3), (self.x + 17, self.y - 10, 2)],
                };
            }
        } else if self.action == AC_STAND {
            self.f_mount = 0;
            match self.direction {
                DIR_LEFT => {
                    self.frame_mount = if self.frame == 1 { 1 } else { 0 };
                    self.x_mount = templates.dx_at(tm, 0);
                    self.y_mount = templates.dy_at(tm, 0);
                    self.dy_mount = templates.dy_stand(tm, 0);
                }
                DIR_RIGHT => {
                    self.frame_mount = if self.frame == 1 { 1 } else { 0 };
                    self.x_mount = templates.dx_at(tm, 2);
                    self.y_mount = templates.dy_at(tm, 2);
                    self.dy_mount = templates.dy_stand(tm, 1);
                }
                DIR_UP => {
                    self.frame_mount = if self.frame == 1 { 11 } else { 10 };
                    self.x_mount = templates.dx_at(tm, 4);
                    self.y_mount = templates.dy_at(tm, 4);
                    self.dy_mount = templates.dy_stand(tm, 2);
                }
                _ => {
                    self.frame_mount = if self.frame == 1 { 6 } else { 5 };
                    self.x_mount = templates.dx_at(tm, 6);
                    self.y_mount = templates.dy_at(tm, 6);
                    self.dy_mount = templates.dy_stand(tm, 3);
                }
            }
        }
        Vec::new()
    }

    pub fn update_eye(&mut self) {
        if self.eye < 8 && self.eye_main >= 8 {
            self.eye = self.eye_main;
        }
    }

    pub fn update_other_player(
        &mut self,
        map: &BanDo,
        templates: &BangMauThuCuoi,
    ) -> Vec<(i32, i32, i32)> {
        let spd = self.effective_v_max(templates);
        if matches!(self.action, AC_FIRE | AC_DIE) {
            self.vx = 0;
            self.vy = 0;
        } else {
            self.move_toward_target_on_map(map, templates, spd);
        }
        self.x += self.vx;
        self.y += self.vy;
        self.update_action_person();
        let dust = self.update_mount_puffs(templates);
        if let Some(pet) = &mut self.companion {
            pet.update(self.x, self.y, spd, map);
        }
        self.update_eye();
        self.y_sort = self.y + self.ysai;
        dust
    }

    pub fn mark_monster_dead(&mut self, now_ms: i64) {
        if self.monster_died_at_ms.is_none() {
            self.monster_died_at_ms = Some(now_ms);
        }
        self.hp = 0;
        self.is_die = true;
        self.action = AC_DIE;
        self.vx = 0;
        self.vy = 0;
        self.to_x = self.x;
        self.to_y = self.y;
        self.pending_monster_cast = None;
    }

    /// MainMonster.Reveive / ReveiceMonster: respawn near the original anchor on walkable ground.
    pub fn revive_monster(&mut self, map: &BanDo) {
        let mut spawn = (self.x_anchor, self.y_anchor);
        if self.type_monster != 7 {
            for _ in 0..15 {
                let candidate = (self.x_anchor + random_int(97) - 48, self.y_anchor + random_int(97) - 48);
                if !matches!(map.get_tile(candidate.0, candidate.1), 1 | -1) {
                    spawn = candidate;
                    break;
                }
            }
        }
        (self.x, self.y) = spawn;
        (self.to_x, self.to_y) = spawn;
        self.is_die = false;
        self.action = AC_STAND;
        self.f = 0;
        self.fplash = 0;
        self.vx = 0;
        self.vy = 0;
        self.hp = self.max_hp;
        self.monster_died_at_ms = None;
        self.quest_kill_credited = false;
        self.is_move = false;
        self.pending_monster_cast = None;
        self.detonate_at_destination = false;
        self.time_tick = 0;
        self.buffs.clear();
        self.y_sort = self.y + self.ysai;
    }

    pub fn update_monster_lifecycle(&mut self, map: &BanDo, tick: i32, now_ms: i64) {
        if self.hp <= 0 || self.is_die || self.action == AC_DIE {
            self.mark_monster_dead(now_ms);
            let elapsed = now_ms.saturating_sub(self.monster_died_at_ms.unwrap()) / 1000;
            let delay = i64::from(self.monster_revive_seconds) - i64::from(self.type_monster == 7);
            if self.monster_revive_seconds >= 0 && elapsed > delay && (self.type_monster == 7 || tick % 10 == 0) {
                self.revive_monster(map);
            }
        }
    }

    pub fn update_monster(&mut self, map: &BanDo, player_x: i32, player_y: i32) {
        if self.is_die && self.action != AC_DIE {
            self.action = AC_DIE;
        }
        if !self.is_die {
            if self.detonate_at_destination || self.pending_monster_cast.is_some() {
                self.move_to_xy_exact();
            } else if self.is_server_control && self.is_move {
                self.move_to_xy();
            } else {
                self.auto_move_monster(player_x, player_y);
            }
            let _ = map;
            self.x += self.vx;
            self.y += self.vy;

            let dir_idx = self.direction.min(2).max(0) as usize;
            let ac_idx = (self.action as usize).min(4);
            let len = match self.type_monster {
                2 => MON_0102[ac_idx][dir_idx].len(),
                _ => MON_012[ac_idx][dir_idx].len(),
            };
            self.f += 1;
            if self.f >= len {
                self.f = 0;
                if self.action == AC_HIT || self.action == AC_FIRE {
                    self.action = AC_STAND;
                    self.vx = 0;
                    self.vy = 0;
                }
            }
            if self.action == AC_MOVE && self.vx == 0 && self.vy == 0 {
                self.action = AC_STAND;
                self.f = 0;
            }
        }
        self.y_sort = self.y + self.ysai;
    }

    fn auto_move_monster(&mut self, px: i32, py: i32) {
        if matches!(self.type_monster, 12 | 13 | 16 | 17 | 18) {
            return;
        }
        if distance(self.x, self.y, self.x_anchor, self.y_anchor) > self.limit_move + self.limit_move / 2 {
            self.to_x = self.x_anchor;
            self.to_y = self.y_anchor;
            self.move_to_xy();
            return;
        }
        self.time_tick += 1;
        if self.action != AC_DIE {
            if self.time_stand > 0 {
                self.time_tick = 0;
                self.action = AC_STAND;
                self.vx = 0;
                self.vy = 0;
                self.time_stand -= 1;
            } else if distance(self.x + self.vx, self.y + self.vy, px, py) < 50 {
                if self.action == AC_MOVE
                    && (self.time_tick > self.time_auto_action / 2 || random_int(12) == 0)
                {
                    self.time_tick = 0;
                    self.action = AC_STAND;
                    self.vx = 0;
                    self.vy = 0;
                    self.direction = if self.x > px { DIR_LEFT } else { DIR_RIGHT };
                } else if self.action == AC_STAND && self.time_tick > self.time_auto_action {
                    self.time_tick = 0;
                    self.action = AC_MOVE;
                    self.direction = random_int(4);
                    self.set_speed_in_direction((self.v_max - 2).max(1));
                }
            } else if self.action == AC_MOVE {
                if self.time_tick > self.time_auto_action
                    || random_int(16) == 0
                    || distance(self.x + self.vx, self.y + self.vy, self.x_anchor, self.y_anchor)
                        >= self.limit_move - self.v_max
                {
                    self.time_tick = 0;
                    self.action = AC_STAND;
                    self.vx = 0;
                    self.vy = 0;
                }
            } else if self.action == AC_STAND && self.time_tick > self.time_auto_action {
                self.time_tick = 0;
                self.action = AC_MOVE;
                self.direction = random_int(4);
                self.set_speed_in_direction((self.v_max - 2).max(1));
            }
        }
    }

    pub fn set_speed_in_direction(&mut self, max: i32) {
        let a = random_range(max - 2, max + 1);
        match self.direction {
            DIR_UP => {
                self.vy = -a;
                self.vx = 0;
            }
            DIR_DOWN => {
                self.vy = a;
                self.vx = 0;
            }
            DIR_LEFT => {
                self.vx = -a;
                self.vy = 0;
            }
            DIR_RIGHT => {
                self.vx = a;
                self.vy = 0;
            }
            _ => {}
        }
    }

    pub fn move_to_xy(&mut self) {
        self.move_to_xy_with_speed(self.v_max);
    }

    pub fn move_to_xy_with_speed(&mut self, spd: i32) {
        let spd = spd.max(1);
        if (self.x - self.to_x).abs() > spd {
            self.vy = 0;
            self.action = AC_MOVE;
            if self.x > self.to_x {
                self.vx = -spd;
                self.prev_dir = self.direction;
                self.direction = DIR_LEFT;
            } else {
                self.vx = spd;
                self.prev_dir = self.direction;
                self.direction = DIR_RIGHT;
            }
        } else if (self.y - self.to_y).abs() > spd {
            self.vx = 0;
            self.action = AC_MOVE;
            if self.y > self.to_y {
                self.vy = -spd;
                self.prev_dir = self.direction;
                self.direction = DIR_UP;
            } else {
                self.vy = spd;
                self.prev_dir = self.direction;
                self.direction = DIR_DOWN;
            }
        } else {
            self.vx = 0;
            self.vy = 0;
        }
    }

    pub fn move_to_xy_exact(&mut self) {
        self.move_to_xy_exact_with_speed(self.v_max);
    }

    pub fn move_to_xy_exact_with_speed(&mut self, spd: i32) {
        let spd = spd.max(1);
        if self.x != self.to_x {
            self.vy = 0;
            self.action = AC_MOVE;
            let diff = (self.x - self.to_x).abs();
            let step = diff.min(spd);
            if self.x > self.to_x {
                self.vx = -step;
                self.prev_dir = self.direction;
                self.direction = DIR_LEFT;
            } else {
                self.vx = step;
                self.prev_dir = self.direction;
                self.direction = DIR_RIGHT;
            }
        } else if self.y != self.to_y {
            self.vx = 0;
            self.action = AC_MOVE;
            let diff = (self.y - self.to_y).abs();
            let step = diff.min(spd);
            if self.y > self.to_y {
                self.vy = -step;
                self.prev_dir = self.direction;
                self.direction = DIR_UP;
            } else {
                self.vy = step;
                self.prev_dir = self.direction;
                self.direction = DIR_DOWN;
            }
        } else {
            self.vx = 0;
            self.vy = 0;
            self.action = AC_STAND;
        }
    }

    fn move_toward_target_on_map(
        &mut self,
        map: &BanDo,
        templates: &BangMauThuCuoi,
        tolerance: i32,
    ) {
        let speed = self.effective_v_max(templates).max(1);
        let fly = templates.is_fly(self.type_mount);
        let previous_action = self.action;
        let dx = self.to_x - self.x;
        let dy = self.to_y - self.y;
        let mut axes = [(dx, 0), (0, dy)];
        // Keep the travel axis through a diagonal update from the server.
        if tolerance > 0 && matches!(self.direction, DIR_UP | DIR_DOWN) {
            axes.swap(0, 1);
        }
        for (vx, vy) in axes {
            if vx.abs().max(vy.abs()) <= tolerance {
                continue;
            }
            self.vx = vx.clamp(-speed, speed);
            self.vy = vy.clamp(-speed, speed);
            self.action = AC_MOVE;
            self.set_move_inner(false, map, speed, fly);
            let direction = match (self.vx, self.vy) {
                (x, _) if x < 0 => DIR_LEFT,
                (x, _) if x > 0 => DIR_RIGHT,
                (_, y) if y < 0 => DIR_UP,
                (_, y) if y > 0 => DIR_DOWN,
                _ => continue,
            };
            self.prev_dir = self.direction;
            self.direction = direction;
            return;
        }
        self.vx = 0;
        self.vy = 0;
        self.set_move_inner(false, map, speed, fly);
        self.action = if previous_action == AC_MOVE { AC_STAND } else { previous_action };
    }

    pub fn set_move(&mut self, auto_slide: bool, map: &BanDo) {
        self.set_move_inner(auto_slide, map, self.v_max, false);
    }

    pub fn set_move_with_mount(
        &mut self,
        auto_slide: bool,
        map: &BanDo,
        templates: &BangMauThuCuoi,
    ) {
        let spd = self.effective_v_max(templates);
        let is_fly = templates.is_fly(self.type_mount);
        self.set_move_inner(auto_slide, map, spd, is_fly);
    }

    fn set_move_inner(&mut self, auto_slide: bool, map: &BanDo, spd: i32, is_fly: bool) {
        if map.map_w <= 0 || map.map_h <= 0 {
            return;
        }
        let is_pass = |t: i32| t == T_MAP_NORMAL || t == T_MAP_SLOW;
        let mid_tile = map.get_tile(self.x + self.vx / 2, self.y + self.vy / 2);
        let end_tile = map.get_tile(self.x + self.vx, self.y + self.vy);
        let blocked = !is_pass(mid_tile) || !is_pass(end_tile);

        if !blocked && end_tile == T_MAP_SLOW && !is_fly {
            let slow_v = (spd - 1).max(1);
            self.vy = self.vy.clamp(-slow_v, slow_v);
            self.vx = self.vx.clamp(-slow_v, slow_v);
            if !is_pass(map.get_tile(self.x + self.vx, self.y + self.vy)) {
                self.vx = 0;
                self.vy = 0;
            }
        } else {
            if blocked {
                // First try stepping as close as possible up to the solid tile edge before sliding/stopping
                let mut clamped_vx = 0;
                let mut clamped_vy = 0;
                if self.vx != 0 {
                    let sign = self.vx.signum();
                    for step in 1..=self.vx.abs() {
                        if is_pass(map.get_tile(self.x + sign * step, self.y)) {
                            clamped_vx = sign * step;
                        } else {
                            break;
                        }
                    }
                }
                if self.vy != 0 {
                    let sign = self.vy.signum();
                    for step in 1..=self.vy.abs() {
                        if is_pass(map.get_tile(self.x + clamped_vx, self.y + sign * step)) {
                            clamped_vy = sign * step;
                        } else {
                            break;
                        }
                    }
                }
                if clamped_vx != 0 || clamped_vy != 0 {
                    self.vx = clamped_vx;
                    self.vy = clamped_vy;
                } else if auto_slide {
                    self.set_auto_move_near_spd(map, spd);
                } else {
                    self.action = AC_STAND;
                    self.vx = 0;
                    self.vy = 0;
                }
            }
            // Final hard guarantee: NEVER allow `(x + vx, y + vy)` to enter a solid/null tile!
            if (self.vx != 0 || self.vy != 0)
                && (!is_pass(map.get_tile(self.x + self.vx / 2, self.y + self.vy / 2))
                    || !is_pass(map.get_tile(self.x + self.vx, self.y + self.vy)))
            {
                self.vx = 0;
                self.vy = 0;
                if self.action == AC_MOVE {
                    self.action = AC_STAND;
                }
            }
        }
        self.is_water = !is_fly && map.get_tile(self.x + self.vx, self.y + self.vy) == T_MAP_SLOW;
        self.dy_water = if self.is_water { 3 } else { 0 };
    }

    /// Runs ONLY on map spawn / area change if the server placed the character inside a `T_MAP_STAND` tile.
    pub fn unstuck_from_solid_tile(&mut self, map: &BanDo) {
        if map.map_w <= 0 || map.map_h <= 0 {
            return;
        }
        let cur = map.get_tile(self.x, self.y);
        if cur == T_MAP_STAND || cur == T_MAP_NULL {
            let mut radius = 24;
            let base_x = self.x * 1000;
            let base_y = self.y * 1000;
            let mut ang = 0;
            let mut tries = 0;
            while tries < 200 {
                tries += 1;
                let nx = base_x + cos_deg(ang) * radius;
                let ny = base_y + sin_deg(ang) * radius;
                if nx >= 0 && ny >= 0 {
                    let t = map.get_tile(nx / 1000, ny / 1000);
                    if t == T_MAP_NORMAL || t == T_MAP_SLOW {
                        self.x = nx / 1000;
                        self.y = ny / 1000;
                        self.to_x = self.x;
                        self.to_y = self.y;
                        self.reset_action();
                        break;
                    }
                }
                ang += 44;
                if ang >= 360 {
                    ang = 0;
                    radius += 24;
                }
            }
        }
    }

    fn set_auto_move_near_spd(&mut self, map: &BanDo, spd: i32) {
        let is_pass = |t: i32| t == T_MAP_NORMAL || t == T_MAP_SLOW;
        if self.vy != 0 {
            let idx = map.get_index(self.x + self.vx, self.y + self.vy);
            if idx % map.map_w.max(1) > 0
                && is_pass(map.get_tile(self.x - spd, self.y))
                && is_pass(map.get_tile(self.x + self.vx - W_TILE, self.y + self.vy))
                && is_pass(map.get_tile(self.x + self.vx - W_TILE, self.y))
            {
                self.vx = -spd;
                self.direction = DIR_LEFT;
                self.vy = 0;
            } else if idx % map.map_w.max(1) < map.map_w - 1
                && is_pass(map.get_tile(self.x + spd, self.y))
                && is_pass(map.get_tile(self.x + self.vx + W_TILE, self.y + self.vy))
                && is_pass(map.get_tile(self.x + self.vx + W_TILE, self.y))
            {
                self.vx = spd;
                self.direction = DIR_RIGHT;
                self.vy = 0;
            } else {
                self.vy = 0;
            }
        } else if self.vx != 0 {
            if is_pass(map.get_tile(self.x, self.y - spd))
                && is_pass(map.get_tile(self.x + self.vx, self.y + self.vy - W_TILE))
                && is_pass(map.get_tile(self.x, self.y + self.vy - W_TILE))
            {
                self.vy = -spd;
                self.direction = DIR_UP;
                self.vx = 0;
            } else if is_pass(map.get_tile(self.x, self.y + spd))
                && is_pass(map.get_tile(self.x + self.vx, self.y + self.vy + W_TILE))
                && is_pass(map.get_tile(self.x, self.y + self.vy + W_TILE))
            {
                self.vy = spd;
                self.direction = DIR_DOWN;
                self.vx = 0;
            } else {
                self.vx = 0;
            }
        }
        if self.vx == 0 && self.vy == 0 {
            self.action = AC_STAND;
        }
    }

    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        is_focused: bool,
        buffs: Option<&crate::effect::QuanLyHieuUng>,
    ) {
        if self.is_npc_server {
            if let Some(ref sub_img) = self.npc_server_sub_img {
                let nf = self.n_frame.max(1);
                let fh = (sub_img.height / nf).max(1);
                let f_idx = if self.npc_server_frames.is_empty() {
                    (game_tick.max(0) / 5) % nf
                } else {
                    let seq_i = (game_tick.max(0) as usize / 2) % self.npc_server_frames.len();
                    (self.npc_server_frames[seq_i] as i32).clamp(0, nf - 1)
                };
                g.draw_region(
                    sub_img,
                    0,
                    f_idx * fh,
                    sub_img.width,
                    fh,
                    TRANS_NONE,
                    self.x,
                    self.y,
                    HCENTER | BOTTOM,
                    false,
                );
            }
            if self.id_image != 127 {
                let mut clone_p = self.clone();
                clone_p.x = self.x + self.npc_server_dx;
                clone_p.y = self.y + self.npc_server_dy;
                clone_p.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, 2, false, buffs);
                if !is_focused && !self.name_giaotiep.is_empty() {
                    fonts.tahoma_7b_yellow.draw_string(
                        g,
                        &self.name_giaotiep,
                        clone_p.x,
                        clone_p.y - 70,
                        ALIGN_CENTER,
                        false,
                    );
                }
            }
            return;
        }
        match self.type_object {
            CAT_NPC => self.paint_npc(g, assets, fonts, parts, world_imgs, session, game_tick, is_focused, buffs),
            CAT_MONSTER => {
                if let Some(effects) = buffs { effects.paint_actor_buffs(self, g, game_tick, false); }
                self.paint_monster(g, assets, fonts, world_imgs, session, game_tick, is_focused);
            }
            _ => self.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, -1, !is_focused, buffs),
        }
    }

    fn paint_dyn_eff_layer(
        g: &mut DoHoa,
        parts: &mut KhoAnhBoPhan,
        eff_id: i16,
        x: i32,
        y: i32,
        period: usize,
        is_horse: bool,
        obj: &DoiTuongGame,
        dir_trans: i32,
        game_tick: i32,
        session: Option<&PhienMang>,
        draw_bottom: bool,
        draw_top: bool,
    ) -> bool {
        if eff_id < 0 {
            return false;
        }
        let Some((img, eff)) = parts.get_eff_mat_na(eff_id, game_tick, session) else {
            return false;
        };
        if eff.list_frames.is_empty() {
            return false;
        }
        let img = img.clone();
        let eff = eff.clone();
        let divisor = if is_horse { 21 } else { 18 };
        let n_sub = (eff.list_frames.len() / divisor).max(1);
        let sub = ((game_tick.max(0) as usize) / period.max(1)) % n_sub;
        let f_idx = if is_horse {
            obj.frame_horse_21(sub)
        } else {
            obj.dir_frame_18(sub)
        };
        if draw_bottom {
            eff.paint_char_part_frame(g, &img, x, y, f_idx, dir_trans, false);
        }
        if draw_top {
            eff.paint_char_part_frame(g, &img, x, y, f_idx, dir_trans, true);
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_player(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        name_color: i32,
        draw_name: bool,
        buffs: Option<&crate::effect::QuanLyHieuUng>,
    ) {
        if self.is_tan_hinh || buffs.is_some_and(|effects| effects.hides_actor(self)) { return; }
        let mut posed;
        let actor = if let Some((direction, finish_weapon)) = buffs.and_then(|effects| effects.finishing_pose(self)) {
            posed = self.clone();
            posed.direction = direction;
            posed.action = AC_FIRE;
            posed.fplash = 6;
            posed.frame = 5;
            if finish_weapon { posed.weapon_frame = 6; }
            &posed
        } else { self };
        actor.paint_player_pose(g, assets, fonts, parts, world_imgs, session, game_tick, name_color, draw_name, buffs);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_player_pose(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        name_color: i32,
        draw_name: bool,
        buffs: Option<&crate::effect::QuanLyHieuUng>,
    ) {
        if self.action == AC_DIE {
            if let Some(ref sh) = assets.img_shadow {
                g.draw_image(sh, self.x + 1, self.y + 1, HCENTER | VCENTER, true);
            }
            if let Some(effects) = buffs { effects.paint_actor_buffs(self, g, game_tick, false); }
            assets.fra_player_die.draw_frame(0, self.x + 1, self.y - self.ysai + 5, 0, HCENTER | BOTTOM, g);
            if self.frame_die == 0 {
                if let Some(ref eye_die) = assets.img_eye_die {
                    g.draw_image(eye_die, self.x + 1, self.y - self.ysai + 5 - 24, HCENTER | TOP, true);
                }
            }
            if draw_name {
                self.paint_name(g, assets, fonts, world_imgs, session, game_tick, name_color);
            }
            return;
        }

        // 1. Ground shadow (`MainObject.java:1029`: only when not Henshin and not riding `idHorse`)
        if self.id_image_henshin < 0 && self.id_horse < 0 {
            if let Some(ref sh) = assets.img_shadow {
                g.draw_image(sh, self.x + 1, self.y - self.ysai + 2, HCENTER | VCENTER, true);
            }
        }

        // 2. Low auto-effects (`veclowEffauto`) & top layer of attached `vecDataSkillEff` (`MainObject.java:1033-1034`)
        if let Some(effects) = buffs { effects.paint_actor_buffs(self, g, game_tick, false); }
        for ea in &self.vec_low_eff_auto {
            let (opt_img, opt_eff) = parts.get_eff_auto(ea.id_image, game_tick, session);
            if let Some(img) = opt_img.cloned() {
                if let Some(ref inline) = ea.inline_eff {
                    inline.paint_at(g, &img, self.x + ea.dx, self.y + ea.dy, ea.f);
                } else if let Some(tmpl) = opt_eff.cloned() {
                    tmpl.paint_at(g, &img, self.x + ea.dx, self.y + ea.dy, ea.f);
                }
            }
        }
        for de in &self.vec_data_eff {
            if let Some((img, _)) = parts.get_eff_mat_na(de.id_eff, game_tick, session) {
                let img = img.clone();
                de.paint_top_parts(g, &img, self.x, self.y);
            }
        }

        let dir_trans = if self.direction == DIR_RIGHT { 2 } else { 0 };

        // 3. `DataSkillEff` `id_horse` bottom layer (classic 3x5 mounts draw at `layer_idx == 1` & post-loop per `MainObject.java:1197,1222`)
        let mount_dy_rider = if self.type_mount >= 0 { self.dy_mount } else { 0 };
        let (mount_x, mount_y) = self.mount_origin();
        if self.id_horse >= 0 {
            let _ = Self::paint_dyn_eff_layer(
                g,
                parts,
                self.id_horse,
                mount_x,
                mount_y,
                5,
                true,
                self,
                dir_trans,
                game_tick,
                session,
                true,
                false,
            );
        }

        // 4. Henshin monster transformation sprite (`MainObject.java:1048-1067`)
        if self.id_image_henshin >= 0 {
            if let Some(himg) = world_imgs.get_monster_img(self.id_image_henshin, session).cloned() {
                let hw = (himg.width / 2).max(1);
                let hh = (himg.height / 3).max(1);
                let d_idx = self.direction.min(2).max(0) as usize;
                let ac_idx = (self.action as usize).min(4);
                let fid = MON_012[ac_idx][d_idx][self.f.min(5)] as i32;
                let trans = if self.direction > 2 { TRANS_MIRROR } else { TRANS_NONE };
                g.draw_region(
                    &himg,
                    (fid / 3) * hw,
                    (fid % 3) * hh,
                    hw,
                    hh,
                    trans,
                    self.x,
                    self.y - self.dy + self.dy_water,
                    HCENTER | BOTTOM,
                    false,
                );
                if draw_name {
                    self.paint_name(g, assets, fonts, world_imgs, session, game_tick, name_color);
                }
                return;
            }
        }

        let eff_y = self.y - mount_dy_rider + self.dy_water - self.y_jum;
        let part_y = self.y - self.ysai - self.dy + self.dy_water - self.y_jum - mount_dy_rider;

        let is_active_gun_blast = self.action == AC_FIRE && self.clazz == 3 && self.weapon_frame >= 4;
        let weapon_before = !is_active_gun_blast
            && (self.direction == 0 || self.direction == 2 || self.direction == 3)
            && ((self.clazz == 3 && self.frame != 4) || (self.clazz != 3 && self.frame != 5));

        // 5. Weapon + `idWeaPon` dynamic aura (`MainObject.java:1068-1079`)
        if weapon_before {
            self.paint_weapon_with_mount(g, parts, session, mount_dy_rider, game_tick);
            if self.action != AC_FIRE {
                let _ = Self::paint_dyn_eff_layer(
                    g,
                    parts,
                    self.id_weapon,
                    self.x,
                    eff_y,
                    5,
                    false,
                    self,
                    dir_trans,
                    game_tick,
                    session,
                    true,
                    true,
                );
            }
        }

        // 6. Cloak (`idPhiPhong`) bottom layer when facing Down/Left/Right (`MainObject.java:1129-1131`)
        if self.direction != DIR_UP {
            let _ = Self::paint_dyn_eff_layer(
                g,
                parts,
                self.id_phi_phong,
                self.x,
                eff_y,
                10,
                false,
                self,
                dir_trans,
                game_tick,
                session,
                true,
                false,
            );
        }

        // 7. Full-body `DataSkillEff` transformation (`idBienhinh`, `MainObject.java:1140-1143`)
        let has_bienhinh = Self::paint_dyn_eff_layer(
            g,
            parts,
            self.id_bienhinh,
            self.x,
            eff_y,
            6,
            false,
            self,
            dir_trans,
            game_tick,
            session,
            true,
            true,
        );

        // 8. 8-layer character body/armor/hair/hat/wing/cloak/mask stack (`MainObject.java:1144-1218`)
        let dir = self.direction.clamp(0, 3) as usize;
        for layer_idx in 0..8 {
            let by = TYPE_PART_PAINT_PLAYER[dir][layer_idx];
            if self.direction == DIR_UP {
                let _ = Self::paint_dyn_eff_layer(
                    g,
                    parts,
                    self.id_phi_phong,
                    self.x,
                    eff_y,
                    10,
                    false,
                    self,
                    dir_trans,
                    game_tick,
                    session,
                    true,
                    true,
                );
                if by == 2 {
                    let _ = Self::paint_dyn_eff_layer(
                        g,
                        parts,
                        self.id_matna,
                        self.x,
                        eff_y,
                        5,
                        false,
                        self,
                        dir_trans,
                        game_tick,
                        session,
                        true,
                        true,
                    );
                }
            } else if by == 4 && self.paint_matna_truoc_non {
                let _ = Self::paint_dyn_eff_layer(
                    g,
                    parts,
                    self.id_matna,
                    self.x,
                    eff_y,
                    5,
                    false,
                    self,
                    dir_trans,
                    game_tick,
                    session,
                    true,
                    true,
                );
            }

            if (by != 6 && by != 4)
                || (by == 6 && self.direction == 1 && layer_idx == 7)
                || (by == 6 && self.direction != 1 && layer_idx == 0)
                || (by == 4 && self.direction != 1)
            {
                if by == 6
                    && Self::paint_dyn_eff_layer(
                        g,
                        parts,
                        self.id_wing,
                        self.x,
                        eff_y,
                        6,
                        false,
                        self,
                        dir_trans,
                        game_tick,
                        session,
                        true,
                        true,
                    )
                {
                    continue;
                }
                if has_bienhinh && matches!(by, 0 | 1 | 2 | 3 | 5) {
                    continue;
                }
                if by == 1
                    && Self::paint_dyn_eff_layer(
                        g,
                        parts,
                        self.id_body,
                        self.x,
                        eff_y,
                        6,
                        false,
                        self,
                        dir_trans,
                        game_tick,
                        session,
                        true,
                        true,
                    )
                {
                    continue;
                }
                // Exact `MainObject.java:782-787`: when riding `type_mount`, skip `leg` (`layer_idx == 1`) and paint background mount (`paintMount_Sau`)!
                if self.type_mount >= 0 && self.id_horse < 0 && layer_idx == 1 {
                    self.paint_mount_sprite(g, world_imgs, session, false);
                    continue;
                }
                if by == 0
                    && Self::paint_dyn_eff_layer(
                        g,
                        parts,
                        self.id_leg,
                        self.x,
                        eff_y,
                        6,
                        false,
                        self,
                        dir_trans,
                        game_tick,
                        session,
                        true,
                        true,
                    )
                {
                    continue;
                }
                if by == 5
                    && Self::paint_dyn_eff_layer(
                        g,
                        parts,
                        self.id_hair,
                        self.x,
                        eff_y,
                        6,
                        false,
                        self,
                        dir_trans,
                        game_tick,
                        session,
                        true,
                        true,
                    )
                {
                    continue;
                }

                let part_id = self.get_type_part(layer_idx);
                if part_id >= 0 {
                    let cp = parts.get_char_part(by, part_id, game_tick, session).clone();
                    cp.paint(g, assets, self.x, part_y, self.direction, self.frame, game_tick);
                    if by == 6 && self.direction != DIR_UP {
                        let _ = Self::paint_dyn_eff_layer(
                            g,
                            parts,
                            self.id_phi_phong,
                            self.x,
                            eff_y,
                            10,
                            false,
                            self,
                            dir_trans,
                            game_tick,
                            session,
                            true,
                            true,
                        );
                    }
                }
            }

            if by == 3 && !self.paint_matna_truoc_non && self.direction != DIR_UP {
                let _ = Self::paint_dyn_eff_layer(
                    g,
                    parts,
                    self.id_matna,
                    self.x,
                    eff_y,
                    5,
                    false,
                    self,
                    dir_trans,
                    game_tick,
                    session,
                    true,
                    true,
                );
            }
        }

        // 9. Cloak (`idPhiPhong`) top layer + foreground weapon + `idHorse` top layer (`MainObject.java:1219-1253`)
        if self.direction != DIR_UP {
            let _ = Self::paint_dyn_eff_layer(
                g,
                parts,
                self.id_phi_phong,
                self.x,
                eff_y,
                10,
                false,
                self,
                dir_trans,
                game_tick,
                session,
                false,
                true,
            );
        }

        if !weapon_before {
            self.paint_weapon_with_mount(g, parts, session, mount_dy_rider, game_tick);
            if self.action != AC_FIRE {
                let _ = Self::paint_dyn_eff_layer(
                    g,
                    parts,
                    self.id_weapon,
                    self.x,
                    eff_y,
                    5,
                    false,
                    self,
                    dir_trans,
                    game_tick,
                    session,
                    true,
                    true,
                );
            }
        }

        // Foreground mount layer (`MainObject.paintMount_Truoc`, `MainObject.java:1222`)
        if self.type_mount >= 0 && self.id_horse < 0 {
            self.paint_mount_sprite(g, world_imgs, session, true);
        }

        if self.id_horse >= 0 {
            let _ = Self::paint_dyn_eff_layer(
                g,
                parts,
                self.id_horse,
                mount_x,
                mount_y,
                5,
                true,
                self,
                dir_trans,
                game_tick,
                session,
                false,
                true,
            );
        }

        // 10. Bottom layer of `vecDataSkillEff` + water splash (`MainObject.java:1256-1266`)
        for de in &self.vec_data_eff {
            if let Some((img, _)) = parts.get_eff_mat_na(de.id_eff, game_tick, session) {
                let img = img.clone();
                de.paint_bottom_parts(g, &img, self.x, self.y);
            }
        }

        if self.is_water && self.dy == 0 {
            if let Some(ref wimg) = assets.img_water {
                let n11 = if self.direction == 2 { 3 } else if self.direction == 3 { -1 } else { 1 };
                let sy = (if self.action != 0 { 2 } else { 0 }) * 17 + (game_tick / 2 % 2) * 17;
                g.draw_region(wimg, 0, sy, 28, 17, TRANS_NONE, self.x + n11, self.y - self.ysai - 2 + self.dy_water, HCENTER | VCENTER, true);
            }
        }

        // 11. Animated title badge (`idName`, `MainObject.java:1272-1282`)
        if self.id_name >= 0 {
            if let Some((img, eff)) = parts.get_eff_mat_na(self.id_name, game_tick, session) {
                if !eff.list_frames.is_empty() {
                    let img = img.clone();
                    let eff = eff.clone();
                    let fname = ((game_tick.max(0) as usize) / 5) % eff.list_frames.len().max(1);
                    eff.paint_char_part_frame(g, &img, self.x, eff_y, fname, 0, false);
                    eff.paint_char_part_frame(g, &img, self.x, eff_y, fname, 0, true);
                }
            }
        }

        // 12. Overhead name + clan + PK flag (`MainObject.java:1284-1286`)
        if draw_name {
            self.paint_name(g, assets, fonts, world_imgs, session, game_tick, name_color);
        }

        // 13. Foreground `vecEffauto` + high-tier equipment upgrade stars `EffectCharWearing` (`Player.java:222`)
        for ea in &self.vec_eff_auto {
            let (opt_img, opt_eff) = parts.get_eff_auto(ea.id_image, game_tick, session);
            if let Some(img) = opt_img.cloned() {
                if let Some(ref inline) = ea.inline_eff {
                    inline.paint_at(g, &img, self.x + ea.dx, self.y + ea.dy, ea.f);
                } else if let Some(tmpl) = opt_eff.cloned() {
                    tmpl.paint_at(g, &img, self.x + ea.dx, self.y + ea.dy, ea.f);
                }
            }
        }
        if !self.eff_char_wearing.is_empty() {
            let now_ms = current_time_millis();
            for ew in &self.eff_char_wearing {
                if let Some(fra) = parts.get_eff_wearing_img(ew.id_image, game_tick, session).cloned() {
                    ew.paint(g, self.x, self.y, now_ms, &fra);
                }
            }
        }
    }

    /// Exact port of `MainObject.paintShowPlayer` (`MainObject.java:1508-1618`), used in `TabMySeftNew`, `SelectChar`, and `CreateChar`.
    pub fn paint_show_player(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        parts: &mut KhoAnhBoPhan,
        session: Option<&PhienMang>,
        x: i32,
        y: i32,
        dir: i32,
        game_tick: i32,
    ) {
        let mut fake = self.clone();
        fake.x = x;
        fake.y = y;
        fake.direction = dir;
        fake.frame = ((game_tick.max(0) / 6) % 2) as usize;
        fake.type_mount = -1;
        fake.dy_mount = 0;

        if fake.wing == -1 && fake.id_part_fashion.get(4).copied().unwrap_or(-1) == -1 {
            let _ = Self::paint_dyn_eff_layer(
                g,
                parts,
                fake.id_phi_phong,
                x,
                y,
                10,
                false,
                &fake,
                0,
                game_tick,
                session,
                true,
                true,
            );
        }
        let _ = Self::paint_dyn_eff_layer(
            g,
            parts,
            fake.id_weapon,
            x,
            y,
            5,
            false,
            &fake,
            0,
            game_tick,
            session,
            true,
            true,
        );
        if let Some(ref sh) = assets.img_shadow {
            g.draw_image(sh, x + 1, y + 2, HCENTER | VCENTER, true);
        }
        fake.paint_weapon_with_mount(g, parts, session, 0, game_tick);

        let dir_u = dir.clamp(0, 3) as usize;
        for layer_idx in 0..7 {
            let by = TYPE_PART_PAINT_PLAYER[0][layer_idx];
            if by == 5
                && Self::paint_dyn_eff_layer(g, parts, fake.id_hair, x, y + 2, 6, false, &fake, 0, game_tick, session, true, true)
            {
                continue;
            }
            if by == 1
                && Self::paint_dyn_eff_layer(g, parts, fake.id_body, x, y + 2, 6, false, &fake, 0, game_tick, session, true, true)
            {
                continue;
            }
            if by == 0
                && Self::paint_dyn_eff_layer(g, parts, fake.id_leg, x, y + 2, 6, false, &fake, 0, game_tick, session, true, true)
            {
                continue;
            }
            if by == 6
                && Self::paint_dyn_eff_layer(g, parts, fake.id_wing, x, y + 2, 6, false, &fake, 0, game_tick, session, true, true)
            {
                continue;
            }
            if (by != 6 && by != 4) || (by == 6 && layer_idx == 0) || (by == 4 && dir_u != 1) {
                let part_id = fake.get_type_part(layer_idx);
                if part_id >= 0 {
                    let cp = parts.get_char_part(by, part_id, game_tick, session).clone();
                    cp.paint(g, assets, x, y, dir, fake.frame, game_tick);
                    if by == 6 {
                        let _ = Self::paint_dyn_eff_layer(
                            g,
                            parts,
                            fake.id_phi_phong,
                            x,
                            y,
                            10,
                            false,
                            &fake,
                            0,
                            game_tick,
                            session,
                            true,
                            true,
                        );
                    }
                }
            }
        }
        let _ = Self::paint_dyn_eff_layer(
            g,
            parts,
            fake.id_matna,
            x,
            y + 2,
            5,
            false,
            &fake,
            0,
            game_tick,
            session,
            true,
            true,
        );
    }

    fn mount_origin(&self) -> (i32, i32) {
        (
            self.x + self.x_mount,
            self.y - self.ysai - self.dy + self.dy_water - self.y_jum + self.y_mount,
        )
    }

    fn paint_mount_sprite(
        &self,
        g: &mut DoHoa,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        draw_truoc: bool,
    ) {
        if self.type_mount < 0 || self.id_horse >= 0 {
            return;
        }
        let is_truoc = world_imgs
            .mount_templates
            .is_frame_truoc(self.type_mount, self.frame_mount);
        if is_truoc != draw_truoc {
            return;
        }
        if let Some(mimg) = world_imgs.get_mount_img(i16::from(self.type_mount), session) {
            let (x, y) = self.mount_origin();
            let f_idx = (self.frame_mount.max(0) as i32).min(14);
            let m_trans = if self.direction > 2 { TRANS_MIRROR } else { TRANS_NONE };
            Self::paint_mount_frame(g, mimg, f_idx, m_trans, x, y);
        }
    }

    fn paint_mount_frame(g: &mut DoHoa, image: &Anh, frame: i32, transform: i32, x: i32, y: i32) {
        // Mount images store five rows of frames for each of three directions.
        let width = (image.width / 3).max(1);
        let height = (image.height / 5).max(1);
        g.draw_region(image, frame / 5 * width, frame % 5 * height, width, height, transform, x, y, HCENTER | BOTTOM, true);
    }

    pub(crate) fn paint_mount_preview(
        &self, g: &mut DoHoa, parts: &mut KhoAnhBoPhan, world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>, x: i32, y: i32, tick: i32,
    ) {
        if Self::paint_dyn_eff_layer(g, parts, self.id_horse, x, y, 5, true, self, TRANS_NONE, tick, session, true, true) {
            return;
        }
        if self.type_mount >= 0 {
            if let Some(image) = world_imgs.get_mount_img(i16::from(self.type_mount), session) {
                Self::paint_mount_frame(g, image, 5, TRANS_NONE, x, y);
            }
        }
    }

    pub fn paint_weapon(&self, g: &mut DoHoa, parts: &mut KhoAnhBoPhan, session: Option<&PhienMang>) {
        self.paint_weapon_with_mount(g, parts, session, self.dy_mount, 0);
    }

    fn paint_weapon_with_mount(
        &self,
        g: &mut DoHoa,
        parts: &mut KhoAnhBoPhan,
        session: Option<&PhienMang>,
        mount_dy: i32,
        game_tick: i32,
    ) {
        let clazz = (self.clazz as usize).min(3);
        let dir = self.direction.clamp(0, 3) as usize;
        if self.action != AC_FIRE || self.weapon_frame < 4 {
            if self.weapon_type < 0 {
                return;
            }
            let mut n6 = self.frame;
            if n6 > 2 {
                n6 = 2;
            }
            if let Some(w) = parts.get_weapon(clazz, self.weapon_type, session).cloned() {
                if let Some(ref img) = w.img {
                    g.draw_region(
                        img,
                        w.m_region[dir][0] as i32,
                        0,
                        w.m_region[dir][1] as i32,
                        w.h_img,
                        TRANS_NONE,
                        self.x + w.m_pos[dir][n6][0] as i32,
                        self.y - self.ysai + w.m_pos[dir][n6][1] as i32 - self.dy + self.dy_water - mount_dy - self.y_jum,
                        LEFT | TOP,
                        true,
                    );
                }
            }
        } else {
            let splash_id = self.plash_now.type_plash.max(0) as usize;
            if let Some(wp) = parts.get_wps(clazz, splash_id, game_tick, session).cloned() {
                let wf = self.weapon_frame.min(7);
                if let Some(ref img) = wp.image {
                    g.draw_region(
                        img,
                        wp.p0_x[dir][wf],
                        wp.p0_y[dir][wf],
                        wp.pf_w[dir][wf],
                        wp.pf_h[dir][wf],
                        TRANS_NONE,
                        self.x + wp.pf_x[dir][wf],
                        self.y - self.ysai + wp.pf_y[dir][wf] - self.dy + self.dy_water - mount_dy - self.y_jum,
                        LEFT | TOP,
                        true,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_npc(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        is_focused: bool,
        buffs: Option<&crate::effect::QuanLyHieuUng>,
    ) {
        if self.id_image < 0 {
            // Humanoid NPC (`Other_Players.java:170-171`): render full layered character body!
            self.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, 0, !is_focused, buffs);
            return;
        }
        if let Some(img) = world_imgs.get_npc_img(self.id_image, session).cloned() {
            if self.w_one == 0 {
                self.h_one = img.height / self.n_frame.max(1);
                self.w_one = img.width;
            }
            let frame = (game_tick / 7) % self.n_frame.max(1);
            g.draw_region(
                &img,
                0,
                frame * self.h_one,
                self.w_one,
                self.h_one,
                TRANS_NONE,
                self.x,
                self.y,
                HCENTER | BOTTOM,
                false,
            );
        }
        if !is_focused {
            self.paint_name(g, assets, fonts, world_imgs, session, game_tick, 0);
        }
    }

    fn paint_monster(
        &mut self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        is_focused: bool,
    ) {
        if self.is_die || self.type_monster == 18 {
            return;
        }
        if let Some(img) = world_imgs.get_monster_img(self.catalogy_monster, session).cloned() {
            if self.w_one < 0 {
                if self.catalogy_monster <= 92 || self.type_monster == 16 {
                    self.h_one = img.height / self.n_frame.max(1);
                    self.w_one = img.width;
                } else {
                    self.h_one = img.height / 3;
                    self.w_one = img.width / 2;
                }
            }
            let dir_idx = self.direction.min(2).max(0) as usize;
            let ac_idx = (self.action as usize).min(4);
            let frame_id = match self.type_monster {
                1 => MON_01[ac_idx][dir_idx][self.f.min(5)],
                2 => MON_0102[ac_idx][dir_idx][self.f.min(7)],
                12 | 16 | 17 => 0,
                _ => MON_012[ac_idx][dir_idx][self.f.min(5)],
            } as i32;
            let (sx, sy) = if self.catalogy_monster > 92 && self.type_monster != 16 {
                ((frame_id / 3) * self.w_one, (frame_id % 3) * self.h_one)
            } else {
                (0, frame_id * self.h_one)
            };
            let trans = if self.direction > 2 { TRANS_MIRROR } else { TRANS_NONE };
            g.draw_region(
                &img,
                sx,
                sy,
                self.w_one,
                self.h_one,
                trans,
                self.x,
                self.y - self.dy + self.dy_water,
                HCENTER | BOTTOM,
                false,
            );
            if self.is_water && self.dy == 0 {
                if let Some(ref wimg) = assets.img_water {
                    let wsy = (if self.action != 0 { 2 } else { 0 }) * 17 + (game_tick / 2 % 2) * 17;
                    g.draw_region(wimg, 0, wsy, 28, 17, TRANS_NONE, self.x + 1, self.y + self.dy_water - 4, HCENTER | VCENTER, false);
                }
            }
        }
        if self.is_show_hp && !is_focused || self.type_monster == 7 {
            self.paint_name(g, assets, fonts, world_imgs, session, game_tick, 0);
        }
    }

    pub(crate) fn overhead_y(&self) -> i32 {
        self.y - self.ysai - self.dy + self.dy_water - self.h_one - self.dy_mount - self.y_jum
    }

    fn paint_overhead_hp(&self, g: &mut DoHoa, y: i32) {
        if self.max_hp <= 0 {
            return;
        }
        let width = (i64::from(self.hp) * 40 / i64::from(self.max_hp)).clamp(0, 40) as i32;
        g.set_color(-8714722);
        g.fill_rect(self.x - 20, y, 40, 3, false);
        g.set_color(-579511);
        g.fill_rect(self.x - 20, y, width, 3, false);
    }

    fn paint_quest_marker(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, y: i32, game_tick: i32) {
        if self.is_npc_actor() && self.type_npc > 0 && self.popup_chat.is_none() {
            assets.fra_quest.draw_frame(
                self.type_npc as i32, self.x - 6, y + game_tick.div_euclid(2).rem_euclid(4),
                0, LEFT | TOP, g,
            );
        }
    }

    fn paint_pk_flag(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, y: i32, tick: i32) {
        let frame = i32::from(self.type_pk) * 3 + tick.div_euclid(3).rem_euclid(3);
        if self.type_object == CAT_PLAYER && (0..assets.fra_pk.n_frame).contains(&frame) {
            assets.fra_pk.draw_frame(frame, self.x, y, 0, HCENTER | BOTTOM, g);
        }
    }

    pub fn paint_name(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
        name_color: i32,
    ) {
        if self.name.is_empty() {
            return;
        }
        let color = if name_color >= 0 { name_color as i8 } else { self.color_name };
        let top = self.overhead_y();
        let name_y = top - if self.type_monster == 7 { 26 } else { 18 };
        if self.id_name < 0 {
            crate::ui::chat::draw_colored_text(fonts, color)
                .draw_string(g, &self.name, self.x, name_y, ALIGN_CENTER, false);
        }
        self.paint_quest_marker(g, assets, name_y - 22, game_tick);

        let show_hp = self.max_hp > 0 && (self.is_show_hp || self.is_party_member || self.type_monster == 7);
        let mut extra_y = 0;
        if show_hp {
            let offset = if self.type_object == CAT_NPC || self.type_monster == 7 { 5 } else { 44 - self.h_one };
            self.paint_overhead_hp(g, name_y - offset);
            extra_y += 5;
        }
        if let Some(clan) = &self.my_clan {
            clan.paint_label(g, fonts, world_imgs, session, self.x - 1, name_y - 8 - extra_y, game_tick);
            extra_y += 16;
        }
        self.paint_pk_flag(g, assets, name_y + self.h_one - 41 - extra_y, game_tick);
    }

    /// Selects one of the ten colored frames based on the focused actor's health.
    pub fn focus_hp_frame(&self) -> i32 {
        if matches!(self.type_object, 3 | 4) || self.max_hp <= 0 {
            return 0;
        }
        let bucket = (i64::from(self.hp) * 10 / i64::from(self.max_hp)).clamp(0, 9) as i32;
        9 - bucket
    }

    fn focus_arrow_y(&self, tick: i32) -> i32 {
        let pad = if self.type_object == CAT_MONSTER {
            if matches!(self.type_monster, 3 | 5 | 8 | 10) { 12 } else { 4 }
        } else {
            1
        };
        self.y - self.h_one - self.dy + self.dy_water - self.dy_mount - self.y_jum
            - pad - tick.rem_euclid(7)
    }

    pub fn paint_focus_and_name(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        game_tick: i32,
    ) {
        if self.type_object != CAT_MONSTER {
            let top = self.overhead_y();
            let title = if self.is_npc_actor() && !self.name_giaotiep.is_empty() {
                &self.name_giaotiep
            } else {
                &self.name
            };
            if !title.is_empty() && self.id_name < 0 {
                let font = if self.type_object == 3 { fonts.by_color_name(i32::from(self.color_name)) } else { &fonts.tahoma_7b_white };
                font.draw_string(g, title, self.x, top - 18, ALIGN_CENTER, false);
            }
            self.paint_quest_marker(g, assets, top - 40, game_tick);

            let mut extra_y = if self.is_party_member || self.is_show_hp { 5 } else { 0 };
            if let Some(clan) = &self.my_clan {
                clan.paint_label(g, fonts, world_imgs, session, self.x, top - 26 - extra_y, game_tick);
                extra_y += 16;
            }
            self.paint_pk_flag(g, assets, top - 20 - extra_y, game_tick);
        }

        let arrow_y = self.focus_arrow_y(game_tick);
        if let Some(img) = assets.img_new_focus.as_ref().filter(|img| img.height >= 10) {
            let h = img.height / 10;
            g.draw_region(
                img, 0, self.focus_hp_frame() * h, img.width, h,
                TRANS_NONE, self.x, arrow_y, HCENTER | VCENTER, false,
            );
        } else if let Some(img) = &assets.img_focus {
            g.draw_image(img, self.x, arrow_y, HCENTER | BOTTOM, false);
        }
        if self.is_show_hp || self.is_party_member {
            let y_padding = if self.type_object == CAT_NPC { self.h_one + 23 } else { 64 };
            self.paint_overhead_hp(g, self.y - y_padding - self.dy_mount - self.y_jum);
        }
    }
}

pub fn distance(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let dx = x1 - x2;
    let dy = y1 - y2;
    ((dx * dx + dy * dy) as f64).sqrt() as i32
}

/// Exact port of `GameScreen.updateFindRoad` gradient-hill-climb + backtrack tile pathfinder.
pub fn update_find_road(
    map: &BanDo,
    mut x_to_tile: i32,
    mut y_to_tile: i32,
    x_from_tile: i32,
    y_from_tile: i32,
    max_len: i32,
) -> Option<Vec<(i32, i32)>> {
    if map.map_w <= 0 || map.map_h <= 0 {
        return None;
    }
    if x_to_tile < 0 || y_to_tile < 0 || x_to_tile >= map.map_w || y_to_tile >= map.map_h {
        return None;
    }
    if x_from_tile < 0 || y_from_tile < 0 || x_from_tile >= map.map_w || y_from_tile >= map.map_h {
        return None;
    }
    let w = map.map_w as usize;
    let h = map.map_h as usize;
    let mut grid = vec![vec![0i16; h]; w];
    for x in 0..w {
        for y in 0..h {
            let idx = y * w + x;
            let t = map.map_type.get(idx).copied().unwrap_or(T_MAP_STAND);
            grid[x][y] = if t == T_MAP_STAND || t == T_MAP_NULL { -1 } else { 0 };
        }
    }
    // If clicking onto an NPC or obstacle (`grid == -1`), snap target to the nearest walkable adjacent tile!
    if grid[x_to_tile as usize][y_to_tile as usize] == -1 {
        let mut best_adj: Option<(i32, i32, i32)> = None;
        for rad in 1..=3 {
            for dx in -rad..=rad {
                for dy in -rad..=rad {
                    let nx = x_to_tile + dx;
                    let ny = y_to_tile + dy;
                    if nx >= 0 && ny >= 0 && nx < map.map_w && ny < map.map_h && grid[nx as usize][ny as usize] == 0 {
                        let d_from = set_dis(nx, ny, x_from_tile, y_from_tile);
                        if best_adj.map(|b| d_from < b.2).unwrap_or(true) {
                            best_adj = Some((nx, ny, d_from));
                        }
                    }
                }
            }
            if best_adj.is_some() {
                break;
            }
        }
        if let Some((nx, ny, _)) = best_adj {
            x_to_tile = nx;
            y_to_tile = ny;
        } else {
            return None;
        }
    }
    if distance(x_to_tile * W_TILE, y_to_tile * W_TILE, x_from_tile * W_TILE, y_from_tile * W_TILE) <= W_TILE {
        return None;
    }

    let mut cur_x = x_to_tile as usize;
    let mut cur_y = y_to_tile as usize;
    let sx = cur_x;
    let sy = cur_y;
    let fx = x_from_tile;
    let fy = y_from_tile;
    grid[cur_x][cur_y] = 1;
    let mut step: i16 = 2;
    let mut iters = 0;

    loop {
        iters += 1;
        if iters > 1000 || (step as i32) > max_len + 1 {
            return None;
        }
        let mut best_nx: isize = -1;
        let mut best_ny: isize = -1;
        for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
            let nx = cur_x as isize + dx;
            let ny = cur_y as isize + dy;
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                let (ux, uy) = (nx as usize, ny as usize);
                if grid[ux][uy] == 0 {
                    grid[ux][uy] = step;
                    if best_nx == -1
                        || set_dis(best_nx as i32, best_ny as i32, fx, fy) > set_dis(nx as i32, ny as i32, fx, fy)
                    {
                        best_nx = nx;
                        best_ny = ny;
                    }
                }
            }
        }
        let mut found_next = false;
        if best_nx != -1 {
            cur_x = best_nx as usize;
            cur_y = best_ny as usize;
            found_next = true;
        } else {
            let mut fallback_d = i32::MAX;
            for x in 0..w {
                for y in 0..h {
                    if grid[x][y] > 1 && has_open_neighbor(x, y, &grid, w, h) {
                        let score = (grid[x][y] as i32) + set_dis(x as i32, y as i32, fx, fy);
                        if score < fallback_d {
                            fallback_d = score;
                            cur_x = x;
                            cur_y = y;
                            found_next = true;
                        }
                    }
                }
            }
        }
        if cur_x as i32 == fx && cur_y as i32 == fy {
            break;
        }
        if !found_next {
            return None;
        }
        step += 1;
    }

    let mut path = Vec::new();
    let mut bx = cur_x;
    let mut by = cur_y;
    let mut guard = 0;
    while (bx != sx || by != sy) && guard < 256 {
        guard += 1;
        path.push((bx as i32, by as i32));
        let target = grid[bx][by] - 1;
        let mut moved = false;
        for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
            let nx = bx as isize + dx;
            let ny = by as isize + dy;
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                if grid[nx as usize][ny as usize] == target {
                    bx = nx as usize;
                    by = ny as usize;
                    moved = true;
                    break;
                }
            }
        }
        if !moved {
            break;
        }
    }
    path.push((x_to_tile, y_to_tile));
    Some(path)
}

fn has_open_neighbor(x: usize, y: usize, grid: &[Vec<i16>], w: usize, h: usize) -> bool {
    for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
        let nx = x as isize + dx;
        let ny = y as isize + dy;
        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && grid[nx as usize][ny as usize] == 0 {
            return true;
        }
    }
    false
}

/// Player movement controller (mirrors `GameObjects.Player`).
pub struct TrangThaiNhanVat {
    pub main: DoiTuongGame,
    pub pos_trans_road: Vec<(i32, i32)>,
    manual_move: bool,
    pub count_auto_move: usize,
    pub x_stop_move: i32,
    pub y_stop_move: i32,
    pub is_send_move: bool,
    pub is_lock_key: bool,
    pub is_new_player: bool,
    pub time_send_move: i64,
    pub time_stand: i32,
    pub diem_tiem_nang: i16,
    pub diem_ky_nang: i16,
    pub focus_pos: Option<(i32, i32, i32)>,
    pub coin: i64,
    pub gold: i32,
    pub suc_khoe: i32,
    pub arena_points: i32,
    pub type_pk: i8,
    pub tiem_nang: [[i32; 4]; 2],
}

#[cfg(test)]
mod movement_tests {
    use super::*;

    #[test]
    fn overhead_focus_uses_sprite_height_and_mount_offset() {
        let mut actor = DoiTuongGame {
            y: 110, h_one: 20, dy: 2, dy_water: 3, dy_mount: 11, y_jum: 4,
            type_object: CAT_PLAYER, ..Default::default()
        };
        assert_eq!(actor.focus_arrow_y(3), 72);
        actor.type_object = CAT_MONSTER;
        actor.type_monster = 8;
        assert_eq!(actor.focus_arrow_y(3), 61);
        actor.hp = i32::MAX - 1;
        actor.max_hp = i32::MAX;
        actor.x = 20;
        let mut graphics = DoHoa::new(40, 10);
        actor.paint_overhead_hp(&mut graphics, 0);
        assert_eq!(graphics.buffer[38], (-579511i32 as u32) & 0xffffff);
        assert_eq!(graphics.buffer[39], (-8714722i32 as u32) & 0xffffff);
    }

    #[test]
    fn clan_label_draws_only_the_active_animation_frame() {
        let rank = BangCuaNhanVat { id: 1, id_icon: 32, short_name: String::new(), chuc_vu: 125 };
        let mut sheet = Anh::create_blank(18, 54);
        for (frame, color) in [0xffff0000, 0xff00ff00, 0xff0000ff].into_iter().enumerate() {
            sheet.pixels[frame * 324..(frame + 1) * 324].fill(color);
        }
        let mut images = KhoAnhGame::new();
        images.clan_icon.insert(32, OAnh { img: Some(sheet), time_null: 0 });
        let mut graphics = DoHoa::new(60, 60);
        rank.paint_label(&mut graphics, &BoPhongChu::load_all(), &mut images, None, 30, 30, 12);
        assert_eq!(graphics.buffer[30 * 60 + 30], 0x0000ff);
        assert_eq!(graphics.buffer[13 * 60 + 30], 0);
    }

    #[test]
    fn dynamic_mount_preserves_mount_and_saddle_offsets_for_each_facing() {
        let mut templates = BangMauThuCuoi::default();
        templates.arr_fly = vec![0, 1, 0];
        templates.dx[1] = vec![1, 0, 3, 0, 5, 0, 7, 0];
        templates.dy[1] = vec![2, 0, 4, 0, 6, 0, 8, 0];
        templates.dy_char_stand[1] = vec![11, 12, 13, 14];
        let mut rider = DoiTuongGame {
            type_mount: 1, id_horse: 114, x: 40, y: 80, ysai: 2,
            dy: 3, dy_water: 4, y_jum: 5, ..Default::default()
        };
        assert!(!templates.is_fly(0));
        assert!(templates.is_fly(1));
        for (dir, x, y, saddle) in [
            (DIR_LEFT, 41, 76, 11), (DIR_RIGHT, 43, 78, 12),
            (DIR_UP, 45, 80, 13), (DIR_DOWN, 47, 82, 14),
        ] {
            rider.direction = dir;
            rider.update_mount_puffs(&templates);
            assert_eq!(rider.mount_origin(), (x, y));
            assert_eq!(rider.dy_mount, saddle);
        }
        rider.action = AC_FIRE;
        rider.update_mount_puffs(&templates);
        assert_eq!(rider.mount_origin(), (47, 82));
        rider.type_mount = -1;
        rider.update_mount_puffs(&templates);
        assert_eq!(rider.dy_mount, 0);
    }

    fn corner_map() -> BanDo {
        let mut map = BanDo::new(300, 300);
        map.map_w = 3;
        map.map_h = 3;
        map.max_w_map = W_TILE * 3;
        map.max_h_map = W_TILE * 3;
        map.map_type = vec![T_MAP_NORMAL; 9];
        map.map_type[4] = T_MAP_STAND;
        map
    }

    #[test]
    fn mounted_player_uses_the_open_axis_around_a_corner() {
        let map = corner_map();
        let templates = BangMauThuCuoi::default();
        let mut player = TrangThaiNhanVat::new();
        player.main = DoiTuongGame::new_player(1, CAT_PLAYER, "Rider", 48, 43);
        player.main.type_mount = 0;
        player.main.direction = DIR_RIGHT;
        player.main.to_x = 40;
        player.main.to_y = 55;
        let mut previous = (player.main.x, player.main.y, player.main.direction);
        for _ in 0..10 {
            player.update(&map, &templates, None);
            let (x, y, direction) = (player.main.x, player.main.y, player.main.direction);
            assert!(x <= previous.0 && y >= previous.1);
            assert_ne!(map.get_tile(x, y), T_MAP_STAND);
            let expected_direction = if x < previous.0 {
                DIR_LEFT
            } else if y > previous.1 {
                DIR_DOWN
            } else {
                previous.2
            };
            assert_eq!(direction, expected_direction);
            previous = (x, y, direction);
        }
        assert_eq!((player.main.x, player.main.y), (40, 55));
    }

    #[test]
    fn automatic_movement_never_ping_pongs_in_front_of_a_wall() {
        let map = corner_map();
        let templates = BangMauThuCuoi::default();
        let mut player = TrangThaiNhanVat::new();
        player.main = DoiTuongGame::new_player(1, CAT_PLAYER, "Rider", 46, 48);
        player.main.type_mount = 0;
        player.main.direction = DIR_UP;
        player.main.to_y = 20;
        for _ in 0..12 {
            player.update(&map, &templates, None);
            assert_eq!((player.main.x, player.main.y, player.main.direction), (46, 48, DIR_UP));
        }

        // A deliberate movement key still uses the normal corner assist.
        let mut keys = [false; 30];
        keys[2] = true;
        player.update_key(&keys, &templates);
        player.update(&map, &templates, None);
        assert!(player.main.x < 46);
        assert_eq!(player.main.direction, DIR_LEFT);
    }

    #[test]
    fn another_rider_does_not_turn_until_a_step_is_possible() {
        let map = corner_map();
        let templates = BangMauThuCuoi::default();
        let mut rider = DoiTuongGame::new_player(1, CAT_PLAYER, "Rider", 48, 39);
        rider.type_mount = 0;
        rider.direction = DIR_DOWN;
        rider.to_x = 32;
        for _ in 0..4 {
            rider.update_other_player(&map, &templates);
            assert_eq!((rider.x, rider.y, rider.direction), (48, 39, DIR_DOWN));
        }

        rider.to_y = 71;
        rider.update_other_player(&map, &templates);
        assert_eq!(rider.x, 48);
        assert!(rider.y > 39);
        assert_eq!(rider.direction, DIR_DOWN);
    }

    #[test]
    fn water_never_extends_the_final_step_past_the_target() {
        let mut map = BanDo::new(423, 383);
        map.map_w = 2;
        map.map_h = 2;
        map.max_w_map = W_TILE * 2;
        map.max_h_map = W_TILE * 2;
        map.map_type = vec![T_MAP_SLOW; 4];
        let mut player = TrangThaiNhanVat::new();
        player.main.x = 10;
        player.main.y = 10;
        player.main.to_x = 12;
        player.main.to_y = 10;
        let templates = BangMauThuCuoi::default();
        for _ in 0..4 {
            player.update(&map, &templates, None);
            assert_eq!((player.main.x, player.main.y), (12, 10));
            assert!(player.main.is_water);
        }
    }
}

impl TrangThaiNhanVat {
    pub fn new() -> Self {
        let mut main = DoiTuongGame::new_player(0, CAT_PLAYER, "unname", 50, 50);
        main.v_max = 6; // Exact `Player.java:133`: `this.vMax = 6;`
        Self {
            main,
            pos_trans_road: Vec::new(),
            manual_move: false,
            count_auto_move: 0,
            x_stop_move: 0,
            y_stop_move: 0,
            is_send_move: true,
            is_lock_key: false,
            is_new_player: false,
            time_send_move: 0,
            time_stand: 0,
            diem_tiem_nang: 0,
            diem_ky_nang: 0,
            focus_pos: None,
            coin: 250_000,
            gold: 120,
            suc_khoe: 100,
            arena_points: 0,
            type_pk: -1,
            tiem_nang: [[10, 8, 12, 6], [2, 1, 2, 0]],
        }
    }

    pub fn update(
        &mut self,
        map: &BanDo,
        templates: &BangMauThuCuoi,
        session: Option<&PhienMang>,
    ) -> Vec<(i32, i32, i32)> {
        if self.main.store_slogan.is_some() {
            self.stop_movement_for_store();
            self.main.update_action_person_with_road(false);
            self.main.update_eye();
            self.main.y_sort = self.main.y + self.main.ysai;
            return Vec::new();
        }
        self.main.update_action_person_with_road(!self.pos_trans_road.is_empty());
        let manual_move = std::mem::take(&mut self.manual_move);
        let casting_or_dead = matches!(self.main.action, AC_FIRE | AC_DIE);
        if casting_or_dead {
            self.main.vx = 0;
            self.main.vy = 0;
        } else if manual_move && self.pos_trans_road.is_empty() && (self.main.vx != 0 || self.main.vy != 0) {
            self.main.set_move_with_mount(true, map, templates);
        } else {
            if !self.pos_trans_road.is_empty() {
                if self.count_auto_move == 0
                    || (self.main.x == self.main.to_x && self.main.y == self.main.to_y)
                {
                    if self.count_auto_move >= self.pos_trans_road.len() {
                        self.count_auto_move = 0;
                        self.pos_trans_road.clear();
                        self.time_stand = 0;
                        self.x_stop_move = 0;
                        self.y_stop_move = 0;
                    } else {
                        if self.count_auto_move == self.pos_trans_road.len() - 1
                            && self.x_stop_move > 0
                            && self.y_stop_move > 0
                            && matches!(
                                map.get_tile(self.x_stop_move, self.y_stop_move),
                                T_MAP_NORMAL | T_MAP_SLOW
                            )
                        {
                            self.main.to_x = self.x_stop_move;
                            self.main.to_y = self.y_stop_move;
                        } else {
                            let (tx, ty) = self.pos_trans_road[self.count_auto_move];
                            self.main.to_x = tx * W_TILE + W_TILE / 2;
                            self.main.to_y = ty * W_TILE + W_TILE / 2;
                        }
                        self.count_auto_move += 1;
                    }
                }
            } else if self.main.x == self.main.to_x && self.main.y == self.main.to_y {
                if !self.is_send_move {
                    self.is_send_move = true;
                    self.main.x_stand = self.main.x;
                    self.main.y_stand = self.main.y;
                }
                self.is_lock_key = false;
            }
            self.main.move_toward_target_on_map(map, templates, 0);
        }
        if !casting_or_dead && self.main.vx == 0 && self.main.vy == 0 {
            self.main.to_x = self.main.x;
            self.main.to_y = self.main.y;
            if !self.pos_trans_road.is_empty() {
                self.pos_trans_road.clear();
                self.is_lock_key = false;
            }
        }

        let d = distance(self.main.x_stand, self.main.y_stand, self.main.x, self.main.y);
        let now = current_time_millis();
        let mut send_now = false;
        if now - self.time_send_move > 250 && self.time_stand <= 0 {
            send_now = true;
        }
        if !self.pos_trans_road.is_empty() && now - self.time_send_move > 250 {
            send_now = true;
        }
        if send_now || (self.time_stand > 20 && d >= 5 && self.pos_trans_road.is_empty()) {
            if self.is_send_move {
                if let Some(s) = session {
                    DichVuMang::player_move(s, self.main.x as i16, self.main.y as i16);
                    self.time_send_move = now;
                }
            }
            self.main.x_stand = self.main.x;
            self.main.y_stand = self.main.y;
        }

        if let Some((_, _, ref mut t)) = self.focus_pos {
            *t -= 1;
            if *t <= 0 {
                self.focus_pos = None;
            }
        }

        self.main.x += self.main.vx;
        self.main.y += self.main.vy;
        let dust = self.main.update_mount_puffs(templates);
        self.main.update_eye();
        self.main.y_sort = self.main.y + self.main.ysai;
        dust
    }

    pub fn stop_movement_for_store(&mut self) {
        if self.main.action == AC_MOVE {
            self.main.reset_action();
        } else {
            self.main.vx = 0;
            self.main.vy = 0;
            self.main.to_x = self.main.x;
            self.main.to_y = self.main.y;
        }
        self.manual_move = false;
        self.pos_trans_road.clear();
        self.count_auto_move = 0;
        self.x_stop_move = 0;
        self.y_stop_move = 0;
        self.focus_pos = None;
    }

    pub fn update_key(&mut self, key_hold: &[bool; 30], templates: &BangMauThuCuoi) {
        if self.main.store_slogan.is_some() {
            if [2, 4, 6, 8].iter().any(|key| key_hold[*key]) {
                self.stop_movement_for_store();
            }
            return;
        }
        if self.main.action == AC_DIE || self.main.action == AC_FIRE {
            return;
        }
        if key_hold[2] || key_hold[4] || key_hold[6] || key_hold[8] {
            self.is_lock_key = false;
        } else if self.is_lock_key {
            return;
        }
        let spd = self.main.effective_v_max(templates);
        self.main.vx = 0;
        self.main.vy = 0;
        // GameCanvas keyMove mappings: 2=Left(4), 3=Right(6), 1=Up(2), 0=Down(8)
        if key_hold[4] {
            self.main.action = AC_MOVE;
            self.main.direction = DIR_LEFT;
            self.main.vx = -spd;
            self.main.to_x = self.main.x - spd;
            self.main.to_y = self.main.y;
            self.pos_trans_road.clear();
        } else if key_hold[6] {
            self.main.action = AC_MOVE;
            self.main.direction = DIR_RIGHT;
            self.main.vx = spd;
            self.main.to_x = self.main.x + spd;
            self.main.to_y = self.main.y;
            self.pos_trans_road.clear();
        } else if key_hold[2] {
            self.main.action = AC_MOVE;
            self.main.direction = DIR_UP;
            self.main.vy = -spd;
            self.main.to_x = self.main.x;
            self.main.to_y = self.main.y - spd;
            self.pos_trans_road.clear();
        } else if key_hold[8] {
            self.main.action = AC_MOVE;
            self.main.direction = DIR_DOWN;
            self.main.vy = spd;
            self.main.to_x = self.main.x;
            self.main.to_y = self.main.y + spd;
            self.pos_trans_road.clear();
        }
        self.manual_move = self.main.vx != 0 || self.main.vy != 0;
        if !self.manual_move {
            self.time_stand += 1;
        } else {
            self.time_stand = 0;
        }
    }
}
