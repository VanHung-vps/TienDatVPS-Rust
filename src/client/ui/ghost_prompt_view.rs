use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER};
use crate::clib::m_graphics::{DoHoa, BOTTOM, HCENTER};
use crate::clib::m_image::Anh;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const IMAGE_RETRY: Duration = Duration::from_millis(4800);
const MAX_PENDING_IMAGES: usize = 8;
const CODE_LENGTH: usize = 5;

/// Displays the challenge image and the keys the player has pressed.
#[derive(Default)]
pub(crate) struct GhostPrompt {
    target: Option<i32>,
    generation: u64,
    pending_images: VecDeque<u64>,
    next_request: Option<Instant>,
    pub(crate) image: Option<Anh>,
    pub(crate) entered: String,
}

impl GhostPrompt {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn cancel(&mut self) {
        self.set_target(None);
    }

    pub(crate) fn set_target(&mut self, target: Option<i32>) {
        if self.target == target {
            return;
        }
        self.target = target;
        self.generation = self.generation.wrapping_add(1);
        self.next_request = None;
        self.image = None;
        self.entered.clear();
    }

    pub(crate) fn needs_image(&mut self, now: Instant) -> bool {
        if self.target.is_none()
            || self.image.is_some()
            || self.pending_images.len() >= MAX_PENDING_IMAGES
            || self.next_request.is_some_and(|due| now < due)
        {
            return false;
        }
        self.pending_images.push_back(self.generation);
        self.next_request = Some(now + IMAGE_RETRY);
        true
    }

    pub(crate) fn receive_image(&mut self, bytes: &[u8]) {
        // Replies have no challenge ID. Match them to requests in connection order.
        if self.pending_images.pop_front() != Some(self.generation)
            || self.target.is_none()
            || self.image.is_some()
            || bytes.len() > 1_048_576
        {
            return;
        }
        let mut decoder = png::Decoder::new(bytes);
        let Ok(info) = decoder.read_header_info() else {
            return;
        };
        if !(1..=512).contains(&info.width) || !(1..=128).contains(&info.height) {
            return;
        }
        self.image = Anh::from_png_bytes(bytes)
            .filter(|image| image.pixels.len() == (image.width * image.height) as usize);
    }

    pub(crate) fn record_key(&mut self, digit: u8) {
        if self.target.is_none() || !matches!(digit, 1 | 3 | 5 | 7 | 9) {
            return;
        }
        if self.entered.len() == CODE_LENGTH {
            self.entered.clear();
        }
        self.entered.push(char::from(b'0' + digit));
    }

    pub(crate) fn paint_above(&self, g: &mut DoHoa, fonts: &BoPhongChu, x: i32, bottom: i32) {
        let Some(image) = &self.image else { return };
        g.draw_image(image, x, bottom, HCENTER | BOTTOM, false);
        if !self.entered.is_empty() {
            fonts.tahoma_7b_white.draw_string(
                g,
                &self.entered,
                x,
                bottom - image.height - 6,
                ALIGN_CENTER,
                false,
            );
        }
    }
}
