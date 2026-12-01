//! `AnimateEffect.java`: world coordinates are stored in tenths of a pixel.
use crate::clib::{m_graphics::{DoHoa, HCENTER, VCENTER}, m_image::Anh};
use crate::model::cres;

#[derive(Clone, Debug)]
pub struct GioThoiTiet { speed: i32, remaining: i32, direction: i32 }
impl GioThoiTiet {
    pub fn new() -> Self { Self { speed: 5, remaining: 0, direction: cres::random_am_0(2) } }
    pub fn update(&mut self, tick: i32) {
        if tick % 6 == 3 && cres::random_int(15) == 0 && self.speed == 5 {
            self.speed = 5 + cres::random_int(20);
            self.remaining = 50 + cres::random_int(100);
        }
        if self.remaining > 0 { self.remaining -= 1; }
        if self.remaining == 0 && self.speed > 5 && tick % 4 == 2 { self.speed -= 1; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_density_sentinels_and_world_coordinates_are_preserved() {
        for (kind, expected) in [(0, 56), (1, 18), (2, 28), (4, 4)] {
            let effect = HieuUngThoiTiet::new(kind, -1, 10, 300, 300, (700, 900), 1000);
            assert_eq!(effect.number, expected);
            for p in &effect.particles {
                assert!((5500..11500).contains(&p.x));
                assert!((3000..9000).contains(&p.y));
            }
        }
        assert_eq!(HieuUngThoiTiet::new(0, 3, 10, 300, 300, (0, 0), 1000).particles.len(), 3);
        assert_eq!(HieuUngThoiTiet::new(0, -4, 10, 300, 300, (0, 0), 1000).number, 225);
    }

    #[test]
    fn original_weather_sheets_have_the_java_frame_regions() {
        for (kind, width, height) in [(1, 16, 40), (2, 7, 42), (3, 10, 40)] {
            let effect = HieuUngThoiTiet::new(kind, 1, -1, 300, 300, (0, 0), 1000);
            let image = effect.image.unwrap();
            assert_eq!((image.width, image.height), (width, height));
        }
    }

    #[test]
    fn stop_drains_particles_instead_of_teleporting_them_and_meteors_stop() {
        let wind = GioThoiTiet { speed: 5, remaining: 0, direction: 1 };
        let mut rain = HieuUngThoiTiet::new(0, 1, -1, 300, 300, (0, 0), 1000);
        rain.particles[0] = HatThoiTiet { x: 1000, y: 1000, h: 2, drift: 0, frame: 0 };
        rain.stopped = true;
        rain.update(300, 300, (0, 0), &wind, 1000);
        assert_eq!((rain.particles[0].x, rain.particles[0].y), (1009, 1048));
        rain.particles[0].y = 100_000;
        rain.update(300, 300, (0, 0), &wind, 1000);
        assert!(rain.finished());
        let mut meteor = HieuUngThoiTiet::new(4, 32767, 1, 300, 300, (0, 0), 1000);
        assert!((1..=2).contains(&meteor.update(300, 300, (0, 0), &wind, 1000)));
        assert_eq!(meteor.update(300, 300, (0, 0), &wind, 2001), 0);
        assert!(meteor.finished());
    }
}

#[derive(Clone, Debug)]
pub struct HatThoiTiet { pub x: i32, pub y: i32, h: i32, drift: i32, frame: i32 }

#[derive(Clone, Debug)]
pub struct HieuUngThoiTiet {
    pub kind: i8,
    pub number: i32,
    pub particles: Vec<HatThoiTiet>,
    pub stopped: bool,
    expires_at: Option<i64>,
    image: Option<Anh>,
}

impl HieuUngThoiTiet {
    pub fn new(kind: i8, count: i32, seconds: i32, w: i32, h: i32, camera: (i32, i32), now: i64) -> Self {
        let weight = match kind { 1 => 3, 2 => 2, 4 => 12, _ => 1 };
        let number = match count {
            1.. => count,
            -4..=-1 => w * h / (match count { -1 => 8, -2 => 6, -3 => 3, _ => 2 } * weight * 200),
            _ => 10,
        };
        let image = match kind { 1 => Some("/efleaf.img"), 2 => Some("/efsnow.img"), 3 => Some("/efhoa.img"), _ => None }
            .and_then(Anh::create_image);
        let stopped = !(0..=4).contains(&kind);
        let particles = if kind == 4 || stopped { Vec::new() } else {
            (0..number).map(|_| HatThoiTiet {
                x: (camera.0 - w / 2 + cres::random_int(w * 2)) * 10,
                y: (camera.1 - h * 2 + cres::random_int(h * 2)) * 10,
                h: cres::random_int(if matches!(kind, 2 | 3) { 3 } else { 4 }),
                drift: cres::random_range(-1, 1),
                frame: cres::random_int(match kind { 1 => 4, 2 => 6, _ => 20 }),
            }).collect()
        };
        Self { kind, number, particles, stopped, image,
            expires_at: (seconds > 0).then_some(now + i64::from(seconds) * 1000) }
    }

    /// Returns a meteor count; the caller dispatches native effect 86.
    pub fn update(&mut self, w: i32, h: i32, camera: (i32, i32), wind: &GioThoiTiet, now: i64) -> i32 {
        if self.expires_at.is_some_and(|end| now > end) { self.stopped = true; }
        if self.kind == 4 {
            return if !self.stopped && cres::random_int(250) < self.number { cres::random_range(1, 3) } else { 0 };
        }
        self.particles.retain_mut(|p| {
            p.y += match self.kind { 0 => (p.h + 1) * 15 + (3 - p.h) * 3, 1 => 15, 2 => (p.h + 4) * 3, _ => (p.h + 2) * 5 };
            p.x += match self.kind { 0 => (4 - p.h) * 2, 1 => p.drift * 10, _ => (p.h + 1) * 2 } + wind.speed * wind.direction;
            let outside = p.y / 10 < camera.1 - w / 2 || p.y / 10 > camera.1 + h + h / 2 - (4 - p.h) * 50
                || p.x / 10 < camera.0 - w / 2 || p.x / 10 > camera.0 + w + w / 2;
            if outside && (self.kind != 2 || cres::random_int(40) == 0) {
                if self.stopped { return false; }
                p.x = (camera.0 - w / 2 + cres::random_int(w * 2)) * 10;
                p.y = (camera.1 - h / 2 + cres::random_int(h * 2)) * 10;
                p.h = match self.kind { 2 | 3 => cres::random_int(3), 0 => cres::random_range(1, 5), _ => cres::random_int(4) };
            }
            if self.kind == 1 && cres::random_int(6) == 0 { p.frame = cres::random_int(4); }
            if self.kind == 3 && p.x / 10 > camera.0 && p.x / 10 < camera.0 + w && p.y / 10 > camera.1 { p.frame = (p.frame + 1) % 20; }
            true
        });
        0
    }

    pub fn finished(&self) -> bool { self.stopped && self.particles.is_empty() }

    pub fn paint(&self, g: &mut DoHoa, camera: (i32, i32), w: i32) {
        g.reset_trans();
        g.translate(-camera.0, -camera.1);
        for p in &self.particles {
            let (x, y) = (p.x / 10, p.y / 10);
            if x <= camera.0 || x >= camera.0 + w || y <= camera.1 { continue; }
            if self.kind == 0 {
                g.set_color(-2236963);
                g.fill_rect(x, y, 1, p.h + 2, false);
            } else if let Some(image) = &self.image {
                let (width, height, frame) = match self.kind {
                    1 => (16, 10, p.frame), 2 => (7, 7, p.frame),
                    _ => (10, 10, if 3 - p.h < 2 { p.frame / 10 } else { 3 - p.h }),
                };
                g.draw_region(image, 0, frame * height, width, height, 0, x, y, HCENTER | VCENTER, false);
            }
        }
    }
}
