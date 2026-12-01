#![allow(dead_code)]
#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod clib;
mod clipboard;
mod effect;
mod full_parity;
mod game_canvas;
mod game_objects;
mod map;
mod managed_client;
mod model;
mod net;
mod screen;
mod skill;
mod ui;

use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Icon, Window, WindowId};

use clib::m_graphics::DoHoa;
use game_canvas::KhungGame;

/// Logical game canvas and initial Windows client area in pixels.
const DEFAULT_W: i32 = 300;
const DEFAULT_H: i32 = 300;
const TICK_MS: u64 = 40;
const NATIVE_WIDTH: u32 = DEFAULT_W as u32;
const NATIVE_HEIGHT: u32 = DEFAULT_H as u32;

const INITIAL_WINDOW_SIZE: PhysicalSize<u32> = PhysicalSize::new(NATIVE_WIDTH, NATIVE_HEIGHT);
const MAX_TAB_SIZE: PhysicalSize<u32> = PhysicalSize::new(1920, 1400);
// Keep enough logical room for both inventory columns while enlarging the original sprites.
const PREFERRED_UI_SIDE: f64 = 350.0;
const MAX_UI_ZOOM: f64 = 1.5;

fn managed_canvas_size(window: PhysicalSize<u32>) -> PhysicalSize<u32> {
    let width = window.width.clamp(NATIVE_WIDTH, MAX_TAB_SIZE.width);
    let height = window.height.clamp(NATIVE_HEIGHT, MAX_TAB_SIZE.height);
    let zoom = (f64::from(width.min(height)) / PREFERRED_UI_SIDE).clamp(1.0, MAX_UI_ZOOM);
    PhysicalSize::new(
        (f64::from(width) / zoom).round() as u32,
        (f64::from(height) / zoom).round() as u32,
    )
}

#[derive(Clone, Copy)]
struct VungHienThi {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    canvas_size: PhysicalSize<u32>,
    pixel_aligned: bool,
}

impl VungHienThi {
    fn fit(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let scale = (width / NATIVE_WIDTH).min(height / NATIVE_HEIGHT);
        let (view_w, view_h) = if scale > 0 {
            (NATIVE_WIDTH * scale, NATIVE_HEIGHT * scale)
        } else {
            let (w, h) = (u64::from(width), u64::from(height));
            let (sw, sh) = (u64::from(NATIVE_WIDTH), u64::from(NATIVE_HEIGHT));
            if w * sh <= h * sw {
                (width, (w * sh / sw).max(1) as u32)
            } else {
                ((h * sw / sh).max(1) as u32, height)
            }
        };
        Some(Self {
            x: (width - view_w) / 2,
            y: (height - view_h) / 2,
            width: view_w,
            height: view_h,
            canvas_size: INITIAL_WINDOW_SIZE,
            pixel_aligned: false,
        })
    }

    fn fill(width: u32, height: u32, canvas_size: PhysicalSize<u32>) -> Option<Self> {
        (width > 0 && height > 0).then_some(Self { x: 0, y: 0, width, height, canvas_size, pixel_aligned: true })
    }

    fn blit(self, pixels: &[u32], buffer: &mut [u32], width: u32, height: u32) {
        if self.canvas_size == PhysicalSize::new(width, height)
            && self.width == width && self.height == height
        {
            buffer.copy_from_slice(pixels);
            return;
        }
        if self.width != width || self.height != height {
            buffer.fill(0x171313);
        }

        let stride = width as usize;
        let (sw, sh) = (self.canvas_size.width as usize, self.canvas_size.height as usize);
        let (dw, dh) = (self.width as usize, self.height as usize);
        let (x, y) = (self.x as usize, self.y as usize);
        let scale = dw / sw;
        if scale > 0 && sw * scale == dw && sh * scale == dh {
            for (sy, source) in pixels.chunks_exact(sw).enumerate() {
                let start = (y + sy * scale) * stride;
                let rows = &mut buffer[start..start + scale * stride];
                let (first_row, copies) = rows.split_at_mut(stride);
                let first_row = &mut first_row[x..x + dw];
                for (block, &pixel) in first_row.chunks_exact_mut(scale).zip(source) {
                    block.fill(pixel);
                }
                for row in copies.chunks_exact_mut(stride) {
                    row[x..x + dw].copy_from_slice(first_row);
                }
            }
        } else {
            for dy in 0..dh {
                let source = (dy * sh / dh) * sw;
                let dest = (y + dy) * stride + x;
                for (dx, target) in buffer[dest..dest + dw].iter_mut().enumerate() {
                    *target = pixels[source + dx * sw / dw];
                }
            }
        }
    }

    fn pointer(self, x: f64, y: f64, clamp_outside: bool) -> Option<(i32, i32)> {
        let x = x - f64::from(self.x);
        let y = y - f64::from(self.y);
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        if !clamp_outside && !(x >= 0.0 && x < w && y >= 0.0 && y < h) {
            return None;
        }
        let (x, y) = if self.pixel_aligned {
            (x.floor() + 0.5, y.floor() + 0.5)
        } else {
            (x, y)
        };
        let (canvas_w, canvas_h) = (self.canvas_size.width as i32, self.canvas_size.height as i32);
        Some((
            ((x * f64::from(canvas_w) / w) as i32).clamp(0, canvas_w - 1),
            ((y * f64::from(canvas_h) / h) as i32).clamp(0, canvas_h - 1),
        ))
    }
}

#[cfg(test)]
mod viewport_tests {
    use super::*;

    #[test]
    fn managed_tab_fills_the_client_area_and_maps_clicks_on_both_axes() {
        let (width, height) = (330, 350);
        let canvas_size = managed_canvas_size(PhysicalSize::new(width, height));
        let view = VungHienThi::fill(width, height, canvas_size).unwrap();
        assert_eq!((view.x, view.y, view.width, view.height), (0, 0, width, height));
        assert_eq!(view.pointer(165.0, 175.0, false), Some((165, 175)));
        assert_eq!(view.pointer(329.0, 349.0, false), Some((329, 349)));
        assert!(view.pointer(329.0, 350.0, false).is_none());
        let mut source = vec![0x6da4d2; (width * height) as usize];
        source[width as usize] = 0x52a544;
        let mut dest = vec![0; (width * height) as usize];
        view.blit(&source, &mut dest, width, height);
        assert_eq!(dest, source);
    }

    #[test]
    fn resizing_a_managed_tab_reflows_inventory_and_preserves_action_hit_testing() {
        use knight_client::managed::{CauHinhFarm, CauHinhMoGame, VERSION};
        use crate::screen::tab_screen::ThaoTacTab;

        let (_sender, commands) = std::sync::mpsc::channel();
        let managed = managed_client::ClientTuDong::new(CauHinhMoGame {
            version: VERSION,
            username: "fixture".into(),
            password: "fixture".into(),
            server: "Chiến Thần".into(),
            slot: 2,
            proxy: None,
            hidden: true,
            compact: false,
            black: false,
            width: 500,
            height: 500,
            farm: CauHinhFarm::default(),
        }, commands);
        let mut app = UngDungGame::with_managed(Some(managed));
        app.canvas.load_demo_phase3("hud_tab");
        assert_eq!(app.canvas.game.tab_screen.w_long, 0);
        let cell_size = app.canvas.game.tab_screen.w_one_item;

        app.set_window_size(PhysicalSize::new(500, 500));
        app.canvas.paint(&mut app.graphics);
        let view = app.viewport().unwrap();
        assert_eq!((view.width, view.height), (500, 500));
        assert_eq!((app.graphics.width, app.graphics.height), (500, 500));
        assert_eq!((view.canvas_size.width, view.canvas_size.height), (350, 350));
        assert_eq!(app.graphics.buffer.len(), 500 * 500);
        assert_eq!(app.canvas.game.camera_main.x_limit, app.canvas.load_map.limit_w);
        assert_eq!(app.canvas.game.camera_main.y_limit, app.canvas.load_map.limit_h);
        let game = &mut app.canvas.game;
        let tab = &mut game.tab_screen;
        assert_eq!((tab.w_screen, tab.h_screen), (350, 350));
        assert_eq!(tab.w_one_item, cell_size);
        assert!(tab.w_long > 0 && tab.x_begin + tab.w_black < tab.x_long);
        assert!(tab.x_long + tab.w_long <= tab.w_screen && tab.y_long + tab.h_small <= tab.h_screen);

        let screen = |x, y| {
            let scale = 500.0 / f64::from(view.canvas_size.width);
            (((f64::from(x) + 0.5) * scale).floor(), ((f64::from(y) + 0.5) * scale).floor())
        };
        let cell_x = tab.x_begin + cell_size + 5;
        let cell_y = tab.y_begin + 5;
        let (screen_x, screen_y) = screen(cell_x, cell_y);
        let (x, y) = view.pointer(screen_x, screen_y, false).unwrap();
        assert_eq!((x, y), (cell_x, cell_y));
        assert_eq!(tab.handle_click(x, y, &game.player, &game.inven, &game.skills, &game.rebuild, false), ThaoTacTab::None);
        assert_eq!(tab.id_select, 1);
        let use_x = tab.x_long + tab.w_long / 4;
        let use_y = tab.y_long + tab.h_small - 39;
        let (screen_x, screen_y) = screen(use_x, use_y);
        let (x, y) = view.pointer(screen_x, screen_y, false).unwrap();
        assert_eq!((x, y), (use_x, use_y));
        assert_eq!(tab.handle_click(x, y, &game.player, &game.inven, &game.skills, &game.rebuild, false), ThaoTacTab::UseInventoryItem { idx: 1 });

        app.set_window_size(INITIAL_WINDOW_SIZE);
        assert_eq!(app.canvas.game.tab_screen.w_long, 0);
        assert!(app.canvas.game.tab_screen.cell_tooltips_enabled());
    }

    #[test]
    fn native_rectangles_share_pixel_boundaries_with_the_pointer() {
        let view = VungHienThi::fill(5, 5, PhysicalSize::new(3, 3)).unwrap();
        let mut graphics = DoHoa::new(5, 5);
        graphics.resize_view(5, 5, 3, 3);
        graphics.translate(-1, 0);
        graphics.set_clip(1, 0, 3, 3);
        let stripes = [0x121212, 0xfff5e5, 0x5f2411];
        for (x, color) in stripes.iter().copied().enumerate() {
            graphics.set_color(color);
            graphics.fill_rect(x as i32 + 1, 0, 1, 3, false);
        }
        for (x, pixel) in graphics.buffer.iter().enumerate() {
            let (sample, _) = view.pointer((x % 5) as f64, (x / 5) as f64, false).unwrap();
            assert_eq!(*pixel, stripes[sample as usize] as u32);
        }
        graphics.set_color(0x224466);
        graphics.draw_rect(1, 1, 2, 1, false);
        assert_eq!(graphics.buffer.chunks_exact(5).filter(|row| row[2] == 0x224466).count(), 2);
    }

    #[test]
    fn a_glyph_keeps_the_same_shape_when_drawn_at_different_pixel_offsets() {
        use crate::clib::m_image::Anh;

        let mut graphics = DoHoa::new(15, 6);
        graphics.resize_view(15, 6, 10, 4);
        let glyph = Anh { width: 2, height: 2, pixels: vec![0xffeeeeee, 0, 0, 0xffeeeeee] };
        graphics.draw_glyph(&glyph, [0, 0, 2, 2], 0, 0);
        graphics.draw_glyph(&glyph, [0, 0, 2, 2], 5, 0);
        for row in graphics.buffer.chunks_exact(15).take(3) {
            assert_eq!(row[..3], row[7..10]);
        }
        assert_eq!(graphics.buffer[0], 0xeeeeee);
        assert_eq!(graphics.buffer[2], 0);
    }

    #[test]
    fn pixel_blocks_and_clicks_match_after_a_fractional_window_resize() {
        let (w, h) = (812, 792);
        let view = VungHienThi::fit(w, h).unwrap();
        assert_eq!((view.width, view.height), (600, 600));
        assert_eq!((view.x, view.y), (106, 96));
        let mut source = vec![0u32; (NATIVE_WIDTH * NATIVE_HEIGHT) as usize];
        source[0] = 0x00ff00;
        source[1] = 0xff0000;
        source[NATIVE_WIDTH as usize] = 0x0000ff;
        let mut dest = vec![0u32; (w * h) as usize];
        view.blit(&source, &mut dest, w, h);
        for (dy, expected) in [vec![0x00ff00, 0x00ff00, 0xff0000, 0xff0000],
                               vec![0x00ff00, 0x00ff00, 0xff0000, 0xff0000],
                               vec![0x0000ff, 0x0000ff, 0, 0]].iter().enumerate() {
            let start = (view.y as usize + dy) * w as usize + view.x as usize;
            assert_eq!(&dest[start..start + 4], expected);
            assert_eq!(dest[start - 1], 0x171313);
        }
        assert_eq!(view.pointer(107.9, 97.9, false), Some((0, 0)));
        assert_eq!(view.pointer(108.0, 98.0, false), Some((1, 1)));
        assert_eq!(view.pointer(105.0, 98.0, false), None);
    }

    #[test]
    fn the_initial_client_area_is_300_physical_pixels_on_each_side() {
        assert_eq!(INITIAL_WINDOW_SIZE, PhysicalSize::new(300, 300));
        let view = VungHienThi::fit(375, 375).unwrap();
        assert_eq!((view.x, view.y, view.width, view.height), (37, 37, 300, 300));
    }

    #[test]
    fn item_tooltips_require_an_exact_300_pixel_window_in_both_dimensions() {
        let mut app = UngDungGame::new();
        assert!(app.canvas.game.tab_screen.cell_tooltips_enabled());
        for size in [(301, 300), (300, 301), (600, 600)] {
            app.set_window_size(PhysicalSize::new(size.0, size.1));
            assert!(!app.canvas.game.tab_screen.cell_tooltips_enabled());
            assert_eq!((app.canvas.w, app.canvas.h), (300, 300));
        }
        app.set_window_size(PhysicalSize::new(300, 300));
        assert!(app.canvas.game.tab_screen.cell_tooltips_enabled());
    }

    #[test]
    fn pointer_and_picture_share_the_aspect_fitted_area() {
        let wide = VungHienThi::fit(1000, DEFAULT_H as u32).unwrap();
        assert_eq!((wide.width, wide.height), (300, 300));
        assert_eq!(wide.pointer(f64::from(wide.x), 0.0, false), Some((0, 0)));
        assert_eq!(wide.pointer(f64::from(wide.x) - 1.0, 0.0, false), None);
        assert_eq!(wide.pointer(999.0, 299.0, true), Some((299, 299)));
        let tall = VungHienThi::fit(DEFAULT_W as u32, 1000).unwrap();
        assert_eq!((tall.width, tall.height), (300, 300));
        assert_eq!(tall.pointer(0.0, f64::from(tall.y) - 1.0, false), None);
        assert!(VungHienThi::fit(0, 0).is_none());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChamTro {
    Press(i32, i32, i64),
    Drag(i32, i32),
    Release(Option<(i32, i32)>, i64),
}

struct UngDungGame {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    canvas: KhungGame,
    graphics: DoHoa,
    next_tick: Instant,
    cursor_x: f64,
    cursor_y: f64,
    win_w: u32,
    win_h: u32,
    modifiers: ModifiersState,
    pointer_input: VecDeque<ChamTro>,
    mouse_held: bool,
    managed: Option<managed_client::ClientTuDong>,
}

impl UngDungGame {
    fn new() -> Self {
        Self::with_managed(None)
    }

    fn with_managed(managed: Option<managed_client::ClientTuDong>) -> Self {
        let canvas = if managed.is_some() {
            KhungGame::with_server_discovery(DEFAULT_W, DEFAULT_H, false)
        } else {
            KhungGame::new(DEFAULT_W, DEFAULT_H)
        };
        Self {
            window: None,
            surface: None,
            canvas,
            graphics: DoHoa::new(DEFAULT_W, DEFAULT_H),
            next_tick: Instant::now(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            win_w: DEFAULT_W as u32,
            win_h: DEFAULT_H as u32,
            modifiers: ModifiersState::empty(),
            pointer_input: VecDeque::new(),
            mouse_held: false,
            managed,
        }
    }

    fn set_window_size(&mut self, size: PhysicalSize<u32>) {
        if (self.win_w, self.win_h) != (size.width, size.height) {
            self.cancel_pointer_input();
        }
        self.win_w = size.width;
        self.win_h = size.height;
        if size.width > 0 && size.height > 0 {
            if self.managed.is_some() {
                let canvas_size = managed_canvas_size(size);
                let (width, height) = (canvas_size.width as i32, canvas_size.height as i32);
                self.canvas.resize(width, height);
                self.graphics.resize_view(size.width as i32, size.height as i32, width, height);
            } else {
                self.canvas.set_item_view_size(size.width as i32, size.height as i32);
            }
        }
    }

    fn cancel_pointer_input(&mut self) {
        self.mouse_held = false;
        self.pointer_input.clear();
        if self.canvas.is_pointer_down {
            self.canvas.is_pointer_move = true;
            self.canvas.pointer_released(self.canvas.px, self.canvas.py);
            self.canvas.is_pointer_click = false;
        }
    }

    fn apply_pointer_input(&mut self) {
        while !self.canvas.is_pointer_select {
            let Some(input) = self.pointer_input.pop_front() else { break };
            match input {
                ChamTro::Press(x, y, at_ms) => self.canvas.pointer_pressed_at(x, y, at_ms),
                ChamTro::Drag(x, y) if self.canvas.is_pointer_down => self.canvas.pointer_dragged(x, y),
                ChamTro::Release(point, at_ms) if self.canvas.is_pointer_down => {
                    if let Some((x, y)) = point {
                        self.canvas.pointer_released_at(x, y, at_ms);
                    } else {
                        self.canvas.is_pointer_move = true;
                        self.canvas.pointer_released_at(self.canvas.px, self.canvas.py, at_ms);
                        self.canvas.is_pointer_click = false;
                    }
                }
                _ => {}
            }
        }
    }

    fn text_edit_key(&mut self, key: &Key) -> bool {
        let control = self.modifiers.control_key() && !self.modifiers.alt_key();
        let extend = self.modifiers.shift_key();
        match key {
            Key::Character(key) if control => explicit_clipboard_or_select(&mut self.canvas, key),
            Key::Named(NamedKey::Delete) => self.canvas.edit_text_field(|field, _| field.delete_forward()),
            Key::Named(NamedKey::Home) => self.canvas.edit_text_field(|field, _| field.move_caret(0, extend)),
            Key::Named(NamedKey::End) => self.canvas.edit_text_field(|field, _| field.move_caret(usize::MAX, extend)),
            Key::Named(direction @ (NamedKey::ArrowLeft | NamedKey::ArrowRight))
                if extend || self.canvas.current_screen != game_canvas::LoaiManHinh::CreateChar =>
            {
                let right = *direction == NamedKey::ArrowRight;
                self.canvas.edit_text_field(|field, _| field.move_horizontal(right, extend))
            }
            _ => false,
        }
    }

    fn present(&mut self) {
        let Some(view) = self.viewport() else { return; };
        let Some(ref mut surface) = self.surface else {
            return;
        };
        let w = self.win_w;
        let h = self.win_h;
        if surface
            .resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
            .is_err()
        {
            return;
        }
        let Ok(mut buf) = surface.buffer_mut() else {
            return;
        };
        if self.canvas.current_screen == game_canvas::LoaiManHinh::Game
            && self.canvas.current_dialog.is_none()
            && !self.canvas.captcha_active()
            && !self.canvas.battlefield_verification_open()
            && self.managed.as_ref().is_some_and(|managed| managed.launch.black)
        {
            buf.fill(0);
        } else if self.managed.is_some() {
            buf.copy_from_slice(&self.graphics.buffer);
        } else {
            view.blit(&self.graphics.buffer, &mut buf, w, h);
        }
        let _ = buf.present();
    }

    fn viewport(&self) -> Option<VungHienThi> {
        if self.managed.is_some() {
            let canvas_size = PhysicalSize::new(self.canvas.w as u32, self.canvas.h as u32);
            VungHienThi::fill(self.win_w, self.win_h, canvas_size)
        } else {
            VungHienThi::fit(self.win_w, self.win_h)
        }
    }
}

fn explicit_clipboard_or_select(canvas: &mut KhungGame, key: &str) -> bool {
    match key {
        "a" | "A" => canvas.edit_text_field(|field, _| field.select_all()),
        "c" | "C" | "x" | "X" => {
            let cut = key.eq_ignore_ascii_case("x");
            canvas.edit_text_field(|field, _| {
                if field.selected_text().is_some_and(clipboard::write) && cut {
                    field.delete_forward();
                }
            })
        }
        "v" | "V" => canvas.edit_text_field(|field, fonts| {
            if let Some(text) = clipboard::read() {
                field.insert_text(&text, fonts);
            }
        }),
        _ => false,
    }
}

fn game_window_icon() -> Option<Icon> {
    let bytes = clib::m_image::read_jar_resource("/icon.png")?;
    let image = clib::m_image::Anh::from_png_bytes(&bytes)?;
    let rgba = image.pixels.iter().flat_map(|argb| {
        [(argb >> 16) as u8, (argb >> 8) as u8, *argb as u8, (argb >> 24) as u8]
    }).collect();
    Icon::from_rgba(rgba, image.width as u32, image.height as u32).ok()
}

impl ApplicationHandler for UngDungGame {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("KnightOnline")
            .with_window_icon(game_window_icon())
            .with_inner_size(INITIAL_WINDOW_SIZE)
            .with_min_inner_size(INITIAL_WINDOW_SIZE);
        if let Some(managed) = &self.managed {
            attrs = attrs
                .with_title(format!("KnightOnline · {} · Ô {}", managed.launch.server, managed.launch.slot))
                .with_visible(!managed.launch.hidden)
                .with_inner_size(PhysicalSize::new(
                    managed.launch.width.clamp(NATIVE_WIDTH, MAX_TAB_SIZE.width),
                    managed.launch.height.clamp(NATIVE_HEIGHT, MAX_TAB_SIZE.height),
                ));
        }
        let win = Rc::new(event_loop.create_window(attrs).expect("create window"));
        let ctx = softbuffer::Context::new(Rc::clone(&win)).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&ctx, Rc::clone(&win)).expect("softbuffer surface");
        self.set_window_size(win.inner_size());
        self.window = Some(win);
        self.surface = Some(surface);
        self.next_tick = Instant::now();
        if let Some(managed) = &mut self.managed {
            managed.start(&mut self.canvas);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let view = self.viewport();
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.set_window_size(size);
                if let Some(ref win) = self.window {
                    win.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_x = position.x;
                self.cursor_y = position.y;
                if self.mouse_held {
                    if let Some((x, y)) = view.and_then(|r| r.pointer(position.x, position.y, true)) {
                        self.pointer_input.push_back(ChamTro::Drag(x, y));
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let point = view.and_then(|r| r.pointer(self.cursor_x, self.cursor_y, false));
                match state {
                    ElementState::Pressed => {
                        if let Some((x, y)) = point {
                            self.mouse_held = true;
                            self.pointer_input.push_back(ChamTro::Press(x, y, clib::m_system::current_time_millis()));
                        }
                    }
                    ElementState::Released if self.mouse_held => {
                        self.mouse_held = false;
                        self.pointer_input.push_back(ChamTro::Release(point, clib::m_system::current_time_millis()));
                    }
                    ElementState::Released => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => ((-x * 26.0) as i32, (-y * 26.0) as i32),
                    winit::event::MouseScrollDelta::PixelDelta(pos) => (-pos.x as i32, -pos.y as i32),
                };
                let horizontal_handled = dx != 0 && dx.abs() >= dy.abs() && self.canvas.on_horizontal_scroll(dx);
                if !horizontal_handled && dy != 0 {
                    let point = view.and_then(|r| r.pointer(self.cursor_x, self.cursor_y, false));
                    if !point.is_some_and(|(x, y)| self.canvas.scroll_preview_at(x, y, dy)) {
                        self.canvas.on_scroll(dy);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Focused(false) => {
                self.cancel_pointer_input();
                self.modifiers = ModifiersState::empty();
                self.canvas.key_hold.fill(false);
                self.canvas.key_pressed.fill(false);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if self.canvas.captcha_active() && self.canvas.current_dialog.is_none()
                    && !self.canvas.battlefield_verification_open()
                {
                    if pressed && !event.repeat {
                        match &event.logical_key {
                            Key::Named(NamedKey::Escape) => self.canvas.on_escape(),
                            Key::Character(key) => { self.canvas.handle_ghost_key(key.as_str()); }
                            _ => {}
                        }
                    }
                    return;
                }
                if pressed && self.text_edit_key(&event.logical_key) {
                    return;
                }
                match &event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => {
                        self.canvas.key_hold[2] = pressed;
                        if pressed {
                            self.canvas.key_pressed[2] = true;
                        }
                    }
                    Key::Named(NamedKey::ArrowDown) => {
                        self.canvas.key_hold[8] = pressed;
                        if pressed {
                            self.canvas.key_pressed[8] = true;
                        }
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        self.canvas.key_hold[4] = pressed;
                        if pressed {
                            self.canvas.key_pressed[4] = true;
                        }
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        self.canvas.key_hold[6] = pressed;
                        if pressed {
                            self.canvas.key_pressed[6] = true;
                        }
                    }
                    Key::Named(NamedKey::F1) if pressed && !event.repeat => self.canvas.on_soft_menu(),
                    Key::Named(NamedKey::F8) if pressed && !event.repeat => self.canvas.export_item_ids(),
                    Key::Named(NamedKey::Enter) if pressed => self.canvas.on_enter(),
                    Key::Named(NamedKey::Backspace) if pressed => self.canvas.on_backspace(),
                    Key::Named(NamedKey::Tab) if pressed => self.canvas.on_tab(),
                    Key::Named(NamedKey::Escape) if pressed => self.canvas.on_escape(),
                    Key::Named(NamedKey::Space) if pressed => self.canvas.on_space(),
                    _ => {
                        if let Key::Character(ref s) = event.logical_key {
                            if self.canvas.current_screen == game_canvas::LoaiManHinh::Game
                                && !self.canvas.is_typing_text()
                            {
                                match s.as_str() {
                                    "w" | "W" => {
                                        self.canvas.key_hold[2] = pressed;
                                        if pressed {
                                            self.canvas.key_pressed[2] = true;
                                        }
                                        return;
                                    }
                                    "s" | "S" => {
                                        self.canvas.key_hold[8] = pressed;
                                        if pressed {
                                            self.canvas.key_pressed[8] = true;
                                        }
                                        return;
                                    }
                                    "a" | "A" => {
                                        self.canvas.key_hold[4] = pressed;
                                        if pressed {
                                            self.canvas.key_pressed[4] = true;
                                        }
                                        return;
                                    }
                                    "d" | "D" => {
                                        self.canvas.key_hold[6] = pressed;
                                        if pressed {
                                            self.canvas.key_pressed[6] = true;
                                        }
                                        return;
                                    }
                                    _ if pressed => {
                                        if self.canvas.handle_game_shortcut(s.as_str()) {
                                            return;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if pressed {
                            if let Some(txt) = &event.text {
                                for ch in txt.chars() {
                                    if !ch.is_control() {
                                        self.canvas.on_char_input(ch);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.canvas.paint(&mut self.graphics);
                self.present();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_tick {
            self.apply_pointer_input();
            let stay_open = if let Some(managed) = self.managed.as_mut() {
                let mut level_held = false;
                self.canvas.update_with_guard(|canvas| {
                    level_held = managed.stop_at_level(canvas);
                    !level_held
                });
                !level_held && managed.update(&mut self.canvas)
            } else {
                self.canvas.update();
                true
            };
            if self.managed.as_mut().is_some_and(managed_client::ClientTuDong::take_reveal_window) {
                if let Some(ref win) = self.window {
                    win.set_visible(true);
                    win.set_minimized(false);
                    win.focus_window();
                }
            }
            if self.canvas.should_exit || !stay_open {
                event_loop.exit();
                return;
            }
            if let Some(ref win) = self.window {
                win.request_redraw();
            }
            let step = Duration::from_millis(TICK_MS);
            self.next_tick += step;
            if self.next_tick <= now {
                self.next_tick = now + step;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.surface = None;
        self.window = None;
        self.canvas.session.close();
    }
}

fn dump_snapshot(path: &str, mode: &str, output: PhysicalSize<u32>) {
    let canvas_size = managed_canvas_size(output);
    let (width, height) = (canvas_size.width as i32, canvas_size.height as i32);
    let mut canvas = KhungGame::with_server_discovery(width, height, false);
    let mut g = DoHoa::new(output.width as i32, output.height as i32);
    g.resize_view(output.width as i32, output.height as i32, width, height);
    canvas.show_login();
    match mode {
        "1" => {
            canvas.login.section = 1;
            canvas.login.set_screen(height, true);
        }
        "list" => {
            let cmd = canvas.login.cmd_choose_server.clone();
            canvas.perform_command(&cmd);
        }
        "select" => {
            canvas.load_demo_select_char();
        }
        "create" => {
            canvas.load_demo_create_char();
        }
        "game" => {
            canvas.load_demo_map();
        }
        "farm_ring" => {
            canvas.load_demo_map();
            let game = &mut canvas.game;
            game.hud.is_auto_fire = true;
            game.auto_combat_engaged = true;
            game.managed_attack_range = Some(110);
            game.managed_farm_anchor = Some((game.player.main.x, game.player.main.y));
        }
        "combat"
        | "hud_tab"
        | "skill_tab"
        | "shop"
        | "chat"
        | "rebuild"
        | "clan"
        | "buy_sell"
        | "world_map"
        | "lottery"
        | "minimap_full"
        | "events" => {
            canvas.load_demo_phase3(mode);
        }
        "info_other" => {
            canvas.load_demo_phase3(mode);
            let inspect = &mut canvas.game.info_other;
            inspect.kind = screen::info_other_player::VIEW_OTHER;
            if let Some(item) = inspect.equips.get_mut(&0) {
                item.content = "Phòng thủ vật lý và kháng hiệu ứng.\n".repeat(10);
                inspect.id_select = Some(0);
            }
        }
        "npc_talk" => {
            canvas.load_demo_phase3("game");
            if let Some(npc) = canvas.game.find_object_mut(10, game_objects::main_object::CAT_NPC) {
                npc.name_giaotiep = "Cửa hàng".into();
                npc.info_object = "Xin chào hiệp sĩ! Làng Sói Trắng đang cần người tài ba giúp đỡ, ngươi muốn mua sắm hay nhận nhiệm vụ?".into();
                npc.is_person = 1;
            }
            canvas.game.inven.quests_available.push(model::item::DuLieuNhiemVu {
                id: 10,
                is_main: true,
                kind_state: 0,
                type_quest: 1,
                id_npc_from: 10,
                id_npc_to: 10,
                name: "Bảo vệ Làng Sói".into(),
                ..Default::default()
            });
            canvas.game.start_npc_interaction(10, 2, None);
            if let Some(req) = canvas.game.pending_menu_request.take() {
                canvas.open_game_menu(req);
            }
            for _ in 0..45 {
                canvas.menu2.update();
            }
        }
        "player_menu" => {
            canvas.load_demo_phase3("game");
            if let Some(other) = canvas.game.vec_players.iter()
                .find(|o| o.type_object == game_objects::main_object::CAT_PLAYER && !o.is_npc_actor())
            {
                canvas.open_game_menu(screen::game_screen::LoaiMenuGame::PlayerContext {
                    id: other.id,
                    name: other.name.clone(),
                });
            }
        }
        _ => {}
    }
    for _ in 0..5 {
        canvas.update();
    }
    canvas.paint(&mut g);

    let pixels = g.buffer;
    let file = File::create(path).expect("create snapshot png");
    let w = BufWriter::new(file);
    let mut enc = png::Encoder::new(w, output.width, output.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().expect("png header");
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for px in pixels {
        rgba.push(((px >> 16) & 0xFF) as u8);
        rgba.push(((px >> 8) & 0xFF) as u8);
        rgba.push((px & 0xFF) as u8);
        rgba.push(255);
    }
    writer.write_image_data(&rgba).expect("write png");
    println!("Saved snapshot {path} ({}x{})", output.width, output.height);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--snapshot") {
        let out = args.get(2).map(|s| s.as_str()).unwrap_or("snapshot_login.png");
        let mode = args.get(3).map(|s| s.as_str()).unwrap_or("0");
        let dimension = |index: usize, min, max| {
            args.get(index)
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(min)
                .clamp(min, max)
        };
        let size = PhysicalSize::new(
            dimension(4, NATIVE_WIDTH, MAX_TAB_SIZE.width),
            dimension(5, NATIVE_HEIGHT, MAX_TAB_SIZE.height),
        );
        dump_snapshot(out, mode, size);
        return;
    }

    let managed = match args.get(1).map(String::as_str) {
        Some("--qltk-check") => {
            let _ = knight_client::managed::write_line(std::io::stdout().lock(), &knight_client::managed::VERSION);
            return;
        }
        Some("--qltk-session") => match managed_client::ClientTuDong::receive() {
            Ok(managed) => Some(managed),
            Err(_) => std::process::exit(2),
        },
        _ => None,
    };
    clib::diagnostics::record(format_args!("client started managed={}", managed.is_some()));
    let event_loop = EventLoop::new().expect("event loop");
    let mut app = UngDungGame::with_managed(managed);
    event_loop.run_app(&mut app).expect("run app");
}

#[cfg(test)]
mod pointer_queue_tests {
    use super::*;

    #[test]
    fn dragging_inspection_details_scrolls_without_generating_a_click() {
        use crate::game_canvas::LoaiManHinh;
        use crate::game_objects::main_object::DoiTuongGame;
        use crate::model::item::VatPham;
        use crate::screen::info_other_player::VIEW_OTHER;

        let mut app = UngDungGame::new();
        app.canvas.current_screen = LoaiManHinh::Game;
        let inspection = &mut app.canvas.game.info_other;
        let item = VatPham {
            item_name: "Trang bị".into(),
            content: "Chỉ số của trang bị.\n".repeat(30),
            ..Default::default()
        };
        inspection.open(DoiTuongGame::default(), [(0, item)].into(), None, VIEW_OTHER, 0);
        inspection.id_select = Some(0);
        let x = inspection.x_equip + inspection.w_size / 2;
        let y = inspection.y_equip + inspection.w_size + 50;

        // Windows may send all three events before the next game tick.
        app.pointer_input.extend([
            ChamTro::Press(x, y, 1_000),
            ChamTro::Drag(x, y - 10),
            ChamTro::Release(Some((x, y - 56)), 1_100),
        ]);
        app.apply_pointer_input();

        assert_eq!(app.canvas.game.info_other.tooltip_scroll_y, 56);
        assert_eq!(app.canvas.game.info_other.id_select, Some(0));
        assert!(!app.canvas.is_pointer_select);
        app.canvas.on_scroll(-30);
        assert_eq!(app.canvas.game.info_other.tooltip_scroll_y, 26);

        // A press outside the tooltip must not become an inspection drag when it crosses it.
        app.pointer_input.extend([
            ChamTro::Press(x, y - 80, 2_000),
            ChamTro::Drag(x, y),
            ChamTro::Release(Some((x, y - 20)), 2_100),
        ]);
        app.apply_pointer_input();
        assert_eq!(app.canvas.game.info_other.tooltip_scroll_y, 26);
    }

    #[test]
    fn quick_chat_hold_uses_event_times_when_press_and_release_are_queued_together() {
        for duration in [200, 500, 501, 1_500] {
            let mut app = UngDungGame::new(); app.canvas.load_demo_map();
            let (session, sent) = clib::session_me::PhienMang::recording(); app.canvas.session = session;
            let [left, top] = app.canvas.game.hud.m_pos_other[1];
            // Both events are handled in the same tick, long after their actual timestamps.
            let start = clib::m_system::current_time_millis() - 5_000;
            app.pointer_input.extend([
                ChamTro::Press(left + 12, top + 12, start),
                ChamTro::Drag(left + 32, top + 16),
                ChamTro::Release(Some((left + 32, top + 16)), start + duration),
            ]);
            app.apply_pointer_input();
            assert_eq!(app.canvas.menu2.is_show_menu, duration > 500);
            assert_eq!(app.canvas.game.chat_bar.is_show, duration <= 500);
            app.canvas.update();
            assert!(sent.try_iter().all(|packet| packet.command != 27));
            assert!(app.pointer_input.is_empty());
        }
    }

    #[test]
    fn quick_chat_hold_cancels_on_native_window_resize_or_outside_release() {
        for reason in ["resize", "outside"] {
            let mut app = UngDungGame::new(); app.canvas.load_demo_map();
            let start = clib::m_system::current_time_millis() - 2_000;
            app.pointer_input.push_back(ChamTro::Press(20, 85, start));
            app.apply_pointer_input();
            app.mouse_held = true;
            if reason == "resize" {
                app.pointer_input.push_back(ChamTro::Release(Some((20, 85)), start + 600));
                app.set_window_size(PhysicalSize::new(600, 600));
                assert!(!app.mouse_held && app.pointer_input.is_empty());
            } else {
                app.pointer_input.push_back(ChamTro::Release(None, start + 600));
                app.apply_pointer_input();
            }
            assert!(!app.canvas.menu2.is_show_menu && !app.canvas.game.chat_bar.is_show);
            assert!(!app.canvas.is_pointer_select && !app.canvas.is_pointer_click);
        }
    }

    #[test]
    fn rapid_clicks_are_delivered_on_separate_ticks() {
        let mut app = UngDungGame::new();
        app.pointer_input.extend([
            ChamTro::Press(3, 4, 1_000), ChamTro::Release(Some((3, 4)), 1_100),
            ChamTro::Press(6, 7, 1_200), ChamTro::Release(Some((6, 7)), 1_300),
        ]);
        let tick = app.canvas.game_tick;
        app.apply_pointer_input();
        assert_eq!(app.canvas.game_tick, tick);
        assert_eq!((app.canvas.px, app.canvas.py), (3, 4));
        assert_eq!(app.pointer_input.len(), 2);
        app.canvas.update();
        app.apply_pointer_input();
        assert_eq!(app.canvas.game_tick, tick + 1);
        assert_eq!((app.canvas.px, app.canvas.py), (6, 7));
        assert!(app.pointer_input.is_empty());
    }
}
