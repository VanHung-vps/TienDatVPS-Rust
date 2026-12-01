use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, HCENTER, TRANS_NONE, VCENTER};
use crate::clib::m_image::Anh;
use crate::model::av_main::TaiNguyenGiaoDien;

/// Exact port of `GameScreen.LoadMapScreen`.
pub struct ManTaiMap {
    pub is_next_map: bool,
    pub is_tele: bool,
    pub time_wait: i64,
    pub enter_time_ms: i64,
}

impl ManTaiMap {
    pub fn new() -> Self {
        Self {
            is_next_map: false,
            is_tele: false,
            time_wait: 0,
            enter_time_ms: 0,
        }
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        logo: Option<&Anh>,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        w: i32,
        h: i32,
        game_tick: i32,
    ) {
        g.set_color(0);
        g.fill_rect(0, 0, w, h, false);
        if let Some(lg) = logo {
            g.draw_image(lg, w / 2, h / 2 - 16, HCENTER | VCENTER, false);
            if let Some(ref load_img) = assets.img_load_img {
                g.draw_region(
                    load_img,
                    0,
                    (game_tick % 12) * 16,
                    16,
                    16,
                    TRANS_NONE,
                    w / 2,
                    h / 2 + lg.height / 2 - 9,
                    HCENTER | VCENTER,
                    false,
                );
            }
            if self.time_wait > 0 {
                fonts.tahoma_7_white.draw_string(
                    g,
                    &self.time_wait.to_string(),
                    w / 2,
                    h / 2 + lg.height / 2 - 15,
                    ALIGN_CENTER,
                    false,
                );
            }
        }
    }
}
