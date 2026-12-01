use crate::ui::i_command::LenhGiaoDien;

#[derive(Clone)]
pub struct DanhSachCuon {
    pub max_w: i32,
    pub item_h: i32,
    pub max_h: i32,
    pub max_size: i32,
    pub x: i32,
    pub y: i32,
    pub value: i32,
    pub cmto_x: i32,
    pub cmx: i32,
    pub cmx_lim: i32,
    pub vec_cmd: Vec<LenhGiaoDien>,
    pointer_down_time: i32,
    wait_to_perform: i32,
    pointer_down_first_y: i32,
    pointer_down_last_y: [i32; 3],
    pointer_is_downing: bool,
    is_down_when_running: bool,
    cm_run: i32,
    cmvx: i32,
    cmdx: i32,
}

impl DanhSachCuon {
    pub fn new(
        x: i32,
        y: i32,
        max_w: i32,
        max_h: i32,
        item_h: i32,
        max_size: i32,
        cmx_lim: i32,
        value: i32,
        vec_cmd: Vec<LenhGiaoDien>,
    ) -> Self {
        Self {
            max_w,
            item_h,
            max_h,
            max_size,
            x,
            y,
            value,
            cmto_x: 0,
            cmx: 0,
            cmx_lim,
            vec_cmd,
            pointer_down_time: 0,
            wait_to_perform: 0,
            pointer_down_first_y: 0,
            pointer_down_last_y: [0; 3],
            pointer_is_downing: false,
            is_down_when_running: false,
            cm_run: 0,
            cmvx: 0,
            cmdx: 0,
        }
    }

    pub fn update(
        &mut self,
        key_pressed: &mut [bool; 30],
        key_hold: &mut [bool; 30],
        px: i32,
        py: i32,
        is_pointer_down: bool,
        is_pointer_click: &mut bool,
    ) -> Option<usize> {
        // Move camera
        if self.cm_run != 0 && !self.pointer_is_downing {
            self.cmto_x += self.cm_run / 100;
            if self.cmto_x < 0 {
                self.cmto_x = 0;
            } else if self.cmto_x > self.cmx_lim {
                self.cmto_x = self.cmx_lim;
            } else {
                self.cmx = self.cmto_x;
            }
            self.cm_run = self.cm_run * 9 / 10;
            if self.cm_run < 100 && self.cm_run > -100 {
                self.cm_run = 0;
            }
        }
        if self.cmx != self.cmto_x && !self.pointer_is_downing {
            self.cmvx = (self.cmto_x - self.cmx) << 2;
            self.cmdx += self.cmvx;
            self.cmx += self.cmdx >> 4;
            self.cmdx &= 0xF;
        }

        // Keyboard up/down
        let mut changed = false;
        if key_pressed[2] || key_pressed[4] {
            changed = true;
            self.value -= 1;
            if self.value < 0 {
                self.value = self.max_size - 1;
            }
            key_pressed[2] = false;
            key_pressed[4] = false;
        } else if key_pressed[8] || key_pressed[6] {
            changed = true;
            self.value += 1;
            if self.value > self.max_size - 1 {
                self.value = 0;
            }
            key_pressed[6] = false;
            key_pressed[8] = false;
        }
        if changed && self.item_h > 0 {
            self.cmto_x = (self.value + 1) * self.item_h - self.max_h / 2;
            if self.cmto_x > self.cmx_lim {
                self.cmto_x = self.cmx_lim;
            }
            if self.cmto_x < 0 {
                self.cmto_x = 0;
            }
            if self.value == self.max_size - 1 || self.value == 0 {
                self.cmx = self.cmto_x;
            }
        }

        if key_hold[5] && self.value >= 0 && (self.value as usize) < self.vec_cmd.len() {
            key_hold[5] = false;
            key_pressed[5] = false;
            return Some(self.value as usize);
        }

        if is_pointer_down {
            let inside = px >= self.x && px <= self.x + self.max_w && py >= self.y && py <= self.y + self.max_h;
            if !self.pointer_is_downing && inside {
                self.pointer_down_last_y[0] = py;
                self.pointer_down_first_y = py;
                self.pointer_is_downing = true;
                self.is_down_when_running = self.cm_run != 0;
                self.cm_run = 0;
            } else if self.pointer_is_downing {
                self.pointer_down_time += 1;
                if self.pointer_down_time > 5 && self.pointer_down_first_y == py && !self.is_down_when_running && self.item_h > 0 {
                    self.pointer_down_first_y = -1000;
                    self.value = (self.cmto_x + py - self.y) / self.item_h;
                }
                let mut dy = py - self.pointer_down_last_y[0];
                if dy != 0 && self.value != -1 {
                    self.value = -1;
                }
                self.pointer_down_last_y[2] = self.pointer_down_last_y[1];
                self.pointer_down_last_y[1] = self.pointer_down_last_y[0];
                self.pointer_down_last_y[0] = py;
                self.cmto_x -= dy;
                if self.cmto_x < 0 {
                    self.cmto_x = 0;
                }
                if self.cmto_x > self.cmx_lim {
                    self.cmto_x = self.cmx_lim;
                }
                if self.cmx < 0 || self.cmx > self.cmx_lim {
                    dy /= 2;
                }
                self.cmx -= dy;
            }
        }

        if *is_pointer_click && self.pointer_is_downing {
            let dy = py - self.pointer_down_last_y[0];
            *is_pointer_click = false;
            if dy.abs() < 20 && (py - self.pointer_down_first_y).abs() < 20 && !self.is_down_when_running && self.item_h > 0 {
                self.cm_run = 0;
                self.cmto_x = self.cmx;
                self.pointer_down_first_y = -1000;
                self.value = (self.cmto_x + py - self.y) / self.item_h;
                self.pointer_down_time = 0;
                self.wait_to_perform = 5;
            } else if self.value != -1 && self.pointer_down_time > 5 {
                self.pointer_down_time = 0;
                self.wait_to_perform = 1;
            } else if self.value == -1 && !self.is_down_when_running {
                if self.cmx < 0 {
                    self.cmto_x = 0;
                } else if self.cmx > self.cmx_lim {
                    self.cmto_x = self.cmx_lim;
                } else {
                    let v = (py - self.pointer_down_last_y[0])
                        + (self.pointer_down_last_y[0] - self.pointer_down_last_y[1])
                        + (self.pointer_down_last_y[1] - self.pointer_down_last_y[2]);
                    let v = if v > 10 { 10 } else if v < -10 { -10 } else { 0 };
                    self.cm_run = -v * 100;
                }
            }
            self.pointer_is_downing = false;
            self.pointer_down_time = 0;
        }

        if self.wait_to_perform > 0 {
            self.wait_to_perform -= 1;
            if self.wait_to_perform == 0 && self.value >= 0 && (self.value as usize) < self.vec_cmd.len() {
                return Some(self.value as usize);
            }
        }
        None
    }
}
