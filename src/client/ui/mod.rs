pub mod captcha;
pub mod ghost_prompt;
pub(crate) mod ghost_prompt_view;
pub mod chat;
pub mod i_command;
pub mod input_dialog;
pub mod main_list;
pub mod menu2;
pub mod msg_dialog;
pub mod open_box;
pub mod item_details;

#[cfg(test)]
mod ghost_captcha_offline_tests {
    use super::captcha::{ThaoTacDietMa403, XacMinhDietMa403, MaDietMa403};
    use crate::clib::m_font::{PhongChu, ALIGN_LEFT, VIETNAMESE_CHARS};
    use crate::clib::m_graphics::DoHoa;
    use crate::clib::m_image::Anh;
    use std::time::{Duration, Instant};

    fn render_captcha_png(code: &str, family: &str, color: &str, background: i32) -> Vec<u8> {
        let font = PhongChu::load(
            VIETNAMESE_CHARS,
            &format!("/mfont/{family}_{color}.png"),
            &format!("/mfont/{family}"),
            0,
        );
        assert!(font.img_font.is_some(), "missing font {family}_{color}");
        let mut g = DoHoa::new(96, 28);
        g.set_color(background);
        g.fill_rect(0, 0, 96, 28, false);
        let mut x = 5;
        for ch in code.chars() {
            let s = ch.to_string();
            font.draw_string(&mut g, &s, x, 4, ALIGN_LEFT, false);
            x += font.get_width(&s) + 3;
        }
        let pixels: Vec<u8> = g
            .buffer
            .iter()
            .flat_map(|p| [((p >> 16) & 255) as u8, ((p >> 8) & 255) as u8, (p & 255) as u8, 255])
            .collect();
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 96, 28);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        png
    }

    fn wait_for_press_key(
        captcha: &mut XacMinhDietMa403,
        target: i32,
        now: Instant,
    ) -> Option<u8> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Some(ThaoTacDietMa403::PressKey(key)) = captcha.update(Some(target), now) {
                return Some(key);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn offline_ghost_code_403_decodes_synthetic_fonts_and_rejects_invalid_inputs() {
        for (code, family, color, bg) in [
            ("13579", "tahoma_7b", "yellow", 0x102028),
            ("97531", "tahoma_7b", "white", 0x102028),
            ("15937", "tahoma_7", "yellow", 0x102028),
            ("53197", "tahoma_7b", "black", 0xD6D6D6),
        ] {
            let png = render_captcha_png(code, family, color, bg);
            assert_eq!(MaDietMa403::read_png(&png).as_deref(), Some(code));
            let img = Anh::from_png_bytes(&png).unwrap();
            assert_eq!(MaDietMa403::read(&img).as_deref(), Some(code));
        }

        // Digits outside {1,3,5,7,9} or wrong length must be rejected.
        let invalid_digits = render_captcha_png("12345", "tahoma_7b", "yellow", 0x102028);
        assert_eq!(MaDietMa403::read_png(&invalid_digits), None);
        let short_code = render_captcha_png("1357", "tahoma_7b", "yellow", 0x102028);
        assert_eq!(MaDietMa403::read_png(&short_code), None);
        assert_eq!(MaDietMa403::read_png(b"not-a-png"), None);
    }

    #[test]
    fn offline_ghost_captcha_403_lifecycle_update_cancel_reset_and_key_timing() {
        let mut captcha = XacMinhDietMa403::default();
        let now = Instant::now();

        // Inactive target produces no action.
        assert_eq!(captcha.update(None, now), None);

        // New target requests image and rate-limits retries to 4800ms.
        assert_eq!(captcha.update(Some(309), now), Some(ThaoTacDietMa403::RequestImage));
        assert_eq!(captcha.update(Some(309), now + Duration::from_millis(4799)), None);
        assert_eq!(
            captcha.update(Some(309), now + Duration::from_millis(4800)),
            Some(ThaoTacDietMa403::RequestImage)
        );

        // Cancelling / switching targets keeps FIFO markers so stale replies are discarded.
        let stale_png = render_captcha_png("11111", "tahoma_7b", "yellow", 0x102028);
        let fresh_png = render_captcha_png("13579", "tahoma_7b", "yellow", 0x102028);
        captcha.cancel();
        assert_eq!(captcha.update(Some(410), now + Duration::from_secs(5)), Some(ThaoTacDietMa403::RequestImage));
        // Pops the first (309) generation marker -> ignored.
        captcha.receive_image(&stale_png);
        // Pops the second (309) generation marker -> ignored.
        captcha.receive_image(&stale_png);
        // Pops the (410) generation marker -> accepted & decoded.
        captcha.receive_image(&fresh_png);

        let mut emitted = Vec::new();
        for i in 0..5 {
            let t = now + Duration::from_secs(5) + Duration::from_millis(i * 180);
            let key = wait_for_press_key(&mut captcha, 410, t)
                .expect("expected decoded key within timeout");
            emitted.push(key);
            assert_eq!(captcha.update(Some(410), t + Duration::from_millis(179)), None);
        }
        assert_eq!(emitted, vec![1, 3, 5, 7, 9]);
        // Only attempts once per challenge.
        assert_eq!(captcha.update(Some(410), now + Duration::from_secs(60)), None);

        // reset() clears state and pending markers completely.
        captcha.reset();
        assert_eq!(captcha.update(None, now + Duration::from_secs(61)), None);
        captcha.receive_image(&fresh_png);
        assert_eq!(captcha.update(Some(500), now + Duration::from_secs(62)), Some(ThaoTacDietMa403::RequestImage));
    }
}
