//! Server-owned status lifetimes with v403 EffectSkill presentation.
use super::HinhBuff;
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER, VCENTER};
use crate::game_objects::main_object::{DoiTuongGame, CAT_MONSTER};
use crate::model::{cres, frame_image::KhungAnh};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct TiaHuongTam {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    vx: i32,
    vy: i32,
    age: i32,
    double: bool,
    color: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::m_image::Anh;

    fn color_frames(id: i32, colors: &[u32]) -> (i32, Option<KhungAnh>) {
        (
            id,
            Some(KhungAnh::from_image(
                Some(Anh {
                    width: 1,
                    height: colors.len() as i32,
                    pixels: colors.iter().map(|color| 0xff000000 | color).collect(),
                }),
                1,
                1,
            )),
        )
    }

    #[test]
    fn sleep_uses_native_two_frame_icon_after_delay_and_follows_mount_height() {
        let mut status = TrangThaiMayChu::new(6, 0, 0);
        let mut actor = DoiTuongGame::new_player(1, 0, "", 50, 80);
        actor.type_mount = 1;
        actor.dy_mount = 10;
        status.refresh(&actor);
        let frames = [color_frames(142, &[0xff0000, 0x00ff00])].into();
        for tick in 1..=10 {
            status.update(tick);
            let mut frame = DoHoa::new(100, 100);
            status.paint(&mut frame, &frames);
            assert!(
                frame.buffer.iter().all(|&color| color == 0),
                "sleep delay tick {tick}"
            );
        }
        status.update(11);
        let mut frame = DoHoa::new(100, 100);
        status.paint(&mut frame, &frames);
        assert_eq!(
            frame.buffer[52 * 100 + 42],
            0x00ff00,
            "native bottom anchor includes mount lift"
        );
        assert_eq!(
            frame.buffer.iter().filter(|&&color| color != 0).count(),
            1,
            "no invented orbiting crosses"
        );
        assert_eq!(status.auto_image(), None);
    }

    #[test]
    fn stun_and_binding_keep_their_java_frame_holds_and_feet_anchors() {
        let actor = DoiTuongGame::new_player(1, 0, "", 50, 80);
        let frames = [
            color_frames(143, &[0xff0000, 0x00ff00, 0x0000ff]),
            color_frames(127, &[0xff0000, 0x00ff00, 0x0000ff, 0xffffff]),
        ]
        .into();
        for (kind, x, y) in [(7, 50, 37), (4, 52, 87)] {
            let mut status = TrangThaiMayChu::new(kind, 0, 0);
            status.refresh(&actor);
            for age in 0..=24 {
                let mut frame = DoHoa::new(100, 100);
                status.paint(&mut frame, &frames);
                let phase = if kind == 7 {
                    age % 9 / 3
                } else {
                    (if age < 12 { age } else { 6 + (age - 12) % 6 }) / 3
                };
                assert_eq!(
                    frame.buffer[y * 100 + x],
                    [0xff0000, 0x00ff00, 0x0000ff, 0xffffff][phase as usize],
                    "kind {kind}, age {age}"
                );
                status.update(age);
            }
        }
    }

    #[test]
    fn freezing_is_original_auto_data_and_charging_has_native_inward_lines() {
        let actor = DoiTuongGame::new_player(1, 0, "", 50, 80);
        let mut freeze = TrangThaiMayChu::new(5, 0, 0);
        freeze.refresh(&actor);
        assert_eq!(freeze.auto_image(), Some(51));
        let mut frame = DoHoa::new(100, 100);
        freeze.paint(&mut frame, &HashMap::new());
        assert!(
            frame.buffer.iter().all(|&pixel| pixel == 0),
            "no unrelated g11 explosion on frozen actor"
        );
        let mut charge = TrangThaiMayChu::new(8, 0, 0);
        charge.refresh(&actor);
        charge.update(1);
        assert_eq!(charge.lines.len(), 8);
        charge.paint(&mut frame, &HashMap::new());
        assert!(frame.buffer.iter().any(|&pixel| pixel != 0));
        let first = charge.lines[0].clone();
        charge.update(2);
        assert_eq!(charge.lines[0].x0, first.x0 + first.vx);
        assert_eq!(charge.lines[0].y0, first.y0 + first.vy);
    }
}

#[derive(Clone, Debug)]
pub(super) struct TrangThaiMayChu {
    pub kind: i8,
    pub age: i32,
    x: i32,
    y: i32,
    height: i32,
    mount: i32,
    monster: bool,
    visible: bool,
    stars: HinhBuff,
    lines: Vec<TiaHuongTam>,
    radii: [i32; 12],
    angles: [i32; 12],
    radius_step: i32,
}

impl TrangThaiMayChu {
    pub fn new(kind: i8, x: i32, y: i32) -> Self {
        Self {
            kind,
            age: 0,
            x,
            y,
            height: 0,
            mount: 0,
            monster: false,
            visible: true,
            stars: HinhBuff::new(9, 0),
            lines: Vec::new(),
            radii: [40; 12],
            angles: [0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330],
            radius_step: 72,
        }
    }

    pub fn images(&self) -> &'static [i32] {
        match self.kind {
            2 => &[11],
            4 => &[127, 86],
            6 => &[142],
            7 => &[143],
            9 => &[27],
            _ => &[],
        }
    }

    pub fn refresh(&mut self, actor: &DoiTuongGame) {
        self.x = actor.x;
        self.y = actor.y;
        self.height = actor.h_one;
        self.mount = if actor.type_mount >= 0 {
            actor.dy_mount
        } else {
            0
        };
        self.monster = actor.type_object == CAT_MONSTER;
        self.visible = !actor.is_tan_hinh && !actor.is_die && actor.hp > 0;
    }

    pub fn auto_image(&self) -> Option<i16> {
        (self.kind == 5).then_some(51)
    }
    pub fn set_skill_hidden(&mut self, hidden: bool) {
        self.visible &= !hidden;
    }
    pub fn position(&self) -> (i32, i32) {
        (self.x, self.y)
    }

    pub fn update(&mut self, tick: i32) -> Vec<(i32, i32, i32)> {
        self.age += 1;
        if self.kind == 1 {
            self.stars.update_with_spark_count(tick, self.x, self.y, 3);
        }
        if self.kind == 8 {
            for line in &mut self.lines {
                line.x0 += line.vx;
                line.x1 += line.vx;
                line.y0 += line.vy;
                line.y1 += line.vy;
                line.age += 1;
            }
            self.lines.retain(|line| line.age < 5);
            let colors = if cres::random_int(2) == 0 {
                [-466912, -479160, -1]
            } else {
                [-9732096, -4133256, -1]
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
                    self.lines.push(TiaHuongTam {
                        x0: self.x * 1000 - cres::sin_deg(angle) * (length + radius),
                        y0: (self.y - 15) * 1000 - cres::cos_deg(angle) * (length + radius),
                        x1: self.x * 1000 - cres::sin_deg(angle) * radius,
                        y1: (self.y - 15) * 1000 - cres::cos_deg(angle) * radius,
                        vx: cres::sin_deg(angle) * velocity,
                        vy: cres::cos_deg(angle) * velocity,
                        age: 0,
                        double,
                        color,
                    });
                }
            }
        }
        if self.kind == 9 && self.age >= 20 {
            for index in 0..12 {
                // Java uses signed bytes for these expanding orbit radii.
                self.radii[index] = i32::from((self.radii[index] + self.radius_step / 2) as i8);
                self.angles[index] = (self.angles[index] + 5).rem_euclid(360);
            }
            self.radius_step /= 2;
        }
        if self.kind == 4 && self.age == 1 {
            vec![(9, self.x, self.y - 2)]
        } else {
            Vec::new()
        }
    }

    pub fn paint_ground(&self, g: &mut DoHoa, frames: &HashMap<i32, Option<KhungAnh>>) {
        if self.visible && self.kind == 4 {
            if let Some(Some(frame)) = frames.get(&86) {
                let index = if self.age < 2 { self.age } else { 2 };
                frame.draw_frame(
                    index.min(frame.n_frame - 1),
                    self.x,
                    self.y,
                    0,
                    HCENTER | VCENTER,
                    g,
                );
            }
        }
    }

    pub fn paint(&self, g: &mut DoHoa, frames: &HashMap<i32, Option<KhungAnh>>) {
        if !self.visible {
            return;
        }
        let c = HCENTER | VCENTER;
        let b = HCENTER | BOTTOM;
        let render = |g: &mut DoHoa, image, index: i32, x, y, anchor| {
            if let Some(Some(frame)) = frames.get(&image) {
                if frame.n_frame > 0 {
                    frame.draw_frame(index.clamp(0, frame.n_frame - 1), x, y, 0, anchor, g);
                }
            }
        };
        match self.kind {
            1 => self.stars.paint_special(g, self.x, self.y, frames),
            2 => {
                if let Some(Some(frame)) = frames.get(&11) {
                    render(
                        g,
                        11,
                        self.age / 2 % frame.n_frame.max(1),
                        self.x,
                        self.y - self.height / 2,
                        c,
                    );
                }
            }
            4 => {
                let phase = if self.age < 12 {
                    self.age
                } else {
                    6 + (self.age - 12) % 6
                };
                render(g, 127, phase / 3, self.x + 2, self.y + 8, b);
            }
            5 => {} // MainObject.paintDongBang uses EffectAuto 51, painted with its original data below.
            6 => {
                if self.age > 10 {
                    render(
                        g,
                        142,
                        i32::from(self.age % 13 >= 7),
                        self.x - 8,
                        self.y - 17 - self.mount,
                        b,
                    );
                }
            }
            7 => render(
                g,
                143,
                (self.age % 9) / 3,
                self.x,
                self.y - 25 - if self.monster { 0 } else { 17 } - self.mount,
                b,
            ),
            8 => {
                for line in &self.lines {
                    g.set_color(line.color);
                    g.draw_line(
                        line.x0 / 1000,
                        line.y0 / 1000,
                        line.x1 / 1000,
                        line.y1 / 1000,
                        false,
                    );
                    if line.double {
                        g.draw_line(
                            line.x0 / 1000 + 1,
                            line.y0 / 1000,
                            line.x1 / 1000 + 1,
                            line.y1 / 1000,
                            false,
                        );
                    }
                }
            }
            9 => {
                if let Some(Some(frame)) = frames.get(&27) {
                    for index in 0..12 {
                        let x = cres::cos_deg(self.angles[index]) * self.radii[index] / 1024
                            + self.x
                            + 2;
                        let y = cres::sin_deg(self.angles[index]) * self.radii[index] / 1024
                            + self.y
                            - if self.age < 20 { 60 } else { 30 };
                        render(g, 27, self.age / 2 % frame.n_frame.max(1), x, y, c);
                    }
                }
            }
            _ => {}
        }
    }
}
