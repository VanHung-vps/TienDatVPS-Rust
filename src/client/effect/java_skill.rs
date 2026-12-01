//! Native v403 `EffectSkill` timelines. Coordinates retain both the actor's feet
//! and height: Java uses different anchors for bolts, vines and ground columns.
use std::collections::HashMap;

use super::{set_bullet_sector, M_IMAGE_BULLET, M_XOAY_BULLET};
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, TOP, VCENTER};
use crate::game_objects::main_object::DoiTuongGame;
use crate::model::{cres, frame_image::KhungAnh};

#[derive(Clone, Copy, Debug)]
pub struct AnhNhanVat {
    pub id: i32,
    pub category: i8,
    pub x: i32,
    pub y: i32,
    pub height: i32,
    pub ysai: i32,
    pub direction: i32,
    pub clazz: i8,
}

impl From<&DoiTuongGame> for AnhNhanVat {
    fn from(actor: &DoiTuongGame) -> Self {
        Self {
            id: actor.id,
            category: actor.type_object,
            x: actor.x,
            y: actor.y,
            height: actor.h_one,
            ysai: actor.ysai,
            direction: actor.direction,
            clazz: actor.clazz,
        }
    }
}

impl AnhNhanVat {
    fn center(self) -> (i32, i32) {
        (self.x, self.y - self.height / 2)
    }
}

#[derive(Clone, Debug, Default)]
struct Diem {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    f: i32,
    life: i32,
    frame: i32,
    trans: i32,
}

#[derive(Clone, Debug)]
struct TiaSang {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    vx: i32,
    vy: i32,
    color: i32,
    double: bool,
}

#[derive(Clone, Debug)]
pub(super) struct HieuUngKyNang {
    pub kind: i32,
    pub images: [i32; 3],
    pub f: i32,
    pub life: i32,
    pub stopped: bool,
    pub x: i32,
    pub y: i32,
    vx: i32,
    vy: i32,
    to: AnhNhanVat,
    caster: AnhNhanVat,
    targets: Vec<AnhNhanVat>,
    points: Vec<Diem>,
    rays: Vec<TiaSang>,
    sector: usize,
    end_kind: bool,
    charge: bool,
    pulse: i32,
    pulse_life: i32,
    beam_end: (i32, i32),
    beam_width_axis: (i32, i32),
    viewport: (i32, i32),
}

fn distance(dx: i32, dy: i32) -> i32 {
    ((f64::from(dx).powi(2) + f64::from(dy).powi(2)).sqrt()) as i32
}

/// `create_Speed`: integer distance / vMax, then integer velocity. No frame cap.
fn speed(mut dx: i32, mut dy: i32, maximum: i32) -> (i32, i32, i32) {
    if dx == 0 {
        dx = 1;
    }
    if dy == 0 {
        dy = 1;
    }
    let ticks = (distance(dx, dy) / maximum).max(1);
    (dx / ticks, dy / ticks, ticks)
}

// v403 intentionally divides its 1024-scaled lookup table by 1000 in effects.
fn sin(angle: i32) -> i32 {
    cres::sin_deg(angle)
}
fn cos(angle: i32) -> i32 {
    cres::cos_deg(angle)
}

impl HieuUngKyNang {
    pub fn attack(
        kind: i32,
        caster: AnhNhanVat,
        targets: &[AnhNhanVat],
        viewport: (i32, i32),
    ) -> Option<Self> {
        if !matches!(
            kind,
            21 | 22
                | 23
                | 25
                | 26
                | 28
                | 31
                | 38
                | 46
                | 47
                | 49
                | 51
                | 52
                | 53
                | 54
                | 59
                | 60
                | 62
                | 64 | 71 | 78 | 104
                | 109
                | 110
                | 112
        ) {
            return None;
        }
        let to = *targets.first()?;
        let (x, y) = caster.center();
        let mut effect = Self {
            kind,
            images: [0; 3],
            f: -1,
            life: 6,
            stopped: false,
            x,
            y,
            vx: 0,
            vy: 0,
            to,
            caster,
            targets: targets.to_vec(),
            points: Vec::new(),
            rays: Vec::new(),
            sector: 0,
            end_kind: false,
            charge: false,
            pulse: 0,
            pulse_life: 2,
            beam_end: (x, y),
            beam_width_axis: (0, 0),
            viewport,
        };
        let (tx, ty) = to.center();
        match kind {
            21 => {
                let first = cres::random_int(4);
                let second = (first + 1 + cres::random_int(3)) % 4;
                effect.images = [118 + first, 118 + second, 0];
                effect.x = tx;
                effect.y = to.y - caster.height / 2;
            }
            28 => {
                effect.images[0] = 53;
                effect.x = tx;
                effect.y = to.y + to.height / 4;
            }
            22 | 23 | 25 | 26 | 31 | 38 | 59 => {
                let mut dx;
                let mut dy;
                let maximum = match kind {
                    22 | 23 => 22,
                    25 | 31 => 16,
                    _ => 14,
                };
                match kind {
                    22 | 31 => {
                        effect.images = if kind == 22 { [74, 0, 0] } else { [97, 31, 0] };
                        effect.y += if kind == 22 { 5 } else { 8 };
                    }
                    23 => {
                        effect.images[0] = 47;
                        effect.y += 5;
                    }
                    25 => {
                        effect.images = [57, 3, 0];
                        effect.y += 8;
                    }
                    26 => {
                        effect.images = [8, 53, 0];
                        effect.y += if caster.direction == 1 { 5 } else { 10 };
                        effect.begin_kill(10);
                    }
                    59 => {
                        effect.images = [17, 24, 0];
                        effect.y += 10;
                    }
                    // v403 effect 38 is a travelling, invisible carrier for end 2.
                    _ => {}
                }
                dx = tx - effect.x;
                dy = if kind == 26 {
                    to.y - effect.y
                } else {
                    ty - effect.y
                };
                effect.sector = set_bullet_sector(dx, dy);
                if kind == 25 {
                    effect.y += 6;
                }
                if kind == 23 {
                    effect.life = 5;
                    for _ in 0..4 {
                        dx = tx + cres::random_am(0, 13) - effect.x;
                        dy = ty + cres::random_am(0, 13) - effect.y;
                        let (vx, vy, life) = speed(dx, dy, maximum);
                        effect.points.push(Diem {
                            x: effect.x,
                            y: effect.y,
                            vx,
                            vy,
                            life,
                            ..Default::default()
                        });
                    }
                } else {
                    (effect.vx, effect.vy, effect.life) = speed(dx, dy, maximum);
                    if kind == 26 && caster.direction != 1 {
                        effect.points.push(Diem {
                            x: effect.x,
                            y: effect.y,
                            ..Default::default()
                        });
                    }
                }
            }
            46 => {
                effect.images = [70, 72, 0];
                effect.life = 15;
            }
            47 | 112 => {
                effect.images = [if kind == 47 { 87 } else { 127 }, 75, 0];
                effect.y = caster.y;
                effect.life = 20;
                let dx = tx - effect.x;
                let dy = to.y - to.height / 4 - effect.y;
                let angle = cres::angle(dx, dy);
                let length = distance(dx, dy);
                let start = if length > 60 { length - 50 } else { 0 };
                for index in 0..6 {
                    let travel = start + 18 * (index + 1);
                    effect.points.push(Diem {
                        x: effect.x * 1000 + travel * cos(angle),
                        y: effect.y * 1000 + travel * sin(angle),
                        life: index / 2,
                        frame: cres::random_int(5),
                        trans: if caster.direction == 2 { 2 } else { 0 },
                        ..Default::default()
                    });
                }
            }
            51 => {
                effect.images = [21, 59, 0];
                effect.life = 16;
                effect.y += 7;
                effect.begin_kill(10);
            }
            49 => {
                effect.images = [23, 24, 0];
                (effect.vx, effect.vy, effect.life) = speed(tx - x, to.y - y, 12);
                let mut muzzle = effect.clone();
                muzzle.y += if caster.direction == 1 { 5 } else { 10 };
                muzzle.begin_kill(10);
                effect.beam_end = (muzzle.x, muzzle.y);
            }
            60 => {
                effect.life = 20;
            }
            62 => {
                effect.images[0] = 47;
                effect.y += 5;
                effect.life = 20;
            }
            52 | 54 => {
                effect.images = [83, 68, 0];
                effect.life = 15;
            }
            53 | 64 | 71 | 78 | 104 => {
                effect.images = [match kind { 53 => 85, 64 => 95, 71 => 36, _ => 117 }, 53, 0];
                effect.life = if kind == 71 { 16 } else { 20 };
            }
            109 | 110 => {
                effect.images[0] = if kind == 109 { 92 } else { 115 };
                effect.f = 0;
                let dx = tx - x;
                let dy = ty - y;
                let count = ((dx.abs() + dy.abs()) / 20).max(2);
                for index in 0..count {
                    effect.points.push(Diem {
                        x: x + index * dx / count,
                        y: y + index * dy / count,
                        ..Default::default()
                    });
                }
                effect.life = count;
            }
            _ => unreachable!(),
        }
        Some(effect)
    }

    fn begin_kill(&mut self, amount: i32) {
        match self.caster.direction {
            0 => self.y += 10 + amount,
            1 => self.y -= 10 + amount,
            2 => self.x -= 10 + amount,
            _ => self.x += 10 + amount,
        }
    }

    pub fn charge(skill_class: i32, caster: AnhNhanVat) -> Option<Self> {
        let (duration, subtype, kind) = match skill_class {
            5 | 21 => (400, 0, 29),
            6 | 47 | 48 => (600, 4, 29),
            14 | 34 => (600, 3, 29),
            18 | 19 => (300, 1, 29),
            20 | 46 | 56 | 61 | 62 | 66 => (300, 4, 29),
            22 | 36 | 44 => (300, 3, 29),
            23 | 41 => (300, 0, 29),
            24 | 40 | 49 | 50 | 57 | 60 | 63 | 67 => (400, 1, 29),
            27 | 37 => (400, 3, 29),
            39 | 51 => (400, 4, 29),
            42 | 43 | 54 | 58 | 64 | 68 => (600, 0, 29),
            52 => (600, 1, 29),
            53 => (600, 1, 30),
            55 | 59 | 65 | 69 => (600, 3, 29),
            _ => return None,
        };
        let mut result = Self::attack(21, caster, &[caster], (300, 300))?;
        result.kind = kind;
        result.charge = true;
        result.images = if kind == 30 {
            [if caster.clazz == 3 { 6 } else { 10 }, 0, 0]
        } else {
            [0; 3]
        };
        result.life = duration / 40 + 1;
        let (dx, dy) = match (subtype, caster.direction) {
            (0, 0) => (-8, 20),
            (0, 1) => (8, 40),
            (0, 2) => (15, 20),
            (0, _) => (-15, 20),
            (1, 0) => (0, 45),
            (1, 1) => (0, 10),
            (1, 2) => (-16, 30),
            (1, _) => (18, 30),
            (3, 0) => (8, 25),
            (3, 1) => (5, 45),
            (3, 2) => (13, 35),
            (3, _) => (-13, 35),
            (_, 0) => (-15, 17),
            (_, 1) => (15, 33),
            (_, 2) => (3, 11),
            _ => (-3, 11),
        };
        result.x = caster.x + dx;
        result.y = caster.y - caster.height + dy;
        result.seed_charge();
        result.pulse = -1;
        Some(result)
    }

    fn seed_charge(&mut self) {
        self.rays.clear();
        self.points.clear();
        self.pulse = 0;
        if self.kind == 30 {
            // `create_Star_Point_In`: sprite particles moving inward, not a line charge.
            let offset = cres::random_range(0, 45);
            for index in 0..8 {
                let angle = offset + index * 45;
                self.points.push(Diem {
                    x: self.x * 1000 - sin(angle) * 30,
                    y: self.y * 1000 - cos(angle) * 30,
                    vx: sin(angle) * 4,
                    vy: cos(angle) * 4,
                    ..Default::default()
                });
            }
            self.pulse_life = 5;
            return;
        }
        let colors = if self.caster.clazz == 1 {
            [-9732096, -4133256, -1]
        } else {
            [-466912, -479160, -1]
        };
        for index in 0..4 {
            let color = colors[if cres::random_int(2) == 0 {
                cres::random_int(3) as usize
            } else {
                2
            }];
            let length = cres::random_range(10, 20);
            let velocity = cres::random_range(5, 8);
            let angle = cres::random_range(5 + 45 * index, 40 + 45 * index);
            let radius = cres::random_range(13, 23);
            let double = cres::random_int(4) == 0;
            for angle in [angle, angle + 180 + cres::random_am(2, 5)] {
                self.rays.push(TiaSang {
                    x0: self.x * 1000 - sin(angle) * (length + radius),
                    y0: self.y * 1000 - cos(angle) * (length + radius),
                    x1: self.x * 1000 - sin(angle) * radius,
                    y1: self.y * 1000 - cos(angle) * radius,
                    vx: sin(angle) * velocity,
                    vy: cos(angle) * velocity,
                    color,
                    double,
                });
            }
        }
    }

    pub fn end(kind: i32, x: i32, y: i32) -> Option<Self> {
        let image = match kind {
            0 => 53,
            1 => 29,
            2 => 18,
            4 => 4,
            5 => 51,
            6 => 52,
            7 => 54,
            9 => 56,
            10 => 58,
            12 => 60,
            13 => 9,
            14 => 1,
            15 => 5,
            25 => 86,
            26 => {
                if cres::random_int(2) == 0 {
                    90
                } else {
                    13
                }
            }
            28 => 96,
            29 => 105,
            33 => 2,
            34 => 14,
            36 => 4,
            _ => return None,
        };
        let actor = AnhNhanVat {
            id: -1,
            category: -1,
            x,
            y,
            height: 0,
            ysai: 0,
            direction: 0,
            clazz: 0,
        };
        let mut effect = Self::attack(21, actor, &[actor], (300, 300))?;
        effect.kind = kind;
        effect.images = [image, 0, 0];
        effect.end_kind = true;
        effect.life = match kind {
            1 => 3,
            2 | 6 | 7 | 10 | 12 | 13 => 4,
            4 => 5,
            0 | 5 => 6,
            25 | 26 | 28 => cres::random_range(74, 85),
            33 => 30,
            34 => 18,
            36 => 10,
            9 | 29 => cres::random_range(11, 15),
            _ => 12,
        };
        if kind == 33 {
            for index in 0..30 {
                let vx = cres::random_range(0, 4);
                effect.points.push(Diem { x: x + cres::random_am_0(10), y: y - cres::random_am_0(8),
                    vx: if index % 2 == 0 { -vx } else { vx }, vy: -cres::random_range(3, 11),
                    frame: cres::random_int(super::ARR_INFO_EFF[2].2.max(1)), ..Default::default() });
            }
        }
        if matches!(kind, 9 | 14 | 15 | 29) {
            let count = if matches!(kind, 14 | 15) {
                cres::random_range(7, 12)
            } else {
                cres::random_range(3, if kind == 9 { 7 } else { 6 })
            };
            for index in 0..count {
                let small = matches!(kind, 14 | 15);
                let vx = cres::random_range(if small { 0 } else { 1 }, if small { 3 } else { 4 });
                effect.points.push(Diem {
                    x: x + cres::random_am_0(if small { 4 } else { 5 }),
                    y: y + cres::random_am_0(if small { 5 } else { 7 }),
                    vx: if index % 2 == 0 { -vx } else { vx },
                    vy: -cres::random_range(if small { 5 } else { 6 }, 9),
                    frame: cres::random_int(4),
                    ..Default::default()
                });
            }
        }
        Some(effect)
    }

    /// Returns Java's subsidiary `EffectEnd` events for this exact frame.
    pub fn refresh_actors(&mut self, player: &DoiTuongGame, actors: &[DoiTuongGame]) {
        if self.end_kind || self.charge || !matches!(self.kind, 46 | 51 | 52 | 54) {
            return;
        }
        let find = |pose: AnhNhanVat| {
            if (pose.id, pose.category) == (player.id, player.type_object) {
                Some(player)
            } else {
                actors
                    .iter()
                    .find(|actor| (actor.id, actor.type_object) == (pose.id, pose.category))
            }
        };
        if let Some(actor) = find(self.to).filter(|actor| !actor.is_remove && !actor.is_stop) {
            if matches!(self.kind, 52 | 54)
                && self.f < self.life
                && ((self.to.x - actor.x).abs() > 2 || (self.to.y - actor.y).abs() > 2)
                && cres::random_int(3) == 0
            {
                self.points.push(Diem {
                    x: self.to.x,
                    y: self.to.y - 5,
                    ..Default::default()
                });
            }
            self.to = actor.into();
        }
        if self.kind == 51 {
            if let Some(actor) = find(self.caster) {
                self.caster = actor.into();
            }
        }
    }

    pub fn update(&mut self) -> Vec<(i32, i32, i32)> {
        self.f += 1;
        let mut ends = Vec::new();
        if self.charge {
            self.pulse += 1;
            for ray in &mut self.rays {
                ray.x0 += ray.vx;
                ray.x1 += ray.vx;
                ray.y0 += ray.vy;
                ray.y1 += ray.vy;
            }
            for p in &mut self.points {
                p.x += p.vx;
                p.y += p.vy;
                p.vx += p.vx / 5;
                p.vy += p.vy / 5;
                p.f += 1;
            }
            if self.pulse >= self.pulse_life {
                self.pulse_life = cres::random_range(4, 6);
                self.seed_charge();
            }
            self.stopped = self.f >= self.life;
            return ends;
        }
        if self.end_kind {
            if matches!(self.kind, 9 | 14 | 15 | 29 | 33) {
                for p in &mut self.points {
                    p.x += p.vx;
                    p.y += p.vy;
                    p.vy += 1; p.f += 1;
                }
            }
            if self.kind == 36 && self.f == 1 {
                ends.push((14, self.x, self.y));
            }
            self.stopped = self.f >= self.life;
            return ends;
        }
        let (tx, ty) = self.to.center();
        match self.kind {
            21 | 28 => {
                if self.kind == 28 && self.f == 0 {
                    ends.push((9, tx, self.to.y - self.to.height / 4));
                }
                self.stopped = self.f >= self.life;
            }
            22 | 38 => {
                if distance(self.x - tx, self.y - ty) <= 8 || self.f >= self.life {
                    ends.push((
                        if self.kind == 22 { 7 } else { 2 },
                        tx,
                        if self.kind == 22 {
                            ty + self.to.height / 4
                        } else {
                            ty
                        },
                    ));
                    self.stopped = true;
                }
            }
            23 => {
                for p in &mut self.points {
                    p.x += p.vx;
                    p.y += p.vy;
                    p.f += 1;
                }
                self.points.retain(|p| p.f < p.life);
                if self.f == 0 {
                    let (dx, dy) = match self.caster.direction {
                        0 => (0, 20),
                        1 => (0, -20),
                        2 => (-20, 0),
                        _ => (20, 0),
                    };
                    ends.push((13, self.x + dx, self.y + dy));
                }
                if self.f >= self.life && self.points.is_empty() {
                    ends.push((12, tx, ty + self.to.height / 4));
                    self.stopped = true;
                }
            }
            25 | 26 | 31 => {
                let trail_life = match self.kind {
                    26 => 7,
                    31 => 8,
                    _ => 4,
                };
                if self.kind == 26 {
                    for p in &mut self.points {
                        p.f += 1;
                    }
                    self.points.retain(|p| p.f < trail_life);
                }
                if self.f < self.life || self.kind == 26 && self.f == self.life {
                    if self.kind != 31 || self.f > 1 {
                        self.points.push(Diem {
                            x: self.x - if self.kind == 31 { self.vx } else { 0 },
                            y: self.y - if self.kind == 31 { self.vy } else { 0 },
                            ..Default::default()
                        });
                    }
                }
                if self.f == self.life {
                    match self.kind {
                        25 => {
                            ends.push((10, tx, ty));
                            ends.push((15, tx, ty + self.to.height / 4));
                        }
                        31 => {
                            ends.push((36, tx, ty + self.to.height / 4));
                            ends.push((14, tx, ty + self.to.height / 4));
                        }
                        _ => {}
                    }
                }
                if self.kind != 26 {
                    for p in &mut self.points {
                        p.f += 1;
                    }
                    self.points.retain(|p| p.f < trail_life);
                }
                self.stopped = self.f >= self.life + if self.kind == 26 { 6 } else { 0 }
                    && self.points.is_empty();
            }
            59 => {
                self.stopped = self.f >= self.life + 6;
            }
            49 => {
                for p in &mut self.points {
                    p.f += 1;
                }
                self.points.retain(|p| p.f < 5);
                if self.f < self.life {
                    self.points.push(Diem {
                        x: self.x,
                        y: self.y,
                        ..Default::default()
                    });
                }
                self.stopped = self.f >= self.life + 6 && self.points.is_empty();
            }
            60 => {
                if self.f == 0 {
                    for target in &self.targets {
                        ends.push((9, target.x, target.y + target.ysai));
                        ends.push((25, target.x, target.y + target.ysai - 2));
                    }
                }
                self.stopped = self.f >= self.life;
            }
            62 => {
                for p in &mut self.points {
                    p.x += p.vx;
                    p.y += p.vy;
                    p.f += 1;
                }
                self.points.retain(|p| p.f < p.life);
                self.stopped = self.f >= self.life && self.points.is_empty();
                if self.f < self.life && self.f % 3 == 0 {
                    let (dx, dy) = match self.caster.direction {
                        0 => (0, 20),
                        1 => (0, -20),
                        2 => (-20, 0),
                        _ => (20, 0),
                    };
                    ends.push((13, self.x + dx, self.y + dy));
                    let sector = set_bullet_sector(tx - self.x, ty - self.y);
                    for _ in 0..6 {
                        let dx = tx + cres::random_am(0, 35) - self.x;
                        let dy = ty + cres::random_am(0, 35) - self.y;
                        let (vx, vy, life) = speed(dx, dy, 22);
                        self.points.push(Diem {
                            x: self.x,
                            y: self.y,
                            vx,
                            vy,
                            life: life + cres::random_int(2),
                            frame: sector as i32,
                            ..Default::default()
                        });
                    }
                }
                if self.f < self.life && self.f % 5 == 4 {
                    ends.push((12, tx, ty + self.to.height / 4));
                }
            }
            46 | 52 | 54 => {
                if self.f == 0 && self.kind != 46 {
                    ends.push((
                        if self.kind == 52 { 14 } else { 3 },
                        tx,
                        self.to.y - if self.kind == 54 { 10 } else { 0 },
                    ));
                }
                for point in &mut self.points {
                    point.f += 1;
                }
                self.points.retain(|point| point.f / 2 < 4);
                self.stopped = self.f >= self.life && self.points.is_empty();
            }
            47 | 112 => {
                for p in &self.points {
                    if self.f == p.life {
                        ends.push((26, p.x / 1000, p.y / 1000 - 5));
                    }
                }
                self.stopped = self.f >= self.life;
            }
            51 => {
                if self.f == 8 {
                    let angle = cres::angle(self.to.x - self.caster.x, self.to.y - self.caster.y);
                    let length = 320.max(self.viewport.0).max(self.viewport.1);
                    self.beam_end = (
                        self.x + cos(angle) * length / 1000,
                        self.y + sin(angle) * length / 1000,
                    );
                    self.beam_width_axis =
                        if (self.to.x - self.caster.x).abs() > (self.to.y - self.caster.y).abs() {
                            (0, 1)
                        } else {
                            (1, 0)
                        };
                }
                if self.f > 8 && self.f < self.life && self.f % 3 == 2 {
                    self.points.push(Diem {
                        x: tx + cres::random_am_0(5),
                        y: ty + cres::random_am_0(5),
                        ..Default::default()
                    });
                }
                for p in &mut self.points {
                    p.f += 1;
                }
                self.points.retain(|p| p.f < 4);
                self.stopped = self.f >= self.life && self.points.is_empty();
            }
            53 | 64 | 71 | 78 | 104 => {
                if self.f == 1 {
                    for target in &self.targets {
                        let y = target.y + target.ysai;
                        ends.push((9, target.x, y));
                        if self.kind == 64 {
                            ends.push((15, target.x, y));
                        }
                        if self.kind != 71 { ends.push((if self.kind == 64 { 28 } else { 25 }, target.x, y - 2)); }
                    }
                }
                self.stopped = self.f >= self.life;
            }
            109 | 110 => {
                if !self.points.is_empty() {
                    let p = self.points.remove(0);
                    self.x = p.x;
                    self.y = p.y;
                }
                if self.points.is_empty() {
                    ends.push(if self.kind == 109 {
                        (15, tx, ty + self.to.height / 4)
                    } else {
                        (29, self.x + 3, self.y + 10)
                    });
                    self.stopped = true;
                }
            }
            _ => {}
        }
        self.x += self.vx;
        self.y += self.vy;
        ends
    }

    pub fn paint(&self, g: &mut DoHoa, frames: &HashMap<i32, Option<KhungAnh>>) {
        if self.f < 0 {
            return;
        }
        let draw = |g: &mut DoHoa, image, index: i32, x, y, trans, anchor| {
            if let Some(Some(frame)) = frames.get(&image) {
                if frame.n_frame > 0 && index >= 0 {
                    frame.draw_frame(index % frame.n_frame, x, y, trans, anchor, g);
                }
            }
        };
        let center = HCENTER | VCENTER;
        let bottom = HCENTER | BOTTOM;
        let f = self.f;
        let (tx, ty) = self.to.center();
        if self.charge {
            for ray in &self.rays {
                g.set_color(ray.color);
                g.draw_line(
                    ray.x0 / 1000,
                    ray.y0 / 1000,
                    ray.x1 / 1000,
                    ray.y1 / 1000,
                    false,
                );
                if ray.double {
                    g.draw_line(
                        ray.x0 / 1000 + 1,
                        ray.y0 / 1000,
                        ray.x1 / 1000 + 1,
                        ray.y1 / 1000,
                        false,
                    );
                }
            }
            for p in &self.points {
                draw(
                    g,
                    self.images[0],
                    p.f.min(3),
                    p.x / 1000,
                    p.y / 1000,
                    0,
                    center,
                );
            }
            return;
        }
        if self.end_kind {
            if matches!(self.kind, 9 | 14 | 15 | 29 | 33) {
                for p in &self.points {
                    let index = if self.kind == 33 { p.frame + p.f / 2 } else
                        if matches!(self.kind, 14 | 15) && f >= self.life / 3 * 2 && p.frame == 0 {
                            3
                        } else {
                            p.frame
                        };
                    draw(g, self.images[0], index, p.x, p.y, 0, center);
                }
            } else {
                let index = match self.kind {
                    0 | 2 | 5 | 36 => f / 2,
                    34 => f / 3,
                    25 | 28 => {
                        if f > self.life - 5 {
                            (self.life - 1 - f) / 2
                        } else {
                            2
                        }
                    }
                    26 => {
                        if f < 2 {
                            f
                        } else if f < self.life - 4 {
                            2
                        } else {
                            (self.life - 1 - f) / 2
                        }
                    }
                    _ => f,
                };
                draw(g, self.images[0], index, self.x, self.y, 0, center);
            }
            return;
        }
        match self.kind {
            21 => {
                for image in &self.images[..2] {
                    draw(g, *image, f / 2 % 3, self.x, self.y, 0, center);
                }
            }
            28 => {
                if let Some(Some(frame)) = frames.get(&53) {
                    draw(
                        g,
                        53,
                        f / 2,
                        self.x,
                        self.y - frame.frame_height,
                        0,
                        HCENTER | TOP,
                    );
                }
            }
            22 | 23 | 25 | 31 => {
                let image = self.images[0];
                let bullet = |g: &mut DoHoa, x, y| {
                    if let Some(Some(frame)) = frames.get(&image) {
                        let n = frame.n_frame / 3;
                        if n > 0 {
                            frame.draw_frame(
                                n * M_IMAGE_BULLET[self.sector] + f % n,
                                x,
                                y,
                                M_XOAY_BULLET[self.sector],
                                center,
                                g,
                            );
                        }
                    }
                };
                if self.kind == 23 {
                    for p in &self.points {
                        bullet(g, p.x, p.y);
                    }
                } else if f < self.life {
                    bullet(g, self.x, self.y);
                }
                for p in &self.points {
                    if self.kind == 23 {
                        break;
                    }
                    let trans = if self.kind == 25 && self.vx < 0 { 2 } else { 0 };
                    draw(
                        g,
                        self.images[1],
                        if self.kind == 31 { p.f / 2 } else { p.f },
                        p.x,
                        p.y,
                        trans,
                        center,
                    );
                }
            }
            59 => {
                if f < self.life {
                    draw(g, 17, f / 2, self.x, self.y, 0, center);
                } else {
                    draw(g, 24, (f - self.life) / 2, tx, ty, 0, center);
                }
            }
            49 => {
                if f < 6 {
                    draw(g, 24, f / 2, self.beam_end.0, self.beam_end.1, 0, center);
                }
                for p in &self.points {
                    draw(g, 23, p.f, p.x, p.y, 0, center);
                }
                if f >= self.life && f < self.life + 6 {
                    draw(g, 24, (f - self.life) / 2, tx, ty, 0, center);
                }
            }
            60 => {} // Area debris lives in the subsidiary EffectEnd instances.
            62 => {
                for p in &self.points {
                    if let Some(Some(frame)) = frames.get(&47) {
                        let n = frame.n_frame / 3;
                        if n > 0 {
                            let sector = p.frame as usize;
                            frame.draw_frame(
                                n * M_IMAGE_BULLET[sector] + f % n,
                                p.x,
                                p.y,
                                M_XOAY_BULLET[sector],
                                center,
                                g,
                            );
                        }
                    }
                }
            }
            26 => {
                for p in &self.points {
                    draw(g, 8, p.f / 2, p.x, p.y, 0, center);
                }
                if f >= self.life && f <= self.life + 5 {
                    draw(
                        g,
                        53,
                        (f - self.life) / 2,
                        tx,
                        self.to.y - self.to.height / 4 - 5,
                        0,
                        center,
                    );
                }
            }
            38 => {} // Java's carrier has no painted sprite.
            46 => {
                if f < 3 {
                    draw(g, 70, f, tx, ty, 0, center);
                } else {
                    draw(
                        g,
                        72,
                        f / 2,
                        tx,
                        self.to.y + 5,
                        cres::random_int(2) * 2,
                        bottom,
                    );
                }
            }
            47 | 112 => {
                for p in &self.points {
                    if f >= p.life && f <= self.life - 3 + p.life {
                        if self.kind == 47 {
                            draw(
                                g,
                                self.images[0],
                                p.frame,
                                p.x / 1000,
                                p.y / 1000,
                                p.trans,
                                bottom,
                            );
                        }
                        draw(
                            g,
                            75,
                            f / 3 + p.life,
                            p.x / 1000,
                            p.y / 1000 + 4,
                            p.trans,
                            bottom,
                        );
                    }
                }
            }
            51 => {
                if f < self.life {
                    draw(g, 21, f, self.x, self.y, 0, center);
                    if f > 8 {
                        let width = (self.life - f).max(1);
                        let (dx, dy) = self.beam_width_axis;
                        for offset in 0..width {
                            g.set_color(if offset == width - 1 { -65536 } else { -1 });
                            for sign in [-1, 1] {
                                g.draw_line(
                                    self.x + sign * offset * dx,
                                    self.y + sign * offset * dy,
                                    self.beam_end.0 + sign * offset * dx,
                                    self.beam_end.1 + sign * offset * dy,
                                    false,
                                );
                            }
                        }
                    }
                }
                for p in &self.points {
                    draw(g, 59, p.f, p.x, p.y, 0, center);
                }
            }
            52 | 54 => {
                draw(g, 83, f / 2, tx, self.to.y, cres::random_int(2) * 2, bottom);
                for point in &self.points {
                    draw(g, 68, point.f / 2, point.x, point.y, 0, center);
                }
            }
            71 => {
                if f < 6 { draw(g, 53, f / 2, self.x, self.y + self.caster.height / 2, 0, bottom); }
                for target in &self.targets {
                    let index = if f < 3 { f } else if f > self.life - 3 { self.life - f } else { cres::random_range(2, 4) };
                    draw(g, 36, index, target.x, target.y + target.ysai, 0, bottom);
                    if f < 6 { draw(g, 53, f / 2, target.x, target.y + target.ysai + 10, 0, bottom); }
                }
            }
            53 | 64 | 78 | 104 => {
                for target in &self.targets {
                    let y = target.y + target.ysai;
                    if let Some(Some(frame)) = frames.get(&self.images[0]) {
                        if let Some(image) = &frame.img_frame {
                            let height = if f > self.life - 5 {
                                frame.frame_height / 5 * (self.life - f + 1)
                            } else {
                                frame.frame_height / 3 * 3
                            };
                            g.draw_region(
                                image,
                                0,
                                0,
                                frame.frame_width,
                                height,
                                0,
                                target.x,
                                y,
                                bottom,
                                false,
                            );
                        }
                    }
                    if f < 3 {
                        draw(g, 53, f, target.x, y + 10, 0, bottom);
                    }
                }
            }
            109 | 110 => {
                draw(g, self.images[0], f / 2, self.x, self.y, 0, center);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::m_image::Anh;
    use crate::effect::{build_eff_frame_image_with_table, QuanLyHieuUng, ARR_INFO_EFF};

    fn actor(x: i32, y: i32) -> AnhNhanVat {
        AnhNhanVat {
            id: x,
            category: 0,
            x,
            y,
            height: 48,
            ysai: 0,
            direction: 3,
            clazz: 0,
        }
    }

    fn solid_frames(id: i32, color: u32) -> (i32, Option<KhungAnh>) {
        let (w, h, n) = ARR_INFO_EFF[id as usize];
        (
            id,
            Some(KhungAnh::from_image(
                Some(Anh {
                    width: w,
                    height: h * n,
                    pixels: vec![0xFF00_0000 | color; (w * h * n) as usize],
                }),
                w,
                h,
            )),
        )
    }

    #[test]
    fn bolts_use_distance_speed_and_emit_only_their_java_arrival_events() {
        let caster = actor(20, 100);
        for (kind, maximum) in [(22, 22), (25, 16), (26, 14), (31, 16), (38, 14)] {
            let mut near = HieuUngKyNang::attack(kind, caster, &[actor(92, 100)], (300, 300)).unwrap();
            let mut far = HieuUngKyNang::attack(kind, caster, &[actor(356, 100)], (300, 300)).unwrap();
            assert!(
                far.life > 6 && far.life > near.life,
                "effect {kind} must keep Java distance/speed, vMax={maximum}"
            );
            let arrival = near.life;
            let mut events = Vec::new();
            for frame in 0..=arrival + 8 {
                for event in near.update() {
                    events.push((frame, event));
                }
                if near.stopped {
                    break;
                }
            }
            match kind {
                22 => {
                    assert_eq!(events.len(), 1);
                    assert_eq!(events[0].1, (7, 92, 88));
                }
                25 => assert_eq!(events, [(arrival, (10, 92, 76)), (arrival, (15, 92, 88))]),
                26 => assert!(
                    events.is_empty(),
                    "the sword trail paints g53 directly and has no generic explosion"
                ),
                31 => assert_eq!(events, [(arrival, (36, 92, 88)), (arrival, (14, 92, 88))]),
                38 => {
                    assert_eq!(far.images, [0; 3]);
                    assert_eq!(events, [(arrival, (2, 92, 76))]);
                }
                _ => unreachable!(),
            }
            assert!(near.stopped);
            assert!(!far.update().iter().any(|event| event.0 == 9));
        }
    }

    #[test]
    fn slash_sheets_share_one_anchor_and_sword_burst_is_top_anchored() {
        for _ in 0..20 {
            let caster = actor(20, 100);
            let mut target = actor(100, 100);
            target.height = 32;
            let mut slash = HieuUngKyNang::attack(21, caster, &[target], (300, 300)).unwrap();
            assert_ne!(slash.images[0], slash.images[1]);
            assert!(slash.images[..2]
                .iter()
                .all(|image| (118..=121).contains(image)));
            assert_eq!((slash.x, slash.y, slash.life), (100, 76, 6));
            let frames = HashMap::from([
                solid_frames(slash.images[0], 0xFF0000),
                solid_frames(slash.images[1], 0x00FF00),
            ]);
            slash.update();
            let mut image = DoHoa::new(200, 200);
            slash.paint(&mut image, &frames);
            let green = image
                .buffer
                .iter()
                .filter(|&&pixel| pixel & 0xFFFFFF == 0x00FF00)
                .count();
            assert_eq!(
                green,
                55 * 55,
                "second slash uses the same frame and anchor, without offset or mirror"
            );
            let mut burst = HieuUngKyNang::attack(28, caster, &[target], (300, 300)).unwrap();
            burst.update();
            let frames = HashMap::from([solid_frames(53, 0x00FF00)]);
            let mut image = DoHoa::new(200, 200);
            burst.paint(&mut image, &frames);
            let (w, h, _) = ARR_INFO_EFF[53];
            let top = 100 + 32 / 4 - h;
            assert_eq!(
                image.buffer[(top * 200 + 100) as usize] & 0xFFFFFF,
                0x00FF00
            );
            assert_eq!(image.buffer[((top + h) * 200 + 100) as usize], 0);
            assert_eq!(
                image
                    .buffer
                    .iter()
                    .filter(|&&p| p & 0xFFFFFF == 0x00FF00)
                    .count(),
                (w * h) as usize
            );
        }
    }

    #[test]
    fn native_vines_and_columns_keep_delays_ground_anchors_and_all_recipients() {
        let caster = actor(20, 100);
        let mut target = actor(130, 100);
        target.ysai = -7;
        for kind in [47, 112] {
            let mut vines = HieuUngKyNang::attack(kind, caster, &[target], (300, 300)).unwrap();
            assert_eq!(vines.images, [if kind == 47 { 87 } else { 127 }, 75, 0]);
            assert_eq!(
                vines.points.iter().map(|p| p.life).collect::<Vec<_>>(),
                [0, 0, 1, 1, 2, 2]
            );
            for frame in 0..3 {
                let ends = vines.update();
                assert_eq!(
                    ends.len(),
                    2,
                    "six vine roots appear in three pairs, frame {frame}"
                );
                assert!(ends.iter().all(|end| end.0 == 26));
            }
        }
        for kind in [53, 64] {
            let targets = [target, actor(190, 160)];
            let mut pillar = HieuUngKyNang::attack(kind, caster, &targets, (300, 300)).unwrap();
            assert_eq!(pillar.images[0], if kind == 53 { 85 } else { 95 });
            assert!(pillar.update().is_empty());
            let ends = pillar.update();
            for target in targets {
                assert!(ends.contains(&(9, target.x, target.y + target.ysai)));
                assert!(ends.contains(&(
                    if kind == 53 { 25 } else { 28 },
                    target.x,
                    target.y + target.ysai - 2
                )));
            }
            assert_eq!(ends.len(), if kind == 53 { 4 } else { 6 });
            for _ in 2..=20 {
                pillar.update();
            }
            assert!(pillar.stopped);
        }
    }

    #[test]
    fn laser_waits_until_frame_nine_and_uses_viewport_and_frame_eight_target() {
        let mut laser =
            HieuUngKyNang::attack(51, actor(50, 100), &[actor(130, 100)], (640, 480)).unwrap();
        let empty = HashMap::new();
        for frame in 0..9 {
            laser.update();
            assert_eq!(laser.f, frame);
            let mut image = DoHoa::new(800, 180);
            laser.paint(&mut image, &empty);
            assert!(
                image.buffer.iter().all(|&pixel| pixel == 0),
                "beam must not appear at frame {frame}"
            );
        }
        assert_eq!(laser.beam_width_axis, (0, 1));
        assert_eq!(laser.beam_end, (725, 83));
        laser.update();
        let mut image = DoHoa::new(800, 180);
        laser.paint(&mut image, &empty);
        assert!(image
            .buffer
            .iter()
            .any(|&pixel| pixel & 0xFFFFFF == 0xFF0000));
        assert_eq!(laser.images, [21, 59, 0]);
    }

    #[test]
    fn line_walkers_and_charges_follow_java_sequences_without_universal_explosions() {
        for kind in [109, 110] {
            let mut effect =
                HieuUngKyNang::attack(kind, actor(20, 100), &[actor(140, 100)], (300, 300)).unwrap();
            assert_eq!(effect.images[0], if kind == 109 { 92 } else { 115 });
            for tick in 0..6 {
                let events = effect.update();
                assert_eq!((effect.x, effect.y), (20 + 20 * tick, 76));
                assert_eq!(events.len(), usize::from(tick == 5));
                if tick == 5 {
                    assert_eq!(events[0].0, if kind == 109 { 15 } else { 29 });
                }
            }
            assert!(effect.stopped);
        }
        assert!(
            HieuUngKyNang::charge(15, actor(20, 100)).is_none(),
            "normal attacks do not charge"
        );
        assert!(
            HieuUngKyNang::charge(45, actor(20, 100)).is_none(),
            "buff 57 has its own burst"
        );
        let charge = HieuUngKyNang::charge(21, actor(20, 100)).unwrap();
        assert_eq!(
            (charge.kind, charge.life, charge.x, charge.y),
            (29, 11, 5, 72)
        );
        assert_eq!(charge.rays.len(), 8);
        let mut caster = actor(20, 100);
        caster.clazz = 3;
        let charge = HieuUngKyNang::charge(53, caster).unwrap();
        assert_eq!(
            (charge.kind, charge.images[0], charge.points.len()),
            (30, 6, 8)
        );
    }

    #[test]
    fn missing_sheets_do_not_turn_native_casts_into_generic_shapes() {
        for kind in [
            21, 22, 23, 25, 26, 28, 31, 38, 46, 47, 52, 53, 54, 59, 64, 109, 110, 112,
        ] {
            let mut effect =
                HieuUngKyNang::attack(kind, actor(20, 100), &[actor(130, 100)], (300, 300)).unwrap();
            effect.update();
            let mut image = DoHoa::new(300, 300);
            effect.paint(&mut image, &HashMap::new());
            assert!(
                image.buffer.iter().all(|&pixel| pixel == 0),
                "effect {kind} should wait for its actual sheets"
            );
        }
    }

    #[test]
    fn mage_shockwave_and_ground_burst_and_gunner_salvos_use_their_own_timelines() {
        let caster = actor(20, 100);
        let target = actor(140, 100);
        let mut shock = HieuUngKyNang::attack(49, caster, &[target], (300, 300)).unwrap();
        assert_eq!(shock.images, [23, 24, 0]);
        assert_eq!(shock.life, 10);
        assert_eq!(shock.beam_end, (40, 86));
        for frame in 0..=16 {
            assert!(shock.update().is_empty());
            if frame < 10 {
                assert!(!shock.points.is_empty());
            }
        }
        assert!(shock.stopped);
        let mut ground =
            HieuUngKyNang::attack(60, caster, &[target, actor(160, 140)], (300, 300)).unwrap();
        assert_eq!(
            ground.update(),
            [(9, 140, 100), (25, 140, 98), (9, 160, 140), (25, 160, 138)]
        );
        assert_eq!(ground.images, [0; 3]);
        let mut salvo = HieuUngKyNang::attack(62, caster, &[target], (300, 300)).unwrap();
        let mut flashes = 0;
        let mut hits = 0;
        for _ in 0..50 {
            for (kind, _, _) in salvo.update() {
                if kind == 13 {
                    flashes += 1;
                }
                if kind == 12 {
                    hits += 1;
                }
            }
            if salvo.f == 0 {
                assert_eq!(salvo.points.len(), 6);
            }
            if salvo.stopped {
                break;
            }
        }
        assert_eq!((flashes, hits), (7, 4));
        assert!(salvo.stopped);
    }

    #[test]
    fn render_java_skill_contact_sheet_when_requested() {
        let Ok(directory) = std::env::var("KNIGHT_SKILL_QA_DIR") else {
            return;
        };
        let kinds = [
            21, 22, 23, 25, 26, 28, 31, 38, 46, 47, 51, 52, 53, 54, 59, 64, 109, 110, 112,
        ];
        let mut result = DoHoa::new(1000, kinds.len() as i32 * 180);
        let mut loaded = HashMap::new();
        for id in 1..164 {
            let image = Anh::create_image(&format!("/eff/g{id}.png")).or_else(|| {
                crate::clib::rms::load_rms(&format!("eff_img_{id}"))
                    .and_then(|bytes| Anh::from_png_bytes(&bytes))
            });
            if let Some(image) = image {
                loaded.insert(
                    id,
                    Some(build_eff_frame_image_with_table(id, image, &ARR_INFO_EFF)),
                );
            }
        }
        for (row, kind) in kinds.into_iter().enumerate() {
            let caster = actor(45, 120);
            let targets = [actor(155, 120)];
            let mut manager = QuanLyHieuUng::default();
            manager.eff_frames = loaded.clone();
            manager.add_attack_cast(kind, caster, &targets, (300, 300));
            let mut tick = -1;
            for (column, wanted) in [0, 2, 5, 9, 14].into_iter().enumerate() {
                while tick < wanted {
                    manager.update();
                    tick += 1;
                }
                let mut frame = DoHoa::new(200, 180);
                frame.set_color(0x253A33);
                frame.fill_rect(0, 0, 200, 180, false);
                frame.set_color(0x8E9A66);
                frame.draw_line(0, 120, 200, 120, false);
                for actor in [caster, targets[0]] {
                    frame.set_color(0x758276);
                    frame.fill_rect(actor.x - 5, actor.y - 24, 10, 24, false);
                }
                for effect in &manager.effects {
                    effect.paint(&mut frame, &manager.eff_frames);
                }
                for y in 0..180usize {
                    let at = (row * 180 + y) * 1000 + column * 200;
                    result.buffer[at..at + 200]
                        .copy_from_slice(&frame.buffer[y * 200..(y + 1) * 200]);
                }
            }
        }
        std::fs::create_dir_all(&directory).unwrap();
        let file = std::fs::File::create(
            std::path::Path::new(&directory).join("java-skill-timelines.png"),
        )
        .unwrap();
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(file),
            result.width as u32,
            result.height as u32,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(
                &result
                    .buffer
                    .iter()
                    .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        std::fs::write(
            std::path::Path::new(&directory).join("java-skill-timelines-rows.txt"),
            format!(
                "Rows: {kinds:?}\nColumns: effect frames 0, 2, 5, 9, 14\nLoaded sheets: {}\n",
                loaded.len()
            ),
        )
        .unwrap();
    }
}
