use std::collections::HashMap;
use std::io::Cursor;

use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::cres;
use crate::model::frame_image::KhungAnh;

mod java_skill;
mod java_extended;
mod java_status;
mod active_buff;
pub use active_buff::HinhBuff;
pub use java_skill::AnhNhanVat;
use java_skill::HieuUngKyNang;
use java_extended::{BuocLuot, KyNangMoRong};
use java_status::TrangThaiMayChu;

#[derive(Clone, Copy, Debug, Default)]
pub struct AnhNho {
    pub id_img: u8,
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub h: i16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KhungBoPhan {
    pub dx: i16,
    pub dy: i16,
    pub id_small_img: i8,
    pub flip: i8,
    pub on_top: i8,
}

#[derive(Clone, Debug, Default)]
pub struct KhungHieuUng {
    pub list_bottom: Vec<KhungBoPhan>,
    pub list_top: Vec<KhungBoPhan>,
}

/// Binary dynamic effect/wing/fashion sprite loader matching `GameObjects/DataSkillEff.java`.
#[derive(Clone, Debug, Default)]
pub struct DuLieuHieuUngSkill {
    pub id_eff: i16,
    pub small_images: Vec<AnhNho>,
    pub list_frames: Vec<KhungHieuUng>,
    pub sequence: Vec<i8>,
    pub index_start_skill: i8,
    pub frame_char: [Vec<i8>; 4],
    pub frame: usize,
    pub transform: i32,
    pub dx: i32,
    pub dy: i32,
    pub is_load_data: bool,
}

fn r_u8(cur: &mut Cursor<&[u8]>) -> Option<u8> {
    use std::io::Read;
    let mut b = [0u8; 1];
    cur.read_exact(&mut b).ok()?;
    Some(b[0])
}
fn r_i8(cur: &mut Cursor<&[u8]>) -> Option<i8> {
    Some(r_u8(cur)? as i8)
}
fn r_i16_be(cur: &mut Cursor<&[u8]>) -> Option<i16> {
    use std::io::Read;
    let mut b = [0u8; 2];
    cur.read_exact(&mut b).ok()?;
    Some(i16::from_be_bytes(b))
}

impl DuLieuHieuUngSkill {
    pub fn parse(id_eff: i16, bytes: &[u8]) -> Option<Self> {
        let mut cur = Cursor::new(bytes);
        let n_small = r_i8(&mut cur)? as usize;
        let mut small_images = Vec::with_capacity(n_small);
        for _ in 0..n_small {
            let id_img = r_u8(&mut cur)?;
            let x = r_u8(&mut cur)? as i16;
            let y = r_u8(&mut cur)? as i16;
            let w = r_u8(&mut cur)? as i16;
            let h = r_u8(&mut cur)? as i16;
            small_images.push(AnhNho { id_img, x, y, w, h });
        }
        let n_frames = r_i16_be(&mut cur)?.max(0) as usize;
        let mut list_frames = Vec::with_capacity(n_frames);
        for _ in 0..n_frames {
            let n_parts = r_i8(&mut cur)?.max(0) as usize;
            let mut list_bottom = Vec::new();
            let mut list_top = Vec::new();
            for _ in 0..n_parts {
                let dx = r_i16_be(&mut cur)?;
                let dy = r_i16_be(&mut cur)?;
                let id_small_img = r_i8(&mut cur)?;
                let flip = r_i8(&mut cur)?;
                let on_top = r_i8(&mut cur)?;
                let pf = KhungBoPhan {
                    dx,
                    dy,
                    id_small_img,
                    flip,
                    on_top,
                };
                // The wire flag is zero for parts drawn in front of the rider.
                if on_top == 0 {
                    list_top.push(pf);
                } else {
                    list_bottom.push(pf);
                }
            }
            list_frames.push(KhungHieuUng {
                list_bottom,
                list_top,
            });
        }
        let seq_len = r_u8(&mut cur)? as usize;
        let mut sequence = Vec::with_capacity(seq_len);
        for _ in 0..seq_len {
            sequence.push(r_i16_be(&mut cur)? as i8);
        }
        let index_start_skill = r_i8(&mut cur)?;
        let mut frame_char: [Vec<i8>; 4] = Default::default();
        for idx in [0usize, 1, 3] {
            if let Some(len) = r_u8(&mut cur) {
                let mut v = Vec::with_capacity(len as usize);
                for _ in 0..len {
                    if let Some(b) = r_i8(&mut cur) {
                        v.push(b);
                    }
                }
                frame_char[idx] = v;
            }
        }
        Some(Self {
            id_eff,
            small_images,
            list_frames,
            sequence,
            index_start_skill,
            frame_char,
            frame: 0,
            transform: 0,
            dx: 0,
            dy: 0,
            is_load_data: true,
        })
    }

    pub fn get_transform(flip: i8, trans: i32, dx: i32, dy: i32) -> (i32, i32, i32) {
        if trans == 0 {
            return (flip as i32, dx, dy);
        }
        let mut f = flip as i32;
        let mut ox = dx;
        let oy = dy;
        match flip {
            0 => f = 2,
            2 => {
                f = 0;
                ox = -dx;
            }
            1 => return (3, dx, -dy),
            4 => return (5, -dx, -dy),
            7 => return (2, dx, dy),
            3 => return (5, -dx, -dy),
            6 => return (0, -dx, dy),
            5 => return (3, dx, -dy),
            _ => {}
        }
        (f, ox, oy)
    }

    pub fn paint_top_parts(&self, g: &mut DoHoa, img: &Anh, x: i32, y: i32) {
        // Matches `DataSkillEff.paintTop(g, x, y)` (`DataSkillEff.java:332-372`, which iterates `listPartBottom`)
        self.paint_char_part_frame(g, img, x, y, self.frame, 0, false);
    }

    pub fn paint_bottom_parts(&self, g: &mut DoHoa, img: &Anh, x: i32, y: i32) {
        // Matches `DataSkillEff.paintBottom(g, x, y)` (`DataSkillEff.java:419-458`, which iterates `listPartTop`)
        self.paint_char_part_frame(g, img, x, y, self.frame, 0, true);
    }

    /// Exact port of `DataSkillEff.paintTopAll / paintBottomAll / paintTopHorse / paintBottomHorse / paintTopPP / ...`
    /// (`DataSkillEff.java:460-1210`).
    /// `dir_trans`: `0` for Down/Up/Left, `2` (`TRANS_MIRROR`) when `Direction == 3` (Right).
    pub fn paint_char_part_frame(
        &self,
        g: &mut DoHoa,
        img: &Anh,
        x: i32,
        y: i32,
        frame_idx: usize,
        dir_trans: i32,
        top: bool,
    ) {
        let Some(frame_eff) = self.list_frames.get(frame_idx) else {
            return;
        };
        let parts = if top {
            &frame_eff.list_top
        } else {
            &frame_eff.list_bottom
        };
        let img_w = img.width.max(1);
        let img_h = img.height.max(1);
        for p in parts {
            if p.id_small_img < 0 {
                continue;
            }
            let Some(sm) = self.small_images.get(p.id_small_img as usize) else {
                continue;
            };
            let mut sx = sm.x as i32;
            let mut sy = sm.y as i32;
            let mut sw = sm.w as i32;
            let mut sh = sm.h as i32;
            if sx > img_w {
                sx = 0;
            }
            if sy > img_h {
                sy = 0;
            }
            if sx + sw > img_w {
                sw = (img_w - sx).max(0);
            }
            if sy + sh > img_h {
                sh = (img_h - sy).max(0);
            }
            if sw <= 0 || sh <= 0 {
                continue;
            }
            let mut tr = if p.flip == 1 { 2 } else { 0 };
            let mut ox = p.dx as i32;
            if dir_trans == 2 || dir_trans == 6 {
                tr = if tr == 2 { 0 } else { 2 };
                ox = -(ox + sw);
            }
            g.draw_region(
                img,
                sx,
                sy,
                sw,
                sh,
                tr,
                x + ox + self.dx,
                y + p.dy as i32 + self.dy,
                TOP | LEFT,
                false,
            );
        }
    }
}

/// Orbiting border & sparkle particles on upgraded items (`+1..+15`) and clan rank icons
/// (`GameEffect/Effect_UpLv_Item.java:14-85`).
const UPGRADE_COLOR_BORDER: [[i32; 7]; 5] = [
    [-1, -1, -1052689, -1052689, -4079167, -4079167, -6250336],
    [-14097665, -14097665, -14104585, -14104585, -14114080, -14114080, -14249063],
    [-1280, -1280, -1251840, -1251840, -3949821, -3949821, -5594621],
    [-423937, -423937, -1473281, -1473281, -3768833, -3768833, -5934642],
    [-20158, -20158, -26313, -26313, -34787, -34787, -3179218],
];

fn upgrade_eff_x(step: i32, size: i32) -> i32 {
    let perim = (4 * size).max(4);
    let m = ((step % perim) + perim) % perim;
    if m < size {
        m
    } else if m < size * 2 {
        size
    } else if m < size * 3 {
        size - (m % size)
    } else {
        0
    }
}

fn upgrade_eff_y(step: i32, size: i32) -> i32 {
    let perim = (4 * size).max(4);
    let m = ((step % perim) + perim) % perim;
    if m < size {
        0
    } else if m < size * 2 {
        m % size
    } else if m < size * 3 {
        size
    } else {
        size - (m % size)
    }
}

pub fn paint_upgrade_effect(
    g: &mut DoHoa,
    cx: i32,
    cy: i32,
    tier: i32,
    size: i32,
    game_tick: i32,
    inset: i32,
) {
    if tier <= 0 || size <= 2 {
        return;
    }
    let palette = &UPGRADE_COLOR_BORDER[((tier - 1) as usize) % 5];
    g.set_color(palette[6]);
    g.draw_rect(cx - size / 2 - inset, cy - size / 2 - inset, size, size, true);
    let draw_trail = |g: &mut DoHoa, base_t: i32| {
        for i in 0..5 {
            let px = cx - size / 2 + upgrade_eff_x(base_t - i as i32, size);
            let py = cy - size / 2 + upgrade_eff_y(base_t - i as i32, size);
            g.set_color(palette[i]);
            g.fill_rect(px - inset, py - inset, 2, 2, true);
        }
    };
    draw_trail(g, game_tick);
    if (6..11).contains(&tier) {
        draw_trail(g, game_tick - size * 2);
    } else if tier >= 11 {
        draw_trail(g, game_tick - size * 13 / 10);
        draw_trail(g, game_tick - size * 13 / 5);
    }
}

/// Character high-tier equipment glow/star particles (`GameEffect/EffectCharWearing.java`).
const EFF_WEARING_FRAMES_0: [u8; 29] = [
    0, 1, 2, 3, 4, 3, 2, 1, 0, 1, 2, 3, 4, 3, 2, 1, 0, 1, 2, 3, 4, 3, 2, 1, 0, 1, 2, 3, 4,
];
const EFF_WEARING_FRAMES_1: [u8; 24] = [
    0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3,
];
const EFF_WEARING_FRAMES_2: [u8; 20] = [
    0, 0, 1, 1, 2, 2, 1, 3, 3, 3, 0, 0, 1, 1, 2, 2, 1, 3, 3, 3,
];

#[derive(Clone, Debug)]
pub struct HieuUngTrangBi {
    pub wear_type: u8, // 0 hat, 1 armor, 2 trousers
    pub id_image: i32,
    f: usize,
    f1: usize,
    frame_eff: i32,
    frame_eff1: i32,
    dx: i32,
    dy: i32,
    pos_paint: u8,
    next_paint_ms: i64,
}

impl HieuUngTrangBi {
    pub fn new(wear_type: u8, id_image: i32, now_ms: i64) -> Self {
        let (dx, dy) = match wear_type {
            0 => (5, -25),
            1 => (0, -12),
            _ => (5, 0),
        };
        Self {
            wear_type,
            id_image,
            f: 0,
            f1: 0,
            frame_eff: 0,
            frame_eff1: 0,
            dx,
            dy,
            pos_paint: 0,
            next_paint_ms: now_ms,
        }
    }

    pub fn update(&mut self, game_tick: i32, now_ms: i64) {
        if now_ms < self.next_paint_ms {
            return;
        }
        match self.wear_type {
            0 => {
                if game_tick % 2 == 0 {
                    self.f += 1;
                }
                if self.f >= EFF_WEARING_FRAMES_0.len() {
                    self.f = 0;
                    let delay_s = cres::random_int(10).max(0);
                    self.next_paint_ms = now_ms + (delay_s as i64) * 1000;
                    self.pos_paint = (delay_s % 2) as u8;
                }
                self.frame_eff = EFF_WEARING_FRAMES_0[self.f] as i32;
                if game_tick % 4 == 0 {
                    self.f1 = (self.f1 + 1) % EFF_WEARING_FRAMES_0.len();
                }
                self.frame_eff1 = EFF_WEARING_FRAMES_0[self.f1] as i32;
            }
            1 => {
                self.f += 1;
                if self.f >= EFF_WEARING_FRAMES_1.len() {
                    self.f = 0;
                    let delay_s = cres::random_int(10).max(0);
                    self.next_paint_ms = now_ms + (delay_s as i64) * 1000;
                }
                self.frame_eff = EFF_WEARING_FRAMES_1[self.f] as i32;
            }
            _ => {
                if game_tick % 2 == 0 {
                    self.f += 1;
                }
                if self.f >= EFF_WEARING_FRAMES_2.len() {
                    self.f = 0;
                    let delay_s = cres::random_int(10).max(0);
                    self.next_paint_ms = now_ms + (delay_s as i64) * 1000;
                }
                self.frame_eff = EFF_WEARING_FRAMES_2[self.f] as i32;
                if game_tick % 3 == 0 {
                    self.f1 = (self.f1 + 1) % EFF_WEARING_FRAMES_2.len();
                }
                self.frame_eff1 = EFF_WEARING_FRAMES_2[self.f1] as i32;
            }
        }
    }

    pub fn paint(&self, g: &mut DoHoa, x: i32, y: i32, now_ms: i64, fra: &KhungAnh) {
        if now_ms < self.next_paint_ms || fra.n_frame <= 0 {
            return;
        }
        match self.wear_type {
            0 => {
                if self.pos_paint == 0 {
                    fra.draw_frame(self.frame_eff % fra.n_frame, x + self.dx, y + self.dy, 0, HCENTER | VCENTER, g);
                } else {
                    fra.draw_frame(self.frame_eff1 % fra.n_frame, x - self.dx, y + self.dy, 0, HCENTER | VCENTER, g);
                }
            }
            1 => {
                fra.draw_frame(self.frame_eff % fra.n_frame, x + self.dx, y + self.dy, 0, HCENTER | VCENTER, g);
            }
            _ => {
                fra.draw_frame(self.frame_eff % fra.n_frame, x + self.dx, y + self.dy, 0, HCENTER | VCENTER, g);
                fra.draw_frame(self.frame_eff1 % fra.n_frame, x - self.dx, y + self.dy, 0, HCENTER | VCENTER, g);
            }
        }
    }
}

/// Template & runtime for character/world `EffectAuto` (`GameEffect/MainEffectAuto.java` + `EffectAuto.java`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AnhBoPhan {
    pub id: u8,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KhungHieuUngTuDong {
    pub x: i16,
    pub y: i16,
    pub id_part: u8,
}

#[derive(Clone, Debug, Default)]
pub struct MauHieuUngTuDong {
    pub parts: HashMap<u8, AnhBoPhan>,
    pub frames: Vec<Vec<KhungHieuUngTuDong>>,
    pub run_frames: Vec<usize>,
}

impl MauHieuUngTuDong {
    pub fn parse(id: i32, bytes: &[u8]) -> Option<Self> {
        Self::parse_inner(bytes).or_else(|| {
            if id < 34 {
                let xored: Vec<u8> = bytes.iter().map(|b| b ^ 3).collect();
                Self::parse_inner(&xored)
            } else {
                None
            }
        })
    }

    fn parse_inner(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        let mut cur = Cursor::new(bytes);
        let n_img = r_u8(&mut cur)? as usize;
        let mut parts = HashMap::with_capacity(n_img);
        for _ in 0..n_img {
            let pid = r_u8(&mut cur)?;
            let x = r_u8(&mut cur)? as i32;
            let y = r_u8(&mut cur)? as i32;
            let w = r_u8(&mut cur)? as i32;
            let h = r_u8(&mut cur)? as i32;
            parts.insert(pid, AnhBoPhan { id: pid, x, y, w, h });
        }
        let n_frames = r_i16_be(&mut cur)?;
        if n_frames <= 0 || n_frames > 2048 {
            return None;
        }
        let mut frames = Vec::with_capacity(n_frames as usize);
        for _ in 0..(n_frames as usize) {
            let n_p = r_i8(&mut cur)?.max(0) as usize;
            let mut fp = Vec::with_capacity(n_p);
            for _ in 0..n_p {
                let x = r_i16_be(&mut cur)?;
                let y = r_i16_be(&mut cur)?;
                let id_part = r_u8(&mut cur)?;
                fp.push(KhungHieuUngTuDong { x, y, id_part });
            }
            frames.push(fp);
        }
        let n_run = r_i16_be(&mut cur)?.max(0) as usize;
        if n_run > 4096 {
            return None;
        }
        let mut run_frames = Vec::with_capacity(n_run);
        for _ in 0..n_run {
            run_frames.push(r_i16_be(&mut cur)?.max(0) as usize);
        }
        Some(Self {
            parts,
            frames,
            run_frames,
        })
    }

    pub fn paint_at(&self, g: &mut DoHoa, img: &Anh, x: i32, y: i32, f: usize) {
        if self.run_frames.is_empty() {
            return;
        }
        let frame_idx = self.run_frames[f % self.run_frames.len()];
        let Some(mparts) = self.frames.get(frame_idx) else {
            return;
        };
        for p in mparts {
            let Some(pi) = self.parts.get(&p.id_part) else {
                continue;
            };
            if pi.w <= 0 || pi.h <= 0 || pi.x + pi.w > img.width || pi.y + pi.h > img.height {
                continue;
            }
            g.draw_region(
                img,
                pi.x,
                pi.y,
                pi.w,
                pi.h,
                0,
                x + p.x as i32,
                y + p.y as i32,
                TOP | LEFT,
                false,
            );
        }
    }
}

#[derive(Clone, Debug)]
pub struct HieuUngTuDong {
    pub id_item: i16,
    pub id_image: i16,
    pub dx: i32,
    pub dy: i32,
    pub f: usize,
    pub time_live_ms: i64,
    pub type_move: i8,
    pub want_destroy: bool,
    pub inline_eff: Option<MauHieuUngTuDong>,
}

impl HieuUngTuDong {
    pub fn new(
        id_item: i16,
        dx: i32,
        dy: i32,
        eff_bytes: &[u8],
        time_live_ms: i64,
        type_move: i8,
    ) -> Self {
        let inline_eff = if eff_bytes.is_empty() {
            None
        } else {
            MauHieuUngTuDong::parse(id_item as i32, eff_bytes)
        };
        Self {
            id_item,
            id_image: id_item,
            dx,
            dy,
            f: 0,
            time_live_ms,
            type_move,
            want_destroy: false,
            inline_eff,
        }
    }

    pub fn update(&mut self, now_ms: i64) {
        if self.time_live_ms > 0 && now_ms >= self.time_live_ms {
            self.want_destroy = true;
            return;
        }
        self.f = self.f.wrapping_add(1);
    }
}

/// Floating combat number/XP/item pickup text matching `GameEffect/EffectNum.java`.
#[derive(Clone, Debug)]
pub struct HieuUngSo {
    pub str_content: String,
    pub type_num: i32,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub f: i32,
    pub f_remove: i32,
    pub is_gravity: bool,
    pub is_stop: bool,
}

impl HieuUngSo {
    pub const COLOR_NORMAL: i32 = 0;
    pub const COLOR_XP: i32 = 1;
    pub const COLOR_FIRE: i32 = 2;
    pub const COLOR_PLUS_HP: i32 = 3;
    pub const COLOR_PLUS_MP: i32 = 4;
    pub const COLOR_PUT_ITEM: i32 = 5;
    pub const COLOR_FIRE_PERSON: i32 = 6;
    pub const COLOR_EFF_CRI: i32 = 7;
    pub const COLOR_OPTION: i32 = 8;
    pub const COLOR_EFF_MON_FIRE: i32 = 9;
    pub const COLOR_DAME_LIGHT: i32 = 10;
    pub const COLOR_DAME_DRAK: i32 = 11;

    pub fn new(str_content: String, x: i32, y: i32, type_num: i32) -> Self {
        let is_gravity = matches!(
            type_num,
            Self::COLOR_FIRE | Self::COLOR_FIRE_PERSON | Self::COLOR_EFF_CRI | Self::COLOR_EFF_MON_FIRE
        );
        let (vy, f_remove) = if is_gravity {
            (-cres::random_range(11, 14), cres::random_range(20, 25))
        } else {
            (-cres::random_range(2, 4), cres::random_range(24, 32))
        };
        Self {
            str_content,
            type_num,
            x,
            y: y + cres::random_am_0(5),
            vx: 0,
            vy,
            f: 0,
            f_remove,
            is_gravity,
            is_stop: false,
        }
    }

    pub fn update(&mut self) {
        self.f += 1;
        if self.is_gravity {
            self.vy += 1;
        }
        self.x += self.vx;
        self.y += self.vy;
        if self.f >= self.f_remove {
            self.is_stop = true;
        }
    }

    pub fn paint(&self, g: &mut DoHoa, fonts: &BoPhongChu) {
        match self.type_num {
            Self::COLOR_FIRE => fonts.tahoma_7b_white.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_FIRE_PERSON => fonts.tahoma_7b_orange.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_EFF_CRI => fonts.tahoma_7b_yellow.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_PLUS_MP => fonts.tahoma_7b_blue.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_PLUS_HP => fonts.tahoma_7b_green.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_XP => fonts.tahoma_7_green.draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
            Self::COLOR_PUT_ITEM => fonts.tahoma_7_white.draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
            Self::COLOR_EFF_MON_FIRE => fonts.tahoma_7b_red.draw_string_shadow(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                &fonts.tahoma_7b_black,
                false,
            ),
            Self::COLOR_DAME_LIGHT => fonts.tahoma_7b_yellow.draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
            Self::COLOR_DAME_DRAK => fonts.tahoma_7b_violet.draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
            n if n < 0 => fonts.by_color_name(-n).draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
            _ => fonts.tahoma_7b_white.draw_string(
                g,
                &self.str_content,
                self.x,
                self.y,
                ALIGN_CENTER,
                false,
            ),
        }
    }
}

/// Speech bubble rendered over NPCs and players (`InterfaceComponents/PopupChat.java`).
#[derive(Clone, Debug)]
pub struct BongChat {
    pub x: i32,
    pub y: i32,
    pub dy: i32,
    pub w: i32,
    pub h: i32,
    pub time_off: i32,
    pub lines: Vec<String>,
    pub is_stop: bool,
    pub index_paint: i32,
}

impl BongChat {
    pub fn new(text: &str, x: i32, y: i32, is_stop: bool, fonts: &BoPhongChu, h_text: i32) -> Self {
        let normalized = text.trim().replace('\u{2026}', "...");
        let w = fonts.tahoma_7_black.get_width(&normalized).clamp(20, 100);
        let lines = fonts.tahoma_7_black.split_font_array(&normalized, w);
        let line_h = h_text.clamp(12, 14);
        let h = (lines.len() as i32).max(1) * line_h;
        let time_off = if lines.len() <= 2 { 80 } else { 140 };
        Self {
            x,
            y,
            dy: 8,
            w,
            h,
            time_off,
            lines,
            is_stop,
            index_paint: 0,
        }
    }

    pub fn update(&mut self, x: i32, y: i32) -> bool {
        self.x = x;
        self.y = y;
        if self.dy > 0 {
            self.dy -= 2;
        }
        self.time_off -= 1;
        self.time_off <= 0 && self.is_stop
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        fonts: &BoPhongChu,
        popup_corner: Option<&Anh>,
        popup_tail: Option<&Anh>,
        h_text: i32,
    ) {
        let ny = self.y - self.h + self.dy;
        let nx = self.x - self.w / 2;
        // Exact Java `color = [-13427660, -16788]`
        g.set_color(-13427660);
        g.fill_rect(nx - 3, ny, self.w + 6, self.h, false);
        g.fill_rect(nx, ny - 3, self.w, self.h + 6, false);
        g.set_color(-16788);
        g.fill_rect(nx, ny - 2, self.w, self.h + 4, false);
        g.fill_rect(nx - 2, ny, self.w + 4, self.h, false);
        if let Some(c_img) = popup_corner {
            g.draw_region(c_img, 0, 0, 3, 3, 0, nx - 3, ny - 3, 0, false);
            g.draw_region(c_img, 0, 3, 3, 3, 0, nx + self.w, ny - 3, 0, false);
            g.draw_region(c_img, 0, 9, 3, 3, 0, nx - 3, ny + self.h, 0, false);
            g.draw_region(c_img, 0, 6, 3, 3, 0, nx + self.w, ny + self.h, 0, false);
        }
        if let Some(t_img) = popup_tail {
            if self.index_paint == 1 {
                g.draw_region(t_img, 0, 0, 7, 7, 3, nx + self.w / 2 - 3, ny - 9, 0, false);
            } else {
                g.draw_image(t_img, nx + self.w / 2 - 3, ny + self.h + 2, 0, false);
            }
        }
        for (i, line) in self.lines.iter().enumerate() {
            fonts.tahoma_7_black.draw_string(
                g,
                line,
                nx + self.w / 2,
                ny + 1 + (i as i32) * h_text,
                ALIGN_CENTER,
                false,
            );
        }
    }
}

#[derive(Clone, Debug)]
struct NetHieuUng {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    vx: i32,
    vy: i32,
    color: i32,
}

#[derive(Clone, Debug)]
struct DiemHieuUng {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    frame: i32,
    color: i32,
}

/// Exact frame dimension table `EffectSkill.arrInfoEff` (`[frameWidth, frameHeight, nFrame]`).
pub const ARR_INFO_EFF: [(i32, i32, i32); 164] = [
    (0, 0, 0), (5, 5, 4), (9, 9, 4), (20, 20, 4), (32, 32, 5), (7, 7, 4), (8, 8, 4), (25, 25, 2),
    (22, 30, 4), (14, 15, 4), (8, 8, 4), (24, 19, 3), (19, 13, 3), (24, 24, 3), (32, 32, 6), (36, 30, 3),
    (23, 32, 8), (20, 20, 4), (32, 32, 2), (41, 17, 3), (32, 14, 3), (48, 48, 3), (21, 34, 3), (12, 12, 5),
    (38, 38, 3), (0, 0, 0), (36, 30, 3), (32, 31, 3), (12, 12, 4), (40, 31, 3), (20, 18, 3), (12, 13, 4),
    (14, 14, 4), (30, 37, 3), (0, 0, 0), (0, 0, 0), (37, 40, 4), (50, 24, 4), (9, 12, 3), (0, 0, 0),
    (23, 33, 2), (32, 32, 3), (24, 24, 5), (0, 0, 0), (0, 0, 0), (14, 11, 3), (0, 0, 0), (15, 15, 3),
    (14, 11, 3), (0, 0, 0), (24, 35, 3), (70, 70, 3), (50, 46, 4), (62, 64, 3), (38, 38, 4), (0, 0, 0),
    (10, 10, 2), (25, 25, 3), (32, 32, 4), (32, 32, 4), (30, 32, 4), (50, 50, 4), (0, 0, 0), (46, 50, 4),
    (0, 0, 0), (42, 27, 6), (5, 5, 4), (59, 17, 1), (17, 23, 4), (0, 0, 0), (50, 50, 4), (31, 31, 2),
    (34, 38, 3), (0, 0, 0), (21, 17, 9), (32, 22, 3), (0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0),
    (10, 10, 18), (17, 10, 3), (0, 0, 0), (27, 32, 3), (0, 0, 0), (19, 45, 1), (50, 26, 3), (24, 30, 5),
    (32, 14, 3), (32, 14, 3), (24, 14, 3), (8, 5, 2), (16, 16, 3), (0, 0, 0), (30, 14, 2), (25, 45, 1),
    (53, 28, 3), (12, 12, 3), (14, 14, 4), (14, 14, 4), (14, 14, 4), (14, 14, 4), (14, 14, 4), (12, 12, 5),
    (12, 12, 5), (12, 11, 4), (50, 25, 4), (50, 25, 4), (50, 25, 4), (50, 25, 4), (50, 25, 4), (32, 30, 6),
    (28, 15, 4), (88, 60, 3), (31, 31, 2), (16, 16, 3), (7, 7, 4), (19, 45, 1), (55, 55, 3), (55, 55, 3),
    (55, 55, 3), (55, 55, 3), (24, 40, 3), (13, 13, 3), (59, 64, 4), (25, 25, 3), (13, 13, 3), (36, 30, 4),
    (53, 24, 4), (44, 44, 4), (50, 51, 4), (40, 40, 4), (31, 23, 3), (26, 24, 3), (32, 32, 4), (32, 24, 3),
    (29, 20, 3), (32, 32, 6), (22, 19, 8), (23, 25, 3), (16, 21, 3), (8, 8, 4), (20, 15, 2), (30, 20, 3),
    (64, 57, 4), (20, 20, 3), (24, 16, 3), (30, 20, 3), (22, 16, 3), (25, 17, 3), (30, 30, 4), (30, 30, 4),
    (16, 16, 2), (7, 7, 4), (9, 9, 4), (13, 13, 5), (7, 7, 4), (9, 9, 4), (13, 13, 5), (7, 7, 4),
    (9, 9, 4), (13, 13, 5), (16, 16, 4), (13, 22, 1),
];

pub fn build_eff_frame_image(eff_id: i32, img: Anh) -> KhungAnh {
    build_eff_frame_image_with_table(eff_id, img, &ARR_INFO_EFF)
}

pub fn build_eff_frame_image_with_table(
    eff_id: i32,
    img: Anh,
    table: &[(i32, i32, i32)],
) -> KhungAnh {
    let index = eff_id as usize;
    for &(fw, fh, nf) in table.get(index).into_iter().chain(ARR_INFO_EFF.get(index)) {
        if (1..=img.width).contains(&fw) && (1..=img.height).contains(&fh) {
            return KhungAnh::from_image(Some(img), fw, fh);
        }
        if (1..=img.height).contains(&nf) {
            let w = img.width.max(1);
            let h = img.height / nf;
            return KhungAnh::from_image(Some(img), w, h);
        }
    }
    let w = img.width.max(1);
    let h = if img.height > w && img.height % w == 0 {
        w
    } else if img.height >= w * 3 {
        (img.height / 3).max(1)
    } else {
        img.height.min(w.max(16)).max(1)
    };
    KhungAnh::from_image(Some(img), w, h)
}

const M_PAINTONE_BULLET: [usize; 24] = [
    12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 23, 22, 21, 20, 19, 18, 17, 16, 15, 14, 13,
];
const M_IMAGE_BULLET: [i32; 24] = [
    0, 0, 2, 1, 1, 2, 0, 0, 2, 1, 1, 2, 0, 0, 2, 1, 1, 2, 0, 0, 2, 1, 1, 2,
];
const M_XOAY_BULLET: [i32; 24] = [
    2, 2, 3, 3, 3, 4, 5, 5, 5, 5, 5, 1, 0, 0, 0, 0, 0, 7, 6, 6, 6, 6, 6, 2,
];
const MOUNT_DUST_FRAMES: [i32; 9] = [0, 0, 0, 1, 1, 1, 2, 2, 2];

fn set_bullet_sector(dx: i32, dy: i32) -> usize {
    let ang = cres::angle(dx, dy);
    if ang > 15 && ang <= 345 {
        let idx = (((ang - 15) / 15) + 1).clamp(0, 23) as usize;
        M_PAINTONE_BULLET[idx]
    } else {
        12
    }
}

const BUFF_CAST_COLORS: [[i32; 3]; 5] = [
    [-4898304, -479160, -1], [-532951, -479160, -1],
    [-7294728, -479160, -1], [-5207896, -479160, -1], [-131200, -3420104, -1],
];

#[derive(Clone, Debug)]
struct TiaBuff {
    x0: i32, y0: i32, x1: i32, y1: i32,
    vx: i32, vy: i32, color: i32, double: bool,
}

#[derive(Clone, Debug)]
struct LuongBuff {
    kind: i32,
    x: i32,
    y: i32,
    cycle: i32,
    rays: Vec<TiaBuff>,
}

impl LuongBuff {
    fn new(kind: i32, x: i32, y: i32) -> Self {
        let mut burst = Self { kind, x, y, cycle: 0, rays: Vec::new() };
        burst.seed_rays();
        burst
    }

    /// EffectSkill.create_Buff_Point_In uses 12 rays in coordinates scaled by 1000.
    fn seed_rays(&mut self) {
        self.rays.clear();
        self.cycle = 0;
        let palette = if self.kind >= 9 { 4 } else if (5..=8).contains(&self.kind) { self.kind - 5 } else { self.kind };
        let colors = BUFF_CAST_COLORS[palette.clamp(0, 4) as usize];
        let angle = cres::random_range(0, 30);
        for index in 0..12 {
            let angle = angle + index * 30;
            let (speed, radius) = if cres::random_int(3) == 0 {
                (8, cres::random_range(40, 55))
            } else { (5, cres::random_range(20, 40)) };
            let (sx, sy) = (cres::sin_deg(angle), cres::cos_deg(angle));
            self.rays.push(TiaBuff {
                x0: self.x * 1000 - sx * radius,
                y0: self.y * 1000 - sy * radius,
                x1: self.x * 1000 - sx * (radius + 6),
                y1: self.y * 1000 - sy * (radius + 6),
                vx: sx * speed, vy: sy * speed,
                color: colors[cres::random_int(3) as usize], double: cres::random_int(3) == 0,
            });
        }
    }

    fn update(&mut self) {
        for ray in &mut self.rays {
            ray.x0 += ray.vx * 2;
            ray.x1 += ray.vx * 2;
            ray.y0 += ray.vy * 2;
            ray.y1 += ray.vy * 2;
            ray.vx += ray.vx / 5;
            ray.vy += ray.vy / 5;
        }
        self.cycle += 1;
        if self.cycle >= 3 { self.seed_rays(); }
    }

    fn paint(&self, g: &mut DoHoa) {
        for ray in self.rays.iter().rev() {
            g.set_color(ray.color);
            g.draw_line(ray.x0 / 1000, ray.y0 / 1000, ray.x1 / 1000, ray.y1 / 1000, false);
            if ray.double {
                g.draw_line(ray.x0 / 1000 + 1, ray.y0 / 1000 + 1, ray.x1 / 1000 + 1, ray.y1 / 1000, false);
            }
        }
    }
}

/// Active combat skill & impact animation matching `EffectSkill` + `EffectEnd`.
#[derive(Clone, Debug)]
pub struct HieuUngChienDau {
    pub type_effect: i32,
    pub is_end_kind: bool,
    pub eff_img_id: i32,
    pub sub_img_id: i32,
    pub proj_img_id: i32,
    pub x: i32,
    pub y: i32,
    pub to_x: i32,
    pub to_y: i32,
    pub f: i32,
    pub f_remove: i32,
    pub is_stop: bool,
    pub color: i32,
    pub trans: i32,
    pub on_impact_end: Option<(i32, i32, i32, Option<i32>)>,
    pub impact_end_spawned: bool,
    server_target: Option<(i32, i8, i8)>,
    buff_cast: Option<LuongBuff>,
    native: Option<HieuUngKyNang>,
    extended: Option<KyNangMoRong>,
    status: Option<TrangThaiMayChu>,
    lines: Vec<NetHieuUng>,
    pts: Vec<DiemHieuUng>,
}

impl HieuUngChienDau {
    pub fn spawn_skill(type_effect: i32, x: i32, y: i32, to_x: i32, to_y: i32) -> Self {
        let color = match type_effect {
            21 | 26 | 28 | 52 | 53 | 54 | 86 => -67185,
            25 | 38 | 49 | 59 | 60 | 61 | 64 | 90 => -12870958,
            27 | 34 | 40 | 46 | 47 | 55 => -11682470,
            22 | 23 | 31 | 51 | 62 | 65 | 66 | 82 => -1722318,
            29 | 42 | 56 | 57 => -460632,
            _ => -1,
        };
        // Exact `EffectSkill.java` sprite sheet IDs (`new FrameImage(id)` -> `/eff/g{id}.png`)
        let (proj_img_id, eff_img_id, sub_img_id) = match type_effect {
            // Basic Sword & Dual-Sword cross-slashes (`EffectSkill.java:472`: `g118..g121`, 55x55x3!)
            21 => {
                let s1 = 118 + cres::random_int(4).clamp(0, 3);
                let s2 = 118 + ((s1 - 117) % 4);
                (0, s1, s2)
            }
            28 => (0, 16, 53),                         // EFF_KIEM_LV2 -> g16 + g53
            26 => (85, 53, 26),                        // EFF_KIEM_LV3 -> g85 + g53
            52 => (83, 68, 52),                        // EFF_KIEM_FIRE -> g83 + g68 + g52
            53 | 116 | 120 => (85, 53, 52),            // EFF_KIEM_LV6 -> g85 + g53
            54 | 110 => (83, 54, 68),                  // EFF_KIEM_LV7 -> g83 + g54 + g68
            27 => (51, 52, 27),                        // EFF_2KIEM_LV2 -> g51 + g52
            34 | 40 => (33, 18, 27),                   // EFF_2KIEM_LV4/LV5 -> g33 + g18
            46 | 47 | 55 | 112 | 117 | 121 => (70, 72, 36), // Dual-blade poison/tornado -> g70 + g72
            38 => (17, 58, 0),                         // EFF_PS_AND_SUNG_LV1 -> projectile g17 + impact g58
            25 => (3, 4, 0),                           // EFF_PS_LV2 -> fireball g3 + explosion g4
            49 => (23, 24, 4),                         // Mage ice/fire -> g23 + g24
            59 | 60 => (17, 24, 58),                   // Mage dark orb -> g17 + g24
            61 | 64 | 109 | 119 | 123 => (71, 61, 92), // Mage meteor/pillar -> g71 + g61 + g92
            // `EffectSkill.java`: Gunner (`22`->g74+g54, `23`->g47+g60+g9, `31`->g97+g56+g31, `51`->g21+g60+g59)
            22 => (74, 54, 0),
            23 => (47, 60, 9),
            31 => (97, 56, 31),
            51 | 105 | 106 => (21, 60, 59),
            62 | 65 | 111 | 118 | 122 => (47, 65, 4), // Gunner rockets -> g47 + g65 + g4
            10 | 66 | 82 => (0, 65, 58),               // Lightning bolt + shockwave
            29 => (0, 0, 0),                           // EFF_STAR_LINE_IN converging cast lines
            11 | 86 => (0, 4, 0),
            12 => (0, 53, 0),
            42 => (0, 29, 57),                         // EFF_LEVEL_UP -> g29
            50 => (0, 50, 0),                          // EFF_MONSTER_NEAR -> g50 (24x35x3)
            56 => (0, 22, 0),
            57 => (0, 0, 0),                          // EFF_BUFF_POINT_IN is drawn with lines, not a sprite.
            94 => (0, 61, 4),
            _ => (0, 118, 53),
        };
        let mut lines = Vec::new();
        let mut pts = Vec::new();
        let f_remove = if type_effect == 57 {
            32
        } else if type_effect == 29 {
            // Crisp short converging cast-charge streaks at weapon tip (`EffectSkill.EFF_STAR_LINE_IN`, `fRemove = 2..5`)
            for k in 0..8 {
                let ang = k * 45 + cres::random_am_0(10);
                let r_out = 26 + (k % 2) * 4;
                let r_in = 14;
                let rx = x + (cres::cos_deg(ang) * r_out) / 1024;
                let ry = y + (cres::sin_deg(ang) * r_out) / 1024;
                let rx_in = x + (cres::cos_deg(ang) * r_in) / 1024;
                let ry_in = y + (cres::sin_deg(ang) * r_in) / 1024;
                lines.push(NetHieuUng {
                    x0: rx,
                    y0: ry,
                    x1: rx_in,
                    y1: ry_in,
                    vx: (x - rx) / 4,
                    vy: (y - ry) / 4,
                    color: if k % 2 == 0 { -1 } else { -460632 },
                });
            }
            5
        } else if type_effect == 42 || type_effect == 56 {
            for k in 0..8 {
                let ang = k * 45;
                let rx = x + (cres::cos_deg(ang) * 14) / 1024;
                let ry = y - (cres::sin_deg(ang) * 8) / 1024;
                lines.push(NetHieuUng {
                    x0: rx,
                    y0: ry,
                    x1: rx,
                    y1: ry - 18,
                    vx: 0,
                    vy: -4,
                    color,
                });
            }
            16
        } else if type_effect == 10 || type_effect == 82 || type_effect == 66 {
            let mut cur_x = to_x + cres::random_am_0(14);
            let mut cur_y = to_y - 96;
            for _ in 0..6 {
                let nx = to_x + cres::random_am_0(12);
                let ny = cur_y + 16;
                lines.push(NetHieuUng {
                    x0: cur_x,
                    y0: cur_y,
                    x1: nx,
                    y1: ny,
                    vx: 0,
                    vy: 0,
                    color,
                });
                cur_x = nx;
                cur_y = ny;
            }
            lines.push(NetHieuUng {
                x0: cur_x,
                y0: cur_y,
                x1: to_x,
                y1: to_y,
                vx: 0,
                vy: 0,
                color,
            });
            12
        } else if matches!(type_effect, 51 | 105 | 106) {
            // Screen-spanning laser ray projecting through target (`EffectSkill.java:3180-3189`)
            let dx = (to_x - x) as f32;
            let dy = (to_y - y) as f32;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let far_x = x + (dx * 320.0 / len) as i32;
            let far_y = y + (dy * 320.0 / len) as i32;
            lines.push(NetHieuUng {
                x0: x,
                y0: y,
                x1: far_x,
                y1: far_y,
                vx: 0,
                vy: 0,
                color: -65536,
            });
            for k in 0..8 {
                let pang = k * 45 + cres::random_am_0(10);
                pts.push(DiemHieuUng {
                    x: to_x + (cres::cos_deg(pang) * 5) / 1024,
                    y: to_y + (cres::sin_deg(pang) * 5) / 1024,
                    vx: (cres::cos_deg(pang) * 3) / 1024,
                    vy: (cres::sin_deg(pang) * 3) / 1024,
                    frame: k % 3,
                    color: if k % 2 == 0 { -1 } else { -1722318 },
                });
            }
            16
        } else {
            for i in 0..10 {
                let ang = i * 36 + cres::random_am_0(12);
                pts.push(DiemHieuUng {
                    x: to_x + cres::random_am_0(6),
                    y: to_y + cres::random_am_0(6),
                    vx: (cres::cos_deg(ang) * 4) / 1024,
                    vy: (cres::sin_deg(ang) * 4) / 1024 - 1,
                    frame: i % 3,
                    color: if i % 3 == 0 { -1 } else { color },
                });
            }
            lines.push(NetHieuUng {
                x0: to_x - 20,
                y0: to_y - 16,
                x1: to_x + 20,
                y1: to_y + 16,
                vx: 0,
                vy: 0,
                color,
            });
            lines.push(NetHieuUng {
                x0: to_x + 18,
                y0: to_y - 18,
                x1: to_x - 18,
                y1: to_y + 18,
                vx: 0,
                vy: 0,
                color,
            });
            12
        };
        Self {
            type_effect,
            is_end_kind: false,
            eff_img_id,
            sub_img_id,
            proj_img_id,
            x,
            y,
            to_x,
            to_y,
            f: 0,
            f_remove,
            is_stop: false,
            color,
            trans: 0,
            on_impact_end: None,
            impact_end_spawned: false,
            server_target: None,
            buff_cast: (type_effect == 57).then(|| LuongBuff::new(0, x, y)),
            native: None,
            extended: None,
            status: None,
            lines,
            pts,
        }
    }

    pub fn spawn_end(type_effect: i32, x: i32, y: i32) -> Self {
        Self::spawn_end_with_dir(type_effect, x, y, 0)
    }

    pub fn spawn_end_with_dir(type_effect: i32, x: i32, y: i32, dir: i32) -> Self {
        let mut pts = Vec::new();
        let n_pts = if type_effect == 55 { 6 } else { 8 };
        for i in 0..n_pts {
            let ang = i * (360 / n_pts);
            pts.push(DiemHieuUng {
                x: x + cres::random_am_0(4),
                y: y + cres::random_am_0(3),
                vx: if type_effect == 55 {
                    let drift = if dir == 2 { 1 } else if dir == 3 { -1 } else { cres::random_am_0(2) };
                    drift + cres::random_am_0(1)
                } else {
                    (cres::cos_deg(ang) * 4) / 1024
                },
                vy: if type_effect == 55 {
                    -1 - (i % 2)
                } else {
                    (cres::sin_deg(ang) * 3) / 1024
                },
                frame: i % 4,
                color: match type_effect {
                    55 => -3093569, // sandy dust puff
                    21 | 33 => -1722318,
                    _ => -67185,
                },
            });
        }
        // Exact `EffectEnd.java` image IDs (`89-450`): `2=>18`, `7=>54`, `9=>56`, `12=>60`, `55=>145`
        let eff_img_id = match type_effect {
            0 => 53,
            1 => 29,
            2 => 18,
            3 => 27,
            4 => 4,
            5 => 51,
            6 => 52,
            7 => 54,
            9 => 56,
            10 => 58,
            11 => 42, // END_DIE_MONSTER -> g42 (24x24x5)
            12 => 60,
            13 | 36 => 9,
            38 => 65,
            43 => 124,
            14 => 1,
            15 => 5,
            21 => 66,
            24 => 59,
            33 => 2,
            55 => 145, // Mount running dust (`MainObject.java:3488`, `EffectEnd.java:433`)
            56 => 152,
            58 => 164,
            _ => 7,
        };
        let f_remove = match type_effect {
            55 => 9, // `nFrame = {0,0,0,1,1,1,2,2,2}`
            56 | 58 => cres::random_range(20, 30),
            2 | 6 | 7 | 10 | 12 | 13 => 4,
            1 => 3,
            4 => 5,
            0 | 5 => 6,
            11 => 9,
            _ => 12,
        };
        // Exact `EffectEnd.java:1176-1188` directional transform (`2=>0`, `3=>2`, `1=>3`, `0=>0`)
        let trans = match (type_effect, dir) {
            (55, 3) => 2,
            (55, 1) | (56 | 58, 0) => 3,
            (56 | 58, 2) => 4,
            (56 | 58, 3) => 7,
            _ => 0,
        };
        Self {
            type_effect,
            is_end_kind: true,
            eff_img_id,
            sub_img_id: if type_effect == 38 { 122 } else { 0 },
            proj_img_id: 0,
            x,
            y,
            to_x: x,
            to_y: y,
            f: 0,
            f_remove,
            is_stop: false,
            color: if type_effect == 55 { -3093569 } else { -1722318 },
            trans,
            on_impact_end: None,
            impact_end_spawned: false,
            server_target: None,
            buff_cast: None,
            native: HieuUngKyNang::end(type_effect, x, y),
            extended: None,
            status: None,
            lines: Vec::new(),
            pts,
        }
    }

    fn travel_frames(&self) -> (bool, i32) {
        let dist = ((self.to_x - self.x).abs()).max((self.to_y - self.y).abs());
        let has_travel = !self.is_end_kind
            && (self.proj_img_id > 0 || matches!(self.type_effect, 1 | 22 | 23 | 25 | 31 | 38 | 49 | 59))
            && !matches!(self.type_effect, 51 | 105 | 106)
            && dist > 8;
        let travel_f = if has_travel { (dist / 20).clamp(3, 6) } else { 0 };
        (has_travel, travel_f)
    }

    pub fn update(&mut self) {
        if let Some(extended) = &mut self.extended {
            let _ = extended.update();
            self.f = extended.f;
            self.is_stop = extended.stopped;
            return;
        }
        if let Some(native) = &mut self.native {
            // EffectManager collects subsidiary effects when updating a scene.
            let _ = native.update();
            self.f = native.f;
            self.is_stop = native.stopped;
            return;
        }
        self.f += 1;
        if let Some(burst) = &mut self.buff_cast {
            burst.update();
            self.is_stop = self.f >= self.f_remove;
            return;
        }
        for l in &mut self.lines {
            l.x0 += l.vx;
            l.y0 += l.vy;
            l.x1 += l.vx;
            l.y1 += l.vy;
        }
        for p in &mut self.pts {
            p.x += p.vx;
            p.y += p.vy;
        }
        if self.f >= self.f_remove {
            self.is_stop = true;
        }
    }

    pub fn paint(&self, g: &mut DoHoa, eff_frames: &HashMap<i32, Option<KhungAnh>>) {
        if let Some(status) = &self.status {
            status.paint(g, eff_frames);
            return;
        }
        if let Some(extended) = &self.extended {
            extended.paint(g, eff_frames);
            return;
        }
        if let Some(native) = &self.native {
            native.paint(g, eff_frames);
            return;
        }
        if let Some(burst) = &self.buff_cast {
            burst.paint(g);
            return;
        }
        if self.type_effect == 29 && !self.is_end_kind {
            // Crisp short converging rays (`EffectSkill.EFF_STAR_LINE_IN`, lines `1461-1475`, `2002`)
            for l in &self.lines {
                g.set_color(l.color);
                g.draw_line(l.x0, l.y0, l.x1, l.y1, false);
                g.draw_line(l.x0 + 1, l.y0, l.x1 + 1, l.y1, false);
                g.draw_line(l.x0, l.y0 + 1, l.x1, l.y1 + 1, false);
            }
            return;
        }

        // Laser beam (`case 51 / 105 / 106`): muzzle charge f=0..7, then tapering 320px beam f=7..16 (`EffectSkill.java:1932-1960`)
        if !self.is_end_kind && matches!(self.type_effect, 51 | 105 | 106) && self.f < 16 {
            if let Some(Some(mfra)) = eff_frames.get(&self.proj_img_id) {
                if mfra.n_frame > 0 {
                    mfra.draw_frame(self.f % mfra.n_frame, self.x, self.y, 0, HCENTER | VCENTER, g);
                }
            } else {
                let r_orb = if self.f < 7 { 4 + (self.f % 3) * 2 } else { 4 };
                g.set_color(-65536);
                g.draw_round_rect(self.x - r_orb, self.y - r_orb, r_orb * 2, r_orb * 2, r_orb * 2, r_orb * 2, false);
                g.draw_line(self.x - r_orb - 2, self.y, self.x + r_orb + 2, self.y, false);
                g.draw_line(self.x, self.y - r_orb - 2, self.x, self.y + r_orb + 2, false);
                g.set_color(-1);
                g.fill_rect(self.x - 1, self.y - 1, 3, 3, false);
            }
            if self.f >= 7 {
                if let Some(beam) = self.lines.first() {
                    let half_w = (16 - self.f).clamp(1, 5);
                    let horizontal = (beam.x1 - beam.x0).abs() >= (beam.y1 - beam.y0).abs();
                    for off in -half_w..=half_w {
                        let c = if off.abs() == half_w { -65536 } else { -1 };
                        g.set_color(c);
                        if horizontal {
                            g.draw_line(beam.x0, beam.y0 + off, beam.x1, beam.y1 + off, false);
                        } else {
                            g.draw_line(beam.x0 + off, beam.y0, beam.x1 + off, beam.y1, false);
                        }
                    }
                }
                if let Some(Some(sfra)) = eff_frames.get(&self.sub_img_id) {
                    if sfra.n_frame > 0 {
                        sfra.draw_frame(self.f % sfra.n_frame, self.to_x, self.to_y, 0, HCENTER | VCENTER, g);
                        return;
                    }
                }
                for p in &self.pts {
                    g.set_color(p.color);
                    g.fill_rect(p.x - 1, p.y - 1, 3, 3, false);
                }
            }
            return;
        } else if !self.is_end_kind && matches!(self.type_effect, 10 | 66 | 82) {
            for l in &self.lines {
                g.set_color(l.color);
                g.draw_line(l.x0 - 1, l.y0, l.x1 - 1, l.y1, false);
                g.set_color(-1);
                g.draw_line(l.x0, l.y0, l.x1, l.y1, false);
            }
        }

        let (has_travel, travel_f) = self.travel_frames();
        if has_travel && self.f < travel_f {
            let px = self.x + (self.to_x - self.x) * self.f / travel_f;
            let py = self.y + (self.to_y - self.y) * self.f / travel_f;
            let sector = set_bullet_sector(self.to_x - self.x, self.to_y - self.y);
            // Trail smoke behind rocket (`case 31`)
            if self.type_effect == 31 && self.f > 0 {
                let sx = self.x + (self.to_x - self.x) * (self.f - 1) / travel_f;
                let sy = self.y + (self.to_y - self.y) * (self.f - 1) / travel_f;
                if let Some(Some(sfra)) = eff_frames.get(&self.sub_img_id) {
                    if sfra.n_frame > 0 {
                        sfra.draw_frame(self.f % sfra.n_frame, sx, sy, M_XOAY_BULLET[sector], HCENTER | VCENTER, g);
                    }
                } else {
                    g.set_color(-3618616);
                    g.fill_rect(sx - 4, sy - 4, 8, 8, false);
                }
            }
            if let Some(Some(pfra)) = eff_frames.get(&self.proj_img_id) {
                if pfra.n_frame > 0 {
                    let per_dir = (pfra.n_frame / 3).max(1);
                    let frame_idx = (per_dir * M_IMAGE_BULLET[sector] + self.f % per_dir) % pfra.n_frame;
                    let tr = M_XOAY_BULLET[sector];
                    if self.type_effect == 23 {
                        for (dx, dy) in [(-4, -6), (3, -2), (-2, 4), (4, 7)] {
                            pfra.draw_frame(frame_idx, px + dx, py + dy, tr, HCENTER | VCENTER, g);
                        }
                    } else {
                        pfra.draw_frame(frame_idx, px, py, tr, HCENTER | VCENTER, g);
                    }
                    return;
                }
            }
        }
        let impact_f = if has_travel { (self.f - travel_f).max(0) } else { self.f };
        let mut drew_sprite = false;
        if !has_travel || self.f >= travel_f {
            if let Some(Some(fra)) = eff_frames.get(&self.eff_img_id) {
                if fra.n_frame > 0 {
                    let idx = match (self.is_end_kind, self.type_effect) {
                        (true, 55) => MOUNT_DUST_FRAMES[(self.f as usize).min(MOUNT_DUST_FRAMES.len() - 1)],
                        (true, 56) => ((self.f_remove - 1 - self.f) / 2).clamp(0, 2),
                        (true, 58) => 0,
                        _ => impact_f / 2,
                    } % fra.n_frame;
                    fra.draw_frame(idx, self.to_x, self.to_y, self.trans, HCENTER | VCENTER, g);
                    drew_sprite = true;
                }
            }
            if self.sub_img_id > 0 && impact_f >= 1 {
                if let Some(Some(sfra)) = eff_frames.get(&self.sub_img_id) {
                    if sfra.n_frame > 0 {
                        let sidx = ((impact_f - 1) / 2) % sfra.n_frame;
                        let ox = if self.type_effect == 21 { 4 } else { 0 };
                        let oy = if self.type_effect == 21 { -3 } else { 0 };
                        sfra.draw_frame(
                            sidx,
                            self.to_x + ox,
                            self.to_y + oy,
                            if self.type_effect == 21 { 2 } else { 0 },
                            HCENTER | VCENTER,
                            g,
                        );
                        drew_sprite = true;
                    }
                }
            }
        }
        if drew_sprite {
            if self.type_effect == 42 || self.type_effect == 56 || self.type_effect == 57 {
                for l in &self.lines {
                    g.set_color(l.color);
                    g.draw_line(l.x0, l.y0, l.x1, l.y1, false);
                }
            }
            return;
        }

        if self.is_end_kind && matches!(self.type_effect, 56 | 58) {
            return;
        }

        // Keep an impact cue visible while the animation frames load.
        if self.is_end_kind && self.type_effect == 55 {
            // Rounded pixel dust puffs (`EffectEnd 55` 20x20 sprite silhouette) shrinking as they rise
            let radius = match self.f {
                0..=2 => 3,
                3..=5 => 2,
                _ => 1,
            };
            let core_c = if self.f < 5 { -1777722 } else { -3093569 };
            let rim_c = -6450049;
            for p in self.pts.iter().take(4) {
                if radius >= 2 {
                    g.set_color(rim_c);
                    g.fill_rect(p.x - radius, p.y - radius + 1, radius * 2 + 1, radius * 2 - 1, false);
                    g.fill_rect(p.x - radius + 1, p.y - radius, radius * 2 - 1, radius * 2 + 1, false);
                }
                g.set_color(core_c);
                g.fill_rect(p.x - radius + 1, p.y - radius + 1, (radius * 2 - 1).max(1), (radius * 2 - 1).max(1), false);
            }
            return;
        }
        if has_travel && self.f < travel_f {
            let progress_x = self.x + (self.to_x - self.x) * self.f / travel_f;
            let progress_y = self.y + (self.to_y - self.y) * self.f / travel_f;
            let tail_x = self.x + (self.to_x - self.x) * (self.f - 1).max(0) / travel_f;
            let tail_y = self.y + (self.to_y - self.y) * (self.f - 1).max(0) / travel_f;
            if self.type_effect == 23 {
                // 4 spread bullets matching `create_Sung_Lv3`
                for dy_off in [-7, -2, 3, 8] {
                    g.set_color(self.color);
                    g.draw_line(tail_x, tail_y + dy_off / 2, progress_x, progress_y + dy_off, false);
                    g.fill_rect(progress_x - 3, progress_y + dy_off - 2, 6, 5, false);
                    g.set_color(-1);
                    g.fill_rect(progress_x - 1, progress_y + dy_off - 1, 3, 2, false);
                }
            } else if self.type_effect == 31 {
                g.set_color(-3618616);
                g.fill_rect(tail_x - 4, tail_y - 4, 8, 8, false);
                g.set_color(self.color);
                g.draw_line(tail_x, tail_y, progress_x, progress_y, false);
                g.draw_line(tail_x, tail_y + 1, progress_x, progress_y + 1, false);
                g.fill_rect(progress_x - 4, progress_y - 3, 8, 7, false);
                g.set_color(-1);
                g.fill_rect(progress_x - 2, progress_y - 1, 4, 3, false);
            } else {
                g.set_color(self.color);
                g.draw_line(tail_x, tail_y - 1, progress_x, progress_y - 1, false);
                g.draw_line(tail_x, tail_y + 1, progress_x, progress_y + 1, false);
                g.fill_rect(progress_x - 3, progress_y - 3, 7, 7, false);
                g.set_color(-1);
                g.draw_line(tail_x, tail_y, progress_x, progress_y, false);
                g.fill_rect(progress_x - 1, progress_y - 1, 3, 3, false);
            }
            return;
        }
        // Crescent sword slash / directional impact burst + glowing sparks
        if !self.is_end_kind && matches!(self.type_effect, 21 | 26 | 27 | 28 | 34 | 40) {
            let sweep = (impact_f * 2).min(12);
            for offset in -2i32..=2 {
                g.set_color(if offset.abs() <= 1 { -1 } else { self.color });
                g.draw_line(
                    self.to_x - 18 + offset,
                    self.to_y - 14 + sweep,
                    self.to_x + 18 + offset,
                    self.to_y + 14 - sweep,
                    false,
                );
                g.draw_line(
                    self.to_x + 16 + offset,
                    self.to_y - 16 + sweep,
                    self.to_x - 16 + offset,
                    self.to_y + 16 - sweep,
                    false,
                );
            }
        } else if impact_f < 6 {
            let r = 3 + impact_f.min(4);
            g.set_color(self.color);
            for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                g.draw_line(self.to_x + dx * (r - 2), self.to_y + dy * (r - 2),
                    self.to_x + dx * r, self.to_y + dy * r, false);
            }
            g.set_color(0xFFF2D7);
            g.fill_rect(self.to_x - 1, self.to_y - 1, 3, 3, false);
        }
        for l in &self.lines {
            g.set_color(l.color);
            g.draw_line(l.x0, l.y0, l.x1, l.y1, false);
            g.draw_line(l.x0 - 1, l.y0, l.x1 - 1, l.y1, false);
            g.set_color(-1);
            g.draw_line(l.x0, l.y0 + 1, l.x1, l.y1 + 1, false);
        }
        for p in &self.pts {
            g.set_color(p.color);
            g.fill_rect(p.x - 1, p.y - 1, 3, 3, false);
        }
    }
}

#[derive(Clone)]
pub struct QuanLyHieuUng {
    pub arena_buff_dame: bool,
    pub effects: Vec<HieuUngChienDau>,
    pub numbers: Vec<HieuUngSo>,
    pub eff_frames: HashMap<i32, Option<KhungAnh>>,
    pub eff_req_cooldown: HashMap<i32, i32>,
    pub pending_eff_requests: Vec<i16>,
    pub preloaded_clazz: Option<i8>,
    pub arr_info_eff: Vec<(i32, i32, i32)>,
    pub popup_corner: Option<Anh>,
    pub popup_tail: Option<Anh>,
    tick: i32,
    world_origin: (i32, i32),
    actor_moves: Vec<BuocLuot>,
    actor_jumps: Vec<(i32, i8)>,
    pub screen_shake_request: i32,
    low_graphic: bool,
    game_tick: i32,
}

impl Default for QuanLyHieuUng {
    fn default() -> Self {
        Self {
            arena_buff_dame: false,
            effects: Vec::new(),
            numbers: Vec::new(),
            eff_frames: HashMap::new(),
            eff_req_cooldown: HashMap::new(),
            pending_eff_requests: Vec::new(),
            preloaded_clazz: None,
            arr_info_eff: ARR_INFO_EFF.to_vec(),
            popup_corner: Anh::create_image("/interface/chatpopup0.img"),
            popup_tail: Anh::create_image("/interface/chatpopup1.img"),
            tick: 0,
            world_origin: (0, 0),
            actor_moves: Vec::new(), actor_jumps: Vec::new(),
            screen_shake_request: 0,
            low_graphic: false,
            game_tick: 0,
        }
    }
}

impl QuanLyHieuUng {
    fn add_extended_effect(&mut self, extended: KyNangMoRong) {
        let mut effect = HieuUngChienDau::spawn_skill(extended.kind, extended.x, extended.y, extended.x, extended.y);
        effect.is_end_kind = extended.end_kind;
        effect.f = extended.f;
        effect.f_remove = extended.life;
        effect.eff_img_id = extended.images[0];
        effect.sub_img_id = extended.images[1];
        effect.proj_img_id = 0;
        effect.lines.clear(); effect.pts.clear();
        for image in extended.images { self.prioritize_eff_image(image); }
        effect.extended = Some(extended);
        self.effects.push(effect);
    }

    pub fn prepare_world(&mut self, map: &crate::map::load_map::BanDo, x: i32, y: i32) {
        self.world_origin = (x, y);
        for effect in &mut self.effects {
            if let Some(extended) = &mut effect.extended {
                extended.set_environment(self.world_origin, self.low_graphic, self.game_tick);
                extended.prepare_world(map);
            }
        }
    }

    pub fn hides_actor(&self, actor: &crate::game_objects::main_object::DoiTuongGame) -> bool {
        self.effects.iter().filter_map(|effect| effect.extended.as_ref()).any(|extended| extended.hides_actor(actor))
    }

    pub(crate) fn take_actor_jumps(&mut self) -> Vec<(i32, i8)> { std::mem::take(&mut self.actor_jumps) }
    pub(crate) fn take_actor_moves(&mut self) -> Vec<BuocLuot> { std::mem::take(&mut self.actor_moves) }

    pub fn clear_scene(&mut self) {
        self.arena_buff_dame = false;
        self.effects.clear();
        self.numbers.clear();
        self.actor_moves.clear(); self.actor_jumps.clear();
        self.screen_shake_request = 0;
        self.world_origin = (0, 0);
    }

    pub fn set_graphics_quality(&mut self, low_graphic: bool, game_tick: i32) {
        self.low_graphic = low_graphic;
        self.game_tick = game_tick;
    }

    pub fn finishing_pose(&self, actor: &crate::game_objects::main_object::DoiTuongGame) -> Option<(i32, bool)> {
        self.effects.iter().filter_map(|effect| effect.extended.as_ref()).find_map(|effect| effect.finishing_pose(actor))
    }

    fn paint_auto(g: &mut DoHoa, parts: &mut crate::game_objects::char_part_info::KhoAnhBoPhan,
        session: Option<&crate::clib::session_me::PhienMang>, tick: i32, id: i16, x: i32, y: i32, frame: usize) {
        let (image, data) = parts.get_eff_auto(id, tick, session);
        if let (Some(image), Some(data)) = (image, data) { data.paint_at(g, image, x, y, frame); }
    }

    pub fn paint_actor_status_auto(&self, actor: &crate::game_objects::main_object::DoiTuongGame, g: &mut DoHoa,
        parts: &mut crate::game_objects::char_part_info::KhoAnhBoPhan, session: Option<&crate::clib::session_me::PhienMang>, tick: i32) {
        if actor.is_tan_hinh || actor.is_die || actor.hp <= 0 || self.hides_actor(actor) { return; }
        for effect in &self.effects {
            if effect.server_target.is_some_and(|(id, category, _)| (id, category) == (actor.id, actor.type_object)) {
                if let Some(status) = &effect.status {
                    if let Some(id) = status.auto_image() { Self::paint_auto(g, parts, session, tick, id, actor.x, actor.y, status.age.max(0) as usize); }
                }
            }
        }
    }

    pub fn add_level_up(&mut self, actor: AnhNhanVat, viewport: (i32, i32)) {
        self.add_attack_cast(42, actor, &[actor], viewport);
    }

    fn add_java_effect(&mut self, native: HieuUngKyNang, is_end_kind: bool) {
        let mut effect = HieuUngChienDau::spawn_skill(native.kind, native.x, native.y, native.x, native.y);
        effect.is_end_kind = is_end_kind;
        effect.eff_img_id = native.images[0];
        effect.sub_img_id = native.images[1];
        effect.proj_img_id = 0;
        effect.f = native.f;
        effect.f_remove = native.life;
        effect.lines.clear();
        effect.pts.clear();
        for image in native.images { self.prioritize_eff_image(image); }
        effect.native = Some(native);
        self.effects.push(effect);
    }

    pub fn add_attack_cast(&mut self, kind: i32, caster: AnhNhanVat, targets: &[AnhNhanVat], viewport: (i32, i32)) {
        if kind == 104 && targets.len() == 1 { self.actor_jumps.push((targets[0].id, targets[0].category)); }
        if matches!(kind, 93 | 104) && targets.len() > 1 {
            for target in targets { self.add_attack_cast(kind, caster, &[*target], viewport); }
            return;
        }
        if kind == 12 { self.screen_shake_request = self.screen_shake_request.max(cres::random_range(6, 12)); }
        // Exact GameScreen.StartAddEffectSkill composition, including each
        // target's own child effect rather than only the first target.
        let mut children = Vec::new();
        match kind {
            116 => { children.push((53, targets.to_vec())); children.push((77, targets.to_vec())); }
            117 => { children.push((20, targets.to_vec())); children.push((91, targets.to_vec())); }
            118 => { children.push((65, targets.to_vec())); for target in targets { children.push((62, vec![*target])); } }
            119 => { children.push((114, targets.to_vec())); children.push((115, targets.to_vec())); }
            120 => { for target in targets { children.push((54, vec![*target])); } children.push((11, targets.to_vec())); }
            121 => { children.push((34, targets.to_vec())); for target in targets { children.push((55, vec![*target])); } }
            122 => { for target in targets { children.push((51, vec![*target])); } children.push((66, targets.to_vec())); }
            123 => { children.push((60, targets.to_vec())); for target in targets { children.push((49, vec![*target])); } }
            _ => {},
        }
        if (116..=123).contains(&kind) {
            for (child, targets) in children { self.add_attack_cast(child, caster, &targets, viewport); }
            return;
        }
        if let Some(native) = HieuUngKyNang::attack(kind, caster, targets, viewport) {
            self.add_java_effect(native, false);
        } else if let Some(extended) = KyNangMoRong::attack(kind, caster, targets, viewport, self.world_origin, self.low_graphic) {
            self.add_extended_effect(extended);
        } else if let Some(target) = targets.first() {
            // Effects not yet ported keep their existing playback, without
            // invented chained projectiles or a universal end-9 explosion.
            self.add_skill_effect(kind, caster.x, caster.y - caster.height / 2,
                target.x, target.y - target.height / 2);
        }
    }

    pub(crate) fn add_monster_cast(&mut self, skill: u8, caster: AnhNhanVat, targets: &[AnhNhanVat], viewport: (i32, i32)) {
        let Some((kind, subtype)) = crate::skill::monster::visual(skill) else { return };
        // EffectSkill case 2 has no painted component in Java.
        if kind == 2 { return; }
        if kind == 124 {
            let side = if caster.x <= 216 { 0 } else if caster.x >= 384 { 1 } else { return };
            for (dx, dy) in [(-72, 144), (0, 192), (120, 120)] {
                self.add_extended_effect(KyNangMoRong::cannon(caster, dx, dy, side, viewport, self.world_origin));
            }
            return;
        }
        if matches!(kind, 0 | 50) {
            if let Some(mut effect) = KyNangMoRong::attack(kind, caster, targets, viewport, self.world_origin, self.low_graphic) {
                effect.set_monster_subtype(subtype);
                self.add_extended_effect(effect);
            }
        } else { self.add_attack_cast(kind, caster, targets, viewport); }
    }

    pub(crate) fn add_absorption(&mut self, caster: AnhNhanVat, target: AnhNhanVat, mp: bool) {
        if let Some(mut effect) = KyNangMoRong::attack(41, caster, &[target], (300, 300), self.world_origin, self.low_graphic) {
            effect.images[0] = if mp { 104 } else { 103 };
            self.add_extended_effect(effect);
        }
    }

    pub fn add_cast_charge(&mut self, skill_class: i32, caster: AnhNhanVat) {
        if let Some(native) = HieuUngKyNang::charge(skill_class, caster) { self.add_java_effect(native, false); }
    }

    /// Preloads core combat & class skill `/eff/g{id}.png` sheets over `-52` (`by = 110`) on map entry.
    pub fn preload_class_combat_effs(&mut self, clazz: i8) {
        self.preloaded_clazz = Some(clazz);
        let common = [29, 50, 42, 57, 145, 7, 9, 53, 18, 1, 5, 56, 60, 65, 66, 67, 142, 143, 127, 86];
        let class_effs: &[i32] = match clazz {
            0 => &[118, 119, 120, 121, 8, 85, 86, 83, 68, 52, 54, 115, 114, 116, 30, 31, 40],
            1 => &[118, 119, 120, 121, 51, 52, 27, 33, 18, 70, 72, 87, 75, 90, 13, 127, 15, 17, 26, 91, 125, 3],
            2 => &[17, 58, 57, 3, 4, 5, 23, 24, 71, 61, 92, 95, 96, 65, 7, 9, 29, 42],
            _ => &[17, 58, 74, 54, 47, 60, 97, 56, 31, 21, 59, 9, 6, 18, 65, 4, 1, 19],
        };
        for &id in common.iter().chain(class_effs.iter()) {
            self.ensure_eff_image(id);
        }
    }
    pub fn set_arr_info_eff(&mut self, table: Vec<(i32, i32, i32)>) {
        if table.is_empty() || table == self.arr_info_eff {
            return;
        }
        self.arr_info_eff = table;
        for (&id, frame) in &mut self.eff_frames {
            if let Some(frame) = frame {
                if let Some(img) = frame.img_frame.take() {
                    *frame = build_eff_frame_image_with_table(id, img, &self.arr_info_eff);
                }
            }
        }
    }

    pub fn add_num(&mut self, msg: impl Into<String>, x: i32, y: i32, type_num: i32) {
        self.numbers.push(HieuUngSo::new(msg.into(), x, y, type_num));
    }

    pub fn add_skill_effect(&mut self, type_eff: i32, x: i32, y: i32, to_x: i32, to_y: i32) {
        let _ = self.add_skill_effect_with_end(type_eff, x, y, to_x, to_y, None);
    }

    pub fn add_buff_cast(&mut self, kind: i32, x: i32, y: i32, duration_ms: i32) -> i32 {
        let mut effect = HieuUngChienDau::spawn_skill(57, x, y, x, y);
        effect.buff_cast = Some(LuongBuff::new(kind, x, y));
        effect.f_remove = (duration_ms.max(0) / 40 + 1).max(1);
        let ticks = effect.f_remove;
        self.effects.push(effect);
        ticks
    }

    /// Spawns a combat skill effect and optionally defers its `EffectEnd` impact burst until projectile arrival.
    /// Returns `true` if the impact burst was queued onto the traveling projectile.
    pub fn add_skill_effect_with_end(
        &mut self,
        type_eff: i32,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        impact_end: Option<(i32, i32, i32, Option<i32>)>,
    ) -> bool {
        let mut ef = HieuUngChienDau::spawn_skill(type_eff, x, y, to_x, to_y);
        for id in [ef.sub_img_id, ef.eff_img_id, ef.proj_img_id] {
            self.prioritize_eff_image(id);
        }
        let (has_travel, _) = ef.travel_frames();
        let queued = if has_travel {
            ef.on_impact_end = impact_end;
            impact_end.is_some()
        } else {
            false
        };
        self.effects.push(ef);
        queued
    }

    pub fn add_end_effect(&mut self, type_eff: i32, x: i32, y: i32) {
        self.add_end_effect_dir(type_eff, x, y, 0);
    }

    pub fn add_end_effect_dir(&mut self, type_eff: i32, x: i32, y: i32, dir: i32) {
        if let Some(native) = HieuUngKyNang::end(type_eff, x, y) {
            self.add_java_effect(native, true);
            return;
        }
        if let Some(extended) = KyNangMoRong::end(type_eff, x, y, self.low_graphic) {
            self.add_extended_effect(extended);
            return;
        }
        let ef = HieuUngChienDau::spawn_end_with_dir(type_eff, x, y, dir);
        self.prioritize_eff_image(ef.eff_img_id);
        self.prioritize_eff_image(ef.sub_img_id);
        self.effects.push(ef);
    }

    pub fn set_server_effect(&mut self, kind: i8, actor: (i32, i8), seconds: i16, x: i32, y: i32) {
        let key = Some((actor.0, actor.1, kind));
        self.effects.retain(|effect| effect.server_target != key);
        if seconds <= 0 {
            return;
        }
        let (effect_type, image, extra) = match kind {
            1 => (85, 0, 0),
            2 => (87, 11, 0),
            4 => (94, 127, 53),
            5 => (100, 0, 0),
            6 => (101, 142, 0),
            7 => (102, 143, 0),
            8 => (107, 0, 0),
            9 => (103, 27, 0),
            _ => return,
        };
        let mut effect = HieuUngChienDau::spawn_skill(effect_type, x, y, x, y);
        effect.eff_img_id = image;
        effect.sub_img_id = extra;
        effect.proj_img_id = 0;
        effect.f_remove = i32::from(seconds) * 25;
        effect.server_target = key;
        let status = TrangThaiMayChu::new(kind, x, y);
        for &id in status.images() { self.prioritize_eff_image(id); }
        effect.status = Some(status);
        for id in [image, extra] {
            self.prioritize_eff_image(id);
        }
        self.effects.push(effect);
    }

    pub fn server_movement_blocked(&self, actor_id: i32, actor_type: i8) -> bool {
        self.effects.iter().any(|effect| {
            matches!(effect.server_target, Some((id, category, 4..=7)) if id == actor_id && category == actor_type)
        })
    }

    pub fn update_server_positions(&mut self, player: &crate::game_objects::main_object::DoiTuongGame, actors: &[crate::game_objects::main_object::DoiTuongGame]) {
        for effect in &mut self.effects {
            if let Some(extended) = &mut effect.extended { extended.refresh_actors(player, actors); }
        }
        let hidden: Vec<_> = std::iter::once(player).chain(actors).filter(|actor| self.hides_actor(actor))
            .map(|actor| (actor.id, actor.type_object)).collect();
        for effect in &mut self.effects {
            if let Some(native) = &mut effect.native { native.refresh_actors(player, actors); }
            let Some((id, category, kind)) = effect.server_target else { continue };
            let target = if (player.id, player.type_object) == (id, category) {
                Some(player)
            } else {
                actors.iter().find(|actor| (actor.id, actor.type_object) == (id, category))
            };
            if let Some(actor) = target.filter(|actor| !actor.is_remove && !actor.is_stop) {
                if let Some(status) = &mut effect.status {
                    status.refresh(actor);
                    status.set_skill_hidden(hidden.contains(&(actor.id, actor.type_object)));
                    if matches!(kind, 4..=7) && (actor.is_die || actor.hp <= 0) { effect.is_stop = true; }
                }
                let lift = if matches!(kind, 6 | 7) { actor.h_one } else { actor.h_one / 2 };
                effect.x = actor.x;
                effect.y = actor.y - lift;
                effect.to_x = effect.x;
                effect.to_y = effect.y;
            } else {
                effect.is_stop = true;
            }
        }
    }

    pub fn paint_arena_effects(&mut self, g: &mut DoHoa, actor: &crate::game_objects::main_object::DoiTuongGame, tick: i32) {
        if actor.arena_no {
            self.ensure_eff_image(139);
            if let Some(frame) = self.eff_frames.get(&139).and_then(Option::as_ref) {
                frame.draw_frame(tick.div_euclid(3).rem_euclid(3), actor.x, actor.y + 5, 0, HCENTER | crate::clib::m_graphics::BOTTOM, g);
            }
        }
        if actor.type_object == 1 && (89..=92).contains(&actor.catalogy_monster) && actor.hp > 0 {
            let index = usize::try_from(actor.catalogy_monster - 89).unwrap();
            let image = 128 + index as i32;
            self.ensure_eff_image(image);
            if let Some(frame) = self.eff_frames.get(&image).and_then(Option::as_ref) {
                let dx = [-3, 0, 0, 22][index]; let dy = [70, 30, 20, 22][index];
                frame.draw_frame(tick.div_euclid(if self.arena_buff_dame { 2 } else { 3 }).rem_euclid(4),
                    actor.x - frame.frame_width / 2 + dx, actor.y - actor.h_one - frame.frame_height + dy, 0, LEFT | TOP, g);
            }
        }
    }

    pub fn paint_actor_buffs(
        &self,
        actor: &crate::game_objects::main_object::DoiTuongGame,
        g: &mut DoHoa,
        tick: i32,
        above: bool,
    ) {
        if actor.is_remove || actor.is_stop || actor.is_tan_hinh || self.hides_actor(actor)
            || actor.is_die && actor.type_object == crate::game_objects::main_object::CAT_MONSTER {
            return;
        }
        for buff in actor.buffs.iter().rev() {
            if matches!(buff.kind, 4 | 9) != above {
                continue;
            }
            if let Some(visual) = actor.buff_visuals.get(&(buff.kind, buff.effect)) {
                if matches!(buff.kind, 4 | 9) {
                    visual.paint_special(g, actor.x, actor.y - actor.h_one + actor.ysai + 5, &self.eff_frames);
                    continue;
                }
            }
            let sprite = buff.sprite_id();
            if let Some(Some(frame)) = self.eff_frames.get(&sprite) {
                if frame.n_frame < 1 { continue; }
                if buff.kind == 4 {
                    let group = i32::from(buff.effect) - i32::from(buff.effect > 3);
                    let phase = tick.div_euclid(2);
                    for particle in 0..3 {
                        let dx = (phase + 17 * particle).rem_euclid(33) - 16;
                        let dy = (phase * 3 + 7 * particle).rem_euclid(21) - 10;
                        let index = if sprite == 81 { 0 } else { group * 3 } + (phase + particle).rem_euclid(3);
                        frame.draw_frame(index.rem_euclid(frame.n_frame), actor.x + dx, actor.y - actor.h_one + actor.ysai + 5 + dy, 0, HCENTER | VCENTER, g);
                    }
                } else {
                    let offset = actor.buff_visuals.get(&(buff.kind, buff.effect)).map_or(0, |visual| visual.frame_offset);
                    let phase = if (11..=14).contains(&buff.kind) {
                        actor.buff_visuals.get(&(buff.kind, buff.effect)).map_or(0, |visual| visual.frame_age / 3)
                    } else { (tick + offset).div_euclid(3).rem_euclid(frame.n_frame) };
                    let index = if matches!(buff.kind, 0 | 1 | 5 | 6 | 10) { (2 - phase).clamp(0, frame.n_frame - 1) } else { phase };
                    let y = actor.y + actor.ysai - if (11..=14).contains(&buff.kind) { 2 } else { 0 };
                    frame.draw_frame(index, actor.x, y, 0, HCENTER | VCENTER, g);
                }
            }
        }
    }

    pub fn prepare_buff_images(
        &mut self,
        player: &crate::game_objects::main_object::DoiTuongGame,
        actors: &[crate::game_objects::main_object::DoiTuongGame],
    ) {
        // Active buffs outlive casting effects. Keep missing sheets eligible for
        // the normal request cooldown until they arrive, even after casting ends.
        for actor in std::iter::once(player).chain(actors).filter(|actor| !actor.is_remove && !actor.is_stop) {
            for buff in &actor.buffs {
                self.prioritize_eff_image(buff.sprite_id());
            }
        }
        // Status sheets can arrive after their initial request was lost, too.
        let status_images: Vec<_> = self.effects.iter().filter(|effect| !effect.is_stop)
            .filter_map(|effect| effect.status.as_ref())
            .flat_map(|status| status.images().iter().copied()).collect();
        for id in status_images { self.prioritize_eff_image(id); }
    }

    pub(crate) fn prioritize_eff_image(&mut self, id: i32) {
        self.ensure_eff_image(id);
        if let Ok(id) = i16::try_from(id) {
            if let Some(index) = self.pending_eff_requests.iter().position(|&pending| pending == id) {
                self.pending_eff_requests[..=index].rotate_right(1);
            }
        }
    }

    fn ensure_eff_image(&mut self, eff_id: i32) {
        if eff_id <= 0 {
            return;
        }
        if let Some(existing) = self.eff_frames.get(&eff_id) {
            if existing.is_some() {
                return;
            }
            let last_t = self.eff_req_cooldown.get(&eff_id).copied().unwrap_or(-999);
            if self.tick - last_t < 150 {
                return;
            }
        }
        let path = format!("/eff/g{eff_id}.png");
        let loaded = Anh::create_image(&path)
            .or_else(|| {
                crate::clib::rms::load_rms(&format!("eff_img_{eff_id}"))
                    .and_then(|b| Anh::from_png_bytes(&b))
            })
            .map(|img| build_eff_frame_image_with_table(eff_id, img, &self.arr_info_eff));
        if loaded.is_none() {
            let sid = eff_id as i16;
            if !self.pending_eff_requests.contains(&sid) {
                self.pending_eff_requests.push(sid);
            }
            self.eff_req_cooldown.insert(eff_id, self.tick);
        }
        self.eff_frames.insert(eff_id, loaded);
    }

    pub fn store_loaded_eff_image(&mut self, eff_id: i16, png_bytes: &[u8]) {
        if let Some(img) = Anh::from_png_bytes(png_bytes) {
            crate::clib::rms::save_rms(&format!("eff_img_{eff_id}"), png_bytes);
            let fra = build_eff_frame_image_with_table(eff_id as i32, img, &self.arr_info_eff);
            self.eff_frames.insert(eff_id as i32, Some(fra));
            self.pending_eff_requests.retain(|&id| id != eff_id);
        }
    }

    pub fn update(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let mut spawned_ends: Vec<(i32, i32, i32)> = Vec::new();
        let mut spawned_skills = Vec::new();
        for e in &mut self.effects {
            if e.is_stop { continue; }
            if let Some(status) = &mut e.status {
                spawned_ends.extend(status.update(self.tick));
                e.f += 1;
                if e.f >= e.f_remove {
                    if status.kind == 5 { let (x, y) = status.position(); spawned_ends.push((15, x, y)); }
                    if status.kind == 4 { let (x, y) = status.position(); spawned_ends.push((47, x, y)); }
                    e.is_stop = true;
                }
                continue;
            }
            if let Some(extended) = &mut e.extended {
                spawned_ends.extend(extended.update());
                spawned_skills.extend(extended.take_spawns());
                self.actor_moves.extend(extended.take_moves());
                e.f = extended.f; e.x = extended.x; e.y = extended.y; e.is_stop = extended.stopped;
                continue;
            }
            if let Some(native) = &mut e.native {
                spawned_ends.extend(native.update());
                e.f = native.f;
                e.is_stop = native.stopped;
                continue;
            }
            let (has_travel, travel_f) = e.travel_frames();
            e.update();
            if has_travel && !e.impact_end_spawned && e.f >= travel_f {
                e.impact_end_spawned = true;
                if let Some((e1, ex, ey, opt_e2)) = e.on_impact_end {
                    spawned_ends.push((e1, ex, ey));
                    if let Some(e2) = opt_e2 {
                        spawned_ends.push((e2, ex, ey));
                    }
                }
            }
        }
        for (e_id, ex, ey) in spawned_ends {
            self.add_end_effect(e_id, ex, ey);
        }
        for spawn in spawned_skills { self.add_attack_cast(spawn.kind, spawn.caster, &spawn.targets, spawn.viewport); }
        self.effects.retain(|e| !e.is_stop);
        for n in &mut self.numbers {
            n.update();
        }
        self.numbers.retain(|n| !n.is_stop);
    }

    pub fn add_foot_trails(&mut self, actor: &crate::game_objects::main_object::DoiTuongGame, game_tick: i32, is_local: bool) {
        use crate::game_objects::main_object::AC_MOVE;

        if game_tick % 5 != 0 || actor.action != AC_MOVE || actor.is_water {
            return;
        }
        if actor.foot_snow {
            self.add_end_effect_dir(56, actor.x, actor.y, actor.direction);
        }
        if is_local && actor.id_horse == 114 {
            let y = actor.y + if actor.direction >= 2 { 10 } else { 0 };
            self.add_end_effect_dir(58, actor.x, y, actor.direction);
        }
    }

    pub fn paint_ground_trails(&self, g: &mut DoHoa) {
        for effect in &self.effects {
            if let Some(status) = &effect.status { status.paint_ground(g, &self.eff_frames); }
            if effect.extended.as_ref().is_some_and(KyNangMoRong::is_ground)
                || effect.is_end_kind && matches!(effect.type_effect, 25 | 26 | 28 | 55 | 56 | 58) {
                effect.paint(g, &self.eff_frames);
            }
        }
    }

    pub fn paint(&self, g: &mut DoHoa, fonts: &BoPhongChu) {
        for e in &self.effects {
            if !e.extended.as_ref().is_some_and(KyNangMoRong::is_ground)
                && (!e.is_end_kind || !matches!(e.type_effect, 25 | 26 | 28 | 55 | 56 | 58)) {
                e.paint(g, &self.eff_frames);
            }
        }
        for n in &self.numbers {
            n.paint(g, fonts);
        }
    }
}

#[cfg(test)]
mod effect_frame_tests {
    use super::*;

    #[test]
    fn active_status_retries_missing_images_and_stops_after_expiry() {
        use crate::game_objects::main_object::DoiTuongGame;
        let mut actor = DoiTuongGame::new_player(1, 0, "", 50, 80);
        actor.hp = 100;
        let mut manager = QuanLyHieuUng::default();
        manager.set_server_effect(7, (1, 0), 30, 50, 80);
        manager.eff_frames.insert(143, None);
        manager.eff_req_cooldown.insert(143, 0);
        manager.pending_eff_requests.clear(); // Initial request sent, reply absent.
        for _ in 0..150 {
            manager.prepare_buff_images(&actor, &[]);
            assert!(manager.pending_eff_requests.is_empty(), "respect request cooldown");
            manager.update_server_positions(&actor, &[]);
            manager.update();
        }
        manager.prepare_buff_images(&actor, &[]);
        assert!(manager.eff_frames[&143].is_some() || manager.pending_eff_requests.contains(&143),
            "retry or load the active status sheet without another cast");
        manager.pending_eff_requests.clear();
        for _ in 0..600 { manager.update(); }
        assert!(manager.effects.is_empty());
        manager.prepare_buff_images(&actor, &[]);
        assert!(manager.pending_eff_requests.is_empty(), "expired status must not request more images");
    }

    #[test]
    fn buff_motion_cast_rays_converge_use_java_class_colors_and_stop_after_1250ms() {
        for kind in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
            let mut manager = QuanLyHieuUng::default();
            let ticks = manager.add_buff_cast(kind, 75, 75, 1250);
            assert_eq!(ticks, 32);
            let burst = manager.effects[0].buff_cast.as_ref().unwrap();
            assert_eq!(burst.rays.len(), 12);
            let palette = match kind { 0 | 5 => 0, 1 | 6 => 1, 2 | 7 => 2, 3 | 8 => 3, _ => 4 };
            assert!(burst.rays.iter().all(|ray| BUFF_CAST_COLORS[palette].contains(&ray.color)));
            let before = burst.rays.clone();
            manager.update();
            let after = &manager.effects[0].buff_cast.as_ref().unwrap().rays;
            let radius = |ray: &TiaBuff| i64::from(ray.x0 - 75_000).pow(2) + i64::from(ray.y0 - 75_000).pow(2);
            assert!(before.iter().zip(after).all(|(a, b)| radius(b) < radius(a)), "all twelve rays must move inwards");
            assert!(manager.pending_eff_requests.is_empty(), "line effects do not request g57 or other sprite sheets");
            for _ in 1..ticks { manager.update(); }
            assert!(manager.effects.is_empty());
        }

        if let Ok(directory) = std::env::var("KNIGHT_BUFF_QA_DIR") {
            let mut sheet = DoHoa::new(600, 640);
            for (row, kind) in [0, 1, 2, 3].into_iter().enumerate() {
                let mut effect = HieuUngChienDau::spawn_skill(57, 100, 80, 100, 80);
                effect.buff_cast = Some(LuongBuff::new(kind, 100, 80));
                for column in 0..3 {
                    let mut frame = DoHoa::new(200, 160);
                    frame.set_color(0x183342);
                    frame.fill_rect(0, 0, 200, 160, false);
                    effect.paint(&mut frame, &HashMap::new());
                    for y in 0..160usize {
                        let offset = (row * 160 + y) * 600 + column * 200;
                        sheet.buffer[offset..offset + 200].copy_from_slice(&frame.buffer[y * 200..(y + 1) * 200]);
                    }
                    effect.update();
                }
            }
            std::fs::create_dir_all(&directory).unwrap();
            let path = std::path::Path::new(&directory).join("buff-cast-native-rays.png");
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), 600, 640);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let pixels: Vec<u8> = sheet.buffer.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]).collect();
            writer.write_image_data(&pixels).unwrap();
        }
    }

    #[test]
    fn foot_trails_use_the_ground_direction_and_skip_water_and_remote_horse_trails() {
        use crate::game_objects::main_object::{DoiTuongGame, AC_MOVE, DIR_RIGHT};

        let mut effects = QuanLyHieuUng::default();
        let mut actor = DoiTuongGame {
            x: 60, y: 80, foot_snow: true, id_horse: 114, direction: DIR_RIGHT,
            action: AC_MOVE, ..Default::default()
        };
        effects.add_foot_trails(&actor, 4, true);
        actor.is_water = true;
        effects.add_foot_trails(&actor, 5, true);
        assert!(effects.effects.is_empty());

        actor.is_water = false;
        effects.add_foot_trails(&actor, 5, false);
        assert_eq!(effects.effects.len(), 1);
        effects.add_foot_trails(&actor, 10, true);
        let drawn: Vec<_> = effects.effects.iter().map(|e| (e.eff_img_id, e.x, e.y, e.trans)).collect();
        assert_eq!(drawn, [(152, 60, 80, 7), (152, 60, 80, 7), (164, 60, 90, 7)]);
    }

    #[test]
    fn loaded_effect_is_reframed_when_metadata_arrives() {
        let id = ARR_INFO_EFF.len() as i32;
        let img = Anh { width: 16, height: 32, pixels: vec![0; 16 * 32] };
        let mut manager = QuanLyHieuUng::default();
        manager.eff_frames.insert(id, Some(build_eff_frame_image(id, img)));
        let frame_count = |m: &QuanLyHieuUng| m.eff_frames[&id].as_ref().unwrap().n_frame;
        assert_eq!(frame_count(&manager), 2);
        let mut table = vec![(0, 0, 0); id as usize + 1];
        table[id as usize] = (16, 8, 4);
        manager.set_arr_info_eff(table.clone());
        assert_eq!(frame_count(&manager), 4);
        table[id as usize] = (64, 64, 99);
        manager.set_arr_info_eff(table);
        assert_eq!(frame_count(&manager), 2);
    }

    #[test]
    fn new_server_buff_rings_start_their_own_java_animation_and_refresh_without_jumping() {
        use crate::game_objects::main_object::{BuffDangCo, DoiTuongGame};
        let mut manager = QuanLyHieuUng::default();
        for (kind, image) in [(11, 149), (12, 147), (13, 146), (14, 148)] {
            manager.eff_frames.insert(image, Some(KhungAnh::from_image(Some(Anh { width: 1, height: 3,
                pixels: vec![0xffff0000, 0xff00ff00, 0xff0000ff] }), 1, 1)));
            let mut actor = DoiTuongGame::new_player(1, 0, "", 20, 25);
            let buff = BuffDangCo { kind, effect: 0, expires_at: 60_000, icon: None, attributes: Vec::new() };
            actor.set_buff(buff.clone());
            let paint = |actor: &DoiTuongGame, tick| {
                let mut image = DoHoa::new(40, 40);
                manager.paint_actor_buffs(actor, &mut image, tick, false);
                image.buffer[23 * 40 + 20]
            };
            assert_eq!(paint(&actor, 8), 0xff0000, "new buff {kind} starts at frame 0 regardless of global tick");
            for tick in 9..12 { actor.update_effects(tick, 0); }
            assert_eq!(paint(&actor, 55), 0x00ff00, "three actor updates advance to frame 1");
            actor.set_buff(buff);
            assert_eq!(paint(&actor, 99), 0x00ff00, "refreshing an active buff preserves Java frBuff");
            for tick in 12..18 { actor.update_effects(tick, 0); }
            assert_eq!(paint(&actor, 123), 0xff0000, "wrap after the native nine-update cycle");
        }
    }

    #[test]
    fn persistent_buff_retries_missing_ring_sheet_after_cast_is_gone() {
        use crate::game_objects::main_object::{BuffDangCo, DoiTuongGame};
        let mut manager = QuanLyHieuUng::default();
        let mut actor = DoiTuongGame::new_player(321, 0, "", 50, 80);
        actor.set_buff(BuffDangCo { kind: 3, effect: 0, expires_at: i64::MAX,
            icon: None, attributes: Vec::new() });
        // Simulate the initial image request having been sent without a reply.
        manager.eff_frames.insert(89, None);
        manager.eff_req_cooldown.insert(89, 0);
        manager.tick = 149;
        manager.prepare_buff_images(&actor, &[]);
        assert!(manager.pending_eff_requests.is_empty(), "respect image request cooldown");
        manager.update();
        manager.prepare_buff_images(&actor, &[]);
        assert!(manager.eff_frames[&89].is_some() || manager.pending_eff_requests.contains(&89),
            "an active foot ring must retry or load from cache without casting again");
        let loaded = KhungAnh::from_image(Some(Anh { width: 1, height: 3,
            pixels: vec![0xff00ff00; 3] }), 1, 1);
        manager.eff_frames.insert(89, Some(loaded));
        manager.pending_eff_requests.clear();
        manager.tick += 150;
        manager.prepare_buff_images(&DoiTuongGame::default(), &[actor]);
        assert!(manager.pending_eff_requests.is_empty(), "a loaded remote ring needs no further requests");
    }

    #[test]
    fn composite_skills_and_rain_dispatch_keep_every_target_on_native_paths() {
        use crate::game_objects::main_object::DoiTuongGame;
        let caster = DoiTuongGame::new_player(1, 0, "", 40, 160);
        let targets: Vec<AnhNhanVat> = [DoiTuongGame::new_player(2, 0, "", 150, 160), DoiTuongGame::new_player(3, 0, "", 210, 200)]
            .iter().map(Into::into).collect();
        for kind in 116..=123 {
            let mut manager = QuanLyHieuUng::default();
            manager.add_attack_cast(kind, (&caster).into(), &targets, (300, 300));
            assert!(manager.effects.len() >= 2);
            assert!(manager.effects.iter().all(|effect| effect.native.is_some() || effect.extended.is_some()), "composite {kind} must never enter generic playback");
            assert!(manager.effects.iter().all(|effect| effect.type_effect != kind));
            manager.update();
            let child = match kind {118 => Some(88), 122 => Some(10), _ => None};
            if let Some(child) = child {
                assert_eq!(manager.effects.iter().filter(|effect| !effect.is_end_kind && effect.type_effect == child).count(), 2,
                    "composite {kind} needs one child for each target");
            }
        }
    }

    #[test]
    fn server_status_hides_with_a_skill_and_returns_after_the_skill_reveals_its_owner() {
        use crate::game_objects::main_object::DoiTuongGame;
        let mut caster = DoiTuongGame::new_player(1, 0, "", 50, 80); caster.hp = 100;
        let target = DoiTuongGame::new_player(2, 0, "", 150, 80);
        let mut manager = QuanLyHieuUng::default();
        manager.set_server_effect(6, (1, 0), 10, 50, 80);
        manager.add_attack_cast(34, (&caster).into(), &[(&target).into()], (300, 300));
        manager.update_server_positions(&caster, &[]);
        let frames = [(142, Some(KhungAnh::from_image(Some(Anh { width: 1, height: 2,
            pixels: vec![0xff00ff00; 2] }), 1, 1)))].into();
        let status = manager.effects[0].status.as_mut().unwrap(); status.age = 11;
        let mut image = DoHoa::new(100, 100); status.paint(&mut image, &frames);
        assert!(image.buffer.iter().all(|&pixel| pixel == 0));
        for effect in &mut manager.effects { if let Some(skill) = &mut effect.extended { skill.f = 56; } }
        manager.update_server_positions(&caster, &[]);
        manager.effects[0].status.as_ref().unwrap().paint(&mut image, &frames);
        assert!(image.buffer.iter().any(|&pixel| pixel == 0x00ff00));
        assert!(!caster.is_tan_hinh, "rendering must preserve the authoritative invisibility state");
    }

    #[test]
    fn native_effect_visual_sheet_uses_original_cached_assets() {
        let Ok(directory) = std::env::var("KNIGHT_EFFECT_QA_DIR") else { return };
        use crate::game_objects::main_object::DoiTuongGame;
        use crate::map::load_map::BanDo;
        let mut caster = DoiTuongGame::new_player(1, 0, "", 60, 135); caster.hp = 100;
        let mut target = DoiTuongGame::new_player(2, 0, "", 175, 135); target.hp = 100;
        let mut map = BanDo::new(240, 180);
        map.map_w = 20; map.map_h = 20; map.max_w_map = 480; map.max_h_map = 480;
        map.map_type = vec![0; 400];
        let fonts = BoPhongChu::load_all();
        let mut sheet = DoHoa::new(1200, 1080);
        let mut loaded = std::collections::BTreeSet::new();
        let mut missing = std::collections::BTreeSet::new();
        for (row, kind) in [34, 88, 115, 111, 42, 20].into_iter().enumerate() {
            let mut manager = QuanLyHieuUng::default();
            manager.add_attack_cast(kind, (&caster).into(), &[(&target).into()], (240, 180));
            let mut column = 0;
            for tick in 0..=18 {
                manager.set_graphics_quality(false, tick);
                manager.prepare_world(&map, 0, 0);
                manager.update_server_positions(&caster, &[target.clone()]);
                manager.update();
                if ![0, 2, 5, 10, 18].contains(&tick) { continue; }
                let mut frame = DoHoa::new(240, 180);
                frame.set_color(0x183342); frame.fill_rect(0, 0, 240, 180, false);
                manager.paint_ground_trails(&mut frame);
                manager.paint(&mut frame, &fonts);
                fonts.tahoma_7_white.draw_string(&mut frame, &format!("Effect {kind} / tick {tick}"), 5, 5, 0, false);
                for y in 0..180usize {
                    let offset = (row * 180 + y) * 1200 + column * 240;
                    sheet.buffer[offset..offset + 240].copy_from_slice(&frame.buffer[y * 240..(y + 1) * 240]);
                }
                for (&image, data) in &manager.eff_frames {
                    if data.is_some() { loaded.insert(image); } else { missing.insert(image); }
                }
                column += 1;
            }
        }
        assert!([9, 18, 29, 33, 42, 50, 65, 97].iter().all(|id| loaded.contains(id)), "QA requires original cached PNGs");
        std::fs::create_dir_all(&directory).unwrap();
        let root = std::path::Path::new(&directory);
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(root.join("native-effect-frames.png")).unwrap()), 1200, 1080);
        encoder.set_color(png::ColorType::Rgb); encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels: Vec<u8> = sheet.buffer.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]).collect();
        writer.write_image_data(&pixels).unwrap();
        let loaded: Vec<_> = loaded.into_iter().collect();
        let missing: Vec<_> = missing.difference(&loaded.iter().copied().collect()).copied().collect();
        std::fs::write(root.join("native-effect-frames.json"), format!("{{\"rows\":[34,88,115,111,42,20],\"ticks\":[0,2,5,10,18],\"originalImageIdsLoaded\":{loaded:?},\"missingOriginalImageIds\":{missing:?},\"liveGameplayVerified\":false}}\n")).unwrap();
    }

    #[test]
    fn server_freeze_uses_native_auto_data_at_feet_and_expires_without_a_stale_overlay() {
        use crate::game_objects::{main_object::DoiTuongGame, char_part_info::{KhoAnhBoPhan, DongHieuUngTuDong}};
        let actor = DoiTuongGame::new_player(1, 0, "", 50, 80);
        let mut manager = QuanLyHieuUng::default();
        manager.set_server_effect(5, (1, 0), 2, 50, 56);
        manager.update_server_positions(&actor, &[]);
        let bytes = [1, 0, 0, 0, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0];
        let mut parts = KhoAnhBoPhan::new();
        parts.eff_auto_cache.insert(51, DongHieuUngTuDong {
            img: Some(Anh { width: 1, height: 1, pixels: vec![0xff00ff00] }),
            eff: Some(MauHieuUngTuDong::parse(51, &bytes).unwrap()), last_request_tick: 0,
        });
        let mut frame = DoHoa::new(100, 100);
        manager.paint_actor_status_auto(&actor, &mut frame, &mut parts, None, 0);
        assert_eq!(frame.buffer[80 * 100 + 50], 0x00ff00);
        for _ in 0..49 { manager.update(); }
        assert!(manager.server_movement_blocked(1, 0));
        manager.update();
        assert!(!manager.server_movement_blocked(1, 0));
        let mut frame = DoHoa::new(100, 100);
        manager.paint_actor_status_auto(&actor, &mut frame, &mut parts, None, 50);
        assert!(frame.buffer.iter().all(|&pixel| pixel == 0));
        manager.set_server_effect(6, (1, 0), 20, 50, 56);
        manager.set_server_effect(6, (1, 0), 0, 50, 56);
        assert!(!manager.server_movement_blocked(1, 0));
    }

    #[test]
    fn active_effect_moves_a_pending_request_ahead_of_preload() {
        let mut manager = QuanLyHieuUng::default();
        let active = 30_001;
        manager.eff_frames.insert(active, None);
        manager.eff_req_cooldown.insert(active, manager.tick);
        manager.pending_eff_requests.extend([50, 51, active as i16, 52]);
        manager.prioritize_eff_image(active);
        assert_eq!(manager.pending_eff_requests, [active as i16, 50, 51, 52]);
    }
}

#[cfg(test)]
mod full_parity_effect_tests {
    use super::*;
    use crate::game_objects::main_object::DoiTuongGame;
    fn actor(id:i32,x:i32)->AnhNhanVat { let mut a=DoiTuongGame::new_player(id,0,"",x,130);a.hp=100;(&a).into() }
    #[test]
    fn pet_arc_and_confirmed_boss_families_never_use_generic_playback() {
        let caster=actor(1,120);let targets=[actor(2,200),actor(3,250)];
        for (skill,kind,images) in [(32,71,[36,53]),(33,72,[45,37]),(34,73,[48,38]),(44,93,[63,107]),(54,104,[117,53]),(64,124,[162,0])] {
            let mut manager=QuanLyHieuUng::default();manager.add_monster_cast(skill,caster,&targets,(300,300));
            assert!(!manager.effects.is_empty());
            assert!(manager.effects.iter().all(|e|e.type_effect==kind && (e.native.is_some()||e.extended.is_some())),"skill {skill}");
            assert!(manager.effects.iter().all(|e| e.eff_img_id==images[0] && e.sub_img_id==images[1]));
            if matches!(kind,93|104) {assert_eq!(manager.effects.len(),2);}
            if kind==124 {assert_eq!(manager.effects.len(),3);}
            for _ in 0..300 {manager.update();}
            assert!(manager.effects.is_empty(),"skill {skill} leaked effects");
        }
        let mut manager=QuanLyHieuUng::default();manager.add_attack_cast(81,caster,&[caster],(300,300));
        assert_eq!((manager.effects[0].eff_img_id,manager.effects[0].sub_img_id),(41,42));
        assert!(manager.effects[0].extended.is_some());
    }
    #[test]
    fn reward_sparkles_use_original_images_and_expire_at_java_ticks() {
        for (kind,image,life) in [(33,2,30),(34,14,18)] {
            let mut manager=QuanLyHieuUng::default();manager.add_end_effect(kind,100,100);
            assert_eq!(manager.effects[0].eff_img_id,image);
            for _ in 0..life {manager.update();}
            assert_eq!(manager.effects.len(),1);
            manager.update();assert!(manager.effects.is_empty());
        }
    }
    #[test]
    fn boss_effects_render_original_cached_sheets_when_requested() {
        let Ok(dir)=std::env::var("KNIGHT_FULL_FIX_DIR") else {return};
        let fonts=BoPhongChu::load_all(); let mut sheet=DoHoa::new(1440,1260);
        let mut loaded=std::collections::BTreeSet::new();let mut missing=std::collections::BTreeSet::new();
        let caster=actor(1,60);let targets=[actor(2,170),actor(3,210)];
        for (row,kind) in [81,71,72,73,93,104,124].into_iter().enumerate() {
            let mut manager=QuanLyHieuUng::default();
            if kind==124 {manager.add_monster_cast(64,caster,&targets,(240,180));} else {manager.add_attack_cast(kind,caster,&targets,(240,180));}
            let mut column=0;
            for tick in 0..=30 {
                manager.update();
                if ![0,3,6,12,20,30].contains(&tick){continue;}
                let mut frame=DoHoa::new(240,180);frame.set_color(0x183342);frame.fill_rect(0,0,240,180,false);
                manager.paint_ground_trails(&mut frame);manager.paint(&mut frame,&fonts);
                fonts.tahoma_7_white.draw_string(&mut frame,&format!("Effect {kind} / {tick}"),5,5,0,false);
                for y in 0..180usize {let offset=(row*180+y)*1440+column*240;sheet.buffer[offset..offset+240].copy_from_slice(&frame.buffer[y*240..(y+1)*240]);}
                for (&id,data) in &manager.eff_frames {if data.is_some(){loaded.insert(id);}else{missing.insert(id);}}
                column+=1;
            }
        }
        std::fs::create_dir_all(&dir).unwrap();let root=std::path::Path::new(&dir);
        let mut encoder=png::Encoder::new(std::fs::File::create(root.join("boss-pet-effects.png")).unwrap(),1440,1260);encoder.set_color(png::ColorType::Rgb);
        let pixels:Vec<u8>=sheet.buffer.iter().flat_map(|p|[(*p>>16)as u8,(*p>>8)as u8,*p as u8]).collect();encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        let missing:Vec<_>=missing.difference(&loaded).copied().collect();
        std::fs::write(root.join("effects-assets.txt"),format!("Loaded: {loaded:?}\nMissing: {missing:?}\nLive gameplay verified: false\n")).unwrap();
    }
}
