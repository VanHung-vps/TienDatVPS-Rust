use std::collections::HashMap;

use crate::clib::m_graphics::{DoHoa, LEFT, TOP, TRANS_MIRROR, TRANS_NONE};
use crate::clib::m_image::{read_jar_resource, Anh};
use crate::clib::rms::{load_rms, save_rms};
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::effect::{build_eff_frame_image, DuLieuHieuUngSkill, MauHieuUngTuDong};
use crate::model::av_main::TaiNguyenGiaoDien;
use crate::model::frame_image::KhungAnh;
use crate::net::global_service::DichVuMang;

/// Exact port of `FilePack.charAvatar`.
pub const CHAR_AVATAR_NAMES: [&str; 7] = ["leg", "body", "head", "hat", "eye", "hair", "wing"];

/// Exact port of `CharPartInfo.PART_OF_FRAME`.
pub const PART_OF_FRAME: [[usize; 6]; 7] = [
    [0, 0, 1, 2, 3, 4],
    [0, 0, 1, 2, 3, 4],
    [0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0],
    [0, 1, 0, 1, 0, 1],
];

pub const WEAPON_TYPE_DIRS: [&str; 4] = ["kiem/", "songkiem/", "phapsu/", "sung/"];

#[derive(Clone, Debug)]
pub struct MauBoPhan {
    pub part_type: i8,
    pub id: i16,
    pub x: [[i32; 5]; 4],
    pub y: [[i32; 5]; 4],
    pub w: [[i32; 5]; 4],
    pub h: [[i32; 5]; 4],
    pub dx: [[i32; 6]; 4],
    pub dy: [[i32; 6]; 4],
    pub n_frames: usize,
    pub image: Option<Anh>,
    pub requested: bool,
    pub last_request_tick: i32,
}

impl MauBoPhan {
    pub fn frame_count_for_type(part_type: i8) -> usize {
        match part_type {
            0 | 1 => 5,
            2 | 3 | 4 | 5 => 1,
            6 => 2,
            _ => 1,
        }
    }

    pub fn load_local(&mut self) -> bool {
        if self.part_type < 0 || self.id < 0 || (self.part_type as usize) >= CHAR_AVATAR_NAMES.len() {
            return false;
        }
        let dir_name = CHAR_AVATAR_NAMES[self.part_type as usize];
        let img_path = format!("/c/{dir_name}/b{}_{dir_name}.png", self.id);
        let data_path = format!("/c/{dir_name}/b{}_{dir_name}_data", self.id);
        let Some(img) = Anh::create_image(&img_path) else {
            return false;
        };
        let Some(data) = read_jar_resource(&data_path) else {
            return false;
        };
        self.apply_binary(img, &data)
    }

    pub fn apply_binary(&mut self, img: Anh, data: &[u8]) -> bool {
        let nf = self.n_frames;
        let expected = 3 * nf * 4 + 4 * 6 * 2;
        if data.len() < expected {
            return false;
        }
        let mut idx = 0usize;
        for dir in 0..3 {
            for f in 0..nf {
                self.x[dir][f] = data[idx] as i32;
                self.y[dir][f] = data[idx + 1] as i32;
                self.w[dir][f] = data[idx + 2] as i32;
                self.h[dir][f] = data[idx + 3] as i32;
                idx += 4;
            }
        }
        for dir in 0..4 {
            for f in 0..6 {
                self.dx[dir][f] = (data[idx] as i8) as i32;
                self.dy[dir][f] = (data[idx + 1] as i8) as i32;
                idx += 2;
            }
        }
        self.image = Some(img);
        true
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        x: i32,
        y: i32,
        dir: i32,
        frame: usize,
        game_tick: i32,
    ) {
        if self.part_type < 0 || (self.part_type as usize) >= PART_OF_FRAME.len() {
            return;
        }
        let n5 = dir.min(2).max(0) as usize;
        let d_idx = dir.clamp(0, 3) as usize;
        let f_idx = frame.min(5);
        let p_frame = PART_OF_FRAME[self.part_type as usize][f_idx].min(self.n_frames.saturating_sub(1));

        if let Some(ref img) = self.image {
            let (dx, dy) = if dir > 2 {
                (-self.dx[n5][f_idx] - self.w[n5][p_frame], self.dy[n5][f_idx])
            } else {
                (self.dx[d_idx][f_idx], self.dy[d_idx][f_idx])
            };
            let trans = if dir > 2 { TRANS_MIRROR } else { TRANS_NONE };
            g.draw_region(
                img,
                self.x[n5][p_frame],
                self.y[n5][p_frame],
                self.w[n5][p_frame],
                self.h[n5][p_frame],
                trans,
                x + dx,
                y + dy,
                LEFT | TOP,
                true,
            );
        } else if let Some(ref load_img) = assets.img_load_img {
            g.draw_region(
                load_img,
                0,
                (game_tick % 12) * 16,
                16,
                16,
                TRANS_NONE,
                x,
                y - 16,
                3,
                true,
            );
        }
    }
}

#[derive(Clone, Debug)]
pub struct MauVuKhi {
    pub img: Option<Anh>,
    pub m_pos: [[[i8; 2]; 3]; 4],
    pub m_region: [[u8; 2]; 4],
    pub h_img: i32,
    pub requested: bool,
}

impl MauVuKhi {
    pub fn load_local(clazz: usize, weapon_id: usize) -> Option<Self> {
        let dir = WEAPON_TYPE_DIRS.get(clazz)?;
        let img = Anh::create_image(&format!("/weapon/{dir}{weapon_id}.img"))?;
        let data = read_jar_resource(&format!("/weapon/{dir}{weapon_id}_data"))?;
        Self::from_parts(img, &data)
    }

    pub fn from_parts(img: Anh, data: &[u8]) -> Option<Self> {
        if data.len() < 32 {
            return None;
        }
        let mut info = Self {
            h_img: img.height,
            img: Some(img),
            m_pos: [[[0; 2]; 3]; 4],
            m_region: [[0; 2]; 4],
            requested: false,
        };
        let mut idx = 0usize;
        for i in 0..4 {
            for j in 0..3 {
                info.m_pos[i][j][0] = data[idx] as i8;
                info.m_pos[i][j][1] = data[idx + 1] as i8;
                idx += 2;
            }
            info.m_region[i][0] = data[idx];
            info.m_region[i][1] = data[idx + 1];
            idx += 2;
        }
        Some(info)
    }
}

#[derive(Clone, Debug)]
pub struct MauVatVuKhi {
    pub p0_x: [[i32; 8]; 4],
    pub p0_y: [[i32; 8]; 4],
    pub pf_x: [[i32; 8]; 4],
    pub pf_y: [[i32; 8]; 4],
    pub pf_w: [[i32; 8]; 4],
    pub pf_h: [[i32; 8]; 4],
    pub image: Option<Anh>,
}

impl MauVatVuKhi {
    pub fn load_local(clazz: usize, splash_id: usize) -> Option<Self> {
        let dir = WEAPON_TYPE_DIRS.get(clazz)?;
        let image = Anh::create_image(&format!("/wps/{dir}{splash_id}.img"))
            .or_else(|| load_rms(&format!("wps_img_{clazz}_{splash_id}")).and_then(|b| Anh::from_png_bytes(&b)))?;
        let data = read_jar_resource(&format!("/wps/{dir}{splash_id}_data"))
            .or_else(|| load_rms(&format!("wps_data_{clazz}_{splash_id}")))?;
        Self::from_parts(image, &data)
    }

    pub fn from_parts(image: Anh, data: &[u8]) -> Option<Self> {
        if data.len() < 4 * 8 * 6 {
            return None;
        }
        let mut wp = Self {
            p0_x: [[0; 8]; 4],
            p0_y: [[0; 8]; 4],
            pf_x: [[0; 8]; 4],
            pf_y: [[0; 8]; 4],
            pf_w: [[0; 8]; 4],
            pf_h: [[0; 8]; 4],
            image: Some(image),
        };
        let mut idx = 0;
        for i in 0..4 {
            for j in 0..8 {
                wp.p0_x[i][j] = data[idx] as i32;
                wp.p0_y[i][j] = data[idx + 1] as i32;
                wp.pf_x[i][j] = (data[idx + 2] as i8) as i32;
                wp.pf_y[i][j] = (data[idx + 3] as i8) as i32;
                wp.pf_w[i][j] = data[idx + 4] as i32;
                wp.pf_h[i][j] = data[idx + 5] as i32;
                idx += 6;
            }
        }
        Some(wp)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MauHieuUngMatNa {
    pub img: Option<Anh>,
    pub eff: Option<DuLieuHieuUngSkill>,
    pub last_request_tick: i32,
}

#[derive(Clone, Debug, Default)]
pub struct DongHieuUngTuDong {
    pub img: Option<Anh>,
    pub eff: Option<MauHieuUngTuDong>,
    pub last_request_tick: i32,
}

pub struct KhoAnhBoPhan {
    pub char_parts: HashMap<(i8, i16), MauBoPhan>,
    pub weapons: HashMap<(usize, i16), MauVuKhi>,
    pub wps_splashes: HashMap<(usize, usize), MauVatVuKhi>,
    pub wps_req_tick: HashMap<(usize, usize), i32>,
    /// Dynamic v403 character costume/cloak/wing/weapon/horse/mask/title effects (`MainObject.ALL_EFF_MAT_NA`, `-52` `by = 112/113`).
    pub eff_mat_na: HashMap<i16, MauHieuUngMatNa>,
    /// Upgrade tier aura sprite sheets (`EffectCharWearing` -> `ImageEffect`, `-52` `by = 110`).
    pub eff_wearing_imgs: HashMap<i32, Option<KhungAnh>>,
    pub eff_wearing_req_tick: HashMap<i32, i32>,
    /// Character/world auto-effects (`ImageEffectAuto` + `DataEffAuto`, `-52` `by = 111`).
    pub eff_auto_cache: HashMap<i16, DongHieuUngTuDong>,
}

impl KhoAnhBoPhan {
    pub fn new() -> Self {
        Self {
            char_parts: HashMap::new(),
            weapons: HashMap::new(),
            wps_splashes: HashMap::new(),
            wps_req_tick: HashMap::new(),
            eff_mat_na: HashMap::new(),
            eff_wearing_imgs: HashMap::new(),
            eff_wearing_req_tick: HashMap::new(),
            eff_auto_cache: HashMap::new(),
        }
    }

    /// Exact port of `MainObject.getEffMatNa(id)` + `GameData.getImgIcon(id, 113)`.
    pub fn get_eff_mat_na(
        &mut self,
        id: i16,
        game_tick: i32,
        session: Option<&PhienMang>,
    ) -> Option<(&Anh, &DuLieuHieuUngSkill)> {
        self.get_dynamic_effect(id, game_tick, session, 113)
    }

    pub fn get_dynamic_effect(&mut self, id: i16, game_tick: i32, session: Option<&PhienMang>, request_type: i8) -> Option<(&Anh, &DuLieuHieuUngSkill)> {
        if id < 0 {
            return None;
        }
        if !self.eff_mat_na.contains_key(&id) {
            let local_img = Anh::create_image(&format!("/imgDataEff/{id}.png"))
                .or_else(|| load_rms(&format!("eff_matna_img_{id}")).and_then(|b| Anh::from_png_bytes(&b)));
            let local_eff = load_rms(&format!("eff_matna_data_{id}"))
                .and_then(|b| DuLieuHieuUngSkill::parse(id, &b));
            let mut req_tick = 0;
            if local_img.is_none() || local_eff.is_none() {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, request_type, id);
                    req_tick = game_tick;
                }
            }
            self.eff_mat_na.insert(
                id,
                MauHieuUngMatNa {
                    img: local_img,
                    eff: local_eff,
                    last_request_tick: req_tick,
                },
            );
        } else if let Some(entry) = self.eff_mat_na.get_mut(&id) {
            if (entry.img.is_none() || entry.eff.is_none())
                && game_tick - entry.last_request_tick > 375
            {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, request_type, id);
                    entry.last_request_tick = game_tick;
                }
            }
        }
        self.eff_mat_na
            .get(&id)
            .and_then(|e| Some((e.img.as_ref()?, e.eff.as_ref()?)))
    }

    pub fn get_eff_wearing_img(
        &mut self,
        eff_id: i32,
        game_tick: i32,
        session: Option<&PhienMang>,
    ) -> Option<&KhungAnh> {
        if eff_id <= 0 {
            return None;
        }
        if !self.eff_wearing_imgs.contains_key(&eff_id) {
            let loaded = Anh::create_image(&format!("/eff/g{eff_id}.png"))
                .or_else(|| load_rms(&format!("eff_img_{eff_id}")).and_then(|b| Anh::from_png_bytes(&b)))
                .map(|img| build_eff_frame_image(eff_id, img));
            if loaded.is_none() {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, 110, eff_id as i16);
                    self.eff_wearing_req_tick.insert(eff_id, game_tick);
                }
            }
            self.eff_wearing_imgs.insert(eff_id, loaded);
        } else if self.eff_wearing_imgs.get(&eff_id).and_then(|o| o.as_ref()).is_none() {
            let last = self.eff_wearing_req_tick.get(&eff_id).copied().unwrap_or(0);
            if game_tick - last > 375 {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, 110, eff_id as i16);
                    self.eff_wearing_req_tick.insert(eff_id, game_tick);
                }
            }
        }
        self.eff_wearing_imgs.get(&eff_id).and_then(|o| o.as_ref())
    }

    pub fn get_eff_auto(
        &mut self,
        id: i16,
        game_tick: i32,
        session: Option<&PhienMang>,
    ) -> (Option<&Anh>, Option<&MauHieuUngTuDong>) {
        if id < 0 {
            return (None, None);
        }
        if !self.eff_auto_cache.contains_key(&id) {
            let local_img = Anh::create_image(&format!("/effauto/eff_{id}.png"))
                .or_else(|| load_rms(&format!("eff_auto_img_{id}")).and_then(|b| Anh::from_png_bytes(&b)));
            let local_eff = read_jar_resource(&format!("/eff_{id}"))
                .or_else(|| load_rms(&format!("eff_auto_data_{id}")))
                .and_then(|b| MauHieuUngTuDong::parse(id as i32, &b));
            let mut req_tick = 0;
            if local_img.is_none() {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, 111, id);
                    req_tick = game_tick;
                }
            }
            self.eff_auto_cache.insert(
                id,
                DongHieuUngTuDong {
                    img: local_img,
                    eff: local_eff,
                    last_request_tick: req_tick,
                },
            );
        } else if let Some(entry) = self.eff_auto_cache.get_mut(&id) {
            if entry.img.is_none() && game_tick - entry.last_request_tick > 375 {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    DichVuMang::load_image_data_part_char(s, 111, id);
                    entry.last_request_tick = game_tick;
                }
            }
        }
        match self.eff_auto_cache.get(&id) {
            Some(e) => (e.img.as_ref(), e.eff.as_ref()),
            None => (None, None),
        }
    }

    pub fn get_char_part(
        &mut self,
        part_type: i8,
        id: i16,
        game_tick: i32,
        session: Option<&PhienMang>,
    ) -> &MauBoPhan {
        let key = (part_type, id);
        if !self.char_parts.contains_key(&key) {
            let mut info = MauBoPhan {
                part_type,
                id,
                x: [[0; 5]; 4],
                y: [[0; 5]; 4],
                w: [[0; 5]; 4],
                h: [[0; 5]; 4],
                dx: [[0; 6]; 4],
                dy: [[0; 6]; 4],
                n_frames: MauBoPhan::frame_count_for_type(part_type),
                image: None,
                requested: false,
                last_request_tick: 0,
            };
            if !info.load_local() {
                if let Some(s) = session {
                    if part_type >= 0 && id >= 0 {
                        DichVuMang::load_image_data_part_char(s, part_type, id);
                        info.requested = true;
                        info.last_request_tick = game_tick;
                    }
                }
            }
            self.char_parts.insert(key, info);
        } else if let Some(existing) = self.char_parts.get_mut(&key) {
            if existing.image.is_none()
                && part_type >= 0
                && id >= 0
                && game_tick - existing.last_request_tick > 375
            {
                if let Some(s) = session {
                    DichVuMang::load_image_data_part_char(s, part_type, id);
                    existing.last_request_tick = game_tick;
                }
            }
        }
        self.char_parts.get(&key).expect("inserted above")
    }

    pub fn get_weapon(
        &mut self,
        clazz: usize,
        weapon_id: i16,
        session: Option<&PhienMang>,
    ) -> Option<&MauVuKhi> {
        if weapon_id < 0 || clazz >= 4 {
            return None;
        }
        let key = (clazz, weapon_id);
        if !self.weapons.contains_key(&key) {
            if let Some(info) = MauVuKhi::load_local(clazz, weapon_id as usize) {
                self.weapons.insert(key, info);
            } else {
                if let Some(s) = session {
                    DichVuMang::load_image_data_part_char(s, (clazz + 50) as i8, weapon_id);
                }
                self.weapons.insert(
                    key,
                    MauVuKhi {
                        img: None,
                        m_pos: [[[0; 2]; 3]; 4],
                        m_region: [[0; 2]; 4],
                        h_img: 0,
                        requested: true,
                    },
                );
            }
        }
        self.weapons.get(&key)
    }

    pub fn get_wps(
        &mut self,
        clazz: usize,
        splash_id: usize,
        game_tick: i32,
        session: Option<&PhienMang>,
    ) -> Option<&MauVatVuKhi> {
        if clazz >= 4 {
            return None;
        }
        let key = (clazz, splash_id);
        if !self.wps_splashes.contains_key(&key) {
            if let Some(wp) = MauVatVuKhi::load_local(clazz, splash_id) {
                self.wps_splashes.insert(key, wp);
            } else {
                let last = self.wps_req_tick.get(&key).copied().unwrap_or(-999);
                if game_tick - last > 375 {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        DichVuMang::load_image_data_part_char(s, (100 + clazz) as i8, splash_id as i16);
                        self.wps_req_tick.insert(key, game_tick);
                    }
                }
            }
        }
        if self.wps_splashes.contains_key(&key) {
            return self.wps_splashes.get(&key);
        }
        // Fallback to local JAR default `splash_id = 0` while higher splash IDs stream over `-52`
        if splash_id != 0 {
            let fb_key = (clazz, 0);
            if !self.wps_splashes.contains_key(&fb_key) {
                if let Some(wp) = MauVatVuKhi::load_local(clazz, 0) {
                    self.wps_splashes.insert(fb_key, wp);
                }
            }
            return self.wps_splashes.get(&fb_key);
        }
        None
    }

    /// Handles `-52` (`load_image_data_part_char`). Returns `Some((by, id, img_bytes))` when `by >= 100`
    /// (e.g. `by == 110` combat effect sprite `ImageEffect`) so `EffectManager` can cache it.
    pub fn on_receive_part_data(&mut self, msg: &GoiTin) -> Option<(i8, i16, Vec<u8>)> {
        let mut r = msg.reader();
        let by = r.read_byte()?;
        let id = r.read_short()?;
        let img_len = r.read_int()?.max(0) as usize;
        let img_bytes = r.read_bytes(img_len)?;
        let rem = r.available();
        let data_bytes = if rem > 0 {
            r.read_bytes(rem).unwrap_or_default()
        } else {
            Vec::new()
        };

        if by >= 0 && by < 50 {
            if let Some(img) = Anh::from_png_bytes(&img_bytes) {
                let mut info = MauBoPhan {
                    part_type: by,
                    id,
                    x: [[0; 5]; 4],
                    y: [[0; 5]; 4],
                    w: [[0; 5]; 4],
                    h: [[0; 5]; 4],
                    dx: [[0; 6]; 4],
                    dy: [[0; 6]; 4],
                    n_frames: MauBoPhan::frame_count_for_type(by),
                    image: None,
                    requested: false,
                    last_request_tick: 0,
                };
                if info.apply_binary(img, &data_bytes) {
                    self.char_parts.insert((by, id), info);
                }
            }
            None
        } else if (50..100).contains(&by) {
            if let Some(img) = Anh::from_png_bytes(&img_bytes) {
                if let Some(w) = MauVuKhi::from_parts(img, &data_bytes) {
                    self.weapons.insert(((by - 50) as usize, id), w);
                }
            }
            None
        } else if (100..104).contains(&by) {
            let clazz = (by - 100) as usize;
            let splash_id = id.max(0) as usize;
            if let Some(img) = Anh::from_png_bytes(&img_bytes) {
                if let Some(wp) = MauVatVuKhi::from_parts(img, &data_bytes) {
                    save_rms(&format!("wps_img_{clazz}_{splash_id}"), &img_bytes);
                    save_rms(&format!("wps_data_{clazz}_{splash_id}"), &data_bytes);
                    self.wps_splashes.insert((clazz, splash_id), wp);
                }
            }
            None
        } else if by == 110 {
            if let Some(img) = Anh::from_png_bytes(&img_bytes) {
                self.eff_wearing_imgs
                    .insert(id as i32, Some(build_eff_frame_image(id as i32, img)));
            }
            Some((by, id, img_bytes))
        } else if by == 111 {
            let img = Anh::from_png_bytes(&img_bytes);
            if img.is_some() {
                save_rms(&format!("eff_auto_img_{id}"), &img_bytes);
            }
            let eff = if !data_bytes.is_empty() {
                save_rms(&format!("eff_auto_data_{id}"), &data_bytes);
                MauHieuUngTuDong::parse(id as i32, &data_bytes)
            } else {
                None
            };
            let entry = self.eff_auto_cache.entry(id).or_default();
            if img.is_some() {
                entry.img = img;
            }
            if eff.is_some() {
                entry.eff = eff;
            }
            None
        } else if by == 112 || by == 113 {
            let img = Anh::from_png_bytes(&img_bytes);
            if img.is_some() {
                save_rms(&format!("eff_matna_img_{id}"), &img_bytes);
            }
            let eff = if !data_bytes.is_empty() {
                save_rms(&format!("eff_matna_data_{id}"), &data_bytes);
                DuLieuHieuUngSkill::parse(id, &data_bytes)
            } else {
                None
            };
            let entry = self.eff_mat_na.entry(id).or_default();
            if img.is_some() {
                entry.img = img;
            }
            if eff.is_some() {
                entry.eff = eff;
            }
            None
        } else {
            Some((by, id, img_bytes))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_jar_char_part_and_weapon_binary() {
        let mut cache = KhoAnhBoPhan::new();
        for dir_id in 0..4 {
            let body = cache.get_char_part(1, dir_id, 0, None);
            assert!(body.image.is_some(), "body {dir_id} image missing in JAR");
            assert!(body.w[0][0] > 0 && body.h[0][0] > 0);
            let leg = cache.get_char_part(0, dir_id, 0, None);
            assert!(leg.image.is_some(), "leg {dir_id} image missing in JAR");
            let hair = cache.get_char_part(5, dir_id, 0, None);
            assert!(hair.image.is_some(), "hair {dir_id} image missing in JAR");
            let eye = cache.get_char_part(4, 8 + dir_id, 0, None);
            assert!(eye.image.is_some(), "eye {} image missing in JAR", 8 + dir_id);
        }
        for clazz in 0..4 {
            let wp = cache.get_weapon(clazz, 0, None);
            assert!(wp.is_some() && wp.unwrap().img.is_some(), "weapon class {clazz} missing in JAR");
        }
    }
}
