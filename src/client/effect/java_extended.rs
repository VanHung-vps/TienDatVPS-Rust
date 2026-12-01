//! Remaining v403 EffectSkill families and their subsidiary events.
//! The numeric IDs here are Java effect IDs, not image IDs.
use std::collections::HashMap;

use super::{AnhNhanVat, M_IMAGE_BULLET, M_XOAY_BULLET};
use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::game_objects::main_object::DoiTuongGame;
use crate::map::load_map::BanDo;
use crate::model::{cres, frame_image::KhungAnh};

#[derive(Clone, Debug, Default)]
struct Diem {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    age: i32,
    life: i32,
    frame: i32,
    mode: i32,
    angle: i32,
    blocked: bool,
    children: Vec<Diem>,
}

#[derive(Clone, Debug)]
struct TiaSang {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    vx: i32,
    vy: i32,
    age: i32,
    life: i32,
    color: i32,
    double: bool,
}

#[derive(Clone, Debug)]
pub(super) struct HieuUngMoi {
    pub kind: i32,
    pub caster: AnhNhanVat,
    pub targets: Vec<AnhNhanVat>,
    pub viewport: (i32, i32),
}

#[derive(Clone, Debug)]
pub(crate) struct BuocLuot {
    pub actor: (i32, i8),
    pub from: (i32, i32),
    pub to: (i32, i32),
}

#[derive(Clone, Debug)]
pub(super) struct KyNangMoRong {
    pub kind: i32,
    pub images: [i32; 3],
    pub f: i32,
    pub life: i32,
    pub stopped: bool,
    pub x: i32,
    pub y: i32,
    pub end_kind: bool,
    caster: AnhNhanVat,
    targets: Vec<AnhNhanVat>,
    missing_rain_targets: Vec<(i32, i8)>,
    to: AnhNhanVat,
    origin: (i32, i32),
    viewport: (i32, i32),
    points: Vec<Diem>,
    sub: Vec<Diem>,
    rays: Vec<TiaSang>,
    vx: i32,
    vy: i32,
    phase: i32,
    target_index: usize,
    spawns: Vec<HieuUngMoi>,
    moves: Vec<BuocLuot>,
    dash_to: (i32, i32),
    low_graphic: bool,
    game_tick: i32,
}

fn dist(dx: i32, dy: i32) -> i32 {
    ((f64::from(dx).powi(2) + f64::from(dy).powi(2)).sqrt()) as i32
}
fn center(actor: AnhNhanVat) -> (i32, i32) {
    (actor.x, actor.y - actor.height / 2)
}
fn speed(mut dx: i32, mut dy: i32, maximum: i32) -> (i32, i32, i32) {
    if dx == 0 {
        dx = 1;
    }
    if dy == 0 {
        dy = 1;
    }
    let ticks = (dist(dx, dy) / maximum).max(1);
    (dx / ticks, dy / ticks, ticks)
}
fn draw(
    g: &mut DoHoa,
    frames: &HashMap<i32, Option<KhungAnh>>,
    image: i32,
    index: i32,
    x: i32,
    y: i32,
    trans: i32,
    anchor: i32,
) {
    if let Some(Some(frame)) = frames.get(&image) {
        if frame.n_frame > 0 {
            frame.draw_frame(index.clamp(0, frame.n_frame - 1), x, y, trans, anchor, g);
        }
    }
}
fn cycle(frames: &HashMap<i32, Option<KhungAnh>>, image: i32, index: i32) -> i32 {
    frames
        .get(&image)
        .and_then(Option::as_ref)
        .map_or(0, |frame| index.rem_euclid(frame.n_frame.max(1)))
}
fn bullet(
    g: &mut DoHoa,
    frames: &HashMap<i32, Option<KhungAnh>>,
    image: i32,
    sector: i32,
    f: i32,
    x: i32,
    y: i32,
) {
    let Some(Some(frame)) = frames.get(&image) else {
        return;
    };
    let count = frame.n_frame / 3;
    if count > 0 {
        let sector = sector.rem_euclid(24) as usize;
        frame.draw_frame(
            count * M_IMAGE_BULLET[sector] + f.rem_euclid(count),
            x,
            y,
            M_XOAY_BULLET[sector],
            HCENTER | VCENTER,
            g,
        );
    }
}

impl KyNangMoRong {
    pub fn attack(
        kind: i32,
        caster: AnhNhanVat,
        targets: &[AnhNhanVat],
        viewport: (i32, i32),
        origin: (i32, i32),
        low_graphic: bool,
    ) -> Option<Self> {
        if !matches!(
            kind,
            0 | 6 | 41 | 50 | 67 | 10 | 11 | 12 | 86 | 89 | 90 | 92
                | 20
                | 27
                | 34
                | 40
                | 42
                | 43
                | 55
                | 61
                | 65
                | 66
                | 77
                | 82
                | 88
                | 91
                | 111
                | 114
                | 115 | 14 | 81 | 72 | 73 | 93 | 124
        ) {
            return None;
        }
        let to = *targets.first()?;
        let (x, y) = center(caster);
        let mut effect = Self {
            kind,
            images: [0; 3],
            f: -1,
            life: 6,
            stopped: false,
            x,
            y,
            end_kind: false,
            caster,
            targets: targets.to_vec(),
            missing_rain_targets: Vec::new(),
            to,
            origin,
            viewport,
            points: Vec::new(),
            sub: Vec::new(),
            rays: Vec::new(),
            vx: 0,
            vy: 0,
            phase: 0,
            target_index: 0,
            spawns: Vec::new(),
            moves: Vec::new(),
            dash_to: (x, y),
            low_graphic,
            game_tick: 0,
        };
        match kind {
            6 => {
                (effect.x, effect.y) = center(to);
                effect.life = cres::random_range(5, 9);
                let colors = [-466912, -479160, -1];
                for index in 0..3 {
                    let color = colors[cres::random_int(3) as usize];
                    let angle = cres::random_range(5 + 60 * index, 55 + 60 * index);
                    let radius = cres::random_range(20, 30);
                    let other_angle = angle + cres::random_am(4, 12);
                    let other_radius = radius + cres::random_am(3, 10);
                    for (a, r, b, q) in [(angle, radius, other_angle, other_radius),
                        (angle + 180, radius + cres::random_am(3, 10), other_angle + 180, radius + cres::random_am(3, 10))] {
                        effect.rays.push(TiaSang { x0: effect.x * 1000 + cres::sin_deg(a) * r,
                            y0: effect.y * 1000 + cres::cos_deg(a) * r,
                            x1: effect.x * 1000 + cres::sin_deg(b) * q,
                            y1: effect.y * 1000 + cres::cos_deg(b) * q,
                            vx: 0, vy: 0, age: 0, life: effect.life, color, double: false });
                    }
                }
            }
            67 => {
                effect.images = [21, 6, 0];
                effect.dash_to = (x, y);
                let (tx, ty) = center(to);
                (effect.vx, effect.vy, effect.life) = speed(tx - x, ty - y, 18);
            }
            0 | 41 | 50 => {
                effect.images[0] = match kind { 0 => 101, 41 => 103, _ => 106 };
                effect.life = if kind == 50 { 6 } else { 60 };
                let (tx, ty) = center(to);
                let dx = tx - x; let dy = ty - y;
                effect.phase = if dx.abs() > dy.abs() { if dx < 0 { 2 } else { 3 } } else if dy < 0 { 1 } else { 0 };
                if kind != 50 {
                    effect.phase = [90, 270, 180, 0][effect.phase as usize];
                    effect.vx = if kind == 41 { 6144 } else { 4096 };
                    if kind == 41 { effect.phase = [0, 180, 90, 270][caster.direction.clamp(0, 3) as usize]; }
                } else {
                    let step = if dist(caster.x - to.y, caster.y - to.y) < 15 { 2 } else { 5 };
                    let (vx, vy) = [(0, step), (0, -step), (-step, 0), (step, 0)][effect.phase as usize];
                    effect.x += vx; effect.y += vy;
                }
            }
            12 => {
                effect.life = 20;
                let (tx, ty) = center(to);
                effect.phase = if (x - tx).abs() > (y - ty).abs() { 0 } else { 1 };
                let angle = cres::angle(tx - x, ty - y);
                let length = dist(tx - x, ty - y) + 24;
                effect.lightning((x, y), (x + cres::cos_deg(angle) * length / 1000,
                    y + cres::sin_deg(angle) * length / 1000));
            }
            10 | 82 | 111 => {
                effect.life = 10;
                let (start, end) = if kind == 10 {
                    ((to.x + cres::random_am_0(20), origin.1 - 5), (to.x, to.y))
                } else {
                    let (tx, ty) = center(to);
                    let angle = cres::angle(tx - x, ty - y);
                    let length = dist(tx - x, ty - y) + 30;
                    let end = (
                        x + cres::cos_deg(angle) * length / 1000,
                        y + cres::sin_deg(angle) * length / 1000,
                    );
                    let mut start = (x, y);
                    match caster.direction {
                        0 => start.1 += 10,
                        1 => start.1 -= 10,
                        2 => start.0 -= 10,
                        _ => start.0 += 10,
                    }
                    (start, end)
                };
                effect.dash_to = end;
                effect.lightning(start, end);
            }
            11 | 86 | 114 | 61 | 77 => {
                let ice = matches!(kind, 61 | 77);
                effect.images = match kind {
                    86 => [30, 31, 40],
                    11 => [30, 31, 40],
                    114 => [24, 7, 9],
                    61 => [71, 5, 92],
                    _ => [114, 116, 115],
                };
                for target in targets {
                    effect.add_drop(*target, ice);
                }
                effect.life = effect
                    .points
                    .iter()
                    .map(|point| point.life)
                    .max()
                    .unwrap_or(1);
            }
            20 => {
                effect.images[0] = 91;
                effect.life = 20;
                effect.arrow_rain();
            }
            27 => {
                effect.images[0] = 50;
                effect.y = caster.y;
                effect.dash(None);
            }
            34 => {
                effect.images = [33, 18, 0];
                effect.life = 57;
                effect.blade_pass(0);
            }
            40 => {
                effect.images = [15, 17, 26];
                effect.life = 20;
                let (tx, ty) = center(to);
                effect.dash_to = (tx, ty);
                let angle = cres::random_int(360);
                for index in 0..5 {
                    let a = (angle + index * 72).rem_euclid(360);
                    let vx = cres::sin_deg(a) * 32;
                    let vy = cres::cos_deg(a) * 32;
                    effect.points.push(Diem {
                        x: tx * 1000,
                        y: ty * 1000,
                        vx,
                        vy,
                        angle: a,
                        frame: super::set_bullet_sector(-vx, -vy) as i32,
                        ..Default::default()
                    });
                    effect.sub.push(Diem {
                        x: tx * 1000 + vx,
                        y: ty * 1000 + vy,
                        vx: cres::sin_deg(a + 180) * 5,
                        vy: cres::cos_deg(a + 180) * 5,
                        ..Default::default()
                    });
                }
            }
            42 | 43 => {
                effect.x = caster.x;
                effect.y = caster.y;
                effect.images = if kind == 42 { [65, 67, 0] } else { [50, 0, 0] };
                effect.life = if kind == 42 { 23 } else { 11 };
                for _ in 0..10 {
                    let angle = cres::random_range(
                        if kind == 42 { 180 } else { 0 },
                        if kind == 42 { 360 } else { 180 },
                    );
                    effect.points.push(Diem {
                        x: 17 * cres::cos_deg(angle) / 1000,
                        y: 15 * cres::sin_deg(angle) / 1000 - 5,
                        mode: cres::random_int(2),
                        frame: cres::random_int(4),
                        life: if kind == 42 { 50 } else { 60 },
                        ..Default::default()
                    });
                }
            }
            55 => {
                effect.images[0] = 51;
                effect.life = 12;
            }
            65 | 66 => {
                effect.life = 2;
            }
            88 | 89 | 92 => {
                effect.images = match kind { 89 => [10, 10, 0], 92 => [141, 141, 0], _ => [97, 9, 0] };
                if matches!(kind, 89 | 92) { (effect.x, effect.y) = center(to); effect.to = caster; }
                effect.life = 60;
                effect.phase = [90, 270, 180, 0][cres::random_int(4) as usize];
                effect.vx = 4096;
            }
            72 => {
                effect.images = [45, 37, 0]; effect.life = 10;
                for target in targets {
                    let (tx, ty) = center(*target);
                    let (vx, vy, life) = speed(tx - x, ty - y, 14);
                    effect.points.push(Diem { x, y, vx, vy, life,
                        frame: super::set_bullet_sector(tx - x, ty - y) as i32, ..Default::default() });
                }
            }
            73 => { effect.images = [48, 38, 0]; effect.y += 8; effect.life = 40; }
            93 => {
                effect.images = [63, 107, 0]; effect.life = 60;
                for _ in targets { effect.points.push(Diem { x, y, ..Default::default() }); }
            }
            // Castle cannon is dispatched through the dedicated constructor below.
            124 => { effect.images[0] = 162; effect.life = 200; }
            90 | 91 | 115 | 14 | 81 => {
                effect.images = match kind { 90 => [57, 3, 0], 91 => [125, 3, 0], 14 | 81 => [41, 42, 0], _ => [29, 42, 0] };
                effect.life = if matches!(kind, 14 | 81 | 115) { 25 } else { 14 };
                for index in 0..16 {
                    let angle = 225 * index / 10;
                    let speed = if kind == 90 { 6 } else { 5 };
                    let vx = 2 * cres::cos_deg(angle) * speed;
                    let vy = cres::sin_deg(angle) * speed;
                    let sector = super::set_bullet_sector((x + vx) * 100 - x, (y + vy) * 100 - y);
                    effect.points.push(Diem {
                        x: x * 1000,
                        y: y * 1000,
                        vx,
                        vy,
                        frame: sector as i32,
                        ..Default::default()
                    });
                }
            }
            _ => unreachable!(),
        }
        Some(effect)
    }

    pub fn cannon(caster: AnhNhanVat, dx: i32, dy: i32, side: i32, viewport: (i32, i32), origin: (i32, i32)) -> Self {
        let mut e = Self::attack(124, caster, &[caster], viewport, origin, false).unwrap();
        e.x = caster.x; e.y = caster.y + 12;
        e.vx = dx.signum(); e.vy = -5; e.dash_to = (caster.x + dx, caster.y + dy); e.phase = side;
        e
    }

    pub fn set_monster_subtype(&mut self, subtype: u8) {
        match self.kind {
            0 => self.images[0] = [101, 98, 100, 99, 32, 102, 32][usize::from(subtype).min(6)],
            50 => self.images[0] = [106, 107, 108, 109, 110, 106, 106][usize::from(subtype).min(6)],
            _ => {},
        }
    }

    pub fn end(kind: i32, x: i32, y: i32, low_graphic: bool) -> Option<Self> {
        if !matches!(kind, 21 | 27 | 30 | 40 | 44 | 45 | 46 | 47 | 49) {
            return None;
        }
        let mut actor: AnhNhanVat = (&DoiTuongGame::default()).into();
        actor.x = x;
        actor.y = y;
        actor.height = 0;
        let mut effect = Self::attack(42, actor, &[actor], (300, 300), (0, 0), low_graphic)?;
        effect.kind = kind;
        effect.end_kind = true;
        effect.f = 0;
        effect.points.clear();
        effect.images = [
            match kind {
                21 => 66,
                27 => 92,
                30 => 115,
                40 => 19,
                44 => 70,
                45 => 63,
                46 | 47 => 86,
                _ => 0,
            },
            0,
            0,
        ];
        // Ordinary End49 has no EffectAuto in Java's three-argument constructor;
        // only the separate timed freeze constructor creates the ice overlay.
        effect.life = match kind {
            21 => 12,
            27 | 30 => 20,
            40 => cres::random_range(74, 85),
            44 => 4,
            45 => 8,
            46 => 6,
            47 => 50,
            49 => 0,
            _ => unreachable!(),
        };
        if low_graphic && kind == 40 {
            effect.life = 20;
        }
        if matches!(kind, 21 | 27 | 30) {
            for index in 0..if kind == 21 { 40 } else { 3 } {
                let point = if kind == 21 {
                    Diem {
                        x: x + cres::random_am_0(10),
                        y: y - cres::random_am_0(8),
                        frame: cres::random_int(super::ARR_INFO_EFF[66].2),
                        vx: cres::random_int(3) * if index % 2 == 0 { -1 } else { 1 },
                        vy: -cres::random_range(3, 11),
                        ..Default::default()
                    }
                } else {
                    let vx = if cres::random_int(2) == 0 {
                        cres::random_int(3) * if index % 2 == 0 { 1 } else { -1 }
                    } else {
                        cres::random_am_0(3)
                    };
                    Diem {
                        x: x + cres::random_am_0(3),
                        y: y + cres::random_am_0(3),
                        vx,
                        vy: -5,
                        life: cres::random_range(6, 12),
                        frame: index,
                        ..Default::default()
                    }
                };
                effect.points.push(point);
            }
        }
        Some(effect)
    }

    fn add_drop(&mut self, target: AnhNhanVat, ice: bool) {
        let mut point = Diem::default();
        if ice {
            point.x = target.x;
            point.y = self.origin.1;
            point.life = ((target.y - point.y).abs() / 22).max(1);
            point.vy = (target.y - point.y).abs() * 1000 / point.life;
            point.frame = cres::random_int(2);
            for _ in 0..cres::random_range(3, 7) {
                point.children.push(Diem {
                    x: point.x + cres::random_am_0(20),
                    y: point.y - 10 - cres::random_int(35),
                    mode: i32::from(cres::random_int(6) == 0),
                    frame: cres::random_int(4),
                    ..Default::default()
                });
            }
        } else {
            let angle = cres::random_range(20, 50);
            point.x = self.origin.0 - cres::random_range(0, 40);
            let distance = (target.x - point.x).abs();
            // CRes.tan uses the same 1024 lookup table as sin/cos.
            let tangent = cres::sin_deg(angle) * 1024 / cres::cos_deg(angle).max(1);
            point.y = target.y - distance * 1000 / tangent.max(1);
            point.vx = if self.kind == 86 { cres::random_range(5, 10) } else { 14 };
            point.life = (distance / point.vx).max(1);
            point.vy = (target.y - point.y).abs() * 1000 / point.life;
        }
        self.points.push(point);
    }

    fn arrow_rain(&mut self) {
        for target in &self.targets {
            if self.missing_rain_targets.contains(&(target.id, target.category)) { continue; }
            for _ in 0..cres::random_range(1, if self.low_graphic { 3 } else { 4 }) {
                let x = target.x - 70 + cres::random_am_0(15);
                let y = self.origin.1 - cres::random_range(10, 20);
                let dx = target.x - x + cres::random_am_0(30);
                let dy = target.y - y + 8 + cres::random_am_0(10);
                let maximum = cres::random_range(14, 18).max(dy / 8);
                let (vx, vy, life) = speed(dx, dy, maximum);
                self.points.push(Diem {
                    x,
                    y,
                    vx,
                    vy,
                    life,
                    ..Default::default()
                });
            }
        }
    }

    fn blade_pass(&mut self, offset: i32) {
        let (tx, ty) = center(self.to);
        let angle = cres::angle(self.x - tx, self.y - ty) + offset;
        let toward = cres::angle(tx - self.x, ty - self.y) + offset;
        self.points.push(Diem {
            x: tx + 50 * cres::cos_deg(angle) / 1000,
            y: ty + 50 * cres::sin_deg(angle) / 1000,
            vx: 30 * cres::cos_deg(toward) / 1000,
            vy: 30 * cres::sin_deg(toward) / 1000,
            ..Default::default()
        });
    }

    fn dash(&mut self, map: Option<&BanDo>) {
        let dx = self.to.x - self.caster.x;
        let dy = self.to.y - self.caster.y;
        let angle = cres::angle(dx, dy);
        let mut length = dist(dx, dy);
        let mut end;
        loop {
            end = (
                self.caster.x + length * cres::cos_deg(angle) / 1000,
                self.caster.y + length * cres::sin_deg(angle) / 1000,
            );
            if length > 120 || map.is_some_and(|map| matches!(map.get_tile(end.0, end.1), 1 | -1)) {
                break;
            }
            length += 10;
        }
        (self.vx, self.vy, self.life) = speed(end.0 - self.x, end.1 - self.y, 20);
        self.dash_to = (
            self.caster.x + (self.life - 1) * self.vx,
            self.caster.y + self.to.height / 4 + (self.life - 1) * self.vy,
        );
        if map.is_some_and(|map| matches!(map.get_tile(self.dash_to.0, self.dash_to.1), 1 | -1)) {
            self.dash_to = (self.caster.x, self.caster.y);
        }
    }

    fn lightning(&mut self, start: (i32, i32), end: (i32, i32)) {
        let count = dist(end.0 - start.0, end.1 - start.1) / 15 + cres::random_int(3);
        let axis = cres::angle(end.0 - start.0, end.1 - start.1);
        let parity = cres::random_int(2);
        let mut deviation: i32 = 0;
        for index in 0..if self.kind == 12 { count } else { count.max(2) } {
            let point = if index == 0 {
                Diem {
                    x: start.0 * 1000,
                    y: start.1 * 1000,
                    ..Default::default()
                }
            } else {
                let previous = self.points.last().unwrap();
                if self.kind != 12 && (dist(previous.x / 1000 - end.0, previous.y / 1000 - end.1) < 25
                    || index == count - 1)
                {
                    self.points.push(Diem {
                        x: end.0 * 1000,
                        y: end.1 * 1000,
                        ..Default::default()
                    });
                    break;
                }
                let sign = if deviation.abs() > 50 {
                    if deviation > 0 {
                        -1
                    } else {
                        1
                    }
                } else if index % 2 == parity {
                    -1
                } else {
                    1
                };
                let turn = sign * if self.kind == 12 && deviation.abs() <= 50 {
                    cres::random_range(10, 40)
                } else { cres::random_range(5, 50) };
                deviation += turn;
                let angle = (axis + turn).rem_euclid(360);
                let step = 20 + cres::random_am_0(10);
                let point = Diem {
                    x: previous.x + cres::cos_deg(angle) * step,
                    y: previous.y + cres::sin_deg(angle) * step,
                    ..Default::default()
                };
                if cres::random_int(6) < 5 {
                    self.sub.push(point.clone());
                    let mut branch = point.clone();
                    for sub_index in 0..cres::random_range(3, 7) {
                        let sign = if sub_index % 2 == parity { -1 } else { 1 };
                        let a = (angle + sign * cres::random_range(10, 40)).rem_euclid(360);
                        let step = 5 + cres::random_am_0(3);
                        branch = Diem {
                            x: branch.x + cres::cos_deg(a) * step,
                            y: branch.y + cres::sin_deg(a) * step,
                            ..Default::default()
                        };
                        self.sub.push(branch.clone());
                    }
                    // Java marks its final branch point as a separator.
                    if let Some(last) = self.sub.last_mut() {
                        last.x = -1;
                    }
                    self.sub.push(Diem {
                        x: -1,
                        ..Default::default()
                    });
                }
                point
            };
            self.points.push(point);
        }
    }

    pub fn prepare_world(&mut self, map: &BanDo) {
        if self.kind == 27 && !self.end_kind && self.f == -1 {
            self.dash(Some(map));
        }
        if matches!(self.kind, 90 | 91 | 115 | 14 | 81) && !self.end_kind && (self.kind != 81 || self.f > 6) {
            let (width, height, _) = super::ARR_INFO_EFF[self.images[0] as usize];
            for point in &mut self.points {
                let (x, y) = ((point.x + point.vx) / 1000, (point.y + point.vy) / 1000);
                point.blocked = matches!(map.get_tile(x, y), 1 | -1)
                    || x < self.origin.0 - width
                    || x > self.origin.0 + self.viewport.0 + width
                    || y < self.origin.1 - height
                    || y > self.origin.1 + self.viewport.1 + height;
            }
        }
        if self.end_kind
            && self.kind == 40
            && self.f == 0
            && matches!(map.get_tile(self.x, self.y), 2 | -1)
        {
            self.stopped = true;
        }
    }

    pub fn refresh_actors(&mut self, player: &DoiTuongGame, actors: &[DoiTuongGame]) {
        let find = |pose: AnhNhanVat| {
            std::iter::once(player).chain(actors).find(|actor| {
                (actor.id, actor.type_object) == (pose.id, pose.category)
                    && !actor.is_remove
                    && !actor.is_stop
            })
        };
        if self.kind == 20 && !self.end_kind {
            // create_Arrow_Rain resolves every target again on each emission.
            // Keep their IDs so a target returning to view can be resolved again.
            self.missing_rain_targets.clear();
            for target in &mut self.targets {
                if let Some(actor) = find(*target) {
                    *target = actor.into();
                } else {
                    self.missing_rain_targets.push((target.id, target.category));
                }
            }
        }
        if matches!(self.kind, 0 | 41 | 34 | 40 | 55 | 88 | 89 | 92 | 73 | 93) && !self.end_kind {
            if let Some(actor) = find(self.to) {
                self.to = actor.into();
            }
            for target in &mut self.targets {
                if let Some(actor) = find(*target) {
                    *target = actor.into();
                }
            }
        }
        if matches!(self.kind, 42 | 43) && !self.end_kind {
            if let Some(actor) = find(self.caster) {
                self.x = actor.x;
                self.y = actor.y;
            }
        }
        if matches!(self.kind, 27 | 34) && !self.end_kind {
            if find(self.caster).is_none_or(|actor| {
                actor.hp <= 0
                    || actor.is_die
                    || actor.action == 1
                    || dist(actor.x - self.caster.x, actor.y - self.caster.y) > 8
                        && !(self.kind == 27
                            && dist(actor.x - self.dash_to.0, actor.y - self.dash_to.1) <= 8)
            }) {
                self.stopped = true;
            }
        }
    }

    pub fn hides_actor(&self, actor: &DoiTuongGame) -> bool {
        !self.end_kind
            && !self.stopped
            && (actor.id, actor.type_object) == (self.caster.id, self.caster.category)
            && match self.kind {
                27 => self.f < self.life,
                34 => self.f < 56,
                _ => false,
            }
    }

    // Render the Java finishing pose without modifying movement, the current
    // server action or the server-owned invisibility flag.
    pub fn finishing_pose(&self, actor: &DoiTuongGame) -> Option<(i32, bool)> {
        if self.end_kind
            || self.stopped
            || (actor.id, actor.type_object) != (self.caster.id, self.caster.category)
            || actor.is_die
            || actor.hp <= 0
            || matches!(actor.action, 1 | 3 | 4)
        {
            return None;
        }
        match self.kind {
            27 if self.f >= self.life => Some((actor.direction, false)),
            34 if self.f == 56 => Some((actor.direction ^ 1, true)),
            _ => None,
        }
    }

    pub fn set_environment(&mut self, origin: (i32, i32), low_graphic: bool, game_tick: i32) {
        self.origin = origin;
        self.low_graphic = low_graphic;
        self.game_tick = game_tick;
    }

    pub fn is_ground(&self) -> bool {
        if self.end_kind {
            matches!(self.kind, 27 | 30 | 40 | 46 | 47)
        } else {
            matches!(self.kind, 12 | 42)
        }
    }
    pub fn take_spawns(&mut self) -> Vec<HieuUngMoi> {
        std::mem::take(&mut self.spawns)
    }
    pub fn take_moves(&mut self) -> Vec<BuocLuot> {
        std::mem::take(&mut self.moves)
    }
    fn spawn(&mut self, kind: i32, targets: Vec<AnhNhanVat>) {
        self.spawns.push(HieuUngMoi {
            kind,
            caster: self.caster,
            targets,
            viewport: self.viewport,
        });
    }

    pub fn update(&mut self) -> Vec<(i32, i32, i32)> {
        if self.stopped {
            return Vec::new();
        }
        self.f += 1;
        let mut ends = Vec::new();
        let f = self.f;
        if self.end_kind {
            for point in &mut self.points {
                point.age += 1;
                if self.kind == 21 {
                    point.x += point.vx;
                    point.y += point.vy;
                    if point.vy < 0 {
                        point.vy += 1;
                    } else {
                        point.vy = 0;
                        point.vx = 0;
                    }
                } else {
                    if point.age < point.life {
                        point.x += point.vx;
                        point.y += point.vy;
                    }
                    point.vy += 1;
                }
            }
            if self.kind == 45 && f == 1 {
                ends.extend([(9, self.x, self.y + 20), (46, self.x, self.y + 20)]);
            }
            if self.kind == 49 {
                ends.push((15, self.x, self.y));
            }
            self.stopped = if matches!(self.kind, 27 | 30) {
                f > self.life
            } else {
                f >= self.life
            };
            return ends;
        }
        match self.kind {
            0 | 41 => {
                let (tx, ty) = center(self.to);
                let (mut dx, mut dy) = (tx - self.x, ty - self.y);
                if (dx.abs() < 16 && dy.abs() < 16) || f >= self.life { self.stopped = true; }
                else {
                    let angle = cres::angle(dx, dy);
                    let delta = angle - self.phase;
                    if delta.abs() < 90 || i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy) > 4096 {
                        self.phase = if delta.abs() < 15 { angle } else if (delta < 0 || delta >= 180) && delta >= -180 {
                            (self.phase - 15).rem_euclid(360)
                        } else { (self.phase + 15).rem_euclid(360) };
                    }
                    if self.vx < 8192 { self.vx += if self.kind == 41 { 3096 } else { 2048 }; }
                    dx += self.vx * cres::cos_deg(self.phase) >> 10;
                    dy += self.vx * cres::sin_deg(self.phase) >> 10;
                    self.x += dx >> 10; self.y += dy >> 10;
                }
            }
            6 => { self.stopped = f >= self.life; }
            67 => {
                if f < self.life { self.x += self.vx; self.y += self.vy; }
                self.stopped = f > 7 && f >= self.life;
            }
            50 => { self.stopped = f >= self.life; }
            12 => { self.stopped = f >= self.life; }
            10 | 82 | 111 => {
                if f == 0 {
                    ends.push((40, self.dash_to.0, self.dash_to.1 + 10));
                }
                self.stopped = f >= self.life;
            }
            11 | 86 | 114 | 61 | 77 => {
                for point in &mut self.points {
                    for child in &mut point.children {
                        child.x += point.vx;
                    }
                    if f == point.life {
                        let y = point.y + point.vy * f / 1000;
                        match self.kind {
                            11 | 86 => ends.extend([
                                (0, point.x, y - 5),
                                (9, point.x, y + 5),
                                (26, point.x, y + 10),
                            ]),
                            114 => ends.extend([(49, point.x, y + 10), (28, point.x, y + 10)]),
                            61 | 77 => ends.extend([
                                (40, point.x, y + 6),
                                (if self.kind == 61 { 27 } else { 30 }, point.x + 3, y + 10),
                                (if self.kind == 61 { 15 } else { 14 }, point.x, y),
                                (0, point.x, y),
                            ]),
                            _ => unreachable!(),
                        }
                    } else if f < point.life {
                        point.x += point.vx;
                        if matches!(self.kind, 11 | 86 | 114) && cres::random_int(2) == 0 {
                            self.sub.push(Diem {
                                x: point.x - point.vx,
                                y: point.y + point.vy * (f - 1) / 1000,
                                ..Default::default()
                            });
                        }
                    }
                }
                for point in &mut self.sub {
                    point.age += 1;
                }
                self.sub.retain(|point| point.age / 2 <= 3);
                self.stopped = self.points.iter().all(|point| f >= point.life);
            }
            20 => {
                for point in &mut self.points {
                    point.age += 1;
                    if point.mode == 0 {
                        point.x += point.vx;
                        point.y += point.vy;
                        if point.age >= point.life {
                            point.mode = 1;
                            point.age = 0;
                            if !self.low_graphic && cres::random_int(4) == 0 {
                                ends.push((24, point.x, point.y));
                            }
                        }
                    }
                }
                self.points.retain(|point| point.mode == 0 || point.age < 2);
                if f < self.life {
                    if !self.low_graphic || self.game_tick % 2 == 0 {
                        self.arrow_rain();
                    }
                } else {
                    self.stopped = self.points.is_empty();
                }
            }
            27 => {
                for point in &mut self.points {
                    point.age += 1;
                }
                self.points.retain(|point| point.age < 3);
                if f < self.life {
                    if f == 0 {
                        ends.push((6, self.x, self.y));
                    }
                    self.points.push(Diem {
                        x: self.x,
                        y: self.y - 10,
                        ..Default::default()
                    });
                } else {
                    if f == self.life {
                        self.moves.push(BuocLuot {
                            actor: (self.caster.id, self.caster.category),
                            from: (self.caster.x, self.caster.y),
                            to: self.dash_to,
                        });
                    }
                    self.stopped = self.points.is_empty();
                }
                if f == self.life / 2 {
                    let (x, y) = center(self.to);
                    ends.push((5, x, y));
                }
                self.x += self.vx;
                self.y += self.vy;
            }
            34 => {
                for point in &mut self.points {
                    point.x += point.vx;
                    point.y += point.vy;
                    point.age += 1;
                }
                self.points.retain(|point| point.age < 3);
                if f == 3 {
                    self.blade_pass(180);
                }
                if f == 6 {
                    self.target_index += 1;
                    if let Some(target) = self.targets.get(self.target_index) {
                        self.to = *target;
                        self.f = 0;
                        self.blade_pass(0);
                    } else {
                        self.f = 56;
                    }
                }
                self.stopped = self.f >= self.life && self.points.is_empty();
            }
            40 => {
                let (tx, ty) = center(self.to);
                if f <= 4 && (self.to.x != self.dash_to.0 || ty != self.dash_to.1) {
                    self.dash_to = (tx, ty);
                    for point in &mut self.points {
                        point.x = tx * 1000;
                        point.y = ty * 1000;
                        point.angle = (point.angle + 5).rem_euclid(360);
                        point.vx = cres::sin_deg(point.angle) * 32;
                        point.vy = cres::cos_deg(point.angle) * 32;
                        point.frame = super::set_bullet_sector(-point.vx, -point.vy) as i32;
                    }
                } else if f > 4 {
                    for point in &mut self.points {
                        if f % 3 == 0 {
                            point.vx /= 2;
                            point.vy /= 2;
                        }
                    }
                    if f > 7 && !self.points.is_empty() {
                        self.points.clear();
                        ends.push((6, tx, ty));
                    }
                }
                for point in &mut self.sub {
                    point.x += point.vx;
                    point.y += point.vy;
                    point.age += 1;
                }
                self.stopped = f > 16;
            }
            42 | 43 => {
                if self.kind == 42 && f == 0 {
                    self.spawn(43, vec![self.caster]);
                }
                if self.kind == 42 && f == self.life / 2 {
                    ends.push((21, self.x, self.y));
                }
                if self.kind == 43 || f < self.life / 2 {
                    for point in &mut self.points {
                        if cres::random_int(3) == 0 {
                            point.mode ^= 1;
                            if point.mode == 1 {
                                point.frame = cres::random_int(4);
                            }
                        }
                    }
                }
                self.stopped = f >= self.life;
            }
            55 => {
                for ray in &mut self.rays {
                    ray.x0 += ray.vx;
                    ray.x1 += ray.vx;
                    ray.y0 += ray.vy;
                    ray.y1 += ray.vy;
                    ray.age += 1;
                }
                self.rays.retain(|ray| ray.age <= ray.life);
                if f < self.life {
                    let (tx, ty) = center(self.to);
                    for _ in 0..cres::random_range(2, 4) {
                        let length = cres::random_range(10, 24);
                        let offset = cres::random_am_0(15);
                        let velocity = cres::random_am(6, 12);
                        let spread = cres::random_am_0(self.to.height / 2 + 10);
                        let (x0, y0, x1, y1, vx, vy) = if matches!(self.caster.direction, 2 | 3) {
                            (
                                tx + offset,
                                ty + spread,
                                tx + offset + if offset > 0 { length } else { -length },
                                ty + spread,
                                velocity,
                                0,
                            )
                        } else {
                            (
                                tx + spread,
                                ty + offset,
                                tx + spread,
                                ty + offset + if offset > 0 { length } else { -length },
                                0,
                                velocity,
                            )
                        };
                        self.rays.push(TiaSang {
                            x0,
                            y0,
                            x1,
                            y1,
                            vx,
                            vy,
                            age: 0,
                            life: cres::random_range(2, 5),
                            color: [-7, -462656, -1][cres::random_int(3) as usize],
                            double: cres::random_int(5) == 0,
                        });
                    }
                } else {
                    self.stopped = self.rays.is_empty();
                }
            }
            65 | 66 => {
                for target in self.targets.clone() {
                    self.spawn(if self.kind == 65 { 88 } else { 10 }, vec![target]);
                    if self.kind == 66 {
                        ends.push((0, target.x, target.y + 5));
                    }
                }
                self.stopped = true;
            }
            88 | 89 | 92 => {
                for point in &mut self.points {
                    point.age += 1;
                }
                self.points.retain(|point| point.age / 2 <= 3);
                let (tx, ty) = center(self.to);
                let (mut dx, mut dy) = (tx - self.x, ty - self.y);
                self.phase = self.phase.rem_euclid(360);
                if f < self.life {
                    self.points.push(Diem {
                        x: self.x,
                        y: self.y,
                        age: 1,
                        ..Default::default()
                    });
                }
                if f < self.life && (dx.abs() >= 16 || dy.abs() >= 16) {
                    let target_angle = cres::angle(dx, dy);
                    let delta = target_angle - self.phase;
                    if delta.abs() < 90 || dx * dx + dy * dy > 4096 {
                        self.phase = if delta.abs() < 15 {
                            target_angle
                        } else if (delta < 0 || delta >= 180) && delta >= -180 {
                            (self.phase - 15).rem_euclid(360)
                        } else {
                            (self.phase + 15).rem_euclid(360)
                        };
                    }
                    if self.vx < 8192 {
                        self.vx += 3096;
                    }
                    dx += self.vx * cres::cos_deg(self.phase) >> 10;
                    dy += self.vx * cres::sin_deg(self.phase) >> 10;
                    self.x += dx >> 10;
                    self.y += dy >> 10;
                } else {
                    if f < self.life {
                        self.f = self.life;
                    }
                    if self.kind == 88 && self.f == self.life {
                        ends.extend([(36, self.x, self.y - 15), (14, self.x, self.y - 15)]);
                    }
                    self.stopped = self.f > self.life && self.points.is_empty();
                }
            }
            72 | 73 => {
                for point in &mut self.sub { point.age += 1; }
                self.sub.retain(|p| p.age / 2 <= 3);
                for point in &mut self.points {
                    point.age += 1; point.x += point.vx; point.y += point.vy;
                    if point.age >= point.life { ends.push((12, point.x, point.y + 10)); }
                    else if self.kind == 73 && point.age > 1 {
                        self.sub.push(Diem { x: point.x - point.vx, y: point.y - point.vy, ..Default::default() });
                    }
                }
                self.points.retain(|p| p.age < p.life);
                if self.kind == 73 && f < self.life && f % 4 == 0 && self.target_index < self.targets.len() {
                    let target = self.targets[self.target_index]; self.target_index += 1;
                    let (tx, ty) = center(target);
                    let (vx, vy, life) = speed(tx - self.x, ty - self.y, 20);
                    self.points.push(Diem { x: self.x, y: self.y, vx, vy, life,
                        frame: super::set_bullet_sector(tx - self.x, ty - self.y) as i32, ..Default::default() });
                    let (dx, dy) = if (tx - self.caster.x).abs() > (ty - self.caster.y).abs() {
                        (20 * (tx - self.caster.x).signum(), 0) } else { (0, 20 * (ty - self.caster.y).signum()) };
                    ends.push((13, self.x + dx, self.y + dy));
                    self.f = 0;
                }
                self.stopped = self.f >= self.life && self.points.is_empty() && self.sub.is_empty();
            }
            93 => {
                let (tx, ty) = center(self.to);
                for p in &mut self.points {
                    let (mut dx, mut dy) = (tx - p.x, ty - p.y);
                    self.target_index += 1;
                    if (dx.abs() < 16 && dy.abs() < 16) || self.target_index > self.life as usize {
                        self.stopped = true; ends.push((45, tx, self.to.y - 20)); break;
                    }
                    let angle = cres::angle(dx, dy); let delta = angle - self.phase;
                    if delta.abs() < 90 || i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy) > 4096 {
                        self.phase = if delta.abs() < 15 { angle } else if (delta < 0 || delta >= 180) && delta >= -180 {
                            (self.phase - 15).rem_euclid(360) } else { (self.phase + 15).rem_euclid(360) };
                    }
                    if self.vx < 8192 { self.vx += 2048; }
                    dx += self.vx * cres::cos_deg(self.phase) >> 10;
                    dy += self.vx * cres::sin_deg(self.phase) >> 10;
                    p.x += dx >> 10; p.y += dy >> 10; p.age += 1;
                    if f % 2 == 0 { ends.extend([(9, p.x, p.y), (46, p.x, p.y - 2)]); }
                }
                self.stopped |= f >= self.life;
            }
            124 => {
                if f == 0 { ends.extend([(14, self.x, self.y), (14, self.x + 24, self.y), (14, self.x - 24, self.y)]); }
                self.x += self.vx; self.y += self.vy;
                if self.vy <= 5 { self.vy += 1; }
                if self.y + self.vy > self.dash_to.1 {
                    self.stopped = true;
                    const PX: [[i32;16];2] = [[4,11,11,15,10,7,5,6,4,3,11,13,13,13,12,15],[14,14,16,15,18,20,22,22,23,21,9,11,9,10,9,9]];
                    const PY: [[i32;16];2] = [[11,9,11,11,13,14,13,14,11,13,15,14,13,13,12,15],[9,12,12,14,14,15,13,11,13,14,9,11,9,10,9,9]];
                    for i in 0..16 {
                        let x = 24 * PX[self.phase as usize][i] + cres::random_range(10, 100);
                        let y = 24 * PY[self.phase as usize][i] + cres::random_range(10, 100);
                        ends.extend([(36, x, y), (9, x, y)]);
                    }
                }
            }
            90 | 91 | 115 | 14 | 81 => {
                for point in &mut self.points {
                    if matches!(self.kind, 90 | 91) {
                        if f < self.life {
                            point.x += point.vx;
                            point.y += point.vy;
                        }
                        if f >= self.life || point.blocked {
                            if self.kind == 90 {
                                ends.extend([(10, point.x / 1000, point.y / 1000),
                                    (15, point.x / 1000, point.y / 1000 + self.to.height / 4)]);
                            } else { ends.push((44, point.x / 1000, point.y / 1000)); }
                            point.mode = -1;
                        }
                    } else if point.age == 0 {
                        if f < self.life {
                            point.x += point.vx;
                            point.y += point.vy;
                        }
                        if f >= self.life || point.blocked {
                            point.age = 1;
                        }
                    } else {
                        point.age += 1;
                    }
                }
                self.points.retain(|point| {
                    point.mode != -1
                        && (matches!(self.kind, 90 | 91) || (point.age - 1) / 2 < super::ARR_INFO_EFF[42].2)
                });
                self.stopped = self.points.is_empty();
            }
            _ => unreachable!(),
        }
        ends
    }

    pub fn paint(&self, g: &mut DoHoa, frames: &HashMap<i32, Option<KhungAnh>>) {
        if self.f < 0 || self.stopped {
            return;
        }
        let f = self.f;
        let c = HCENTER | VCENTER;
        let render = |g: &mut DoHoa, image, index, x, y, trans, anchor| {
            draw(g, frames, image, index, x, y, trans, anchor)
        };
        if self.end_kind {
            if matches!(self.kind, 21 | 27 | 30) {
                for point in &self.points {
                    render(
                        g,
                        self.images[0],
                        if self.kind == 21 && f >= self.life / 3 * 2 && point.frame == 0 {
                            3
                        } else {
                            point.frame
                        },
                        point.x,
                        point.y,
                        0,
                        c,
                    );
                }
            } else if self.kind != 49 {
                let index = if matches!(self.kind, 40 | 46) {
                    if f > self.life - 5 {
                        (self.life - 1 - f) / 2
                    } else {
                        2
                    }
                } else if self.kind == 47 {
                    ((self.life - f).max(0) / 25).min(2)
                } else {
                    f
                };
                render(g, self.images[0], index, self.x, self.y, 0, c);
            }
            return;
        }
        match self.kind {
            0 | 41 => render(g, self.images[0], cycle(frames, self.images[0], f / 2), self.x, self.y, 0, c),
            6 => {
                if self.game_tick % 2 == 0 {
                    for ray in &self.rays {
                        g.set_color(ray.color);
                        g.fill_triangle(self.x, self.y, ray.x0 / 1000, ray.y0 / 1000, ray.x1 / 1000, ray.y1 / 1000);
                    }
                }
            }
            67 => {
                draw(g, frames, 21, f / 2, self.dash_to.0, self.dash_to.1, 0, c);
                if f < self.life { render(g, 6, cycle(frames, 6, f), self.x, self.y, 0, c); }
            }
            50 => {
                if f < 3 {
                    let (trans, anchor) = [(5, 17), (6, 33), (2, 10), (0, 6)][self.phase as usize];
                    draw(g, frames, self.images[0], cycle(frames, self.images[0], f), self.x, self.y, trans, anchor);
                }
            }
            12 => {
                let axis = if self.phase == 0 { (0, 1) } else { (1, 0) };
                let count = ((self.points.len() as i32 / self.life + 2) * f).max(0) as usize;
                for pair in self.points[..self.points.len().min(count)].windows(2) {
                    for offset in [-1, 1, 2] {
                        if f <= self.life - if offset == 2 { 2 } else { 1 } {
                            g.set_color(0);
                            g.draw_line(pair[0].x / 1000 + axis.0 * offset, pair[0].y / 1000 + axis.1 * offset,
                                pair[1].x / 1000 + axis.0 * offset, pair[1].y / 1000 + axis.1 * offset, false);
                        }
                    }
                    g.set_color(-12636649);
                    g.draw_line(pair[0].x / 1000, pair[0].y / 1000, pair[1].x / 1000, pair[1].y / 1000, false);
                }
                if f <= self.life - 2 {
                    let count = ((self.sub.len() as i32 / self.life + 2) * f).max(0) as usize;
                    g.set_color(0);
                    for pair in self.sub[..self.sub.len().min(count)].windows(2).filter(|p| p[0].x != -1 && p[1].x != -1) {
                        for offset in [0, 1] {
                            g.draw_line(pair[0].x / 1000 + axis.0 * offset, pair[0].y / 1000 + axis.1 * offset,
                                pair[1].x / 1000 + axis.0 * offset, pair[1].y / 1000 + axis.1 * offset, false);
                        }
                    }
                }
            }
            10 | 82 | 111 => {
                if f % 5 < 2 || f % 5 == 3 {
                    let outer = if self.kind == 111 { 16514254 } else { -985352 };
                    let inner = if self.kind == 111 { 16514254 } else { -5708810 };
                    for pair in self.points.windows(2) {
                        let (a, b) = (&pair[0], &pair[1]);
                        g.set_color(outer);
                        for dy in [-1, 1, 2] {
                            g.draw_line(
                                a.x / 1000,
                                a.y / 1000 + dy,
                                b.x / 1000,
                                b.y / 1000 + dy,
                                false,
                            );
                        }
                        g.set_color(inner);
                        g.draw_line(a.x / 1000, a.y / 1000, b.x / 1000, b.y / 1000, false);
                    }
                    g.set_color(outer);
                    for pair in self
                        .sub
                        .windows(2)
                        .filter(|pair| pair[0].x != -1 && pair[1].x != -1)
                    {
                        for dy in [0, 1] {
                            g.draw_line(
                                pair[0].x / 1000,
                                pair[0].y / 1000 + dy,
                                pair[1].x / 1000,
                                pair[1].y / 1000 + dy,
                                false,
                            );
                        }
                    }
                }
            }
            11 | 86 | 114 | 61 | 77 => {
                for point in &self.sub {
                    if point.age / 2 <= 3 {
                        render(g, self.images[1], point.age / 2, point.x, point.y, 0, c);
                    }
                }
                for point in self.points.iter().filter(|point| f < point.life) {
                    let y = point.y + point.vy * f / 1000;
                    if matches!(self.kind, 61 | 77) {
                        for child in &point.children {
                            render(
                                g,
                                self.images[if child.mode == 1 { 2 } else { 1 }],
                                if child.mode == 1 { 0 } else { child.frame },
                                child.x,
                                child.y + point.vy * f / 1000,
                                0,
                                c,
                            );
                        }
                    } else {
                        render(
                            g,
                            self.images[2],
                            (f + point.x).rem_euclid(2),
                            point.x - 10,
                            y - 13,
                            0,
                            c,
                        );
                    }
                    render(g, self.images[0], point.frame, point.x, y, 0, c);
                }
            }
            20 => {
                for point in &self.points {
                    if point.mode == 0 {
                        g.set_color(-5324012);
                        for dx in [5, 6] {
                            g.draw_line(point.x, point.y, point.x + dx, point.y + 8, false);
                        }
                    } else if point.age < 2 {
                        render(g, 91, point.age, point.x, point.y - point.vy / 2, 0, 0);
                    }
                }
            }
            27 => {
                for point in &self.points {
                    render(g, 50, cycle(frames, 50, point.age), point.x, point.y, 0, c);
                }
            }
            34 => {
                for point in &self.points {
                    render(
                        g,
                        33,
                        cycle(frames, 33, point.age),
                        point.x,
                        point.y,
                        if point.vx < 0 { 2 } else { 0 },
                        c,
                    );
                    if point.age % 3 != 2 {
                        let (x, y) = center(self.to);
                        render(g, 18, cycle(frames, 18, point.age), x, y, 0, c);
                    }
                }
            }
            40 => {
                for point in &self.points {
                    bullet(
                        g,
                        frames,
                        if f / 2 % 2 == 0 { 15 } else { 26 },
                        point.frame,
                        f,
                        (point.x + point.vx) / 1000,
                        (point.y + point.vy) / 1000,
                    );
                }
                for point in &self.sub {
                    render(
                        g,
                        17,
                        cycle(frames, 17, f),
                        point.x / 1000,
                        point.y / 1000,
                        0,
                        c,
                    );
                }
            }
            42 | 43 => {
                render(
                    g,
                    self.images[0],
                    cycle(
                        frames,
                        self.images[0],
                        f / if self.kind == 42 { 4 } else { 2 },
                    ),
                    self.x,
                    self.y - if self.kind == 43 { 10 } else { 0 },
                    0,
                    c,
                );
                if self.kind == 43 || f < self.life / 2 {
                    for point in &self.points {
                        g.set_color(if point.frame == 1 { -7309104 } else { -1 });
                        if point.mode == 1 {
                            g.draw_line(
                                self.x + point.x,
                                self.y + point.y,
                                self.x + point.x,
                                self.y + point.y - point.life,
                                false,
                            );
                        }
                        if point.frame == 2 {
                            g.set_color(-7309104);
                            g.draw_line(
                                self.x + point.x + 1,
                                self.y + point.y,
                                self.x + point.x + 1,
                                self.y + point.y - point.life,
                                false,
                            );
                        }
                    }
                } else {
                    render(
                        g,
                        67,
                        0,
                        self.x,
                        self.y - 50 - (f - self.life / 2) * 2,
                        0,
                        c,
                    );
                }
            }
            55 => {
                let (x, y) = center(self.to);
                if f < 6 {
                    render(g, 51, f / 2, x, y, 0, c);
                }
                for ray in &self.rays {
                    g.set_color(ray.color);
                    g.draw_line(ray.x0, ray.y0, ray.x1, ray.y1, false);
                    if ray.double {
                        g.draw_line(ray.x0 + 1, ray.y0, ray.x1 + 1, ray.y1, false);
                    }
                }
            }
            88 | 89 | 92 => {
                for point in &self.points {
                    render(
                        g,
                        self.images[1],
                        cycle(frames, self.images[1], point.age / 2),
                        point.x,
                        point.y,
                        0,
                        c,
                    );
                }
                if f < self.life {
                    bullet(
                        g,
                        frames,
                        self.images[0],
                        super::set_bullet_sector(
                            cres::cos_deg(self.phase),
                            cres::sin_deg(self.phase),
                        ) as i32,
                        f,
                        self.x,
                        self.y,
                    );
                }
            }
            72 | 73 => {
                if self.kind == 72 && f < self.life { render(g, 37, cycle(frames, 37, f / 2), self.x, self.y, 0, c); }
                for p in &self.sub { render(g, 38, cycle(frames, 38, p.age / 2), p.x, p.y, 0, c); }
                for p in &self.points { if self.kind == 72 || p.age > 0 {
                    bullet(g, frames, self.images[0], p.frame, f, p.x, p.y);
                } }
            }
            93 => {
                if f < 6 { render(g, 107, f / 2, self.x, self.y + self.caster.height / 2, 0, HCENTER | crate::clib::m_graphics::BOTTOM); }
                let index = if f < 3 { f } else if f > self.life - 3 { self.life - f } else { cres::random_range(2, 4) };
                for p in &self.points { render(g, 63, index, p.x, p.y, 0, HCENTER | crate::clib::m_graphics::BOTTOM); }
            }
            124 => render(g, 162, cycle(frames, 162, f / 2), self.x, self.y, 0, c),
            90 | 91 => {
                for point in &self.points {
                    bullet(
                        g,
                        frames,
                        self.images[0],
                        point.frame,
                        f,
                        point.x / 1000,
                        point.y / 1000,
                    );
                }
            }
            14 | 81 | 115 => {
                for point in &self.points {
                    let image = if point.age == 0 { self.images[0] } else { 42 };
                    render(
                        g,
                        image,
                        cycle(
                            frames,
                            image,
                            if point.age == 0 {
                                f
                            } else {
                                (point.age - 1) / 2
                            },
                        ),
                        point.x / 1000,
                        point.y / 1000 - if point.age == 0 { 0 } else { 4 + point.age },
                        0,
                        c,
                    );
                }
            }
            65 | 66 => {}
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_rain_tracks_live_targets_and_stops_emitting_for_removed_actors() {
        let caster = DoiTuongGame::new_player(1, 0, "", 40, 160);
        let mut target = DoiTuongGame::new_player(2, 0, "", 100, 200);
        let mut rain = KyNangMoRong::attack(20, (&caster).into(), &[(&target).into()],
            (300, 300), (0, 0), false).unwrap();
        target.x = 220;
        rain.refresh_actors(&caster, &[target.clone()]);
        let in_flight = rain.points.len();
        rain.update();
        assert!(rain.points.len() > in_flight);
        assert!(rain.points[in_flight..].iter().all(|arrow|
            (target.x - 85..=target.x - 55).contains(&arrow.x)),
            "new arrows must originate relative to the live target");
        target.is_remove = true;
        rain.refresh_actors(&caster, &[target.clone()]);
        assert_eq!(rain.missing_rain_targets, [(2, 0)]);
        let in_flight = rain.points.len();
        rain.update();
        assert!(rain.points.len() <= in_flight, "no new arrows at a removed target");
        assert!(!rain.points.is_empty(), "existing arrows finish their flight");
        target.is_remove = false;
        target.x = 300;
        rain.refresh_actors(&caster, &[target]);
        assert!(rain.missing_rain_targets.is_empty());
        let in_flight = rain.points.len();
        rain.update();
        assert!(rain.points[in_flight..].iter().all(|arrow| (215..=245).contains(&arrow.x)));
        assert!(rain.points.len() > in_flight, "resume emission if the target returns to view");
    }

    fn actor(id: i32, x: i32, y: i32) -> AnhNhanVat {
        AnhNhanVat {
            id,
            category: 0,
            x,
            y,
            height: 48,
            ysai: 0,
            direction: 3,
            clazz: 1,
        }
    }

    #[test]
    fn falling_ice_impacts_each_target_at_its_own_java_arrival_tick() {
        let caster = actor(1, 40, 160);
        let targets = [actor(2, 120, 88), actor(3, 180, 220)];
        let mut effect =
            KyNangMoRong::attack(61, caster, &targets, (300, 300), (0, 0), false).unwrap();
        assert_eq!(effect.images, [71, 5, 92]);
        let mut impacts = Vec::new();
        for tick in 0..=11 {
            for event in effect.update() {
                if event.0 == 27 {
                    impacts.push((tick, event.1, event.2));
                }
            }
        }
        assert_eq!(impacts, [(4, 123, 98), (10, 183, 230)]);
        assert!(effect.stopped);
    }

    #[test]
    fn dual_blade_passes_visit_all_targets_and_release_invisibility() {
        let caster = actor(1, 40, 160);
        let targets = [actor(2, 120, 160), actor(3, 180, 160)];
        let owner = DoiTuongGame::new_player(1, 0, "", 40, 160);
        let mut effect =
            KyNangMoRong::attack(34, caster, &targets, (300, 300), (0, 0), false).unwrap();
        assert!(effect.hides_actor(&owner));
        for _ in 0..7 {
            effect.update();
        }
        assert_eq!(effect.to.id, 3, "second target gets its own pair of passes");
        assert!(effect.hides_actor(&owner));
        for _ in 0..6 {
            effect.update();
        }
        assert!(!effect.hides_actor(&owner));
        effect.update();
        assert!(effect.stopped);
        assert!(
            effect.take_moves().is_empty(),
            "multi-pass skill returns to its source rather than moving the actor"
        );
    }

    #[test]
    fn dash_respects_collision_and_a_new_manual_move_cancels_its_pending_move() {
        let caster = actor(1, 72, 96);
        let mut effect =
            KyNangMoRong::attack(27, caster, &[actor(2, 140, 96)], (300, 300), (0, 0), false)
                .unwrap();
        let mut map = BanDo::new(300, 300);
        map.map_w = 20;
        map.map_h = 20;
        map.max_w_map = 480;
        map.max_h_map = 480;
        map.map_type = vec![0; 400];
        for row in 0..20 {
            map.map_type[row * 20 + 6] = 1;
        }
        effect.prepare_world(&map);
        assert_ne!(map.get_tile(effect.dash_to.0, effect.dash_to.1), 1);
        let mut owner = DoiTuongGame::new_player(1, 0, "", 100, 96);
        owner.hp = 100;
        effect.refresh_actors(&owner, &[]);
        effect.update();
        assert!(effect.stopped && effect.take_moves().is_empty());
    }

    #[test]
    fn level_up_tracks_feet_and_emits_its_second_phase_once() {
        let caster = actor(1, 90, 150);
        let mut effect =
            KyNangMoRong::attack(42, caster, &[caster], (300, 300), (0, 0), false).unwrap();
        assert_eq!(
            (effect.x, effect.y, effect.images, effect.life),
            (90, 150, [65, 67, 0], 23)
        );
        let mut sparks = Vec::new();
        let mut children = Vec::new();
        for _ in 0..24 {
            sparks.extend(effect.update());
            children.extend(effect.take_spawns());
        }
        assert_eq!(sparks, [(21, 90, 150)]);
        assert_eq!(
            children.iter().map(|child| child.kind).collect::<Vec<_>>(),
            [43]
        );
        assert!(effect.is_ground() && effect.stopped);
    }

    #[test]
    fn finishing_pose_and_binding_residue_follow_java_without_mutating_the_actor() {
        use crate::clib::m_image::Anh;
        let mut owner = DoiTuongGame::new_player(1, 0, "", 40, 160);
        owner.hp = 100;
        let mut blade = KyNangMoRong::attack(
            34,
            (&owner).into(),
            &[actor(2, 150, 160)],
            (300, 300),
            (0, 0),
            false,
        )
        .unwrap();
        blade.f = 56;
        assert_eq!(
            blade.finishing_pose(&owner),
            Some((owner.direction ^ 1, true))
        );
        assert_eq!(
            (owner.frame, owner.weapon_frame, owner.is_tan_hinh),
            (0, 0, false)
        );
        owner.action = 1;
        assert!(
            blade.finishing_pose(&owner).is_none(),
            "manual movement overrides a finishing pose"
        );
        let frames = [(
            86,
            Some(KhungAnh::from_image(
                Some(Anh {
                    width: 1,
                    height: 3,
                    pixels: vec![0xffff0000, 0xff00ff00, 0xff0000ff],
                }),
                1,
                1,
            )),
        )]
        .into();
        let mut residue = KyNangMoRong::end(47, 25, 25, false).unwrap();
        for (tick, color) in [
            (0, 0x0000ff),
            (1, 0x00ff00),
            (25, 0x00ff00),
            (26, 0xff0000),
            (49, 0xff0000),
        ] {
            residue.f = tick;
            let mut image = DoHoa::new(50, 50);
            residue.paint(&mut image, &frames);
            assert_eq!(
                image.buffer[25 * 50 + 25],
                color,
                "native residue decay at tick {tick}"
            );
        }
        residue.update();
        assert!(residue.stopped);
    }

    #[test]
    fn low_graphics_reduces_rain_cadence_and_ground_residue() {
        let caster = actor(1, 40, 160);
        let mut rain =
            KyNangMoRong::attack(20, caster, &[actor(2, 150, 260)], (300, 300), (0, 0), true)
                .unwrap();
        let initial = rain.points.len();
        assert!((1..=2).contains(&initial));
        rain.set_environment((0, 0), true, 1);
        assert!(rain.update().is_empty());
        assert_eq!(
            rain.points.len(),
            initial,
            "skip alternate game ticks as Java does"
        );
        rain.set_environment((0, 0), true, 2);
        rain.update();
        assert!((initial + 1..=initial + 2).contains(&rain.points.len()));
        for tick in 3..60 {
            rain.set_environment((0, 0), true, tick);
            assert!(
                rain.update().iter().all(|event| event.0 != 24),
                "low graphics disables rain impact particles"
            );
        }
        assert!(rain.stopped);
        assert_eq!(KyNangMoRong::end(40, 25, 25, true).unwrap().life, 20);
    }

    #[test]
    fn rocket_keeps_its_original_trail_until_it_fades_after_impact() {
        let caster = actor(1, 100, 100);
        let mut effect =
            KyNangMoRong::attack(88, caster, &[actor(2, 100, 100)], (300, 300), (0, 0), false)
                .unwrap();
        assert_eq!(effect.update(), [(36, 100, 61), (14, 100, 61)]);
        assert!(!effect.stopped && !effect.points.is_empty());
        for _ in 0..8 {
            assert!(effect.update().is_empty());
        }
        assert!(effect.stopped && effect.points.is_empty());
    }

    #[test]
    fn new_attack_families_finish_without_leaking_or_emitting_generic_fallbacks() {
        let caster = actor(1, 40, 160);
        for kind in [
            0, 6, 10, 11, 12, 20, 27, 34, 40, 41, 42, 43, 50, 55, 61, 65, 66, 67, 77, 82, 86, 88, 89, 90, 91, 92, 111, 114, 115,
        ] {
            let mut effect = KyNangMoRong::attack(
                kind,
                caster,
                &[actor(2, 180, 180)],
                (300, 300),
                (0, 0),
                false,
            )
            .unwrap();
            let mut ended = false;
            for _ in 0..250 {
                effect.prepare_world(&BanDo::new(300, 300));
                effect.update();
                if effect.stopped {
                    ended = true;
                    break;
                }
            }
            assert!(ended, "effect {kind} must have a finite native timeline");
        }
        for target in [
            actor(2, 40, 40),
            actor(2, 40, 250),
            actor(2, 250, 40),
            actor(2, 250, 250),
        ] {
            let effect = KyNangMoRong::attack(
                111,
                actor(1, 150, 150),
                &[target],
                (300, 300),
                (0, 0),
                false,
            )
            .unwrap();
            assert_eq!(
                effect.images, [0; 3],
                "lightning is segmented geometry, not a rocket sprite"
            );
            assert!(effect.points.len() >= 2);
        }
    }
}
