use crate::clib::m_graphics::{DoHoa, LEFT, TOP, HCENTER, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::cres::{random_int, random_range};
use crate::model::frame_image::KhungAnh;

/// Exact port of `Map.BackGround`.
pub struct NenMap {
    pub img_sky: Option<Anh>,
    pub img_sea: Option<Anh>,
    pub img_cloud: [Option<Anh>; 3],
    pub img_boat: Option<Anh>,
    pub img_floating: Option<Anh>,
    pub img_sea_auto: Option<KhungAnh>,
    pub cloud_x: [f32; 7],
    pub cloud_y: [f32; 7],
    pub floating_x: [f32; 3],
    pub floating_y: [f32; 3],
    pub cloud_type: [usize; 7],
    pub cloud_velo: [i32; 7],
    pub fill_sky_h: i32,
    num_sky_draw: i32,
    sky_width: i32,
    sky_height: i32,
    num_sea_draw_w: i32,
    num_sea_draw_h: i32,
    sea_width: i32,
    sea_height: i32,
    cloud_width: i32,
    cloud_height: i32,
    pub static_cloud_pos: Vec<i32>,
}

impl NenMap {
    pub fn new() -> Self {
        Self {
            img_sky: None,
            img_sea: None,
            img_cloud: [None, None, None],
            img_boat: None,
            img_floating: None,
            img_sea_auto: None,
            cloud_x: [0.0; 7],
            cloud_y: [0.0; 7],
            floating_x: [0.0; 3],
            floating_y: [0.0; 3],
            cloud_type: [1; 7],
            cloud_velo: [1; 7],
            fill_sky_h: 70,
            num_sky_draw: 1,
            sky_width: 1,
            sky_height: 1,
            num_sea_draw_w: 1,
            num_sea_draw_h: 1,
            sea_width: 1,
            sea_height: 1,
            cloud_width: 1,
            cloud_height: 1,
            static_cloud_pos: vec![0; 3],
        }
    }

    pub fn load_background(&mut self) {
        self.img_sky = Anh::create_image("/bg/sky.img");
        self.img_sea = Anh::create_image("/bg/sea.img");
        for i in 0..3 {
            self.img_cloud[i] = Anh::create_image(&format!("/bg/cloud{i}.img"));
        }
        self.img_boat = Anh::create_image("/bg/boat.img");
        self.img_floating = Anh::create_image("/bg/floating.img");
        if self.img_sea_auto.is_none() {
            self.img_sea_auto = Some(KhungAnh::from_image(
                Anh::create_image("/bg/seabg.png"),
                24,
                24,
            ));
        }
    }

    pub fn init(&mut self, w: i32, h: i32) {
        self.load_background();
        let hw = w / 2;
        self.sky_width = self.img_sky.as_ref().map(|i| i.width).unwrap_or(32).max(1);
        self.sky_height = self.img_sky.as_ref().map(|i| i.height).unwrap_or(32).max(1);
        self.num_sky_draw = w / self.sky_width;

        self.sea_width = self.img_sea.as_ref().map(|i| i.width).unwrap_or(32).max(1);
        self.sea_height = self.img_sea.as_ref().map(|i| i.height).unwrap_or(32).max(1);
        self.num_sea_draw_w = w / self.sea_width;
        self.num_sea_draw_h = (h - (self.fill_sky_h + self.sky_height)) / self.sea_height;

        self.cloud_width = self.img_cloud[0].as_ref().map(|i| i.width).unwrap_or(32).max(1);
        self.cloud_height = self.img_cloud[0].as_ref().map(|i| i.height).unwrap_or(32).max(1);
        let num_cloud_draw = w / self.cloud_width;

        for n in 0..7 {
            self.cloud_x[n] = random_range(0, w) as f32;
            self.cloud_y[n] = (random_int(6) * 10) as f32;
            self.cloud_type[n] = random_range(1, 3) as usize;
            self.cloud_velo[n] = random_range(0, 2);
        }
        for n in 0..3 {
            self.floating_x[n] = (hw - 80 + (n as i32) * 80) as f32;
            self.floating_y[n] = (h - 50 - (n as i32 % 2) * 25) as f32;
        }
        self.static_cloud_pos = vec![0; (num_cloud_draw + 2).max(1) as usize];
        for n in 0..self.static_cloud_pos.len() {
            self.static_cloud_pos[n] = (n as i32) * self.cloud_width - self.cloud_width;
        }
    }

    pub fn paint(&mut self, g: &mut DoHoa, w: i32, h: i32) {
        if self.img_sky.is_none() || self.img_sea.is_none() || self.img_floating.is_none() {
            self.load_background();
        } else {
            self.paint_sky(g, w);
            self.paint_boat(g);
            self.paint_sea(g);
            self.paint_cloud(g);
        }
        let _ = h;
    }

    pub fn paint_boat(&self, g: &mut DoHoa) {
        if let Some(ref img) = self.img_boat {
            g.draw_image(img, 10, self.fill_sky_h + self.sky_height / 2, TOP | LEFT, false);
        }
    }

    pub fn paint_sky(&self, g: &mut DoHoa, w: i32) {
        g.set_color(-11835756);
        g.fill_rect(0, 0, w, self.fill_sky_h, false);
        if let Some(ref img) = self.img_sky {
            for i in 0..=self.num_sky_draw {
                g.draw_image(img, i * self.sky_width, self.fill_sky_h, TOP | LEFT, false);
            }
        }
    }

    pub fn paint_sea(&self, g: &mut DoHoa) {
        let base_y = self.fill_sky_h + self.sky_height;
        if let Some(ref img) = self.img_sea {
            for i in 0..=self.num_sea_draw_w {
                for j in 0..=self.num_sea_draw_h {
                    g.draw_image(
                        img,
                        i * self.sea_width,
                        j * self.sea_height + base_y,
                        TOP | LEFT,
                        false,
                    );
                }
            }
        }
    }

    pub fn paint_cloud(&self, g: &mut DoHoa) {
        for i in 0..4 {
            let ct = self.cloud_type[i].min(2);
            if let Some(ref img) = self.img_cloud[ct] {
                g.draw_image(img, self.cloud_x[i] as i32, self.cloud_y[i] as i32, TOP | LEFT, false);
            }
        }
    }

    pub fn paint_static_cloud(&self, g: &mut DoHoa, h: i32) {
        let y = h - self.cloud_height;
        if let Some(ref img) = self.img_cloud[0] {
            for &x in &self.static_cloud_pos {
                g.draw_image(img, x, y, TOP | LEFT, false);
            }
        }
    }

    pub fn paint_cloud_on_logo(&self, g: &mut DoHoa) {
        for i in 4..7 {
            let ct = self.cloud_type[i].min(2);
            if let Some(ref img) = self.img_cloud[ct] {
                g.draw_image(img, self.cloud_x[i] as i32, self.cloud_y[i] as i32, TOP | LEFT, false);
            }
        }
    }

    pub fn paint_floating_platform(&self, g: &mut DoHoa) {
        if let Some(ref img) = self.img_floating {
            for i in 0..3 {
                g.draw_image(
                    img,
                    self.floating_x[i] as i32,
                    self.floating_y[i] as i32,
                    HCENTER | VCENTER,
                    false,
                );
            }
        }
    }

    pub fn update_sky(&mut self, w: i32) {
        let w1 = self.img_cloud[1].as_ref().map(|i| i.width).unwrap_or(32);
        for n in 0..7 {
            self.cloud_velo[n] = 1;
            self.cloud_x[n] += self.cloud_velo[n] as f32;
            if self.cloud_x[n] > w as f32 {
                self.cloud_x[n] = -(w1 as f32);
                self.cloud_y[n] = (random_int(6) * 10) as f32;
                self.cloud_type[n] = random_range(1, 3) as usize;
                self.cloud_velo[n] = random_range(1, 2);
            }
        }
        let mut wrap_idx: isize = -1;
        let mut next_idx: isize = -1;
        let len = self.static_cloud_pos.len();
        for i in 0..len {
            self.static_cloud_pos[i] += 2;
            if self.static_cloud_pos[i] > w {
                let mut n4 = i + 1;
                if n4 > len - 1 {
                    n4 = 0;
                }
                if wrap_idx == -1 {
                    wrap_idx = i as isize;
                    next_idx = n4 as isize;
                }
            }
        }
        if wrap_idx != -1 && next_idx != -1 {
            self.static_cloud_pos[wrap_idx as usize] =
                self.static_cloud_pos[next_idx as usize] - self.cloud_width;
        }
    }
}
