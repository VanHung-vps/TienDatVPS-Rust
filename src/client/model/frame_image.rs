use crate::clib::m_graphics::DoHoa;
use crate::clib::m_image::Anh;

#[derive(Clone)]
pub struct KhungAnh {
    pub frame_width: i32,
    pub frame_height: i32,
    pub n_frame: i32,
    pub img_frame: Option<Anh>,
    pub id: i32,
}

impl KhungAnh {
    pub fn from_image(img: Option<Anh>, frame_width: i32, frame_height: i32) -> Self {
        let n_frame = img
            .as_ref()
            .map(|i| if frame_height > 0 { i.height / frame_height } else { 0 })
            .unwrap_or(0);
        Self {
            frame_width,
            frame_height,
            n_frame,
            img_frame: img,
            id: -1,
        }
    }

    pub fn draw_frame(
        &self,
        idx: i32,
        x: i32,
        y: i32,
        transform: i32,
        anchor: i32,
        g: &mut DoHoa,
    ) {
        if idx >= 0 && idx < self.n_frame {
            if let Some(ref img) = self.img_frame {
                g.draw_region(
                    img,
                    0,
                    idx * self.frame_height,
                    self.frame_width,
                    self.frame_height,
                    transform,
                    x,
                    y,
                    anchor,
                    true,
                );
            }
        }
    }
}
