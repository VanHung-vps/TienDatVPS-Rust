use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::game_objects::main_object::{AC_DIE, CAT_MONSTER, DoiTuongGame};
use crate::map::load_map::{BanDo, MINIMAP_TILE_PIXELS, W_TILE};
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::camera::MayQuay;
use crate::model::social::NhomChoi;

/// Coordinates for 19 destinations matching `WorldMapScreen.mPosPoint`.
pub const WORLD_MAP_POINTS: [[i32; 2]; 19] = [
    [222, 263], [266, 213], [266, 213], [238, 205], [225, 197],
    [201, 195], [201, 195], [329, 182], [317, 161], [305, 151],
    [305, 151], [362, 189], [387, 195], [415, 191], [415, 191],
    [372, 165], [386, 148], [390, 134], [345, 161],
];

const DEFAULT_REGION_NAMES: [&str; 19] = [
    "Làng Sói Trắng",
    "Bìa Rừng",
    "Rừng Cao Nguyên",
    "Đèo Gió",
    "Thung Lũng Băng",
    "Thành Phố Kho Báu",
    "Cổng Đông",
    "Cánh Đồng Hoa",
    "Đầm Lầy",
    "Hang Sói",
    "Cổng Nam",
    "Vùng Đất Chết",
    "Hầm Mộ Cổ",
    "Thành Lũy Lửa",
    "Đỉnh Núi Lửa",
    "Bến Cảng",
    "Đảo Hoang",
    "Rừng Rậm",
    "Khu Vực Đấu Trường",
];

#[allow(clippy::too_many_arguments)]
pub fn paint_minimap(
    g: &mut DoHoa,
    map: &BanDo,
    assets: &TaiNguyenGiaoDien,
    player: &DoiTuongGame,
    objects: &[DoiTuongGame],
    party: Option<&NhomChoi>,
    x: i32,
    y: i32,
    tiles_w: i32,
    tiles_h: i32,
) {
    let scale = MINIMAP_TILE_PIXELS;
    let w = tiles_w * scale;
    let h = tiles_h * scale;
    if w <= 0 || h <= 0 {
        return;
    }
    for (edge, color) in [(3, -9164782), (2, -470164), (1, -12052464)] {
        g.set_color(color);
        g.fill_rect(x - edge, y - edge, w + edge * 2, h + edge * 2, false);
    }
    let camera_x = (player.x / W_TILE - tiles_w / 2).clamp(0, (map.map_w - tiles_w).max(0));
    let camera_y = (player.y / W_TILE - tiles_h / 2).clamp(0, (map.map_h - tiles_h).max(0));
    let origin_x = x - camera_x * scale;
    let origin_y = y - camera_y * scale;
    g.with_intersected_clip(x, y, w, h, |g| {
        if let Some(image) = &map.img_mini_map {
            g.draw_image(image, origin_x, origin_y, TOP | LEFT, false);
        }
        let draw_marker = |g: &mut DoHoa, frame, px, py| {
            assets.fra_obj_minimap.draw_frame(
                frame, origin_x + px / W_TILE * scale, origin_y + py / W_TILE * scale,
                0, HCENTER | VCENTER, g,
            );
        };
        if map.type_map == 2 {
            for object in objects.iter().filter(|object| object.type_object == CAT_MONSTER && object.visible_in_world(false) && !object.is_die) {
                draw_marker(g, 11, object.x, object.y);
            }
        }
        for npc in objects.iter().filter(|npc| npc.is_npc_actor() && npc.visible_in_world(false)) {
            draw_marker(g, 4 + npc.type_npc.min(3) as i32, npc.x, npc.y);
        }
        if let Some(party) = party {
            for member in &party.members {
                if member.is_remove || member.name.eq_ignore_ascii_case(&player.name)
                    || member.id_map != i32::from(map.id_map) || member.id_area != map.area
                {
                    continue;
                }
                if let Some((x, y)) = member.position {
                    draw_marker(g, 10, x, y);
                }
            }
        }
        let player_frame = if player.action == AC_DIE { 9 } else { player.direction.clamp(0, 3) };
        draw_marker(g, player_frame, player.x, player.y);
    });
}

/// Expanding full-map overlay matching `Thread_More/MiniMapFull_Screen.java`.
pub struct BanDoNhoMoRong {
    map_size: (i32, i32),
    pub is_show: bool,
    pub max_x: i32,
    pub max_y: i32,
    pub limit_x: i32,
    pub limit_y: i32,
    pub speed_x: i32,
    pub speed_y: i32,
    pub w_mini: i32,
    pub type_end: i8, // -1 opening, 0 open, 1 closing, 2 done
}

impl BanDoNhoMoRong {
    pub fn new() -> Self {
        Self {
            map_size: (0, 0),
            is_show: false,
            max_x: 25,
            max_y: 20,
            limit_x: 25,
            limit_y: 20,
            speed_x: 4,
            speed_y: 4,
            w_mini: MINIMAP_TILE_PIXELS,
            type_end: -1,
        }
    }

    pub fn open(&mut self, map: &BanDo, w_screen: i32, h_screen: i32) {
        if map.map_w <= 0 || map.map_h <= 0 {
            return;
        }
        self.w_mini = MINIMAP_TILE_PIXELS;
        self.map_size = (map.map_w, map.map_h);
        self.max_x = map.map_w.min(25);
        self.max_y = map.map_h.min(20);
        let max_tile_x = ((w_screen - 20) / self.w_mini).max(self.max_x);
        let max_tile_y = ((h_screen - 28) / self.w_mini).max(self.max_y);
        self.limit_x = map.map_w.min(max_tile_x).max(self.max_x);
        self.limit_y = map.map_h.min(max_tile_y).max(self.max_y);
        self.speed_x = ((self.limit_x - self.max_x) / 5).max(1);
        self.speed_y = ((self.limit_y - self.max_y) / 5).max(1);
        self.type_end = if self.max_x == self.limit_x && self.max_y == self.limit_y {
            0
        } else {
            -1
        };
        self.is_show = true;
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        if !self.is_show { return; }
        let available_x = ((w_screen - 20) / self.w_mini).max(1);
        let available_y = ((h_screen - 28) / self.w_mini).max(1);
        let base_x = self.map_size.0.min(25).min(available_x).max(1);
        let base_y = self.map_size.1.min(20).min(available_y).max(1);
        self.limit_x = self.map_size.0.min(available_x).max(base_x);
        self.limit_y = self.map_size.1.min(available_y).max(base_y);
        self.max_x = if self.type_end == 0 { self.limit_x } else { self.max_x.clamp(base_x, self.limit_x) };
        self.max_y = if self.type_end == 0 { self.limit_y } else { self.max_y.clamp(base_y, self.limit_y) };
        self.speed_x = ((self.limit_x - base_x) / 5).max(1);
        self.speed_y = ((self.limit_y - base_y) / 5).max(1);
    }

    pub fn close(&mut self) {
        if self.max_x == self.limit_x && self.max_y == self.limit_y && self.type_end == 0 {
            self.type_end = 1;
        } else {
            self.type_end = 2;
        }
    }

    pub fn update(&mut self, map: &BanDo) {
        if !self.is_show {
            return;
        }
        let base_x = map.map_w.min(25).min(self.limit_x);
        let base_y = map.map_h.min(20).min(self.limit_y);
        match self.type_end {
            2 => {
                self.is_show = false;
            }
            1 => {
                self.max_x = (self.max_x - self.speed_x * 2).max(base_x);
                self.max_y = (self.max_y - self.speed_y * 2).max(base_y);
                if self.max_x == base_x && self.max_y == base_y {
                    self.type_end = 2;
                }
            }
            _ => {
                if self.max_x < self.limit_x {
                    self.max_x = (self.max_x + self.speed_x).min(self.limit_x);
                }
                if self.max_y < self.limit_y {
                    self.max_y = (self.max_y + self.speed_y).min(self.limit_y);
                }
                if self.max_x >= self.limit_x && self.max_y >= self.limit_y {
                    self.type_end = 0;
                }
            }
        }
    }

    pub fn handle_key_or_click(&mut self) -> bool {
        if !self.is_show {
            return false;
        }
        self.close();
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        g: &mut DoHoa,
        map: &BanDo,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        player: &DoiTuongGame,
        objects: &[DoiTuongGame],
        party: Option<&NhomChoi>,
        w_screen: i32,
        game_tick: i32,
    ) {
        if !self.is_show {
            return;
        }
        let mw = self.max_x * self.w_mini;
        let mh = self.max_y * self.w_mini;
        let mx = w_screen - mw - 4;
        let my = 4;

        g.reset_trans();
        paint_minimap(g, map, assets, player, objects, party, mx, my, self.max_x, self.max_y);

        let map_label = format!(
            "{} - Kv {} (Chạm để đóng)",
            if map.name_map.is_empty() { "Bản đồ" } else { &map.name_map },
            map.area + 1
        );
        GiaoDienNen::font_3d_white(g, fonts, &map_label, w_screen - 4, my + mh + 5, ALIGN_RIGHT);
        let _ = game_tick;
    }
}

#[cfg(test)]
mod minimap_tests {
    use super::*;
    use crate::clib::m_image::Anh;
    use crate::game_objects::main_object::{CAT_NPC, CAT_PLAYER};
    use crate::model::frame_image::KhungAnh;

    #[test]
    fn minimap_uses_quest_frames_and_only_marks_party_in_the_same_area() {
        let mut map = BanDo::new(423, 383);
        map.map_w = 16;
        map.map_h = 16;
        map.id_map = 2;
        map.area = 1;
        map.type_map = 1;
        let mut assets = TaiNguyenGiaoDien::load();
        let mut marks = Anh::create_blank(1, 12);
        for (index, pixel) in marks.pixels.iter_mut().enumerate() {
            *pixel = 0xff00_0000 | (index as u32 + 1);
        }
        assets.fra_obj_minimap = KhungAnh::from_image(Some(marks), 1, 1);
        let player = DoiTuongGame::new_player(1, CAT_PLAYER, "Player", W_TILE, W_TILE);
        let mut npc = DoiTuongGame::new_player(2, CAT_NPC, "NPC", 2 * W_TILE, 3 * W_TILE);
        npc.type_npc = 3;
        let mob = DoiTuongGame::new_player(3, CAT_MONSTER, "Mob", 3 * W_TILE, 3 * W_TILE);
        let mut party = NhomChoi::new("Player".into(), 1, 2, 1);
        party.add_member("Same area".into(), 1, 2, 1);
        party.add_member("Other area".into(), 1, 2, 2);
        party.set_pos("Same area", 4 * W_TILE, 3 * W_TILE, 100, 100);
        party.set_pos("Other area", 5 * W_TILE, 3 * W_TILE, 100, 100);
        let mut gfx = DoHoa::new(60, 60);
        let objects = [npc, mob];
        let at = |gfx: &DoHoa, x, y| gfx.buffer[(y * gfx.width + x) as usize];
        paint_minimap(&mut gfx, &map, &assets, &player, &objects, Some(&party), 0, 0, 16, 16);
        assert_eq!(at(&gfx, 6, 9), 8);
        assert_eq!(at(&gfx, 12, 9), 11);
        assert_ne!(at(&gfx, 15, 9), 11);
        assert_ne!(at(&gfx, 9, 9), 12);

        map.type_map = 2;
        paint_minimap(&mut gfx, &map, &assets, &player, &objects, Some(&party), 0, 0, 16, 16);
        assert_eq!(at(&gfx, 9, 9), 12);
    }
}

impl Default for BanDoNhoMoRong {
    fn default() -> Self {
        Self::new()
    }
}

/// Interactive World Map explorer matching `GameScreen/WorldMapScreen.java`.
pub struct BanDoTheGioi {
    pub is_show: bool,
    pub chart: Option<crate::screen::map_chart::SoDoMap>,
    pub x: i32,
    pub y: i32,
    pub dy: i32,
    pub x_point: i32,
    pub y_point: i32,
    pub id_point: usize,
    pub x_player: i32,
    pub y_player: i32,
    pub name_pos: Vec<String>,
    pub cam: MayQuay,
    pub w_screen: i32,
    pub h_screen: i32,
    dragging: bool,
    drag_start_x: i32,
    drag_start_y: i32,
    cam_start_x: i32,
    cam_start_y: i32,
}

impl BanDoTheGioi {
    pub fn new(w_screen: i32, h_screen: i32) -> Self {
        let mut s = Self {
            is_show: false,
            chart: None,
            x: ((w_screen - 480) / 2).max(0),
            y: ((h_screen - 320) / 2).max(0),
            dy: 0,
            x_point: WORLD_MAP_POINTS[1][0],
            y_point: WORLD_MAP_POINTS[1][1],
            id_point: 1,
            x_player: WORLD_MAP_POINTS[5][0],
            y_player: WORLD_MAP_POINTS[5][1],
            name_pos: DEFAULT_REGION_NAMES.iter().map(|s| (*s).to_string()).collect(),
            cam: MayQuay::new(),
            w_screen,
            h_screen,
            dragging: false,
            drag_start_x: 0,
            drag_start_y: 0,
            cam_start_x: 0,
            cam_start_y: 0,
        };
        s.resize(w_screen, h_screen);
        s
    }

    pub fn resize(&mut self, w_screen: i32, h_screen: i32) {
        if let Some(chart) = &mut self.chart { chart.resize(w_screen, h_screen); }
        self.w_screen = w_screen;
        self.h_screen = h_screen;
        self.x = ((w_screen - 480) / 2).max(0);
        self.y = ((h_screen - 320) / 2).max(0);
        self.cam.set_all((480 - w_screen).max(0), (320 - h_screen).max(0), 0, 0);
    }

    pub fn open(&mut self, map_id: i32) {
        self.chart = None;
        let idx = (map_id as usize).min(WORLD_MAP_POINTS.len() - 1);
        self.id_point = idx;
        self.x_player = WORLD_MAP_POINTS[idx][0];
        self.y_player = WORLD_MAP_POINTS[idx][1];
        self.x_point = self.x_player;
        self.y_point = self.y_player;
        self.cam.x_cam = (self.x_point - self.w_screen / 2).clamp(0, self.cam.x_limit);
        self.cam.y_cam = (self.y_point - self.h_screen / 2).clamp(0, self.cam.y_limit);
        self.cam.x_to = self.cam.x_cam;
        self.cam.y_to = self.cam.y_cam;
        self.is_show = true;
    }

    pub fn open_chart(&mut self, map_id: i32) {
        self.chart = Some(crate::screen::map_chart::SoDoMap::new(self.w_screen, self.h_screen, map_id));
        self.is_show = true;
    }

    pub fn begin_chart_drag(&mut self, x: i32, y: i32) {
        if self.is_show {
            if let Some(chart) = &mut self.chart { chart.begin_drag(x, y); }
        }
    }

    pub fn handle_key(&mut self, code: u32) -> bool {
        if !self.is_show {
            return false;
        }
        if let Some(chart) = &mut self.chart {
            if matches!(code, 5 | 13) { self.is_show = false; }
            else { chart.handle_key(code); }
            return true;
        }
        match code {
            13 => {
                self.is_show = false;
                true
            }
            4 => {
                self.x_point = (self.x_point - 8).max(5);
                self.cam.x_to = (self.cam.x_to - 8).max(0);
                self.snap_nearest();
                true
            }
            6 => {
                self.x_point = (self.x_point + 8).min(475);
                self.cam.x_to = (self.cam.x_to + 8).min(self.cam.x_limit);
                self.snap_nearest();
                true
            }
            2 => {
                self.y_point = (self.y_point - 8).max(5);
                self.cam.y_to = (self.cam.y_to - 8).max(0);
                self.snap_nearest();
                true
            }
            8 => {
                self.y_point = (self.y_point + 8).min(315);
                self.cam.y_to = (self.cam.y_to + 8).min(self.cam.y_limit);
                self.snap_nearest();
                true
            }
            5 => {
                self.id_point = (self.id_point + 1) % WORLD_MAP_POINTS.len();
                self.x_point = WORLD_MAP_POINTS[self.id_point][0];
                self.y_point = WORLD_MAP_POINTS[self.id_point][1];
                self.cam.x_to = (self.x_point - self.w_screen / 2).clamp(0, self.cam.x_limit);
                self.cam.y_to = (self.y_point - self.h_screen / 2).clamp(0, self.cam.y_limit);
                true
            }
            _ => false,
        }
    }

    pub fn handle_pointer_down(&mut self, px: i32, py: i32) -> bool {
        if !self.is_show {
            return false;
        }
        if let Some(chart) = &mut self.chart {
            if chart.close_hit(px, py) { self.is_show = false; }
            else { chart.select_at(px, py); }
            return true;
        }
        // Close button bottom-left (`PaintInfoGameScreen.fraBack`)
        if px <= 40 && py >= self.h_screen - 34 {
            self.is_show = false;
            return true;
        }
        let wx = px + self.cam.x_cam - self.x;
        let wy = py + self.cam.y_cam - self.y;
        self.x_point = wx;
        self.y_point = wy;
        self.snap_nearest();
        self.dragging = true;
        self.drag_start_x = px;
        self.drag_start_y = py;
        self.cam_start_x = self.cam.x_cam;
        self.cam_start_y = self.cam.y_cam;
        true
    }

    pub fn handle_pointer_drag(&mut self, px: i32, py: i32) {
        if self.is_show {
            if let Some(chart) = &mut self.chart { chart.drag_to(px, py); return; }
        }
        if self.is_show && self.dragging {
            self.cam.x_cam = (self.cam_start_x - (px - self.drag_start_x)).clamp(0, self.cam.x_limit);
            self.cam.y_cam = (self.cam_start_y - (py - self.drag_start_y)).clamp(0, self.cam.y_limit);
            self.cam.x_to = self.cam.x_cam;
            self.cam.y_to = self.cam.y_cam;
        }
    }

    pub fn handle_pointer_up(&mut self) {
        if let Some(chart) = &mut self.chart { chart.end_drag(); }
        self.dragging = false;
    }

    fn snap_nearest(&mut self) {
        let mut best_i = self.id_point;
        let mut best_d = 18;
        for (i, pt) in WORLD_MAP_POINTS.iter().enumerate() {
            let d = (pt[0] - self.x_point).abs() + (pt[1] - self.y_point).abs();
            if d < best_d {
                best_d = d;
                best_i = i;
            }
        }
        if best_i != self.id_point {
            self.id_point = best_i;
            self.x_point = WORLD_MAP_POINTS[best_i][0];
            self.y_point = WORLD_MAP_POINTS[best_i][1];
        }
    }

    pub fn update(&mut self, game_tick: i32) {
        if !self.is_show {
            return;
        }
        if let Some(chart) = &mut self.chart { chart.cam.update_camera(); return; }
        self.dy = game_tick % 4;
        self.cam.update_camera();
    }

    pub fn paint(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, game_tick: i32) {
        if !self.is_show {
            return;
        }
        if let Some(chart) = &self.chart { chart.paint(g, assets, fonts, game_tick); return; }
        g.reset_trans();
        g.set_color(-11181978);
        g.fill_rect(0, 0, self.w_screen, self.h_screen, false);
        g.translate(-self.cam.x_cam, -self.cam.y_cam);

        if let Some(ref wm) = assets.img_world_map {
            g.draw_image(wm, self.x, self.y, TOP | LEFT, false);
        } else {
            // Crisp cartographic fallback when `worldmap.img` is omitted in stripped J2ME builds
            g.set_color(-13673874);
            g.fill_rect(self.x, self.y, 480, 320, false);
            g.set_color(-11761586);
            g.fill_round_rect(self.x + 170, self.y + 125, 275, 165, 24, 24, false);
            g.set_color(-9462688);
            for win in WORLD_MAP_POINTS.windows(2) {
                g.draw_line(
                    self.x + win[0][0],
                    self.y + win[0][1],
                    self.x + win[1][0],
                    self.y + win[1][1],
                    false,
                );
            }
            for (i, pt) in WORLD_MAP_POINTS.iter().enumerate() {
                g.set_color(if i == self.id_point { -256 } else { -12627531 });
                g.fill_round_rect(self.x + pt[0] - 4, self.y + pt[1] - 4, 8, 8, 4, 4, false);
                g.set_color(-1);
                g.draw_round_rect(self.x + pt[0] - 4, self.y + pt[1] - 4, 8, 8, 4, 4, false);
            }
        }

        // Player beacon + cursor
        assets.fra_obj_minimap.draw_frame(
            (game_tick / 2 % 4).max(0),
            self.x + self.x_player,
            self.y + self.y_player,
            0,
            HCENTER | VCENTER,
            g,
        );
        if let Some(ref sel) = assets.img_select {
            g.draw_image(sel, self.x + self.x_point, self.y + self.y_point - self.dy - 8, HCENTER | VCENTER, false);
        } else {
            g.set_color(-65536);
            g.draw_rect(self.x + self.x_point - 7, self.y + self.y_point - 7 - self.dy, 14, 14, false);
        }

        let region_name = self
            .name_pos
            .get(self.id_point)
            .map(|s| s.as_str())
            .unwrap_or("Khu vực");
        fonts.tahoma_7b_black.draw_string(
            g,
            region_name,
            self.cam.x_cam + self.w_screen - 6,
            self.cam.y_cam + 5,
            ALIGN_RIGHT,
            false,
        );
        fonts.tahoma_7b_white.draw_string(
            g,
            region_name,
            self.cam.x_cam + self.w_screen - 7,
            self.cam.y_cam + 4,
            ALIGN_RIGHT,
            false,
        );

        g.reset_trans();
        if assets.fra_back.img_frame.is_some() {
            assets.fra_back.draw_frame(0, 22, self.h_screen - 16, 0, HCENTER | VCENTER, g);
        } else {
            g.set_color(-11777749);
            g.fill_round_rect(6, self.h_screen - 28, 48, 22, 4, 4, false);
            fonts.tahoma_7b_white.draw_string(g, "Đóng", 30, self.h_screen - 22, ALIGN_CENTER, false);
        }
    }
}
