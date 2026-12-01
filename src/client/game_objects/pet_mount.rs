use std::collections::VecDeque;

use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, LEFT, TOP, TRANS_MIRROR, TRANS_NONE, VCENTER};
use crate::clib::m_image::Anh;
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::effect::{KhungBoPhan, AnhNho};
use crate::game_objects::main_object::{distance, KhoAnhGame};
use crate::map::load_map::{BanDo, T_MAP_SLOW};
use crate::model::av_main::TaiNguyenGiaoDien;

pub const PET_WALK: i8 = 0;
pub const PET_FLY: i8 = 1;
pub const PET_FLY_MOVE: i8 = 2;
pub const PET_TOOL: i8 = 3;

/// Frame data for pets whose sprite sheet contains independent parts.
pub struct DongHinhPet {
    regions: Vec<AnhNho>,
    frames: Vec<Vec<KhungBoPhan>>,
    animations: [Vec<u8>; 8],
    pub flies: bool,
}

impl DongHinhPet {
    pub fn read(data: Vec<u8>) -> Option<Self> {
        let message = GoiTin::new_in(26, data);
        let mut r = message.reader();
        let count = usize::try_from(r.read_byte()?).ok()?;
        let mut regions = Vec::with_capacity(count);
        for _ in 0..count {
            regions.push(AnhNho {
                id_img: r.read_unsigned_byte()?,
                x: i16::from(r.read_unsigned_byte()?),
                y: i16::from(r.read_unsigned_byte()?),
                w: i16::from(r.read_unsigned_byte()?),
                h: i16::from(r.read_unsigned_byte()?),
            });
        }

        let count = usize::try_from(r.read_short()?).ok()?;
        let mut frames = Vec::with_capacity(count);
        for _ in 0..count {
            let part_count = usize::try_from(r.read_byte()?).ok()?;
            let mut parts = Vec::with_capacity(part_count);
            for _ in 0..part_count {
                let part = KhungBoPhan {
                    dx: r.read_short()?,
                    dy: r.read_short()?,
                    id_small_img: r.read_byte()?,
                    flip: r.read_byte()?,
                    on_top: r.read_byte()?,
                };
                regions.get(part.id_small_img as usize)?;
                parts.push(part);
            }
            frames.push(parts);
        }
        let sequence_len = usize::try_from(r.read_short()?).ok()?;
        r.read_bytes(sequence_len * 2)?;
        let mut animations = std::array::from_fn(|_| Vec::new());
        for sequence in &mut animations {
            let Some(len) = r.read_byte() else { break };
            let len = usize::try_from(len).ok()?;
            *sequence = r.read_bytes(len)?;
            if sequence.iter().any(|&frame| usize::from(frame) >= frames.len()) {
                return None;
            }
        }
        if animations[0].is_empty() {
            return None;
        }
        let flies = frames[0].iter()
            .map(|part| i32::from(part.dy) + i32::from(regions[part.id_small_img as usize].h))
            .max()
            .is_some_and(|y| y <= -5);
        Some(Self { regions, frames, animations, flies })
    }

    pub fn paint(&self, g: &mut DoHoa, image: &Anh, x: i32, y: i32, tick: i32) {
        self.paint_action(g, image, x, y, tick, 0, 2);
    }

    fn paint_action(&self, g: &mut DoHoa, image: &Anh, x: i32, y: i32, tick: i32, action: usize, direction: i32) {
        let sequence_index = if direction == 1 { 4 + action } else { action };
        let sequence = &self.animations[sequence_index];
        let sequence = if sequence.is_empty() { &self.animations[0] } else { sequence };
        let frame = sequence[tick.max(0) as usize % sequence.len()];
        let mirrored = direction == 3;
        for part in &self.frames[usize::from(frame)] {
            let region = self.regions[part.id_small_img as usize];
            let sx = i32::from(region.x);
            let sy = i32::from(region.y);
            let w = i32::from(region.w).min(image.width - sx);
            let h = i32::from(region.h).min(image.height - sy);
            if w > 0 && h > 0 {
                let transform = if (part.flip == 1) ^ mirrored { TRANS_MIRROR } else { TRANS_NONE };
                let px = i32::from(part.dx);
                let px = if mirrored { -px - w } else { px };
                g.draw_region(image, sx, sy, w, h, transform, x + px, y + i32::from(part.dy), LEFT | TOP, false);
            }
        }
    }
}

/// Exact port of `GameObjects/MountTemplate.java` + `ReadMessenge.catalogyMonster` (`lines 2151-2333`).
/// Stores per-mount foreground frame lists (`FRAME_VE_TRUOC`), rider vertical offsets (`DY_CHAR_STAND`, `DY_CHAR_MOVE`),
/// mount sprite offsets (`dx`, `dy`), running frame sequences (`FRAME_MOVE_LR/DOWN/UP`), `speed`, and `arr_fly`.
#[derive(Clone, Debug)]
pub struct BangMauThuCuoi {
    pub frame_ve_truoc: Vec<Vec<i8>>,
    pub dy_char_stand: Vec<Vec<i8>>,
    pub dy_char_move: Vec<Vec<i8>>,
    pub dx: Vec<Vec<i8>>,
    pub dy: Vec<Vec<i8>>,
    pub frame_move_lr: Vec<Vec<i8>>,
    pub frame_move_down: Vec<Vec<i8>>,
    pub frame_move_up: Vec<Vec<i8>>,
    pub speed: Vec<i8>,
    pub arr_fly: Vec<i8>,
}

impl Default for BangMauThuCuoi {
    fn default() -> Self {
        // Authentic defaults matching KnightOnline v403 3x5 mount sheets (overridden by `cmd 26` on login).
        let n = 40usize;
        Self {
            // Facing DOWN (`5..9`) & UP (`10..14`) draw mount head/neck in front of rider's waist/saddle by default (`cmd 26` overrides per mount).
            frame_ve_truoc: vec![vec![5, 6, 7, 8, 9, 10, 11, 12, 13, 14]; n],
            // `[dir2_left, dir3_right, dir1_up, dir0_down]`
            dy_char_stand: vec![vec![11, 11, 12, 10]; n],
            // 12-entry rider bobbing table: `[LR_f3, LR_f2, LR_else, R_f3, R_f2, R_else, UP_13, UP_12, UP_else, DN_8, DN_7, DN_else]`
            dy_char_move: vec![vec![12, 11, 10, 12, 11, 10, 13, 12, 11, 11, 10, 9]; n],
            // `[stand_L, move_L, stand_R, move_R, stand_U, move_U, stand_D, move_D]`
            dx: vec![vec![0, 0, 0, 0, 0, 0, 0, 0]; n],
            dy: vec![vec![2, 2, 2, 2, 2, 2, 2, 2]; n],
            frame_move_lr: vec![vec![2, 2, 3, 3, 4, 4]; n],
            frame_move_down: vec![vec![7, 7, 8, 8, 9, 9]; n],
            frame_move_up: vec![vec![12, 12, 13, 13, 14, 14]; n],
            speed: vec![3; n],
            arr_fly: Vec::new(),
        }
    }
}

impl BangMauThuCuoi {
    pub fn speed_of(&self, type_mount: i8) -> i32 {
        if type_mount < 0 {
            return 0;
        }
        self.speed
            .get(type_mount as usize)
            .copied()
            .unwrap_or(3)
            .max(0) as i32
    }

    pub fn is_fly(&self, type_mount: i8) -> bool {
        self.arr_fly.get(type_mount as usize) == Some(&1)
    }

    pub fn is_frame_truoc(&self, type_mount: i8, frame_mount: i8) -> bool {
        if type_mount < 0 || frame_mount < 0 {
            return false;
        }
        self.frame_ve_truoc
            .get(type_mount as usize)
            .map(|arr| arr.contains(&frame_mount))
            .unwrap_or(false)
    }

    pub fn dx_at(&self, type_mount: i8, idx: usize) -> i32 {
        self.dx
            .get(type_mount.max(0) as usize)
            .and_then(|v| v.get(idx))
            .copied()
            .unwrap_or(0) as i32
    }

    pub fn dy_at(&self, type_mount: i8, idx: usize) -> i32 {
        self.dy
            .get(type_mount.max(0) as usize)
            .and_then(|v| v.get(idx))
            .copied()
            .unwrap_or(2) as i32
    }

    pub fn dy_stand(&self, type_mount: i8, idx: usize) -> i32 {
        self.dy_char_stand
            .get(type_mount.max(0) as usize)
            .and_then(|v| v.get(idx))
            .copied()
            .unwrap_or(11) as i32
    }

    pub fn dy_move(&self, type_mount: i8, idx: usize) -> i32 {
        self.dy_char_move
            .get(type_mount.max(0) as usize)
            .and_then(|v| v.get(idx))
            .copied()
            .unwrap_or(11) as i32
    }

    pub fn move_seq<'a>(&'a self, type_mount: i8, dir: i32) -> &'a [i8] {
        const DEF_LR: [i8; 6] = [2, 2, 3, 3, 4, 4];
        const DEF_UP: [i8; 6] = [12, 12, 13, 13, 14, 14];
        const DEF_DN: [i8; 6] = [7, 7, 8, 8, 9, 9];
        let u = type_mount.max(0) as usize;
        match dir {
            1 => self
                .frame_move_up
                .get(u)
                .filter(|v| !v.is_empty())
                .map(|v| v.as_slice())
                .unwrap_or(&DEF_UP),
            0 => self
                .frame_move_down
                .get(u)
                .filter(|v| !v.is_empty())
                .map(|v| v.as_slice())
                .unwrap_or(&DEF_DN),
            _ => self
                .frame_move_lr
                .get(u)
                .filter(|v| !v.is_empty())
                .map(|v| v.as_slice())
                .unwrap_or(&DEF_LR),
        }
    }
}

pub fn mount_frame(dir: i32, is_moving: bool, tick: i32) -> usize {
    let d_idx = dir.clamp(0, 3) as usize;
    let t = tick.max(0) as usize;
    const STAND: [[usize; 12]; 4] = [
        [5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6],
        [10, 10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11],
        [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1],
        [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1],
    ];
    const MOVE: [[usize; 6]; 4] = [
        [7, 7, 8, 8, 9, 9],
        [12, 12, 13, 13, 14, 14],
        [2, 2, 3, 3, 4, 4],
        [2, 2, 3, 3, 4, 4],
    ];
    if is_moving {
        MOVE[d_idx][(t / 2) % 6]
    } else {
        STAND[d_idx][(t / 3) % 12]
    }
}

pub fn pet_sheet_region(image_w: i32, image_h: i32, rows: i32, frame: i32) -> Option<(i32, i32, i32, i32)> {
    if image_w < 2 || rows <= 0 || image_h < rows || !(0..6).contains(&frame) || frame % 3 >= rows {
        return None;
    }
    let w = image_w / 2;
    let h = image_h / rows;
    Some((frame / 3 * w, frame % 3 * h, w, h))
}

#[derive(Clone, Debug)]
pub struct PetRaDon {
    pub kind: i8,
    pub owner: i32,
    pub targets: Vec<(crate::effect::AnhNhanVat, i32)>,
}

/// Position and animation state for an equipped pet on the map.
#[derive(Clone, Debug)]
pub struct ThuDongHanh {
    pub pet_type: i16,
    pub image_id: i16,
    pub frame_rows: i32,
    pub movement_type: i8,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub direction: i32,
    pub state: i8,
    attack_timer: i32,
    pending_attack: Option<PetRaDon>,
    attack_index: usize,
    next_attack_ms: i64,
    attack_target: Option<(i32, i32)>,
    flight_height: i32,
    in_water: bool,
    owner_position: (i32, i32),
    owner_heading: (i32, i32),
    last_waypoint: (i32, i32),
    waypoints: VecDeque<(i32, i32)>,
}

impl ThuDongHanh {
    pub fn new(pet_type: i16, image_id: i16, frame_rows: i32, x: i32, y: i32) -> Self {
        Self {
            pet_type, image_id, frame_rows, x, y, movement_type: [2,1,0,2,0,1].get(pet_type as usize).copied().unwrap_or(PET_WALK),
            vx: 0, vy: 0, direction: 0, state: 1,
            attack_timer: 0, pending_attack: None, attack_index: 0, next_attack_ms: 0, attack_target: None, flight_height: 50, in_water: false,
            owner_position: (x, y), owner_heading: (0, 0),
            last_waypoint: (x, y), waypoints: VecDeque::new(),
        }
    }

    pub fn matches_appearance(&self, kind: i16, image: i16, rows: i32) -> bool {
        (self.pet_type, self.image_id, self.frame_rows) == (kind, image, rows)
    }

    pub fn reset_position(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        self.vx = 0;
        self.vy = 0;
        self.state = 1;
        self.attack_timer = 0;
        self.pending_attack = None;
        self.attack_index = 0;
        self.next_attack_ms = 0;
        self.attack_target = None;
        self.flight_height = 50;
        self.in_water = false;
        self.owner_position = (x, y);
        self.owner_heading = (0, 0);
        self.last_waypoint = (x, y);
        self.waypoints.clear();
    }

    pub fn start_attack(&mut self, target: Option<(i32, i32)>) {
        self.state = 2;
        self.attack_target = target;
        self.attack_timer = target.map_or(10, |(x, y)| {
            (distance(self.x, self.y, x, y) / 12 + 12).max(12)
        });
    }

    pub fn queue_attack(&mut self, attack: PetRaDon) {
        if attack.targets.is_empty() { self.start_attack(None); self.pending_attack = None; return; }
        self.attack_index = 0; self.next_attack_ms = 0;
        self.start_attack(attack.targets.first().map(|(target, _)| (target.x, target.y)));
        self.pending_attack = Some(attack);
    }

    pub fn refresh_attack_targets(&mut self, actors: &[crate::effect::AnhNhanVat]) {
        if let Some(attack) = &mut self.pending_attack {
            for (target, _) in &mut attack.targets {
                if let Some(live) = actors.iter().find(|a| (a.id, a.category) == (target.id, target.category)) { *target = *live; }
            }
            self.attack_target = attack.targets.get(self.attack_index).map(|(a, _)| (a.x, a.y));
        }
    }

    pub fn take_attack_effect(&mut self) -> Option<(PetRaDon, crate::effect::AnhNhanVat)> {
        self.take_attack_effect_at(crate::clib::m_system::current_time_millis())
    }

    pub(crate) fn take_attack_effect_at(&mut self, now: i64) -> Option<(PetRaDon, crate::effect::AnhNhanVat)> {
        let target = self.attack_target?;
        if now < self.next_attack_ms || distance(self.x, self.y, target.0, target.1) >= 30 || self.movement_type != PET_WALK && self.flight_height > 15 { return None; }
        let mut attack = self.pending_attack.as_ref()?.clone();
        if self.attack_index > 0 { for (_, amount) in &mut attack.targets { *amount = 0; } }
        let actor = crate::effect::AnhNhanVat { id: attack.owner, category: 9, x: self.x, y: self.y,
            height: 0, ysai: 0, direction: self.direction, clazz: 0 };
        self.attack_index += 1;
        self.next_attack_ms = now + 200;
        let limit = if self.movement_type != PET_WALK { 1 } else if attack.kind == 5 { 3.min(attack.targets.len()) } else { attack.targets.len() };
        if self.attack_index >= limit {
            self.pending_attack = None; self.attack_target = None; self.attack_timer = 0; self.state = 1;
        } else {
            self.attack_target = attack.targets.get(self.attack_index).map(|(a, _)| (a.x, a.y));
        }
        Some((attack, actor))
    }

    pub fn update(&mut self, owner_x: i32, owner_y: i32, owner_speed: i32, map: &BanDo) {
        let owner = (owner_x, owner_y);
        let previous = self.owner_position;
        let heading = ((owner_x - previous.0).signum(), (owner_y - previous.1).signum());
        if owner != previous {
            let turned = self.owner_heading != (0, 0)
                && heading.0 * self.owner_heading.0 + heading.1 * self.owner_heading.1 <= 0;
            let waypoint = if turned { previous } else { owner };
            let step = distance(waypoint.0, waypoint.1, self.last_waypoint.0, self.last_waypoint.1);
            if step > 40 || turned && step > 0 {
                self.waypoints.push_back(waypoint);
                self.last_waypoint = waypoint;
                if self.waypoints.len() > 32 {
                    self.waypoints.pop_front();
                }
            }
            self.owner_heading = heading;
            self.owner_position = owner;
        }
        let following_attack = self.attack_target.is_some();
        if !following_attack {
            while self.waypoints.front().is_some_and(|&(x, y)| distance(self.x, self.y, x, y) <= 4) {
                self.waypoints.pop_front();
            }
        }

        let (target_x, target_y) = self.attack_target.or_else(|| self.waypoints.front().copied()).unwrap_or(owner);
        let dx = target_x - self.x;
        let dy = target_y - self.y;
        let dist = distance(self.x, self.y, target_x, target_y);
        let was_moving = self.vx != 0 || self.vy != 0;
        self.vx = 0;
        self.vy = 0;
        let following_waypoint = !self.waypoints.is_empty();
        if dist > if following_waypoint && !following_attack { 4 } else { 10 }
            && (following_attack || following_waypoint || was_moving || dist > 40)
        {
            let speed = if following_attack { if self.movement_type == PET_WALK { 9 } else { 12 } } else { owner_speed.clamp(2, 12) }.min(dist);
            self.vx = dx * speed / dist;
            self.vy = dy * speed / dist;
            self.x += self.vx;
            self.y += self.vy;
            self.direction = match self.vx.cmp(&0) {
                std::cmp::Ordering::Less => 2,
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal if self.vy < 0 => 1,
                std::cmp::Ordering::Equal => 0,
            };
        }
        self.in_water = map.get_tile(self.x, self.y) == T_MAP_SLOW;

        if self.state == 2 && (self.attack_target.is_none() || dist < 30) {
            self.flight_height = (self.flight_height - 15).max(15);
        } else {
            self.flight_height = (self.flight_height + 5).min(50);
        }

        if self.attack_timer > 0 && self.pending_attack.is_none() {
            self.attack_timer -= 1;
            if self.attack_timer == 0 {
                self.state = 1;
                self.attack_target = None;
            }
        }
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        assets: &TaiNguyenGiaoDien,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        tick: i32,
    ) {
        let kind = world_imgs.pet_move_types.get(self.pet_type as usize).copied().unwrap_or(PET_WALK);
        if world_imgs.get_pet_img(self.image_id, session).is_none() {
            return;
        }
        let Some(image) = world_imgs.pet.get(&self.image_id).and_then(|slot| slot.img.as_ref()) else {
            return;
        };
        let moving = self.vx != 0 || self.vy != 0;
        let attacking = self.state == 2;
        let paint_splash = |g: &mut DoHoa| {
            if let Some(img) = &assets.img_water {
                let row = if moving { 2 } else { 0 } + tick.div_euclid(2).rem_euclid(2);
                g.draw_region(img, 0, row * 17, 28, 17, TRANS_NONE, self.x + 1, self.y - 1, HCENTER | VCENTER, false);
            }
        };
        let shadow = |g: &mut DoHoa, y: i32| {
            if let Some(img) = &assets.img_shadow {
                g.draw_image(img, self.x, y, HCENTER | VCENTER, false);
            }
        };
        let animation = world_imgs.pet_animations.get(&self.image_id);
        if kind == PET_TOOL || animation.is_some() {
            if let Some(Some(animation)) = animation {
                let action = if attacking { 2 } else if moving { 1 } else { 0 };
                let height = if animation.flies { 35 } else { 0 };
                if animation.flies || !self.in_water {
                    shadow(g, self.y - if animation.flies { 6 } else { 0 });
                } else {
                    paint_splash(g);
                }
                animation.paint_action(g, image, self.x, self.y - height, tick, action, self.direction);
            }
            return;
        }

        let flying = matches!(kind, PET_FLY | PET_FLY_MOVE);
        let attack_pose = attacking && (!flying || self.flight_height <= 15);
        let frames: &[i32] = match (kind, moving, attack_pose) {
            (_, _, true) if self.frame_rows >= 3 => &[5, 5, 5, 1, 1],
            (PET_FLY, _, _) => &[2, 2, 2, 3, 3, 3, 4, 4, 3],
            (PET_FLY_MOVE, true, _) => &[2, 2, 2, 3, 3, 3, 4, 4, 3, 3],
            (PET_FLY_MOVE, false, _) => &[1],
            (_, true, _) => &[2, 2, 2, 3, 3, 3, 4, 4],
            _ => &[0, 0, 0, 0, 1, 1, 1, 1],
        };
        let frame = frames[tick.max(0) as usize % frames.len()];
        let Some((sx, sy, w, h)) = pet_sheet_region(image.width, image.height, self.frame_rows, frame) else {
            return;
        };
        let height = if flying { self.flight_height } else { 0 };
        if flying {
            let shadow_offset = if matches!(self.image_id, 3 | 9) { 0 } else { 6 };
            shadow(g, self.y - shadow_offset);
        }
        let transform = if self.direction == 3 { TRANS_MIRROR } else { TRANS_NONE };
        let wet = self.in_water && !flying;
        let bottom = self.y - height + if wet { 7 } else { 0 };
        g.draw_region(image, sx, sy, w, h, transform, self.x, bottom, HCENTER | BOTTOM, false);
        if wet {
            paint_splash(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_objects::main_object::OAnh;

    #[test]
    fn flying_pet_approaches_the_target_before_diving_and_rises_gradually() {
        let mut pet = ThuDongHanh::new(1, 2, 3, 20, 20);
        let map = BanDo::new(423, 383);
        pet.start_attack(Some((68, 20)));
        pet.update(20, 20, 6, &map);
        assert_eq!((pet.x, pet.y, pet.direction, pet.flight_height), (32, 20, 3, 50));

        for _ in 0..4 {
            pet.update(20, 20, 6, &map);
        }
        assert_eq!(pet.flight_height, 15);
        assert_eq!(pet.state, 2);
        let remaining = pet.attack_timer;
        for _ in 0..remaining {
            pet.update(20, 20, 6, &map);
        }
        assert_eq!(pet.state, 1);
        pet.update(20, 20, 6, &map);
        assert_eq!(pet.flight_height, 20);
    }

    #[test]
    fn world_pet_uses_the_image_id_and_row_count_from_the_server() {
        let mut images = KhoAnhGame::new();
        images.pet_move_types = vec![PET_WALK; 10];
        let mut sheet = Anh::create_blank(8, 16);
        // Row 1 occupies y=4..8 on the four-row sheet.
        sheet.pixels[32..64].fill(0xff008822);
        let mut wrong_image = Anh::create_blank(8, 16);
        wrong_image.pixels.fill(0xff882200);
        images.pet.insert(2, OAnh { img: Some(sheet), time_null: 0 });
        images.pet.insert(9, OAnh { img: Some(wrong_image), time_null: 0 });
        let pet = ThuDongHanh::new(9, 2, 4, 20, 20);
        let assets = TaiNguyenGiaoDien::load();
        let mut g = DoHoa::new(40, 40);
        pet.paint(&mut g, &assets, &mut images, None, 4);
        assert_eq!(g.buffer[(17 * 40 + 19) as usize], 0x008822);
    }
}

pub use super::weather::HieuUngThoiTiet;

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn pet_keeps_the_owner_corner_as_a_waypoint() {
        let map = BanDo::new(423, 383);
        let mut pet = ThuDongHanh::new(0, 0, 3, 0, 0);
        for x in (6..=48).step_by(6) {
            pet.update(x, 0, 6, &map);
        }
        for y in (6..=48).step_by(6) {
            pet.update(48, y, 6, &map);
            if pet.x < 44 {
                assert_eq!(pet.y, 0);
            }
        }
        assert!(pet.y > 0);
        pet.reset_position(200, 200);
        assert!(pet.waypoints.is_empty());
    }
}

#[cfg(test)]
mod attack_sequence_tests {
    use super::*;
    #[test]
    fn pet_visits_each_target_with_two_hundred_ms_spacing_then_returns() {
        let mut pet=ThuDongHanh::new(2,1,3,100,100);pet.flight_height=15;
        let actor=crate::effect::AnhNhanVat {id:1,category:1,x:100,y:100,height:20,ysai:0,direction:0,clazz:0};
        let targets=vec![(actor,20),(crate::effect::AnhNhanVat{id:2,x:200,..actor},30)];
        pet.queue_attack(PetRaDon{kind:2,owner:99,targets});
        assert!(pet.take_attack_effect_at(1000).is_some());assert!(pet.pending_attack.is_some());
        pet.x=200;assert!(pet.take_attack_effect_at(1199).is_none());
        let (hit, _) = pet.take_attack_effect_at(1200).unwrap(); assert!(hit.targets.iter().all(|(_, damage)| *damage == 0)); assert!(pet.pending_attack.is_none());
        assert_eq!(pet.state,1);assert!(pet.take_attack_effect_at(1400).is_none());
    }
}
