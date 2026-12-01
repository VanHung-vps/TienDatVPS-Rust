/// Exact port of `Model.mCamera`.
#[derive(Clone, Debug, Default)]
pub struct MayQuay {
    pub x_cam: i32,
    pub y_cam: i32,
    pub x_to: i32,
    pub y_to: i32,
    pub x_limit: i32,
    pub y_limit: i32,
    pub cmvx_x: i32,
    pub cmvx_y: i32,
}

impl MayQuay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_all(&mut self, x_limit: i32, y_limit: i32, x_cam: i32, y_cam: i32) {
        self.x_limit = x_limit.max(0);
        self.y_limit = y_limit.max(0);
        self.x_cam = x_cam.clamp(0, self.x_limit);
        self.y_cam = y_cam.clamp(0, self.y_limit);
        self.x_to = self.x_cam;
        self.y_to = self.y_cam;
    }

    pub fn move_camera(&mut self, x: i32, y: i32) {
        self.x_to = x.clamp(0, self.x_limit);
        self.y_to = y.clamp(0, self.y_limit);
    }

    pub fn set_camera_with_lim(&mut self, x: i32, y: i32) {
        self.x_cam = x.clamp(0, self.x_limit);
        self.y_cam = y.clamp(0, self.y_limit);
        self.x_to = self.x_cam;
        self.y_to = self.y_cam;
    }

    pub fn update_camera(&mut self) {
        if self.x_cam != self.x_to {
            let mut dx = self.x_to - self.x_cam;
            if dx.abs() > 1 {
                dx /= 4;
                if dx == 0 {
                    dx = if self.x_to > self.x_cam { 1 } else { -1 };
                }
            }
            self.x_cam = (self.x_cam + dx).clamp(0, self.x_limit);
        }
        if self.y_cam != self.y_to {
            let mut dy = self.y_to - self.y_cam;
            if dy.abs() > 1 {
                dy /= 4;
                if dy == 0 {
                    dy = if self.y_to > self.y_cam { 1 } else { -1 };
                }
            }
            self.y_cam = (self.y_cam + dy).clamp(0, self.y_limit);
        }
    }
}
