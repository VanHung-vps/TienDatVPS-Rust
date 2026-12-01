use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::camera::MayQuay;
pub use knight_client::map_catalog::MAP_CHART_NAMES;

// Original MapScr.x/y and T.mapName from Java v403. Sentinel (1, 1) has no map position.
pub const MAP_CHART_POINTS: [[i32; 2]; 123] = [
    [108, 247],
    [111, 233],
    [131, 220],
    [93, 235],
    [76, 236],
    [58, 238],
    [39, 237],
    [102, 216],
    [83, 212],
    [66, 216],
    [49, 205],
    [121, 210],
    [135, 204],
    [154, 203],
    [160, 182],
    [100, 196],
    [94, 180],
    [80, 172],
    [128, 183],
    [73, 117],
    [100, 144],
    [88, 130],
    [53, 134],
    [83, 146],
    [73, 134],
    [127, 162],
    [109, 160],
    [89, 160],
    [72, 160],
    [171, 141],
    [172, 125],
    [185, 114],
    [202, 116],
    [134, 145],
    [117, 144],
    [157, 147],
    [135, 128],
    [99, 118],
    [102, 98],
    [122, 96],
    [139, 88],
    [156, 75],
    [47, 149],
    [44, 165],
    [28, 165],
    [23, 181],
    [0, 0],
    [47, 118],
    [87, 224],
    [0, 0],
    [133, 235],
    [159, 59],
    [23, 200],
    [207, 201],
    [207, 187],
    [239, 162],
    [226, 167],
    [207, 129],
    [207, 143],
    [168, 171],
    [182, 171],
    [217, 166],
    [23, 217],
    [71, 57],
    [24, 62],
    [88, 60],
    [25, 83],
    [66, 92],
    [99, 72],
    [40, 92],
    [47, 69],
    [28, 43],
    [64, 42],
    [47, 35],
    [47, 18],
    [67, 14],
    [83, 8],
    [98, 14],
    [111, 28],
    [128, 27],
    [0, 0],
    [0, 0],
    [117, 132],
    [219, 116],
    [191, 96],
    [219, 71],
    [241, 94],
    [218, 94],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
];




/// MapScr is the atlas opened by TabQuest, separate from the 19-destination WorldMapScreen.
pub struct SoDoMap {
    pub map_id: i32,
    pub selected_id: Option<usize>,
    pub cam: MayQuay,
    pub w_screen: i32,
    pub h_screen: i32,
    pub image: Option<Anh>,
    focus: Option<Anh>,
    cursor: (i32, i32),
    drag_start: Option<(i32, i32, i32, i32)>,
    pub dragged: bool,
}

impl SoDoMap {
    pub fn new(w: i32, h: i32, map_id: i32) -> Self {
        let mut chart = Self {
            map_id, selected_id: None, cam: MayQuay::new(), w_screen: w, h_screen: h,
            image: Anh::create_image("/wm.png"),
            focus: Anh::create_image("/interface/focusmap.img"),
            cursor: (0, 0), drag_start: None, dragged: false,
        };
        chart.resize(w, h);
        if let Some(point) = chart.current_point() {
            chart.cursor = (point[0], point[1]);
            let (dx, dy) = chart.offset();
            chart.cam.move_camera(point[0] + dx - w / 2, point[1] + dy - h / 2);
            chart.selected_id = usize::try_from(map_id).ok();
        }
        chart
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w_screen = w; self.h_screen = h;
        self.cam.set_all((340 - w).max(0), (340 - h).max(0), self.cam.x_cam, self.cam.y_cam);
        self.end_drag();
    }

    fn offset(&self) -> (i32, i32) {
        let (w, h) = self.image.as_ref().map_or((256, 256), |image| (image.width, image.height));
        (((self.w_screen - w) / 2).max(0), ((self.h_screen - h) / 2).max(0))
    }

    fn point(id: usize) -> Option<[i32; 2]> {
        MAP_CHART_NAMES.get(id)?;
        MAP_CHART_POINTS.get(id).copied().filter(|point| *point != [1, 1])
    }

    pub fn current_point(&self) -> Option<[i32; 2]> {
        usize::try_from(self.map_id).ok().and_then(Self::point)
    }

    fn close_center(&self) -> (i32, i32) {
        (self.w_screen / 2 - if self.w_screen >= 320 { 35 } else { 0 }, self.h_screen - 16)
    }

    pub fn close_hit(&self, x: i32, y: i32) -> bool {
        let (cx, cy) = self.close_center();
        (x - cx).abs() <= 40 && (y - cy).abs() <= 15
    }

    pub fn select_at(&mut self, x: i32, y: i32) {
        let (dx, dy) = self.offset();
        self.cursor = (x + self.cam.x_cam - 10 - dx, y + self.cam.y_cam - 10 - dy);
        self.selected_id = MAP_CHART_POINTS.iter().enumerate().find_map(|(id, point)| {
            Self::point(id).filter(|_| (point[0] - self.cursor.0).abs() < 10
                && (point[1] - self.cursor.1).abs() < 10).map(|_| id)
        });
    }

    pub fn begin_drag(&mut self, x: i32, y: i32) {
        self.dragged = false;
        self.drag_start = (!self.close_hit(x, y)).then_some((x, y, self.cam.x_cam, self.cam.y_cam));
    }

    pub fn drag_to(&mut self, x: i32, y: i32) {
        if let Some((start_x, start_y, cam_x, cam_y)) = self.drag_start {
            if (x - start_x).abs() >= 4 || (y - start_y).abs() >= 4 { self.dragged = true; }
            if self.dragged { self.cam.set_camera_with_lim(cam_x - (x - start_x), cam_y - (y - start_y)); }
        }
    }

    pub fn end_drag(&mut self) { self.drag_start = None; }

    pub fn handle_key(&mut self, code: u32) {
        match code {
            2 => self.cursor.1 -= 4,
            8 => self.cursor.1 += 4,
            4 => self.cursor.0 -= 4,
            6 => self.cursor.0 += 4,
            _ => return,
        }
        self.cursor.0 = self.cursor.0.clamp(-10, 320);
        self.cursor.1 = self.cursor.1.clamp(-10, 300);
        let (dx, dy) = self.offset();
        self.cam.move_camera(self.cursor.0 + dx - self.w_screen / 2, self.cursor.1 + dy - self.h_screen / 2);
        self.selected_id = MAP_CHART_POINTS.iter().enumerate().find_map(|(id, point)| {
            Self::point(id).filter(|_| (point[0] - self.cursor.0).abs() < 13
                && (point[1] - self.cursor.1).abs() < 13).map(|_| id)
        });
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, tick: i32) {
        g.reset_trans(); g.set_color(0); g.fill_rect(0, 0, self.w_screen, self.h_screen, false);
        let (dx, dy) = self.offset();
        let (origin_x, origin_y) = (10 + dx - self.cam.x_cam, 10 + dy - self.cam.y_cam);
        g.with_intersected_clip(0, 0, self.w_screen, self.h_screen, |g| {
            if let Some(image) = &self.image { g.draw_image(image, origin_x, origin_y, TOP | LEFT, false); }
            let label = |g: &mut DoHoa, id: usize, point: [i32; 2], y: i32| {
                let align = if point[0] < 100 { ALIGN_LEFT } else if point[0] > 200 { ALIGN_RIGHT } else { ALIGN_CENTER };
                let x = origin_x + point[0];
                fonts.tahoma_7b_black.draw_string(g, MAP_CHART_NAMES[id], x + 1, origin_y + y + 1, align, false);
                fonts.tahoma_7b_yellow.draw_string(g, MAP_CHART_NAMES[id], x, origin_y + y, align, false);
            };
            let mut current_label_y = 0;
            if let Some(point) = self.current_point() {
                if let Some(focus) = &self.focus {
                    g.draw_region(focus, 0, tick.rem_euclid(3) * 10, 10, 10, 0,
                        origin_x + point[0], origin_y + point[1], HCENTER | VCENTER, false);
                }
                current_label_y = point[1] - 20;
                label(g, self.map_id as usize, point, current_label_y);
            }
            if let Some(id) = self.selected_id {
                if let Some(point) = Self::point(id) {
                    if Some(id) != usize::try_from(self.map_id).ok() {
                        let mut y = point[1] - 20;
                        if y > current_label_y && y - current_label_y < 30 { y += 40; }
                        if y < current_label_y && current_label_y - y < 20 { y -= 5; }
                        label(g, id, point, y);
                    }
                    if let Some(Some(cursor)) = assets.img_tab.get(5) {
                        g.draw_region(cursor, 0, 0, 10, 10, 0, origin_x + point[0] - 9, origin_y + point[1], TOP | LEFT, false);
                    }
                }
            }
        });
        let (x, y) = self.close_center();
        assets.fra_button.draw_frame(0, x, y, 0, HCENTER | VCENTER, g);
        GiaoDienNen::font_3d_white(g, fonts, "Đóng", x, y - 6, ALIGN_CENTER);
    }
}
