//! Per-buff animation state from v403 GameObjects/MainBuff.java.
use std::collections::HashMap;

use crate::clib::m_graphics::{DoHoa, HCENTER, VCENTER};
use crate::model::{cres, frame_image::KhungAnh};

#[derive(Clone, Debug)]
struct TiaLua {
    x: i32,
    y: i32,
    length: i32,
    velocity: i32,
    age: i32,
    life: i32,
    color: i32,
    double: bool,
}

#[derive(Clone, Debug)]
struct DiemDau {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    age: i32,
}

#[derive(Clone, Debug)]
pub struct HinhBuff {
    pub frame_offset: i32,
    pub frame_age: i32,
    kind: i32,
    subtype: i8,
    sparks: Vec<TiaLua>,
    points: Vec<DiemDau>,
}

impl HinhBuff {
    pub fn new(kind: i32, subtype: i8) -> Self {
        let mut result = Self {
            frame_offset: if kind < 11 { cres::random_int(9) } else { 0 },
            frame_age: 0,
            kind,
            subtype,
            sparks: Vec::new(),
            points: Vec::new(),
        };
        if kind == 4 {
            for _ in 0..3 {
                result.add_head_point();
            }
        }
        result
    }

    fn add_head_point(&mut self) {
        self.points.push(DiemDau {
            x: cres::random_am_0(16),
            y: cres::random_am_0(10),
            vx: if self.subtype == 3 {
                cres::random_am_0(3)
            } else {
                0
            },
            vy: if self.subtype == 3 {
                cres::random_am_0(2)
            } else {
                0
            },
            age: 0,
        });
    }

    pub fn update(&mut self, tick: i32, x: i32, y: i32) {
        self.update_with_spark_count(tick, x, y, 4);
    }

    pub(crate) fn update_with_spark_count(&mut self, tick: i32, x: i32, y: i32, maximum: i32) {
        // MainBuff 11..14 advances its own frBuff through {0,0,0,1,1,1,2,2,2}.
        // Starting a new ring must not inherit the global game-tick phase.
        if (11..=14).contains(&self.kind) {
            self.frame_age = (self.frame_age + 1) % 9;
        }
        if self.kind == 4 {
            if cres::random_int(2) == 0 {
                self.add_head_point();
            }
            for point in &mut self.points {
                point.x += point.vx;
                point.y += point.vy;
                point.age += 1;
            }
            self.points.retain(|point| point.age < 3);
        } else if self.kind == 9 {
            if tick % 2 == 0 {
                for _ in 0..cres::random_range(1, maximum) {
                    let length = cres::random_range(3, 12);
                    let (life, velocity) = if length <= 5 {
                        (16, 2)
                    } else if length <= 8 {
                        (12, 4)
                    } else {
                        (9, 5)
                    };
                    self.sparks.push(TiaLua {
                        x: x + cres::random_am_0(15),
                        y: y - cres::random_am_0(10),
                        length,
                        velocity,
                        age: 0,
                        life,
                        color: [-466912, -479160, -1][cres::random_int(3) as usize],
                        double: cres::random_int(5) == 0,
                    });
                }
            }
            for spark in &mut self.sparks {
                spark.y -= spark.velocity;
                spark.age += 1;
            }
            self.sparks.retain(|spark| spark.age < spark.life);
        }
    }

    pub fn paint_special(
        &self,
        g: &mut DoHoa,
        x: i32,
        y: i32,
        frames: &HashMap<i32, Option<KhungAnh>>,
    ) {
        if self.kind == 9 {
            for spark in self.sparks.iter().rev() {
                g.set_color(spark.color);
                g.draw_line(spark.x, spark.y, spark.x, spark.y - spark.length, false);
                if spark.double {
                    g.draw_line(
                        spark.x + 1,
                        spark.y,
                        spark.x + 1,
                        spark.y - spark.length,
                        false,
                    );
                }
            }
        } else if self.kind == 4 {
            let sprite = if self.subtype == 3 { 81 } else { 80 };
            let group = if self.subtype == 3 {
                0
            } else {
                i32::from(self.subtype) - i32::from(self.subtype > 3)
            };
            if let Some(Some(frame)) = frames.get(&sprite) {
                if frame.n_frame <= 0 {
                    return;
                }
                for point in &self.points {
                    frame.draw_frame(
                        group * 3 + point.age % frame.n_frame,
                        x + point.x,
                        y + point.y,
                        0,
                        HCENTER | VCENTER,
                        g,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistent_crazy_buff_emits_native_upward_sparks_and_keeps_their_world_positions() {
        let mut visual = HinhBuff::new(9, 0);
        visual.update(2, 50, 80);
        assert!((1..=3).contains(&visual.sparks.len()));
        let previous = visual.sparks.clone();
        visual.update(3, 100, 120);
        assert_eq!(visual.sparks.len(), previous.len());
        for (before, after) in previous.iter().zip(&visual.sparks) {
            assert_eq!((after.x, after.y), (before.x, before.y - before.velocity));
            assert!([-466912, -479160, -1].contains(&after.color));
        }
        let mut frame = DoHoa::new(150, 150);
        visual.paint_special(&mut frame, 100, 120, &HashMap::new());
        assert!(
            frame.buffer.iter().any(|&pixel| pixel != 0),
            "buff 9 has native lines even though it has no sprite"
        );
        for _ in 0..16 {
            visual.update(3, 100, 120);
        }
        assert!(visual.sparks.is_empty());
    }
}
