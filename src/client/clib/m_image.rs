use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::{Mutex, OnceLock};
use zip::ZipArchive;

/// RGBA pixel image (`0xAARRGGBB` in `pixels`, row-major).
#[derive(Clone, Debug)]
pub struct Anh {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

static JAR_ASSETS: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();

fn asset_map() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    JAR_ASSETS.get_or_init(|| {
        let packed = include_bytes!(concat!(env!("OUT_DIR"), "/assets.zip"));
        let mut archive = ZipArchive::new(Cursor::new(packed)).expect("embedded asset archive");
        let mut map = HashMap::with_capacity(archive.len());
        for i in 0..archive.len() {
            if let Ok(mut entry) = archive.by_index(i) {
                let mut buf = Vec::with_capacity(entry.size() as usize);
                if entry.read_to_end(&mut buf).is_ok() {
                    map.insert(entry.name().to_owned(), buf);
                }
            }
        }
        Mutex::new(map)
    })
}

/// Reads a raw resource from inside `KnightOnline_v403.jar` (path may start with `/`).
pub fn read_jar_resource(path: &str) -> Option<Vec<u8>> {
    let key = path.trim_start_matches('/');
    let guard = asset_map().lock().ok()?;
    guard.get(key).cloned()
}

pub fn replace_img_to_png(s: &str, from_ext: &str, to_ext: &str) -> String {
    if let Some(dot) = s.rfind('.') {
        let ext = &s[dot + 1..];
        let prefix = &s[..=dot];
        if ext == from_ext {
            return format!("{prefix}{to_ext}");
        }
    }
    s.to_string()
}

impl Anh {
    pub fn from_png_bytes(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let data = &buf[..info.buffer_size()];
        let w = info.width as i32;
        let h = info.height as i32;
        let mut pixels = Vec::with_capacity((w * h) as usize);

        match info.color_type {
            png::ColorType::Rgba => {
                for px in data.chunks_exact(4) {
                    let argb = ((px[3] as u32) << 24)
                        | ((px[0] as u32) << 16)
                        | ((px[1] as u32) << 8)
                        | (px[2] as u32);
                    pixels.push(argb);
                }
            }
            png::ColorType::Rgb => {
                for px in data.chunks_exact(3) {
                    let argb = 0xFF00_0000
                        | ((px[0] as u32) << 16)
                        | ((px[1] as u32) << 8)
                        | (px[2] as u32);
                    pixels.push(argb);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for px in data.chunks_exact(2) {
                    let g = px[0] as u32;
                    let a = px[1] as u32;
                    pixels.push((a << 24) | (g << 16) | (g << 8) | g);
                }
            }
            png::ColorType::Grayscale => {
                for &g in data {
                    let g = g as u32;
                    pixels.push(0xFF00_0000 | (g << 16) | (g << 8) | g);
                }
            }
            _ => return None,
        }

        Some(Self {
            width: w,
            height: h,
            pixels,
        })
    }

    pub fn create_encoded_image(path: &str, zoom_level: i32) -> Option<Self> {
        let full = format!("/x{zoom_level}{path}");
        let mut bytes = read_jar_resource(&full)?;
        for b in &mut bytes {
            *b ^= 3;
        }
        Self::from_png_bytes(&bytes)
    }

    /// Mirrors `CLib.mImage.createImage(String)`.
    pub fn create_image(path: &str) -> Option<Self> {
        let zoom_level = 1;
        let normalized = replace_img_to_png(path, "img", "png");
        if let Some(dot) = normalized.rfind('.') {
            if &normalized[dot + 1..] == "img" {
                return Self::create_encoded_image(&normalized, zoom_level);
            }
        }
        let full = format!("/x{zoom_level}{normalized}");
        let bytes = read_jar_resource(&full)?;
        Self::from_png_bytes(&bytes)
    }

    pub fn create_image_all(path: &str) -> Option<Self> {
        let bytes = read_jar_resource(path)?;
        Self::from_png_bytes(&bytes)
    }

    pub fn create_blank(w: i32, h: i32) -> Self {
        Self {
            width: w,
            height: h,
            pixels: vec![0xFF00_0000; (w.max(0) * h.max(0)) as usize],
        }
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }
}

// Tên dùng trong mô-đun GhostPrompt.
pub use Anh as MImage;
