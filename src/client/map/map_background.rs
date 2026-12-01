use crate::clib::m_graphics::{DoHoa, LEFT, TOP, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::camera::MayQuay;
use crate::model::cres::random_range;

#[derive(Clone, Debug, Default)]
pub struct MayNen {
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub frame: usize,
}

/// Exact port of `Map.MapBackGround`.
pub struct NenBanDo {
    pub type_map: i8,
    pub m_list3: Vec<usize>,
    pub w1: i32,
    pub w2: i32,
    pub size1: i32,
    pub size2: i32,
    pub h1: i32,
    pub h2: i32,
    pub h3: i32,
    pub size_screen: i32,
    pub size_screen2: i32,
    pub h_back: i32,
    pub h_limit: i32,
    pub value_random: i32,
    pub n_x: i32,
    pub pos_cloud: Vec<MayNen>,
    pub m_img: Vec<Option<Anh>>,
    pub m_img_cloud: [Option<Anh>; 2],
    pub color: i32,
    pub color_mini: i32,
}

impl NenBanDo {
    pub fn set_background(type_map: i8, h_back: i16, map_w: i32, screen_w: i32, low_graphic: bool) -> Self {
        let mut bg = Self {
            type_map,
            m_list3: Vec::new(),
            w1: 1,
            w2: 1,
            size1: 0,
            size2: 0,
            h1: 0,
            h2: 0,
            h3: 0,
            size_screen: 0,
            size_screen2: 0,
            h_back: h_back as i32,
            h_limit: 0,
            value_random: 1,
            n_x: 0,
            pos_cloud: Vec::new(),
            m_img: Vec::new(),
            m_img_cloud: [None, None],
            color: -9784873,
            color_mini: -9784873,
        };
        if low_graphic {
            return bg;
        }
        let map_px = map_w * 24;
        match type_map {
            1 => {
                bg.w1 = 256;
                bg.size1 = map_px / bg.w1 + 1;
                bg.color = -8725531;
                bg.color_mini = -8725531;
                bg.h1 = 92;
                bg.h2 = 85;
                bg.h3 = 110;
                bg.h_limit = bg.h_back - (bg.h1 + bg.h2 + bg.h3);
                bg.m_img = vec![
                    Anh::create_image("/bg/bg1_0.img"),
                    Anh::create_image("/bg/bg1_1.img"),
                    Anh::create_image("/bg/bg1_2.img"),
                ];
                bg.value_random = (bg.h_limit + 30) / 2;
            }
            2 => {
                bg.w1 = 120;
                bg.size1 = map_px / bg.w1 + 1;
                bg.color = -10836481;
                bg.color_mini = -11759720;
                bg.h1 = 72;
                bg.h2 = 28;
                bg.h3 = 77;
                bg.h_limit = bg.h_back - (bg.h1 + bg.h2 + bg.h3);
                bg.m_img = vec![
                    Anh::create_image("/bg/bg2_0.img"),
                    Anh::create_image("/bg/bg2_1.img"),
                    Anh::create_image("/bg/bg2_20.img"),
                    Anh::create_image("/bg/bg2_21.img"),
                    Anh::create_image("/bg/bg2_22.img"),
                ];
                bg.m_list3 = (0..bg.size1).map(|_| random_range(0, 3) as usize).collect();
                bg.value_random = 25;
            }
            3 => {
                bg.w1 = 253;
                bg.w2 = 96;
                bg.size1 = map_px / bg.w1 + 1;
                bg.size2 = map_px / bg.w2 + 1;
                bg.color = -9784873;
                bg.color_mini = -9784873;
                bg.h1 = 108;
                bg.h2 = 72;
                bg.n_x = ((bg.h_back - 120) / bg.h2).min(5);
                bg.h_limit = bg.h_back - (bg.h1 + bg.h2 * bg.n_x);
                bg.m_img = vec![
                    Anh::create_image("/bg/bg3_0.img"),
                    Anh::create_image("/bg/bg3_1.img"),
                ];
                bg.value_random = (bg.h_limit + 30) / 2;
            }
            _ => {}
        }
        bg.resize_viewport(screen_w);

        let cloud_count = (map_px / 250 + 1).max(1) as usize;
        let vr = bg.value_random.abs().max(1);
        for n in 0..cloud_count {
            let x = 125 + random_range(-vr.min(125), 125) + (n as i32) * 250;
            let y = bg.value_random + random_range(-vr, vr + 1);
            let vx = -random_range(1, 3);
            let frame = random_range(0, 2) as usize;
            bg.pos_cloud.push(MayNen { x, y, vx, frame });
        }
        bg.m_img_cloud = [
            Anh::create_image("/bg/may0.img"),
            Anh::create_image("/bg/may1.img"),
        ];
        bg
    }

    pub fn resize_viewport(&mut self, screen_w: i32) {
        self.size_screen = screen_w / self.w1 + 1;
        self.size_screen2 = screen_w / self.w2 + 1;
    }

    pub fn paint(&self, g: &mut DoHoa, cam: &MayQuay, screen_w: i32, screen_h: i32, low_graphic: bool) {
        if low_graphic {
            if cam.y_cam <= self.h_back {
                g.set_color(self.color);
                g.fill_rect(cam.x_cam, cam.y_cam, screen_w, screen_h, false);
            }
            return;
        }
        match self.type_map {
            1 => {
                let n2 = (cam.x_cam / self.w1.max(1)).max(0);
                let n4 = (n2 + self.size_screen + 1).min(self.size1);
                if cam.y_cam <= self.h_limit {
                    g.set_color(self.color);
                    g.fill_rect(cam.x_cam, cam.y_cam, screen_w, self.h_limit.max(0), false);
                }
                for n in n2..n4 {
                    if cam.y_cam <= self.h1 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(0) {
                            g.draw_image(img, n * self.w1, self.h_limit, LEFT | TOP, false);
                        }
                    }
                    if cam.y_cam <= self.h2 + self.h1 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(1) {
                            g.draw_image(img, n * self.w1, self.h1 + self.h_limit, LEFT | TOP, false);
                        }
                    }
                    if cam.y_cam <= self.h2 + self.h1 + self.h3 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(2) {
                            g.draw_image(img, n * self.w1, self.h1 + self.h2 + self.h_limit, LEFT | TOP, false);
                        }
                    }
                }
            }
            2 => {
                let n2 = (cam.x_cam / self.w1.max(1)).max(0);
                let n4 = (n2 + self.size_screen + 1).min(self.size1);
                if cam.y_cam <= self.h_limit {
                    g.set_color(self.color);
                    g.fill_rect(cam.x_cam, cam.y_cam, screen_w, self.h_limit.max(0), false);
                }
                for n in n2..n4 {
                    if cam.y_cam <= self.h1 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(0) {
                            g.draw_image(img, n * self.w1, self.h_limit, LEFT | TOP, false);
                        }
                    }
                    if cam.y_cam <= self.h2 + self.h1 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(1) {
                            g.draw_image(img, n * self.w1, self.h1 + self.h_limit, LEFT | TOP, false);
                        }
                    }
                    if cam.y_cam <= self.h2 + self.h1 + self.h3 + self.h_limit {
                        let idx = 2 + self.m_list3.get(n as usize).copied().unwrap_or(0);
                        if let Some(Some(ref img)) = self.m_img.get(idx) {
                            g.draw_image(img, n * self.w1, self.h1 + self.h2 + self.h_limit, LEFT | TOP, false);
                        }
                    }
                }
            }
            3 => {
                if cam.y_cam <= self.h_limit {
                    g.set_color(self.color);
                    g.fill_rect(cam.x_cam, cam.y_cam, screen_w, self.h_limit.max(0), false);
                }
                let n3 = (cam.x_cam / self.w2.max(1)).max(0);
                let n5 = (n3 + self.size_screen2 + 1).min(self.size2);
                for n in n3..n5 {
                    for i in 0..self.n_x {
                        if let Some(Some(ref img)) = self.m_img.get(1) {
                            g.draw_image(img, n * self.w2, self.h_limit + self.h1 + i * self.h2, LEFT | TOP, false);
                        }
                    }
                }
                let n2 = (cam.x_cam / self.w1.max(1)).max(0);
                let n4 = (n2 + self.size_screen + 1).min(self.size1);
                for n in n2..n4 {
                    if cam.y_cam <= self.h1 + self.h_limit {
                        if let Some(Some(ref img)) = self.m_img.get(0) {
                            g.draw_image(img, n * self.w1, self.h_limit, LEFT | TOP, false);
                        }
                    }
                }
            }
            _ => {}
        }

        for cl in &self.pos_cloud {
            if cam.y_cam - 10 > cl.y {
                continue;
            }
            if let Some(ref img) = self.m_img_cloud[cl.frame.min(1)] {
                g.draw_image(img, cl.x, cl.y, LEFT | VCENTER, false);
            }
        }
    }

    pub fn update_cloud(&mut self, map_w: i32, low_graphic: bool) {
        if low_graphic {
            return;
        }
        let vr = self.value_random.abs().max(1);
        for cl in &mut self.pos_cloud {
            cl.x += cl.vx;
            if cl.x < -80 {
                cl.x = map_w * 24 + random_range(-125, 125);
                cl.y = self.value_random + random_range(-vr, vr + 1);
                cl.vx = -random_range(1, 3);
                cl.frame = random_range(0, 2) as usize;
            }
        }
    }
}
