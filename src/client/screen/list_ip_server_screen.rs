use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, LEFT, TOP};
use crate::clib::m_system::HeThong;
use crate::map::background::NenMap;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien, AV_COLOR};
use crate::model::text_vn::ChuGiaoDien;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use crate::ui::main_list::DanhSachCuon;

pub struct ManNhapMayChu {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub id_select: i32,
    pub h_item: i32,
    pub list: DanhSachCuon,
    pub server_list_status: String,
    refresh: Option<std::sync::mpsc::Receiver<Option<String>>>,
}

impl ManNhapMayChu {
    pub fn new(
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        is_touch: bool,
        sys: &HeThong,
        source: &str,
        refresh_failed: bool,
    ) -> Self {
        let server_list_status = format!(
            "{}:{}{}",
            source,
            sys.list_server.len(),
            if refresh_failed { "!" } else { "" }
        );
        let h_item = h_cmd;
        let w = (w_screen - 20).min(180);
        let mut h = (sys.list_server.len() as i32) * h_item;
        let mut cmx_lim = 0;
        let max_h = h_screen / 5 * 4;
        if h > max_h {
            cmx_lim = h - max_h;
            h = max_h;
        }
        let x = w_screen / 2 - w / 2;
        let y = h_screen / 2 - h / 2 + h_item / 2;
        let vec_choice: Vec<LenhGiaoDien> = sys
            .list_server
            .iter()
            .enumerate()
            .map(|(i, sv)| LenhGiaoDien::new(&sv.name, 0, i as i32, NoiNhanLenh::ListIpServer))
            .collect();
        let id_select = if is_touch { -1 } else { 0 };
        let list = DanhSachCuon::new(
            x,
            y,
            w,
            h,
            h_item,
            sys.list_server.len() as i32,
            cmx_lim,
            id_select,
            vec_choice,
        );
        Self {
            x,
            y,
            w,
            h,
            id_select,
            h_item,
            list,
            server_list_status,
            refresh: None,
        }
    }

    pub fn refresh_in_background(&mut self, url: String) {
        let (send, receive) = std::sync::mpsc::channel();
        self.refresh = Some(receive);
        std::thread::spawn(move || {
            let _ = send.send(crate::clib::m_system::connect_http(&url, 1200));
        });
    }

    pub fn take_refresh(&mut self) -> Option<Option<String>> {
        use std::sync::mpsc::TryRecvError;
        let result = match self.refresh.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        self.refresh = None;
        Some(result)
    }

    pub fn update(
        &mut self,
        key_pressed: &mut [bool; 30],
        key_hold: &mut [bool; 30],
        px: i32,
        py: i32,
        is_pointer_down: bool,
        is_pointer_click: &mut bool,
        bg: &mut NenMap,
        w_screen: i32,
    ) -> Option<usize> {
        let selected = self.list.update(
            key_pressed,
            key_hold,
            px,
            py,
            is_pointer_down,
            is_pointer_click,
        );
        self.id_select = self.list.value;
        if self.id_select >= self.list.vec_cmd.len() as i32 {
            self.id_select = -1;
            self.list.value = -1;
        }
        bg.update_sky(w_screen);
        selected
    }

    pub fn paint(
        &self,
        g: &mut DoHoa,
        bg: &mut NenMap,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        text: &ChuGiaoDien,
        w_screen: i32,
        h_screen: i32,
        h_cmd: i32,
        low_graphic: bool,
    ) {
        bg.paint(g, w_screen, h_screen);
        if let Some(ref img18) = assets.img_18_plus {
            g.draw_image(img18, 0, 0, TOP | LEFT, false);
        }
        let title = format!("{} [{}]", text.listserver, self.server_list_status);
        GiaoDienNen::paint_form_list(
            g,
            assets,
            fonts,
            self.x,
            self.y - self.h_item,
            self.w,
            self.h + self.h_item,
            &title,
            h_cmd,
            low_graphic,
        );
        g.set_clip(self.x, self.y, self.w, self.h);
        g.translate(0, -self.list.cmx);
        if self.id_select > -1 {
            g.set_color(-3689060);
            g.fill_rect(
                self.x + 5,
                self.y + self.id_select * self.h_item + self.h_item / 2 - 11,
                self.w - 10,
                22,
                false,
            );
        }
        let total = self.list.vec_cmd.len();
        for (i, cmd) in self.list.vec_cmd.iter().enumerate() {
            fonts.tahoma_7b_white.draw_string(
                g,
                &cmd.caption,
                self.x + self.w / 2,
                self.y + self.h_item / 2 + (i as i32) * self.h_item - 6,
                ALIGN_CENTER,
                true,
            );
            if i + 1 < total {
                g.set_color(AV_COLOR[4]);
                g.fill_rect(
                    self.x + 8,
                    self.y + ((i as i32) + 1) * self.h_item - 1,
                    self.w - 16,
                    1,
                    true,
                );
            }
        }
        g.reset_trans();
    }
}
