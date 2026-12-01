use std::collections::HashMap;

use crate::clib::m_graphics::{DoHoa, LEFT, TOP, TRANS_NONE};
use crate::clib::m_image::{read_jar_resource, Anh};
use crate::clib::rms::{load_rms, save_rms};
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::model::camera::MayQuay;
use crate::net::global_service::DichVuMang;

#[derive(Clone, Debug)]
pub struct VatTheMap {
    pub type_item: u8,
    pub id_item: i16,
    pub id_image: i16,
    pub dx: i32,
    pub dy: i32,
    pub x: i32,
    pub y: i32,
    pub w_one: i32,
    pub h_one: i32,
    pub blocks: Vec<(i8, i8)>,
}

impl VatTheMap {
    pub fn new(id_item: i16, id_image: i16, dx: i32, dy: i32, blocks: Vec<(i8, i8)>) -> Self {
        Self {
            type_item: 0,
            id_item,
            id_image,
            dx,
            dy,
            x: 0,
            y: 0,
            w_one: 0,
            h_one: 0,
            blocks,
        }
    }

    pub fn is_in_screen(&self, cam: &MayQuay, screen_w: i32, screen_h: i32) -> bool {
        let w = if self.w_one == 0 { 64 } else { self.w_one };
        let h = if self.h_one == 0 { 64 } else { self.h_one };
        self.x + self.dx + w >= cam.x_cam
            && self.x + self.dx - w <= cam.x_cam + screen_w
            && self.y + self.dy + h >= cam.y_cam
            && self.y + self.dy - h <= cam.y_cam + screen_h
    }
}

#[derive(Clone, Debug)]
pub struct CongDoiMap {
    pub x: i32,
    pub y: i32,
    pub x2: i32,
    pub y2: i32,
    pub dis: i32,
    pub f: i32,
    pub vx: i32,
    pub vy: i32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct ThacNuoc {
    pub id: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Default)]
pub struct AnhDaLuu {
    pub img: Option<Anh>,
    pub time_null: i32,
}

pub const W_TILE: i32 = 24;
pub const MINIMAP_TILE_PIXELS: i32 = 3;
pub const T_MAP_NULL: i32 = -1;
pub const T_MAP_NORMAL: i32 = 0;
pub const T_MAP_STAND: i32 = 1;
pub const T_MAP_SLOW: i32 = 2;

pub struct BanDo {
    pub vec_map_item: Vec<VatTheMap>,
    pub m_item_map: Vec<VatTheMap>,
    pub vec_point_change: Vec<CongDoiMap>,
    pub thac_nuoc: Vec<ThacNuoc>,
    pub id_map: i16,
    pub id_map_mini: i16,
    pub name_map: String,
    pub id_tile: i32,
    pub map_w: i32,
    pub map_h: i32,
    pub limit_w: i32,
    pub limit_h: i32,
    pub limit_map: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_w_map: i32,
    pub max_h_map: i32,
    pub map_paint: Vec<i32>,
    pub map_type: Vec<i32>,
    pub map_find: Vec<Vec<i8>>,
    pub area: i8,
    pub max_area: i8,
    pub type_map: i8,
    pub f_water: i32,
    pub f_stand: i32,
    pub f_start_water: i32,
    pub f_end_water: i32,
    pub time_vibrate_screen: i32,
    pub img_tile: Option<Anh>,
    pub img_tile_water: Option<Anh>,
    pub img_tile_small: Option<Anh>,
    pub tile_thac: [Option<Anh>; 9],
    pub hash_item_map: HashMap<i16, AnhDaLuu>,
    pub img_mini_map: Option<Anh>,
}

impl BanDo {
    pub fn new(screen_w: i32, screen_h: i32) -> Self {
        let mut thac: [Option<Anh>; 9] = Default::default();
        for (i, slot) in thac.iter_mut().enumerate() {
            *slot = Anh::create_image(&format!("/tilethac{i}.png"));
        }
        let mut lm = Self {
            vec_map_item: Vec::new(),
            m_item_map: Vec::new(),
            vec_point_change: Vec::new(),
            thac_nuoc: Vec::new(),
            id_map: 0,
            id_map_mini: 0,
            name_map: String::new(),
            id_tile: -1,
            map_w: 0,
            map_h: 0,
            limit_w: 0,
            limit_h: 0,
            limit_map: 0,
            max_x: screen_w / W_TILE + 1,
            max_y: screen_h / W_TILE + 1,
            max_w_map: 0,
            max_h_map: 0,
            map_paint: Vec::new(),
            map_type: Vec::new(),
            map_find: Vec::new(),
            area: 0,
            max_area: 10,
            type_map: 0,
            f_water: 0,
            f_stand: 0,
            f_start_water: 0,
            f_end_water: 0,
            time_vibrate_screen: 0,
            img_tile: None,
            img_tile_water: None,
            img_tile_small: None,
            tile_thac: thac,
            hash_item_map: HashMap::new(),
            img_mini_map: None,
        };
        if let Some(raw) = read_jar_resource("/table_item") {
            lm.load_table_map_bytes(&raw);
        }
        lm
    }

    pub fn update_viewport(&mut self, screen_w: i32, screen_h: i32) {
        self.max_x = screen_w / W_TILE + 1;
        self.max_y = screen_h / W_TILE + 1;
        self.limit_w = (self.max_w_map - screen_w).max(0);
        self.limit_h = (self.max_h_map - screen_h).max(0);
    }

    pub fn is_tile_moi(id_tile: i32) -> bool {
        id_tile >= 9
    }

    pub fn load_table_map_bytes(&mut self, data: &[u8]) {
        let msg = GoiTin::new_in(0, data.to_vec());
        let mut r = msg.reader();
        let Some(count) = r.read_short() else {
            return;
        };
        self.vec_map_item.clear();
        for s2 in 0..count {
            let Some(id_image) = r.read_short() else { break };
            let _ = r.read_byte();
            let Some(dx) = r.read_short() else { break };
            let Some(dy) = r.read_short() else { break };
            let Some(nb) = r.read_byte() else { break };
            let nb = (nb as u8) as usize;
            let mut blocks = Vec::with_capacity(nb);
            for _ in 0..nb {
                let bx = r.read_byte().unwrap_or(0);
                let by = r.read_byte().unwrap_or(0);
                blocks.push((bx, by));
            }
            self.vec_map_item.push(VatTheMap::new(
                s2,
                id_image,
                dx as i32,
                dy as i32,
                blocks,
            ));
        }
    }

    pub fn loadmap(
        &mut self,
        data: &[u8],
        session: Option<&PhienMang>,
        screen_w: i32,
        screen_h: i32,
        player_x: i32,
        player_y: i32,
        camera: &mut MayQuay,
    ) {
        self.thac_nuoc.clear();
        if data.len() < 3 {
            return;
        }
        let msg = GoiTin::new_in(0, data.to_vec());
        let mut r = msg.reader();
        self.map_w = (r.read_byte().unwrap_or(0) as u8) as i32;
        self.map_h = (r.read_byte().unwrap_or(0) as u8) as i32;
        let by = r.read_byte().unwrap_or(0) as i32;
        if self.id_tile != by {
            self.id_tile = by;
            self.img_tile = Anh::create_image(&format!("/tile{by}.png"))
                .or_else(|| load_rms(&format!("image{}", by + 10400)).and_then(|b| Anh::from_png_bytes(&b)));
            if self.img_tile.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image_data_part_char(s, 100, by as i16);
                    DichVuMang::load_image(s, (by + 10400) as i16);
                }
            }

            self.img_tile_water = Anh::create_image(&format!("/tilewater{by}.png"))
                .or_else(|| load_rms(&format!("image{}", by + 10500)).and_then(|b| Anh::from_png_bytes(&b)));
            if self.img_tile_water.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image_data_part_char(s, 102, by as i16);
                    DichVuMang::load_image(s, (by + 10500) as i16);
                }
            }

            self.img_tile_small = Anh::create_image(&format!("/tile_small{by}.png"))
                .or_else(|| load_rms(&format!("image{}", by + 10600)).and_then(|b| Anh::from_png_bytes(&b)));
            if self.img_tile_small.is_none() {
                if let Some(s) = session {
                    DichVuMang::load_image_data_part_char(s, 101, by as i16);
                    DichVuMang::load_image(s, (by + 10600) as i16);
                }
            }

            if let Some(info) = read_jar_resource(&format!("/tile_map_info_{by}")) {
                self.f_water = info.first().copied().unwrap_or(0) as i32;
                self.f_stand = info.get(1).copied().unwrap_or(self.f_water as u8) as i32;
                if Self::is_tile_moi(self.id_tile) {
                    match self.id_tile {
                        9 => {
                            self.f_water = 127;
                            self.f_stand = 19;
                            self.f_start_water = 19;
                            self.f_end_water = 26;
                        }
                        10 => {
                            self.f_water = 127;
                            self.f_stand = 5;
                            self.f_start_water = 4;
                            self.f_end_water = 25;
                        }
                        11 => {
                            self.f_water = 127;
                            self.f_stand = 21;
                            self.f_start_water = 20;
                            self.f_end_water = 37;
                        }
                        12 => {
                            self.f_water = 127;
                            self.f_stand = 34;
                            self.f_start_water = 35;
                            self.f_end_water = 44;
                        }
                        13 => {
                            self.f_water = 0;
                            self.f_stand = 47;
                            self.f_start_water = 0;
                            self.f_end_water = 0;
                        }
                        14 => {
                            self.f_water = 0;
                            self.f_stand = 26;
                            self.f_start_water = 0;
                            self.f_end_water = 0;
                        }
                        15 => {
                            self.f_water = 0;
                            self.f_stand = 9;
                            self.f_start_water = 0;
                            self.f_end_water = 0;
                        }
                        16 => {
                            self.f_water = 0;
                            self.f_stand = 42;
                            self.f_start_water = 0;
                            self.f_end_water = 0;
                        }
                        _ => {}
                    }
                }
            }
        }

        self.max_w_map = self.map_w * W_TILE;
        self.max_h_map = self.map_h * W_TILE;
        self.max_x = screen_w / W_TILE + 1;
        self.max_y = screen_h / W_TILE + 1;
        self.limit_w = (self.max_w_map - screen_w).max(0);
        self.limit_h = (self.max_h_map - screen_h).max(0);
        camera.set_all(
            self.limit_w,
            self.limit_h,
            player_x - screen_w / 2,
            player_y - screen_h / 2,
        );

        let total = (self.map_w * self.map_h).max(0) as usize;
        self.limit_map = total as i32;
        self.map_paint = vec![0; total];
        self.map_type = vec![0; total];
        self.map_find = vec![vec![0; self.map_h.max(0) as usize]; self.map_w.max(0) as usize];

        for i in 0..total {
            let by2 = r.read_unsigned_byte().unwrap_or(0) as i32;
            self.map_paint[i] = by2;
            if !Self::is_tile_moi(self.id_tile) {
                if by2 >= self.f_stand || by2 == 0 {
                    self.map_type[i] = T_MAP_STAND;
                } else if by2 >= self.f_water {
                    self.map_type[i] = T_MAP_SLOW;
                } else {
                    self.map_type[i] = T_MAP_NORMAL;
                }
            } else {
                let tx = (i as i32 % self.map_w.max(1)) * W_TILE;
                let ty = (i as i32 / self.map_w.max(1)) * W_TILE;
                if self.id_tile == 9 && (27..=31).contains(&by2) {
                    self.thac_nuoc.push(ThacNuoc { id: by2 - 27, x: tx, y: ty });
                } else if self.id_tile == 10 && (by2 == 18 || by2 == 19) {
                    self.thac_nuoc.push(ThacNuoc { id: by2 - 18 + 5, x: tx, y: ty });
                } else if self.id_tile == 11 && (by2 == 38 || by2 == 39) {
                    self.thac_nuoc.push(ThacNuoc { id: by2 - 38 + 7, x: tx, y: ty });
                }
                self.map_type[i] = if by2 >= self.f_stand || by2 == 0 {
                    T_MAP_STAND
                } else {
                    T_MAP_NORMAL
                };
            }
        }
    }

    pub fn load_item_map(&mut self, data: &[u8]) {
        let msg = GoiTin::new_in(0, data.to_vec());
        let mut r = msg.reader();
        self.m_item_map.clear();
        let Some(n4) = r.read_short() else {
            return;
        };
        for _ in 0..n4 {
            let Some(mut n2) = r.read_short() else { break };
            let tmpl = self
                .get_item(n2)
                .cloned()
                .or_else(|| {
                    n2 = 85;
                    self.get_item(n2).cloned()
                });
            let Some(tmpl) = tmpl else {
                let _ = r.read_short();
                let _ = r.read_short();
                continue;
            };
            let s = r.read_short().unwrap_or(0) as i32;
            let n = r.read_short().unwrap_or(0) as i32;
            self.block_tile_map_item(s, n, &tmpl.blocks);
            let mut item = tmpl;
            item.x = s * W_TILE;
            item.y = n * W_TILE;
            self.m_item_map.push(item);
        }
        self.m_item_map.sort_by_key(|it| it.y);
    }

    pub fn get_item(&self, id: i16) -> Option<&VatTheMap> {
        self.vec_map_item.iter().find(|it| it.id_item == id)
    }

    pub fn block_tile_map_item(&mut self, sx: i32, sy: i32, blocks: &[(i8, i8)]) {
        for &(bx, by) in blocks {
            let tx = sx + bx as i32;
            let ty = sy + by as i32;
            if tx >= 0 && tx < self.map_w && ty >= 0 && ty < self.map_h {
                let idx = (ty * self.map_w + tx) as usize;
                if idx < self.map_type.len() {
                    self.map_type[idx] = T_MAP_STAND;
                }
            }
        }
    }

    pub fn set_block_npc(&mut self, x: i32, y: i32, w_block: i32, h_block: i32) {
        if self.map_w <= 0 || self.map_h <= 0 {
            return;
        }
        let idx = self.get_index(x, y);
        let cx = idx % self.map_w;
        let cy = idx / self.map_w;
        for i in 0..w_block {
            for j in 0..h_block {
                let tx = cx - w_block / 2 + i;
                let ty = cy - h_block / 2 + j;
                if tx >= 0 && tx < self.map_w && ty >= 0 && ty < self.map_h {
                    let k = (ty * self.map_w + tx) as usize;
                    if k < self.map_type.len() {
                        self.map_type[k] = T_MAP_STAND;
                    }
                }
            }
        }
    }

    /// Exact port of `LoadMap.setBlockNPC_Server` (`LoadMap.java` used by `NPCserver` `-96`).
    pub fn set_block_npc_server(&mut self, x_block: i32, y_block: i32, w_block: i32, h_block: i32) {
        if self.map_w <= 0 || self.map_h <= 0 {
            return;
        }
        let idx = self.get_index(x_block, y_block);
        let cx = idx % self.map_w;
        let cy = idx / self.map_w;
        for i in 0..w_block {
            for j in 0..h_block {
                let tx = cx + i;
                let ty = cy - h_block / 2 + j;
                if tx >= 0 && tx < self.map_w && ty >= 0 && ty < self.map_h {
                    let k = (ty * self.map_w + tx) as usize;
                    if k < self.map_type.len() {
                        self.map_type[k] = T_MAP_STAND;
                    }
                }
            }
        }
    }

    pub fn get_index(&self, x: i32, y: i32) -> i32 {
        (y / W_TILE) * self.map_w + (x / W_TILE)
    }

    pub fn get_tile(&self, x: i32, y: i32) -> i32 {
        if self.map_w <= 0 || self.map_h <= 0 {
            return T_MAP_NORMAL;
        }
        if x < 0 || y < 0 || x >= self.max_w_map || y >= self.max_h_map {
            return T_MAP_STAND;
        }
        let idx = ((y / W_TILE) * self.map_w + (x / W_TILE)) as usize;
        self.map_type.get(idx).copied().unwrap_or(T_MAP_STAND)
    }

    pub fn get_or_request_item_map_img(
        &mut self,
        id_image: i16,
        session: Option<&PhienMang>,
    ) -> Option<&Anh> {
        let entry = self.hash_item_map.entry(id_image).or_insert_with(|| {
            let local = Anh::create_image(&format!("/resLocal/tree/{id_image}.png"))
                .or_else(|| load_rms(&format!("image{id_image}")).and_then(|b| Anh::from_png_bytes(&b)));
            AnhDaLuu {
                img: local,
                time_null: 200,
            }
        });
        if entry.img.is_none() {
            entry.time_null += 1;
            if entry.time_null >= 200 {
                if let Some(s) = session {
                    DichVuMang::load_image(s, id_image);
                }
                entry.time_null = 0;
            }
        }
        entry.img.as_ref()
    }

    pub fn on_receive_image(&mut self, id: i16, png_bytes: &[u8]) {
        if id >= 10600 && id < 10700 {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                self.img_tile_small = Some(img);
                save_rms(&format!("image{id}"), png_bytes);
                self.rebuild_minimap(None);
            }
        } else if id >= 10500 && id < 10600 {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                self.img_tile_water = Some(img);
                save_rms(&format!("image{id}"), png_bytes);
            }
        } else if id >= 10400 && id < 10500 {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                self.img_tile = Some(img);
                save_rms(&format!("image{id}"), png_bytes);
            }
        } else if id >= 0 && id < 1000 {
            if let Some(img) = Anh::from_png_bytes(png_bytes) {
                save_rms(&format!("image{id}"), png_bytes);
                self.hash_item_map.insert(
                    id,
                    AnhDaLuu {
                        img: Some(img),
                        time_null: 0,
                    },
                );
            }
        }
    }

    pub fn paint(&self, g: &mut DoHoa, cam: &MayQuay, game_tick: i32) {
        if self.map_w <= 0 || self.map_h <= 0 {
            return;
        }
        let start_x = (cam.x_cam / W_TILE - 1).max(0);
        let start_y = (cam.y_cam / W_TILE - 1).max(0);
        let end_x = (start_x + self.max_x + 2).min(self.map_w);
        let end_y = (start_y + self.max_y + 2).min(self.map_h);

        let is_moi = Self::is_tile_moi(self.id_tile);
        for i in start_x..end_x {
            for j in start_y..end_y {
                let idx = (j * self.map_w + i) as usize;
                let n5 = self.map_paint.get(idx).copied().unwrap_or(0) - 1;
                if n5 <= -1 {
                    continue;
                }
                let anim_phase = (game_tick % 14 < 7 && i % 2 == 0)
                    || (game_tick % 14 > 7 && i % 2 != 0);
                if !is_moi {
                    if n5 >= self.f_water - 1 && n5 < self.f_stand - 1 && anim_phase {
                        if let Some(ref wimg) = self.img_tile_water {
                            let sx = (n5 - (self.f_water - 1)) / 10 * W_TILE;
                            let sy = (n5 - (self.f_water - 1)) % 10 * W_TILE;
                            g.draw_region(wimg, sx, sy, W_TILE, W_TILE, TRANS_NONE, i * W_TILE, j * W_TILE, LEFT | TOP, false);
                            continue;
                        }
                    }
                    if let Some(ref timg) = self.img_tile {
                        g.draw_region(timg, 0, n5 * W_TILE, W_TILE, W_TILE, TRANS_NONE, i * W_TILE, j * W_TILE, LEFT | TOP, false);
                    } else {
                        // Subtle fallback tile grid only while streaming tileset from server
                        let c = if self.map_type[idx] == T_MAP_STAND { 0x3E352B } else { 0x5D7B4A };
                        g.set_color(c);
                        g.fill_rect(i * W_TILE, j * W_TILE, W_TILE, W_TILE, false);
                    }
                } else {
                    if n5 >= self.f_start_water - 1 && n5 < self.f_end_water && anim_phase {
                        if let Some(ref wimg) = self.img_tile_water {
                            let sx = (n5 - (self.f_start_water - 1)) / 10 * W_TILE;
                            let sy = (n5 - (self.f_start_water - 1)) % 10 * W_TILE;
                            g.draw_region(wimg, sx, sy, W_TILE, W_TILE, TRANS_NONE, i * W_TILE, j * W_TILE, LEFT | TOP, false);
                            continue;
                        }
                    }
                    if let Some(ref timg) = self.img_tile {
                        g.draw_region(timg, 0, n5 * W_TILE, W_TILE, W_TILE, TRANS_NONE, i * W_TILE, j * W_TILE, LEFT | TOP, false);
                    }
                }
            }
        }

        for th in &self.thac_nuoc {
            if let Some(Some(ref img)) = self.tile_thac.get(th.id as usize) {
                let fh = img.height / 2;
                let frame = (game_tick / 3) % 2;
                if fh > 0 {
                    g.draw_region(img, 0, frame * fh, img.width, fh, TRANS_NONE, th.x, th.y, LEFT | TOP, false);
                }
            }
        }
    }

    pub fn paint_item_map(&mut self, g: &mut DoHoa, idx: usize, session: Option<&PhienMang>) {
        let Some(item) = self.m_item_map.get(idx).cloned() else {
            return;
        };
        if let Some(img) = self.get_or_request_item_map_img(item.id_image, session).cloned() {
            if let Some(slot) = self.m_item_map.get_mut(idx) {
                slot.w_one = img.width;
                slot.h_one = img.height;
            }
            g.draw_image(&img, item.x + item.dx, item.y + item.dy, LEFT | TOP, false);
        }
    }

    pub fn rebuild_minimap(&mut self, bg_color: Option<i32>) {
        if self.map_w <= 0 || self.map_h <= 0 {
            return;
        }
        let w_mini = MINIMAP_TILE_PIXELS;
        let mw = self.map_w * w_mini;
        let mh = self.map_h * w_mini;
        let mut mg = DoHoa::new(mw, mh);
        let fill = bg_color.unwrap_or(-15731219);
        mg.set_color(fill);
        mg.fill_rect(0, 0, mw, mh, false);
        if let Some(ref small) = self.img_tile_small {
            for x in 0..self.map_w {
                for y in 0..self.map_h {
                    let tile = self.map_paint.get((y * self.map_w + x) as usize).copied().unwrap_or(0) - 1;
                    if tile > -1 {
                        mg.draw_region(
                            small,
                            0,
                            tile * w_mini,
                            w_mini,
                            w_mini,
                            TRANS_NONE,
                            x * w_mini,
                            y * w_mini,
                            LEFT | TOP,
                            false,
                        );
                    }
                }
            }
        } else {
            for x in 0..self.map_w {
                for y in 0..self.map_h {
                    let t = self.map_type.get((y * self.map_w + x) as usize).copied().unwrap_or(T_MAP_NORMAL);
                    let c = match t {
                        T_MAP_STAND => 0x3E352B,
                        T_MAP_SLOW => 0x3B75A5,
                        _ => 0x5D7B4A,
                    };
                    mg.set_color(c);
                    mg.fill_rect(x * w_mini, y * w_mini, w_mini, w_mini, false);
                }
            }
        }
        mg.set_color(-10621185);
        for exit in &self.vec_point_change {
            let x = exit.x * w_mini / W_TILE;
            let y = exit.y * w_mini / W_TILE;
            match exit.f {
                0 => mg.fill_rect(x - w_mini, y - 2 * w_mini, w_mini, 4 * w_mini, false),
                1 => mg.fill_rect(x, y - 2 * w_mini, w_mini, 4 * w_mini, false),
                2 | 3 => mg.fill_rect(x - 2 * w_mini, y, 4 * w_mini, w_mini, false),
                _ => {}
            }
        }
        // The framebuffer stores RGB, while images require an explicit alpha byte.
        for pixel in &mut mg.buffer {
            *pixel |= 0xff00_0000;
        }
        self.img_mini_map = Some(Anh { width: mw, height: mh, pixels: mg.buffer });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::cres::{cos_deg, sin_deg};

    #[test]
    fn generated_minimap_keeps_opaque_tiles_and_exit_marks() {
        let mut map = BanDo::new(423, 383);
        map.map_w = 10;
        map.map_h = 10;
        map.img_tile_small = None;
        map.map_type = vec![T_MAP_NORMAL; 100];
        map.vec_point_change.push(CongDoiMap {
            x: 4 * W_TILE, y: 4 * W_TILE, x2: 0, y2: 0,
            dis: 2, f: 2, vx: 0, vy: -1, name: String::new(),
        });
        map.rebuild_minimap(None);
        let image = map.img_mini_map.as_ref().unwrap();
        assert_eq!((image.width, image.height), (30, 30));
        assert_eq!(image.pixels[0], 0xff5d7b4a);
        assert_eq!(image.pixels[12 * 30 + 12], (-10621185i32 as u32) | 0xff000000);

        let mut output = DoHoa::new(30, 30);
        output.draw_image(image, 0, 0, TOP | LEFT, false);
        assert_eq!(output.buffer[0], 0x5d7b4a);
        assert_eq!(output.buffer[12 * 30 + 12], image.pixels[12 * 30 + 12] & 0xffffff);
    }

    #[test]
    fn test_load_jar_table_item_and_maplogin() {
        let lm = BanDo::new(423, 383);
        assert_eq!(lm.vec_map_item.len(), 363, "table_item should parse 363 items");
        assert_eq!(lm.vec_map_item[0].id_item, 0);
        assert_eq!(lm.vec_map_item[0].dx, -12);
        assert_eq!(lm.vec_map_item[0].dy, -43);
        assert_eq!(lm.vec_map_item[0].blocks.len(), 1);
        assert_eq!(lm.vec_map_item[1].blocks.len(), 8);

        let raw_map = read_jar_resource("/maplogin").expect("maplogin in JAR");
        let mut lm2 = BanDo::new(423, 383);
        let mut cam = MayQuay::new();
        lm2.loadmap(&raw_map, None, 423, 383, 120, 120, &mut cam);
        assert_eq!(lm2.map_w, 19);
        assert_eq!(lm2.map_h, 10);
        assert_eq!(lm2.map_paint.len(), 190);
        assert_eq!(lm2.f_water, 23);
        assert_eq!(lm2.f_stand, 32);

        // J2ME 1024-scaled trig sanity check matching CRes.sin/cos
        assert_eq!(sin_deg(0), 0);
        assert_eq!(cos_deg(0), 1024);
        assert_eq!(sin_deg(90), 1024);
        assert_eq!(cos_deg(90), 0);
        assert_eq!(sin_deg(180), 0);
        assert_eq!(cos_deg(180), -1024);
    }
}
