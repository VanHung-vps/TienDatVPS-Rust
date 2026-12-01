use crate::clib::m_image::{read_jar_resource, Anh};
use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use std::collections::VecDeque;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const DIGITS: &[u8] = b"0123456789";
const INPUT_DIGITS: &[u8] = b"13579";

const WIDTH: usize = 16;
const HEIGHT: usize = 24;

type MatNaAnh = Vec<Vec<bool>>;

static TEMPLATES: OnceLock<Vec<MauChu>> = OnceLock::new();

#[derive(Clone)]
struct MauChu {
    value: u8,
    bits: [bool; WIDTH * HEIGHT],
    aspect: f64,
    height: usize,
    count: usize,
}

pub struct MaDietMa403;

impl MaDietMa403 {
    /// Decode only the small PNG used by the server's image 9999.
    pub fn read_png(bytes: &[u8]) -> Option<String> {
        let reader = png::Decoder::new(Cursor::new(bytes)).read_info().ok()?;
        let info = reader.info();
        if !(8..=512).contains(&info.width) || !(5..=128).contains(&info.height) {
            return None;
        }
        Self::read(&Anh::from_png_bytes(bytes)?)
    }

    pub fn read(image: &Anh) -> Option<String> {
        let (width, height) = (image.width, image.height);

        if width < 8 || width > 512 || height < 5 || height > 128 {
            return None;
        }
        if image.pixels.len() != (width * height) as usize {
            return None;
        }

        let library = templates();
        let mut answer: Option<String> = None;

        // 0: Yellow
        // 1: White
        // 2: Dark
        for mode in 0..3 {
            let pixels = mask(image, mode);

            if let Some(candidate) = read_mask(&pixels, library) {
                if let Some(previous) = &answer {
                    if previous != &candidate {
                        return None;
                    }
                }

                answer = Some(candidate);
            }
        }

        answer
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ThaoTacDietMa403 {
    RequestImage,
    PressKey(u8),
}

/// Per-challenge work. Dropping a receiver discards results from a previous ghost.
#[derive(Default)]
pub struct XacMinhDietMa403 {
    target: Option<i32>,
    generation: u64,
    pending_images: VecDeque<u64>,
    next_request: Option<Instant>,
    reader: Option<Receiver<Option<String>>>,
    attempted: bool,
    keys: VecDeque<u8>,
    next_key: Option<Instant>,
}

impl XacMinhDietMa403 {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn cancel(&mut self) {
        // Image replies have no challenge ID. Keep their FIFO markers on the
        // same connection so a late old reply cannot become the new ghost's code.
        let pending_images = std::mem::take(&mut self.pending_images);
        let generation = self.generation.wrapping_add(1);
        *self = Self {
            generation,
            pending_images,
            ..Self::default()
        };
    }

    pub fn update(&mut self, target: Option<i32>, now: Instant) -> Option<ThaoTacDietMa403> {
        if self.target != target {
            self.cancel();
            self.target = target;
        }
        target?;
        if let Some(reader) = &self.reader {
            match reader.try_recv() {
                Ok(code) => {
                    self.reader = None;
                    if let Some(code) = code.filter(|code| {
                        code.len() == 5 && code.bytes().all(|b| INPUT_DIGITS.contains(&b))
                    }) {
                        self.keys = code.bytes().map(|b| b - b'0').collect();
                        self.next_key = Some(now);
                    }
                }
                Err(TryRecvError::Disconnected) => self.reader = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if !self.keys.is_empty() && self.next_key.is_none_or(|due| now >= due) {
            self.next_key = Some(now + Duration::from_millis(180));
            return self.keys.pop_front().map(ThaoTacDietMa403::PressKey);
        }
        // The Java image request repeats after 120 game ticks when no image arrives.
        if !self.attempted
            && self.pending_images.len() < 8
            && self.next_request.is_none_or(|due| now >= due)
        {
            self.pending_images.push_back(self.generation);
            self.next_request = Some(now + Duration::from_millis(4800));
            return Some(ThaoTacDietMa403::RequestImage);
        }
        None
    }

    pub fn receive_image(&mut self, bytes: &[u8]) {
        let Some(generation) = self.pending_images.pop_front() else {
            return;
        };
        if generation != self.generation
            || self.target.is_none()
            || self.attempted
            || bytes.len() > 1_048_576
        {
            return;
        }
        self.attempted = true;
        let bytes = bytes.to_vec();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("knight-captcha".into())
            .spawn(move || {
                let _ = tx.send(MaDietMa403::read_png(&bytes));
            })
            .is_ok()
        {
            self.reader = Some(rx);
        }
    }
}

fn read_mask(pixels: &MatNaAnh, library: &[MauChu]) -> Option<String> {
    let height = pixels.len();
    let width = pixels.first()?.len();

    let mut regions: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;

    // Segment glyphs by vertical projection.
    for x in 0..=width {
        let ink = x < width && (0..height).any(|y| pixels[y][x]);

        if ink {
            if start.is_none() {
                start = Some(x);
            }
        } else if let Some(left) = start.take() {
            regions.push((left, x));
        }
    }

    if regions.len() != 5 {
        return None;
    }

    let mut answer = String::with_capacity(5);

    for (left, right) in regions {
        let observed = glyph(b'?', pixels, left, 0, right, height)?;

        if observed.height < 5 || observed.count < 5 {
            return None;
        }

        let mut scores = [0.0_f64; 10];

        for template in library {
            let score = similarity(&observed, template);
            let index = (template.value - b'0') as usize;

            if score > scores[index] {
                scores[index] = score;
            }
        }

        let mut best = 0;

        for i in 1..scores.len() {
            if scores[i] > scores[best] {
                best = i;
            }
        }

        let mut second = 0.0_f64;

        for i in 0..scores.len() {
            if i != best {
                second = second.max(scores[i]);
            }
        }

        let margin = if scores[best] >= 0.999999 {
            0.02
        } else {
            0.075
        };

        let digit = DIGITS[best];

        if !INPUT_DIGITS.contains(&digit) || scores[best] < 0.88 || scores[best] - second < margin {
            return None;
        }

        answer.push(digit as char);
    }

    Some(answer)
}

fn similarity(first: &MauChu, second: &MauChu) -> f64 {
    let mut intersect = 0;
    let mut a = 0;
    let mut b = 0;

    for i in 0..first.bits.len() {
        if first.bits[i] {
            a += 1;
        }

        if second.bits[i] {
            b += 1;
        }

        if first.bits[i] && second.bits[i] {
            intersect += 1;
        }
    }

    if a + b == 0 {
        return 0.0;
    }

    let aspect = first.aspect.min(second.aspect) / first.aspect.max(second.aspect);

    (2.0 * intersect as f64 / (a + b) as f64) * (0.85 + 0.15 * aspect)
}

fn mask(image: &Anh, mode: u8) -> MatNaAnh {
    let width = image.width as usize;
    let height = image.height as usize;

    let mut result = vec![vec![false; width]; height];

    for y in 0..height {
        for x in 0..width {
            let pixel = image.pixels[y * width + x];
            let [alpha, r, g, b] = pixel.to_be_bytes();

            result[y][x] = alpha >= 150
                && match mode {
                    0 => r >= 160 && g >= 140 && b < 140,
                    1 => r >= 180 && g >= 180 && b >= 180,
                    _ => r < 100 && g < 100 && b < 100,
                };
        }
    }

    result
}

fn glyph(
    value: u8,
    pixels: &MatNaAnh,
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
) -> Option<MauChu> {
    let mut min_x = right;
    let mut min_y = bottom;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut count = 0;

    for y in top..bottom {
        for x in left..right {
            if pixels[y][x] {
                min_x = min_x.min(x);
                min_y = min_y.min(y);

                max_x = max_x.max(x);
                max_y = max_y.max(y);

                count += 1;
            }
        }
    }

    if count == 0 {
        return None;
    }

    let w = max_x - min_x + 1;
    let h = max_y - min_y + 1;

    let mut bits = [false; WIDTH * HEIGHT];

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            bits[y * WIDTH + x] = pixels[min_y + y * h / HEIGHT][min_x + x * w / WIDTH];
        }
    }

    Some(MauChu {
        value,
        bits,
        aspect: w as f64 / h as f64,
        height: h,
        count,
    })
}

fn templates() -> &'static [MauChu] {
    TEMPLATES.get_or_init(|| {
        let mut result = Vec::new();

        // Load native bitmap fonts.
        for name in ["tahoma_7b", "tahoma_7", "tahoma_8b", "number"] {
            load_native_font(&mut result, name);
        }

        // Load fallback system fonts.
        load_system_fonts(&mut result);

        result
    })
}

fn read_u16_be(reader: &mut impl Read) -> Option<u16> {
    let mut bytes = [0_u8; 2];

    reader.read_exact(&mut bytes).ok()?;

    Some(u16::from_be_bytes(bytes))
}

fn load_native_font(result: &mut Vec<MauChu>, name: &str) {
    let png = if name == "tahoma_8b" {
        format!("{}.png", name)
    } else {
        format!("{}_yellow.png", name)
    };

    let data_path = format!("/mfont/{name}");
    let image_path = format!("/mfont/{png}");

    let data = match read_jar_resource(&data_path) {
        Some(data) => data,
        None => return,
    };

    let image = match Anh::create_image(&image_path) {
        Some(image) => image,
        None => return,
    };

    let mut input = Cursor::new(data);

    let size = match read_u16_be(&mut input) {
        Some(size) => size,
        None => return,
    };

    for i in 0..size {
        let (x, y, w, h) = match (
            read_u16_be(&mut input),
            read_u16_be(&mut input),
            read_u16_be(&mut input),
            read_u16_be(&mut input),
        ) {
            (Some(x), Some(y), Some(w), Some(h)) => (x as u32, y as u32, w as u32, h as u32),
            _ => break,
        };

        if i < 1 || i > 10 {
            continue;
        }

        let digit = b'0' + (i - 1) as u8;

        if w == 0 || h == 0 || x + w > image.width as u32 || y + h > image.height as u32 {
            continue;
        }

        let mut subimage = Anh {
            width: w as i32,
            height: h as i32,
            pixels: Vec::with_capacity((w * h) as usize),
        };
        for row in y..y + h {
            let start = (row * image.width as u32 + x) as usize;
            subimage
                .pixels
                .extend_from_slice(&image.pixels[start..start + w as usize]);
        }

        add_variants(result, digit, &mask(&subimage, 0));
    }
}

fn add_variants(result: &mut Vec<MauChu>, digit: u8, pixels: &MatNaAnh) {
    let h = pixels.len();

    if h == 0 {
        return;
    }

    let w = pixels[0].len();

    for shear in -2_i32..=2 {
        let mut shifted = vec![vec![false; w + 4]; h];

        for y in 0..h {
            for x in 0..w {
                if pixels[y][x] {
                    let offset = (shear as f32 * (h - 1 - y) as f32 / (h - 1).max(1) as f32 + 0.5)
                        .floor() as i32;

                    let nx = x as i32 + 2 + offset;

                    if nx >= 0 && nx < (w + 4) as i32 {
                        shifted[y][nx as usize] = true;
                    }
                }
            }
        }

        if let Some(template) = glyph(digit, &shifted, 0, 0, w + 4, h) {
            result.push(template);
        }
    }
}

fn load_system_fonts(result: &mut Vec<MauChu>) {
    let fonts = [
        "arial.ttf",
        "arialbd.ttf",
        "ariali.ttf",
        "arialbi.ttf",
        "tahoma.ttf",
        "tahomabd.ttf",
        "verdana.ttf",
        "verdanab.ttf",
        "verdanai.ttf",
        "verdanaz.ttf",
        "segoeui.ttf",
        "segoeuib.ttf",
        "segoeuii.ttf",
        "segoeuiz.ttf",
    ];

    let windows_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());

    let font_dir = Path::new(&windows_dir).join("Fonts");

    for name in fonts {
        let path = font_dir.join(name);

        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(_) => continue,
        };

        let font = match FontArc::try_from_vec(data) {
            Ok(font) => font,
            Err(_) => continue,
        };

        for size in 9..=18 {
            for &digit in DIGITS {
                let pixels = render_digit(&font, digit, size);

                if let Some(template) = glyph(digit, &pixels, 0, 0, 40, 32) {
                    result.push(template);
                }
            }
        }
    }
}

fn render_digit(font: &FontArc, digit: u8, size: u32) -> MatNaAnh {
    let mut pixels = vec![vec![false; 40]; 32];

    let scale = PxScale::from(size as f32);
    let scaled = font.as_scaled(scale);

    let mut character = scaled.glyph_id(digit as char).with_scale(scale);

    character.position = point(8.0, 24.0);

    if let Some(outlined) = font.outline_glyph(character) {
        let bounds = outlined.px_bounds();

        outlined.draw(|x, y, coverage| {
            let px = bounds.min.x as i32 + x as i32;
            let py = bounds.min.y as i32 + y as i32;

            if px >= 0 && px < 40 && py >= 0 && py < 32 && coverage >= 0.5 {
                pixels[py as usize][px as usize] = true;
            }
        });
    }

    pixels
}

// Battle registration captcha (CT). Independent of GhostCaptcha403.
pub(crate) const CT_VERIFY_ID: i16 = 33466_u16 as i16;
pub(crate) const CT_VERIFY_KIND: i16 = 0;

// Java resolves these IDs through the client configuration, not fixed constants.
pub const CT_CAPTCHA_NPC_KEY: &str = "appjava_ct.captcha_npc";
pub const CT_CAPTCHA_MENU_KEY: &str = "appjava_ct.captcha_menu";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThaoTacMaChienTruong {
    Submit { dialog_id: i16, menu_id: i16, code: String },
}

#[derive(Default)]
pub struct XacMinhChienTruong {
    dialog: Option<(i16, i16)>,
    pub text: String,
    pub input: String,
}

impl XacMinhChienTruong {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_active(&self) -> bool {
        self.dialog.is_some()
    }

    // Called by the dialog handler after it identifies the CT dialog type.
    pub fn open(&mut self, dialog_id: i16, menu_id: i16, text: &str) {
        self.reset();
        self.dialog = Some((dialog_id, menu_id));
        self.text = text.to_owned();
    }

    // Match both the dialog type and configured NPC ID, as Java does.
    pub fn open_checked(
        &mut self,
        is_input_dialog: bool,
        dialog_id: i16,
        expected_npc_id: i16,
        menu_id: i16,
        text: &str,
    ) -> bool {
        if !is_input_dialog || dialog_id != expected_npc_id {
            self.reset();
            return false;
        }
        if self.dialog != Some((dialog_id, menu_id)) || self.text != text {
            self.open(dialog_id, menu_id, text);
        }
        true
    }

    pub fn set_input(&mut self, input: &str) {
        if self.is_active() {
            self.input = input.to_owned();
        }
    }

    // Validate the code entered by the player, independently of the dialog text.
    pub fn validate_input(input: &str) -> Option<String> {
        let code = input.trim().to_ascii_lowercase();
        if code.len() == 4 && code.bytes().all(|b| b.is_ascii_alphanumeric()) {
            Some(code)
        } else {
            None
        }
    }

    // Port of ModAutoCaptchaCt's text parser. Java trims, lowercases, then
    // returns the first four consecutive ASCII letters/digits, if present.
    pub fn read_code_from_text(text: &str) -> Option<String> {
        let normalized = text.trim_matches(|c: char| c <= '\u{0020}').to_lowercase();
        normalized.as_bytes().windows(4)
            .find(|part| part.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
            .and_then(|part| std::str::from_utf8(part).ok())
            .map(str::to_owned)
    }

    // Preserve the source priority in the Java class. The dialog handler
    // supplies the extracted first field and the last server message.
    pub fn read_dialog_code(
        &self,
        first_field_text: Option<&str>,
        last_message: Option<&str>,
    ) -> Option<String> {
        self.dialog?;
        Self::read_code_from_text(&self.text)
            .or_else(|| first_field_text.and_then(Self::read_code_from_text))
            .or_else(|| last_message.and_then(Self::read_code_from_text))
    }

    // Produce the CT submission action for the registration controller.
    // Sending via the game's service and closing its dialog are caller duties.
    pub fn confirm_from_dialog(
        &mut self,
        first_field_text: Option<&str>,
        last_message: Option<&str>,
    ) -> Option<ThaoTacMaChienTruong> {
        self.input = self.read_dialog_code(first_field_text, last_message)?;
        self.confirm()
    }

    // Return a submission action. The caller sends the real game packet.
    // Do not close/reset until the caller confirms that the send succeeded.
    pub fn confirm(&mut self) -> Option<ThaoTacMaChienTruong> {
        let (dialog_id, menu_id) = self.dialog?;
        let code = Self::validate_input(&self.input)?;
        Some(ThaoTacMaChienTruong::Submit { dialog_id, menu_id, code })
    }

    pub fn finish_submit(&mut self, sent: bool) {
        if sent {
            self.reset();
        }
    }

    pub fn cancel(&mut self) {
        self.reset();
    }
}

#[cfg(test)]
mod ct_captcha_tests {
    use super::*;

    #[test]
    fn ct_manual_confirmation_and_send_result() {
        let mut ct = XacMinhChienTruong::default();
        assert!(!ct.open_checked(false, 10, 10, 20, "test"));
        assert!(!ct.open_checked(true, 9, 10, 20, "test"));
        assert!(ct.open_checked(true, 10, 10, 20, "test"));
        ct.set_input(" A1B2 ");
        assert_eq!(ct.confirm(), Some(ThaoTacMaChienTruong::Submit {
            dialog_id: 10, menu_id: 20, code: "a1b2".to_owned(),
        }));
        ct.finish_submit(false);
        assert!(ct.is_active());
        ct.finish_submit(true);
        assert!(!ct.is_active());
        assert_eq!(ct.confirm(), None);
    }

    #[test]
    fn ct_java_text_parser() {
        for (input, expected) in [
            (" A1B2 ", Some("a1b2")),
            ("! A1B2 / C3D4", Some("a1b2")),
            ("abcdef", Some("abcd")),
            ("a-b-c-d", None),
            ("123", None),
            ("", None),
        ] {
            assert_eq!(XacMinhChienTruong::read_code_from_text(input).as_deref(), expected);
        }
    }

    #[test]
    fn ct_java_source_priority_and_submit() {
        let mut ct = XacMinhChienTruong::default();
        assert_eq!(ct.read_dialog_code(Some("a1b2"), Some("c3d4")), None);
        assert!(ct.open_checked(true, 10, 10, 20, "A1B2"));
        assert_eq!(ct.read_dialog_code(Some("c3d4"), Some("e5f6")).as_deref(), Some("a1b2"));
        assert!(ct.open_checked(true, 10, 10, 20, "?!"));
        assert_eq!(ct.read_dialog_code(Some("C3D4"), Some("e5f6")).as_deref(), Some("c3d4"));
        assert_eq!(ct.read_dialog_code(Some("?!"), Some("E5F6")).as_deref(), Some("e5f6"));
        assert_eq!(ct.confirm_from_dialog(None, Some("E5F6")), Some(ThaoTacMaChienTruong::Submit {
            dialog_id: 10, menu_id: 20, code: "e5f6".to_owned(),
        }));
        ct.finish_submit(true);
        assert!(!ct.is_active());
    }

    #[test]
    fn ct_rejects_invalid_manual_input() {
        for input in ["", "123", "12345", "a-bc", "á123"] {
            assert_eq!(XacMinhChienTruong::validate_input(input), None);
        }
        assert_eq!(XacMinhChienTruong::validate_input(" 9Z0Q ").as_deref(), Some("9z0q"));
    }
}
