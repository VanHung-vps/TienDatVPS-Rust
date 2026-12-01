use super::*;
use crate::managed_client::ClientTuDong;
use knight_client::managed::{CauHinhFarm, CauHinhMoGame, SHOW_WINDOW_ON_CAPTCHA, VERSION};
use std::sync::mpsc::Receiver;

// A solid swatch, not a generated or solved verification code.
fn placeholder_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 40, 16);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 200, 40, 255].repeat(40 * 16))
            .unwrap();
    }
    bytes
}

fn scene(w: i32, h: i32) -> (KhungGame, Receiver<GoiTin>) {
    let mut canvas = KhungGame::with_server_discovery(w, h, false);
    canvas.load_demo_map();
    let (session, sent) = PhienMang::recording();
    canvas.session = session;
    canvas.game.tab_screen.is_show = false;
    let (x, y) = (canvas.game.player.main.x, canvas.game.player.main.y + 60);
    canvas
        .game
        .add_or_update_object(DoiTuongGame::new_monster(309, 1, 3, "Ma".into(), x, y, 10, 1));
    let mut info = GoiTin::new_out(7);
    info.write_short(309);
    info.write_byte(1);
    info.write_short(x as i16);
    info.write_short(y as i16);
    info.write_int(10);
    info.write_int(10);
    info.write_byte(0);
    info.write_int(-3);
    info.write_utf("");
    info.write_short(-1);
    canvas.handle_server_message(info);
    assert!(canvas.captcha_active());
    (canvas, sent)
}

fn deliver_image(canvas: &mut KhungGame, sent: &Receiver<GoiTin>) {
    canvas.update_ghost_prompt(Instant::now());
    let request = sent.try_recv().unwrap();
    assert_eq!(request.command, -51);
    assert_eq!(request.reader().read_short(), Some(CAPTCHA_IMAGE_ID));
    let mut response = GoiTin::new_out(-51);
    response.write_short(CAPTCHA_IMAGE_ID);
    response.data.extend(placeholder_png());
    canvas.handle_server_message(response);
    assert_eq!(canvas.ghost_prompt.image.as_ref().unwrap().width, 40);
}

#[test]
fn manual_ghost_unchecked_profile_runs_the_full_recorded_challenge() {
    let (mut canvas, sent) = scene(300, 300);
    let mut farm = CauHinhFarm::default();
    farm.options
        .insert(SHOW_WINDOW_ON_CAPTCHA.into(), false.into());
    let (_commands, receiver) = std::sync::mpsc::channel();
    let mut client = ClientTuDong::new(
        CauHinhMoGame {
            version: VERSION,
            username: "fixture".into(),
            password: "fixture".into(),
            server: "fixture.invalid".into(),
            slot: 1,
            proxy: None,
            hidden: true,
            compact: false,
            black: false,
            width: 300,
            height: 300,
            farm,
        },
        receiver,
    );
    assert!(client.update(&mut canvas));
    deliver_image(&mut canvas, &sent);
    assert!(!canvas.handle_game_shortcut("m"));
    assert!(!canvas.game.msg_chat.is_show);
    canvas.update();
    assert!(sent.try_recv().is_err());

    for (key, digit) in [("t", 3), ("7", 7), ("r", 1), ("5", 5), ("i", 9)] {
        assert!(canvas.handle_game_shortcut(key));
        let submission = sent.try_recv().expect("record the player's key");
        assert_eq!((submission.command, submission.data), (-28, vec![digit]));
    }
    assert_eq!(canvas.ghost_prompt.entered, "37159");
    assert!(canvas.captcha_active());
    assert!(sent.try_recv().is_err());

    let mut removed = GoiTin::new_out(90);
    removed.write_byte(CAT_MONSTER);
    removed.write_short(309);
    canvas.handle_server_message(removed);
    assert!(client.update(&mut canvas));
    canvas.update();
    assert!(!canvas.captcha_active());
    assert!(!canvas.game.hud.ghost_prompt_active);
    assert!(canvas.ghost_prompt.image.is_none());
    assert!(canvas.ghost_prompt.entered.is_empty());
    assert!(canvas.handle_game_shortcut("m"));
    assert!(canvas.game.msg_chat.is_show);
    assert!(sent.try_iter().all(|message| message.command != -28));
}

#[test]
fn manual_ghost_shows_raw_image_and_never_answers_on_its_own() {
    let (mut canvas, sent) = scene(300, 300);
    deliver_image(&mut canvas, &sent);
    for elapsed in [0, 1, 5, 60] {
        canvas.update_ghost_prompt(Instant::now() + Duration::from_secs(elapsed));
        assert!(sent.try_recv().is_err());
    }
    assert!(canvas.ghost_prompt.entered.is_empty());
    assert_eq!(
        canvas.ghost_prompt.image.as_ref().unwrap().pixels[0],
        0xffffc828
    );
}

#[test]
fn manual_ghost_keyboard_mouse_and_touch_rows_share_java_key_positions() {
    for (w, h, row) in [(300, 300, false), (421, 387, false), (802, 660, true)] {
        let (mut canvas, sent) = scene(w, h);
        canvas.game.hud.is_level_point = row;
        deliver_image(&mut canvas, &sent);
        assert!(canvas.handle_game_shortcut("t"));
        let key = sent.try_recv().unwrap();
        assert_eq!((key.command, key.data), (-28, vec![3]));
        assert_eq!(canvas.ghost_prompt.entered, "3");
        assert!(!canvas.handle_game_shortcut("2"));
        assert!(sent.try_recv().is_err());
        let (x, y) = if row {
            let (left, top, spacing) = canvas.game.hud.hotkey_row_geometry();
            (left + 3 * spacing + 11, top + 11)
        } else {
            let [x, y] = canvas.game.hud.m_pos_kill[2];
            (x, y)
        };
        canvas.pointer_pressed(x, y);
        canvas.pointer_released(x, y);
        canvas.update();
        let key = sent.try_recv().unwrap();
        assert_eq!((key.command, key.data), (-28, vec![7]));
        assert_eq!(canvas.ghost_prompt.entered, "37");
        canvas.update();
        assert!(
            sent.try_recv().is_err(),
            "a click must not repeat on another frame"
        );

        canvas.pointer_pressed(1, h / 2);
        canvas.pointer_released(x, y);
        canvas.update();
        assert!(
            sent.try_recv().is_err(),
            "release over a key alone is not a press"
        );
    }
}

#[test]
fn manual_ghost_modals_death_and_removal_prevent_key_submission() {
    let (mut canvas, sent) = scene(300, 300);
    deliver_image(&mut canvas, &sent);
    canvas.start_ok_dialog("Thông báo");
    assert!(!canvas.handle_ghost_key("1"));
    canvas.current_dialog = None;
    canvas.game.tab_screen.is_show = true;
    assert!(!canvas.handle_ghost_key("1"));
    canvas.on_escape();
    assert!(!canvas.game.tab_screen.is_show);
    canvas.on_escape();
    assert!(!canvas.game.tab_screen.is_show);
    canvas.game.player.main.action = AC_DIE;
    assert!(!canvas.handle_ghost_key("1"));
    canvas.game.player.main.action = AC_STAND;
    let mut removed = GoiTin::new_out(90);
    removed.write_byte(CAT_MONSTER);
    removed.write_short(309);
    canvas.handle_server_message(removed);
    assert!(!canvas.handle_ghost_key("1"));
    assert!(canvas.ghost_prompt.entered.is_empty());
    assert!(canvas.ghost_prompt.image.is_none());
    assert!(!canvas.game.hud.ghost_prompt_active);
    assert!(sent.try_recv().is_err());
}

#[test]
fn manual_ghost_late_images_cannot_replace_the_next_challenge() {
    let mut view = GhostPrompt::default();
    let now = Instant::now();
    view.set_target(Some(1));
    assert!(view.needs_image(now));
    view.record_key(3);
    view.set_target(Some(2));
    assert!(view.entered.is_empty());
    assert!(view.needs_image(now));
    view.receive_image(&placeholder_png());
    assert!(view.image.is_none());
    view.receive_image(&placeholder_png());
    assert!(view.image.is_some());
    view.reset();
    assert!(view.image.is_none());
    assert!(!view.needs_image(now));
}

#[test]
fn manual_ghost_image_tracks_actor_and_camera_at_both_sizes() {
    fn ghost(canvas: &KhungGame) -> &DoiTuongGame {
        canvas.game.vec_players.iter()
            .find(|actor| actor.id == 309 && actor.type_object == CAT_MONSTER)
            .unwrap()
    }

    for (w, h) in [(300, 300), (421, 387)] {
        let (mut canvas, sent) = scene(w, h);
        let mut graphics = DoHoa::new(w, h);
        canvas.paint(&mut graphics);
        for _ in sent.try_iter() {}

        deliver_image(&mut canvas, &sent);
        let (ghost_x, ghost_y) = (ghost(&canvas).x, ghost(&canvas).overhead_y());
        canvas.game.camera_main.x_cam = ghost_x - w / 2;
        canvas.game.camera_main.y_cam = ghost_y - h / 2;
        for offset in [0, 52] {
            canvas.game.camera_main.x_cam += offset;
            canvas.paint(&mut graphics);
            let ghost = ghost(&canvas);
            let x = ghost.x - canvas.game.camera_main.x_cam;
            let y = ghost.overhead_y() - canvas.game.camera_main.y_cam - 28;
            assert_eq!(graphics.buffer[(y * w + x) as usize], 0xffc828);
            if offset > 0 {
                assert_ne!(graphics.buffer[(y * w + w / 2) as usize], 0xffc828);
            }
        }
        if let Some(directory) = std::env::var_os("KNIGHT_GHOST_MANUAL_QA") {
            let path = std::path::PathBuf::from(directory).join(format!("manual-{w}x{h}.png"));
            let file = std::fs::File::create(path).unwrap();
            let mut encoder = png::Encoder::new(file, w as u32, h as u32);
            encoder.set_color(png::ColorType::Rgb);
            let mut writer = encoder.write_header().unwrap();
            let pixels: Vec<u8> = graphics
                .buffer
                .iter()
                .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
                .collect();
            writer.write_image_data(&pixels).unwrap();
        }
    }
}
