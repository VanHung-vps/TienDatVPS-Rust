use super::*;
use crate::clib::session_me::PhienMang;
use crate::ui::captcha::{CT_VERIFY_ID, CT_VERIFY_KIND};
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use std::sync::mpsc::Receiver;

fn clock() -> GioVietNam {
    GioVietNam {
        day: vietnam_time(SystemTime::now()).unwrap().day,
        weekday: 2,
        minute: OPEN,
    }
}

fn profile() -> CauHinhFarm {
    let mut profile = CauHinhFarm::default();
    profile
        .options
        .insert("vip_Chiến Trường".into(), true.into());
    profile
}

#[test]
fn ct_uu_tien_xa_nu_va_bo_qua_nguoi_choi() {
    use crate::game_objects::main_object::{DoiTuongGame, CAT_MONSTER, CAT_PLAYER};
    use crate::net::phase3_service::GoiLenhGame;
    use knight_client::managed::{BATTLE_RANGE, BATTLE_XA_NU};

    let (mut canvas, sent, mut profile, now) = scene(27501);
    let mut tran = tran_chien::TranChien::default();
    canvas.load_map.id_map = 61;
    let player = &mut canvas.game.player.main;
    player.type_pk = 1;
    let (x, y) = (player.x, player.y);
    canvas.game.player.suc_khoe = 100;
    canvas.game.skills.cur_lv_skill.fill(0);
    canvas.game.vec_players = [
        (10, CAT_PLAYER, -1, "Xà nữ", 2, 4),
        (11, CAT_MONSTER, 0, "Sói đỏ", 1, 4),
        (12, CAT_MONSTER, 0, "Sói đỏ", 2, 10),
        (20, CAT_PLAYER, 126, "Xà nữ", 2, 32),
    ].into_iter().map(|(id, type_object, is_bot, name, type_pk, dx)| DoiTuongGame {
        id, type_object, is_bot, name: name.into(), type_pk, x: x + dx, y, hp: 100, max_hp: 100,
        ..DoiTuongGame::default()
    }).collect();

    profile.options.insert(BATTLE_XA_NU.into(), true.into());
    profile.options.insert(BATTLE_RANGE.into(), 30.into());
    assert_eq!(tran.update(&mut canvas, &profile, now, None), "CT · đang ưu tiên Xà nữ");
    assert_eq!(canvas.game.obj_focus, Some((20, CAT_PLAYER)));
    assert!(sent.try_recv().is_err(), "mục tiêu ngoài tầm cấu hình");

    profile.options.insert(BATTLE_RANGE.into(), 120.into());
    tran.update(&mut canvas, &profile, now + Duration::from_secs(1), None);
    let actual = sent.try_recv().unwrap();
    let expected = GoiLenhGame::build_fire_pk(&[20], 0);
    assert_eq!((actual.command, actual.data), (expected.command, expected.data));

    profile.options.insert(BATTLE_XA_NU.into(), false.into());
    assert_eq!(tran.update(&mut canvas, &profile, now + Duration::from_secs(2), None), "CT · đang đánh quái");
    assert_eq!(canvas.game.obj_focus, Some((12, CAT_MONSTER)));
}

#[test]
fn ct_cho_danh_sach_khu_va_khong_doi_lap_sau_xac_nhan() {
    use knight_client::managed::{BATTLE_ZONE, BATTLE_ZONE_MODE};

    let (mut canvas, sent, mut profile, now) = scene(27502);
    let mut controller = DangKyChienTruong::default();
    canvas.load_map.id_map = 61;
    canvas.load_map.area = 0;
    profile.options.insert("battle_auto_enter".into(), false.into());
    profile.options.insert(BATTLE_ZONE_MODE.into(), 2.into());

    let update = |controller: &mut DangKyChienTruong, canvas: &mut KhungGame, profile: &CauHinhFarm, step: u64| {
        controller.update_match(canvas, profile, now + Duration::from_secs(step))
    };
    assert_eq!(update(&mut controller, &mut canvas, &profile, 0), Some("CT · đang đọc danh sách khu"));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    let mut list = GoiTin::new_out(54);
    for byte in [3, 10, 0, 1, 0, 3, 0] { list.write_byte(byte); }
    canvas.handle_server_message(list);
    assert_eq!(update(&mut controller, &mut canvas, &profile, 1), Some("CT · đang đổi khu"));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![2]));
    assert_eq!(update(&mut controller, &mut canvas, &profile, 2), Some("CT · chờ máy chủ xác nhận chuyển khu"));
    assert!(sent.try_recv().is_err());
    let mut arrived = GoiTin::new_out(51);
    arrived.write_byte(2);
    arrived.write_short(4);
    arrived.write_short(4);
    canvas.handle_server_message(arrived);
    assert!(canvas.current_screen == LoaiManHinh::LoadMap);
    controller.cancel(&mut canvas, now + Duration::from_secs(3));
    canvas.current_screen = LoaiManHinh::Game;
    assert_eq!(update(&mut controller, &mut canvas, &profile, 4), Some("CT · chờ mục tiêu"));
    update(&mut controller, &mut canvas, &profile, 25);
    assert!(sent.try_recv().is_err(), "đã ổn định ở khu mới");

    profile.options.insert(BATTLE_ZONE_MODE.into(), 1.into());
    profile.options.insert(BATTLE_ZONE.into(), 8.into());
    update(&mut controller, &mut canvas, &profile, 26);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    let mut list = GoiTin::new_out(54);
    for byte in [3, 10, 0, 1, 0, 3, 0] { list.write_byte(byte); }
    canvas.handle_server_message(list);
    update(&mut controller, &mut canvas, &profile, 27);
    assert!(sent.try_recv().is_err(), "máy chủ chưa báo khu 8 khả dụng");
}

#[test]
fn ct_danh_nha_doi_phuong_sau_khi_vao_map() {
    use crate::game_objects::main_object::{DoiTuongGame, CAT_MONSTER};
    use knight_client::managed::BATTLE_HOUSE;

    let (mut canvas, sent, mut profile, now) = scene(27503);
    let mut tran = tran_chien::TranChien::default();
    profile.options.insert(BATTLE_HOUSE.into(), true.into());
    canvas.load_map.id_map = 53;
    canvas.game.player.main.name.clear();
    canvas.game.player.main.type_pk = 1;
    canvas.game.player.suc_khoe = 100;
    tran.update(&mut canvas, &profile, now, None);
    canvas.load_map.id_map = 56;
    let player = &canvas.game.player.main;
    let (x, y) = (player.x, player.y);
    canvas.game.vec_players = [
        (30, "Nhà Ánh Sáng", 1),
        (31, "Lính canh Nhà Gió", 2),
        (32, "Nhà Gió", 2),
    ].into_iter().map(|(id, name, type_pk)| DoiTuongGame {
        id, name: name.into(), type_object: CAT_MONSTER, type_pk, x: x + 12, y, hp: 100, max_hp: 100,
        ..DoiTuongGame::default()
    }).collect();
    assert_eq!(tran.update(&mut canvas, &profile, now + Duration::from_secs(1), None), "CT · đang đánh nhà chính");
    assert_eq!(canvas.game.obj_focus, Some((32, CAT_MONSTER)));
    assert_eq!(sent.try_recv().unwrap().command, 9);
}

fn scene(id: i32) -> (KhungGame, Receiver<GoiTin>, CauHinhFarm, Instant) {
    let mut canvas = KhungGame::with_server_discovery(300, 300, false);
    canvas.load_demo_map();
    let (session, sent) = PhienMang::recording();
    canvas.session = session;
    canvas.sys.list_server[canvas.index_server as usize].host =
        "ct-registration-test.invalid".into();
    canvas.game.player.main.id = id;
    canvas.game.player.gold = 10;
    canvas.wallet_ready = true;
    let key = canvas.battlefield_record_key().unwrap();
    let record = serde_json::to_vec(&BanGhiDangKy {
        day: clock().day,
        outcome: KetQuaDangKy::Ready,
    })
    .unwrap();
    assert!(try_save_rms(&key, &record).is_ok());
    assert!(try_save_rms(
        &entry::record_key(&key),
        &serde_json::to_vec(&entry::BanGhiVaoTran::default()).unwrap()
    )
    .is_ok());
    (canvas, sent, profile(), Instant::now())
}

fn tick(
    controller: &mut DangKyChienTruong,
    canvas: &mut KhungGame,
    profile: &CauHinhFarm,
    now: Instant,
) -> Option<KetQuaTacVu> {
    controller.update_at(canvas, profile, true, now, Some(clock()))
}

fn menu(canvas: &mut KhungGame, npc: i16, id: i8, option: &str) {
    menu_options(canvas, npc, id, &[option]);
}

fn menu_options(canvas: &mut KhungGame, npc: i16, id: i8, options: &[&str]) {
    let mut msg = GoiTin::new_out(-30);
    msg.write_short(npc);
    msg.write_byte(id);
    msg.write_byte(options.len() as i8);
    for option in options {
        msg.write_utf(option);
    }
    msg.write_utf("Chiến Trường");
    canvas.handle_server_message(msg);
}

#[test]
fn ct_registration_selects_the_named_option_after_menu_reordering() {
    let (mut canvas, sent, profile, now) = scene(27005);
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu_options(&mut canvas, NPC, 0, &["Hướng dẫn Chiến Trường", "Chiến Trường"]);
    tick(&mut controller, &mut canvas, &profile, now + Duration::from_millis(900));
    let root = sent.try_recv().unwrap();
    assert_eq!((root.command, root.data), (-30, vec![255, 203, 0, 1]));

    menu_options(&mut canvas, NPC, 1, &["Vào Chiến Trường", "Đăng ký tham gia", "Hủy đăng ký"]);
    tick(&mut controller, &mut canvas, &profile, now + Duration::from_millis(1800));
    let registration = sent.try_recv().unwrap();
    assert_eq!((registration.command, registration.data), (-30, vec![255, 203, 1, 1]));
    assert!(sent.try_recv().is_err());

    assert_eq!(registration_menu_index(1, &["Vào Chiến Trường".into(), "Tham gia".into()]), Some(1));
    assert_eq!(registration_menu_index(1, &["Đăng ký A".into(), "Đăng ký B".into()]), None);
}

#[test]
fn ct_verification_reports_its_own_manual_prompt_to_the_manager() {
    use super::super::ClientTuDong;

    let (mut canvas, sent, _, _) = scene(27006);
    let launch = serde_json::from_value(serde_json::json!({
        "version": knight_client::managed::VERSION,
        "username": "fixture", "password": "fixture", "server": "fixture.invalid",
        "slot": 1, "hidden": true, "compact": true, "black": true, "width": 300, "height": 300,
        "farm": {"options": {"show_window_on_captcha": false}}
    })).unwrap();
    let (_commands, receiver) = std::sync::mpsc::channel();
    let mut managed = ClientTuDong::new(launch, receiver);

    canvas.handle_server_message(verification_form());
    assert!(canvas.battlefield_verification_open());
    assert!(managed.update(&mut canvas));
    let report = managed.last_report.as_ref().unwrap();
    assert!(report.battlefield_verification_pending);
    assert!(!report.captcha_pending);
    assert!(report.detail.contains("Nhập mã đăng ký"));
    assert!(sent.try_recv().is_err());

    canvas.on_escape();
    assert!(managed.update(&mut canvas));
    assert!(!managed.last_report.unwrap().battlefield_verification_pending);
    assert!(sent.try_recv().is_err());
}

fn confirmation(canvas: &mut KhungGame, id: i16, fee: i32) {
    let mut msg = GoiTin::new_out(-32);
    msg.write_short(id);
    msg.write_byte(CONFIRM_KIND);
    msg.write_utf(&format!("Bạn muốn đăng ký Chiến Trường với {fee} Ngọc?"));
    canvas.handle_server_message(msg);
}

fn verification_form() -> GoiTin {
    let mut form = GoiTin::new_out(-31);
    form.write_short(CT_VERIFY_ID);
    form.write_byte(CT_VERIFY_KIND as i8);
    form.write_utf("Xác minh đăng ký CT");
    form.write_byte(1);
    form.write_utf("Nhập mã xác minh");
    form.write_byte(0);
    form.write_utf("Z9Y8");
    form.write_byte(0);
    form
}

fn notice(canvas: &mut KhungGame, text: &str) {
    let mut msg = GoiTin::new_out(37);
    msg.write_utf(text);
    msg.write_utf("");
    msg.write_byte(0);
    canvas.handle_server_message(msg);
}

fn reach_confirmation(
    controller: &mut DangKyChienTruong,
    canvas: &mut KhungGame,
    sent: &Receiver<GoiTin>,
    profile: &CauHinhFarm,
    now: Instant,
) {
    assert!(matches!(
        tick(controller, canvas, profile, now),
        Some(KetQuaTacVu::Pending(_))
    ));
    let msg = sent.try_recv().unwrap();
    assert_eq!((msg.command, msg.data), (23, vec![NPC as i8 as u8]));
    menu(canvas, NPC, 0, "Chiến Trường");
    tick(
        controller,
        canvas,
        profile,
        now + Duration::from_millis(899),
    );
    assert!(sent.try_recv().is_err());
    tick(
        controller,
        canvas,
        profile,
        now + Duration::from_millis(900),
    );
    let msg = sent.try_recv().unwrap();
    assert_eq!((msg.command, msg.data), (-30, vec![255, 203, 0, 0]));
    menu(canvas, NPC, 1, "Đăng ký tham gia");
    tick(
        controller,
        canvas,
        profile,
        now + Duration::from_millis(1800),
    );
    let msg = sent.try_recv().unwrap();
    assert_eq!((msg.command, msg.data), (-30, vec![255, 203, 1, 0]));
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_registration_schedule_is_vietnam_time_and_keeps_inflight_work_after_entry_time() {
    let mut profile = profile();
    let epoch = vietnam_time(UNIX_EPOCH).unwrap();
    assert_eq!((epoch.day, epoch.weekday, epoch.minute), (0, 4, 420));
    let next_day = vietnam_time(UNIX_EPOCH + Duration::from_secs(17 * 3600)).unwrap();
    assert_eq!((next_day.day, next_day.weekday, next_day.minute), (1, 5, 0));
    for weekday in 1..=7 {
        for minute in [OPEN - 1, OPEN, 21 * 60 + 30, CLOSE - 1, CLOSE] {
            let clock = GioVietNam {
                day: 1,
                weekday,
                minute,
            };
            assert_eq!(
                scheduled(&profile, clock),
                matches!(weekday, 2 | 4 | 6) && (OPEN..BATTLE_START).contains(&minute)
            );
        }
    }
    profile.options.insert("battle_hour".into(), "21:00".into());
    assert!(!scheduled(&profile, clock()));
    assert!(scheduled(
        &profile,
        GioVietNam {
            minute: 1260,
            ..clock()
        }
    ));
    profile.options.insert("battle_hour".into(), "24:00".into());
    assert!(!scheduled(&profile, clock()));
}

#[test]
fn ct_registration_10_gems_runs_native_menus_and_waits_for_manual_verification() {
    let (mut canvas, sent, profile, now) = scene(27001);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_millis(3400),
    );
    let msg = sent.try_recv().unwrap();
    assert_eq!(msg.command, -32);
    let mut reader = msg.reader();
    assert_eq!(reader.read_short(), Some(CONFIRM_ID));
    assert_eq!(reader.read_byte(), Some(CONFIRM_KIND));
    assert_eq!(reader.read_byte(), Some(1));
    let saved: BanGhiDangKy =
        serde_json::from_slice(&load_rms(&canvas.battlefield_record_key().unwrap()).unwrap())
            .unwrap();
    assert!(saved.outcome == KetQuaDangKy::Unconfirmed);

    let form = verification_form();
    canvas.handle_server_message(form.clone());
    let progress = controller.update_at(
        &mut canvas,
        &profile,
        true,
        now + Duration::from_secs(90),
        Some(GioVietNam {
            minute: 21 * 60 + 31,
            ..clock()
        }),
    );
    assert!(matches!(progress, Some(KetQuaTacVu::Pending(text)) if text.contains("nhập mã")));
    assert!(canvas.game.input_dialog.is_show);
    assert!(canvas.game.input_dialog.fields[0].get_text().is_empty());
    assert!(
        sent.try_recv().is_err(),
        "automation must not generate or submit verification values"
    );

    canvas.on_enter();
    assert!(canvas.game.input_dialog.is_show);
    assert!(sent.try_recv().is_err());

    canvas.game.input_dialog.fields[0].set_text(" A1B2 ");
    let dialog = &canvas.game.input_dialog;
    let (x, y) = (dialog.x + dialog.w / 2, dialog.y + dialog.h - 17);
    assert!(canvas.game.handle_phase4_pointer(
        x,
        y,
        &canvas.load_map,
        canvas.w,
        canvas.h,
        Some(&canvas.session),
        &canvas.fonts,
    ));
    assert!(!canvas.game.input_dialog.is_show);
    let submitted = sent.try_recv().unwrap();
    assert_eq!(submitted.command, -31);
    let mut code = submitted.reader();
    assert_eq!(code.read_short(), Some(CT_VERIFY_ID));
    assert_eq!(code.read_short(), Some(CT_VERIFY_KIND));
    assert_eq!(code.read_byte(), Some(1));
    assert_eq!(code.read_utf().as_deref(), Some("a1b2"));
    assert!(sent.try_recv().is_err());

    canvas.handle_server_message(form);
    assert!(canvas.game.input_dialog.is_show);
    notice(
        &mut canvas,
        "Bạn đã đăng ký tham gia Chiến Trường thành công.",
    );
    assert!(
        matches!(tick(&mut controller, &mut canvas, &profile, now + Duration::from_secs(91)),
        Some(KetQuaTacVu::Notice(text)) if text.contains("xác nhận"))
    );
    assert!(!canvas.game.managed_route_pending);
    assert!(!canvas.game.input_dialog.is_show);
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Registered);
}

#[test]
fn ct_registration_restarts_only_after_the_server_rejects_a_submitted_code() {
    let (mut canvas, sent, profile, now) = scene(27076);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    tick(&mut controller, &mut canvas, &profile, now + Duration::from_secs(4));
    assert_eq!(sent.try_recv().unwrap().command, -32);
    canvas.handle_server_message(verification_form());

    notice(&mut canvas, "Mã xác minh không đúng.");
    tick(&mut controller, &mut canvas, &profile, now + Duration::from_secs(5));
    assert!(controller.transaction.is_some());
    assert!(sent.try_recv().is_err());
    canvas.current_dialog = None;

    canvas.game.input_dialog.fields[0].set_text("abc");
    canvas.on_enter();
    assert!(!canvas.game.input_dialog.is_show);
    let reply = sent.try_recv().unwrap();
    assert_eq!(reply.command, -31);
    assert!(reply.data.ends_with(b"abc"));

    canvas.handle_server_message(verification_form());
    notice(&mut canvas, "Mã xác minh không đúng.");
    assert!(matches!(
        tick(&mut controller, &mut canvas, &profile, now + Duration::from_secs(6)),
        Some(KetQuaTacVu::Notice(text)) if text.contains("đăng ký lại")
    ));
    assert!(!canvas.game.input_dialog.is_show);
    assert!(canvas.current_dialog.is_none());
    assert_eq!(controller.history.as_ref().unwrap().1.outcome, KetQuaDangKy::IncorrectCode);
    assert!(sent.try_recv().is_err());

    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now + Duration::from_secs(7));
    confirmation(&mut canvas, CONFIRM_ID, 10);
    tick(&mut controller, &mut canvas, &profile, now + Duration::from_secs(11));
    assert_eq!(sent.try_recv().unwrap().command, -32);
    assert!(sent.try_recv().is_err());
    assert_eq!(controller.history.as_ref().unwrap().1.outcome, KetQuaDangKy::Unconfirmed);
}

#[test]
fn ct_registration_requires_ten_gems_and_a_known_wallet() {
    let (mut canvas, sent, profile, now) = scene(27002);
    let mut controller = DangKyChienTruong::default();
    canvas.wallet_ready = false;
    assert!(tick(&mut controller, &mut canvas, &profile, now).is_none());
    canvas.wallet_ready = true;
    canvas.game.player.gold = 9;
    assert!(
        matches!(tick(&mut controller, &mut canvas, &profile, now), Some(KetQuaTacVu::Notice(text)) if text.contains("10"))
    );
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
    canvas.game.player.gold = 10;
    assert!(matches!(
        tick(&mut controller, &mut canvas, &profile, now),
        Some(KetQuaTacVu::Pending(_))
    ));
    assert_eq!(sent.try_recv().unwrap().command, 23);
}

#[test]
fn ct_registration_will_not_accept_old_fees_or_foreign_confirmations() {
    for (index, fee, id) in [
        (0, 5, CONFIRM_ID),
        (1, 20, CONFIRM_ID),
        (2, 10, CONFIRM_ID + 1),
    ] {
        let (mut canvas, sent, profile, now) = scene(27010 + index);
        let mut controller = DangKyChienTruong::default();
        reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
        confirmation(&mut canvas, id, fee);
        tick(
            &mut controller,
            &mut canvas,
            &profile,
            now + Duration::from_secs(4),
        );
        assert!(sent.try_recv().is_err());
        assert!(
            canvas.current_dialog.is_some(),
            "the user retains the confirmation"
        );
        assert!(!controller.transaction.as_ref().unwrap().confirmed);
    }
    assert!(!registration_confirmation(
        "Đăng ký Chiến Trường mất 110 Ngọc"
    ));
    assert!(!registration_confirmation(
        "Đăng ký Chiến Trường mất 10.000 Ngọc"
    ));
}

#[test]
fn ct_registration_uncertainty_survives_restart_and_never_counts_spending_as_success() {
    let (mut canvas, sent, mut profile, now) = scene(27020);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
    );
    assert_eq!(sent.try_recv().unwrap().command, -32);
    canvas.game.player.gold = 0;
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(23),
    );
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Unconfirmed);
    let mut reopened = DangKyChienTruong::default();
    canvas.game.player.gold = 100;
    assert!(matches!(
        tick(
            &mut reopened,
            &mut canvas,
            &profile,
            now + Duration::from_secs(100)
        ),
        Some(KetQuaTacVu::Notice(_))
    ));
    profile
        .options
        .insert("vip_Chiến Trường".into(), false.into());
    tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(101),
    );
    profile
        .options
        .insert("vip_Chiến Trường".into(), true.into());
    tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(102),
    );
    assert!(
        sent.try_recv().is_err(),
        "re-enabling or restarting must not charge again"
    );
}

#[test]
fn ct_registration_ignores_stale_menus_player_chat_and_obsolete_world_replies() {
    let (mut canvas, sent, profile, now) = scene(27030);
    notice(&mut canvas, "Đăng ký thành công");
    canvas.current_dialog = None;
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(&mut canvas, -3, 0, "Chiến Trường");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
    );
    assert!(sent.try_recv().is_err());
    let mut chat = GoiTin::new_out(27);
    chat.write_short(canvas.game.player.main.id as i16);
    chat.write_byte(crate::game_objects::main_object::CAT_PLAYER);
    chat.write_utf("Đăng ký thành công");
    canvas.handle_server_message(chat);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(2),
    );
    assert!(controller.transaction.is_some());
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Ready);
    canvas.server_events.reset();
    notice(&mut canvas, "Đăng ký thành công");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(3),
    );
    assert!(controller.transaction.is_none());
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Ready);
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_registration_timeout_retries_before_payment_and_disable_or_death_cancels() {
    let (mut canvas, sent, mut profile, now) = scene(27040);
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(18),
    );
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(77),
    );
    assert!(sent.try_recv().is_err());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(78),
    );
    assert_eq!(sent.try_recv().unwrap().command, 23);
    profile
        .options
        .insert("vip_Chiến Trường".into(), false.into());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(79),
    );
    assert!(controller.transaction.is_none());
    assert!(!canvas.game.managed_route_pending);
    profile
        .options
        .insert("vip_Chiến Trường".into(), true.into());
    canvas.game.player.main.action = AC_DIE;
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(200),
    );
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_registration_waits_for_other_jobs_and_persists_only_its_character() {
    let (mut canvas, sent, profile, now) = scene(27050);
    let mut controller = DangKyChienTruong::default();
    assert!(controller
        .update_at(&mut canvas, &profile, false, now, Some(clock()))
        .is_none());
    assert!(sent.try_recv().is_err());
    let first_key = canvas.battlefield_record_key().unwrap();
    assert!(controller.save(&first_key, clock().day, KetQuaDangKy::Registered));
    let mut reopened = DangKyChienTruong::default();
    tick(&mut reopened, &mut canvas, &profile, now);
    assert!(sent.try_recv().is_err());
    canvas.game.player.main.id = 27051;
    let second_key = canvas.battlefield_record_key().unwrap();
    assert_ne!(first_key, second_key);
    let ready = serde_json::to_vec(&BanGhiDangKy {
        day: clock().day,
        outcome: KetQuaDangKy::Ready,
    })
    .unwrap();
    try_save_rms(&second_key, &ready).unwrap();
    assert!(matches!(
        tick(&mut reopened, &mut canvas, &profile, now),
        Some(KetQuaTacVu::Pending(_))
    ));
    assert_eq!(sent.try_recv().unwrap().command, 23);
    assert_eq!(
        registration_reply("Bạn chưa đăng ký tham gia Chiến Trường"),
        Some(KetQuaDangKy::Rejected)
    );
    assert_eq!(registration_reply("Chiến Trường sẽ bắt đầu"), None);
}

#[test]
fn ct_registration_manual_accept_is_persisted_before_a_tick_or_restart() {
    let (mut canvas, sent, mut profile, now) = scene(27060);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    canvas.perform_command(&LenhGiaoDien::new("Ok", 30, 1, NoiNhanLenh::MsgDialog));
    let reply = sent.try_recv().unwrap();
    assert_eq!((reply.command, reply.data), (-32, vec![57, 196, 45, 1]));
    let key = canvas.battlefield_record_key().unwrap();
    let saved: BanGhiDangKy = serde_json::from_slice(&load_rms(&key).unwrap()).unwrap();
    assert_eq!(saved.day, clock().day);
    assert!(
        saved.outcome == KetQuaDangKy::Unconfirmed,
        "persist before the controller sees any verification form"
    );
    assert!(canvas.current_dialog.is_none());
    assert!(!canvas.game.input_dialog.is_show);

    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
    );
    assert!(controller.transaction.as_ref().unwrap().confirmed);
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Unconfirmed);
    profile
        .options
        .insert("vip_Chiến Trường".into(), false.into());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(5),
    );
    profile
        .options
        .insert("vip_Chiến Trường".into(), true.into());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(100),
    );
    let mut reopened = DangKyChienTruong::default();
    tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(200),
    );
    assert!(reopened.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Unconfirmed);
    assert!(
        sent.try_recv().is_err(),
        "manual payment must not authorize an automatic repeat"
    );
}

#[test]
fn ct_registration_manual_cancel_stops_the_day_and_preserves_earlier_uncertainty() {
    let (mut canvas, sent, profile, now) = scene(27061);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    canvas.perform_command(&LenhGiaoDien::new("Hủy", 30, 0, NoiNhanLenh::MsgDialog));
    assert_eq!(sent.try_recv().unwrap().data, vec![57, 196, 45, 0]);
    assert!(matches!(
        tick(
            &mut controller,
            &mut canvas,
            &profile,
            now + Duration::from_secs(3)
        ),
        Some(KetQuaTacVu::Notice(_))
    ));
    assert!(controller.transaction.is_none());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(100),
    );
    let mut reopened = DangKyChienTruong::default();
    tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(200),
    );
    assert!(reopened.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Cancelled);
    assert!(sent.try_recv().is_err());

    let key = canvas.battlefield_record_key().unwrap();
    assert!(reopened.save(&key, clock().day, KetQuaDangKy::Unconfirmed));
    confirmation(&mut canvas, CONFIRM_ID, 10);
    canvas.perform_command(&LenhGiaoDien::new("Hủy", 30, 0, NoiNhanLenh::MsgDialog));
    assert_eq!(sent.try_recv().unwrap().command, -32);
    let saved: BanGhiDangKy = serde_json::from_slice(&load_rms(&key).unwrap()).unwrap();
    assert!(saved.outcome == KetQuaDangKy::Unconfirmed);
}

#[test]
fn ct_registration_does_not_send_manual_payment_when_persistence_fails() {
    let (mut canvas, sent, _, _) = scene(27062);
    canvas.sys.list_server[canvas.index_server as usize].host = "x".repeat(300);
    confirmation(&mut canvas, CONFIRM_ID, 10);
    canvas.perform_command(&LenhGiaoDien::new("Ok", 30, 1, NoiNhanLenh::MsgDialog));
    assert!(sent.try_recv().is_err());
    assert!(canvas
        .current_dialog
        .as_ref()
        .unwrap()
        .message()
        .contains("Chưa gửi xác nhận"));
}

#[test]
fn ct_registration_ignores_other_dialog_actions_and_unrelated_registration_notices() {
    let (mut canvas, sent, profile, now) = scene(27063);
    let mut controller = DangKyChienTruong::default();
    reach_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    confirmation(&mut canvas, CONFIRM_ID + 1, 10);
    canvas.perform_command(&LenhGiaoDien::new("Ok", 30, 1, NoiNhanLenh::MsgDialog));
    assert_eq!(sent.try_recv().unwrap().command, -32);
    let key = canvas.battlefield_record_key().unwrap();
    let saved: BanGhiDangKy = serde_json::from_slice(&load_rms(&key).unwrap()).unwrap();
    assert!(saved.outcome == KetQuaDangKy::Ready);
    notice(&mut canvas, "Đăng ký thành công");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
    );
    assert!(controller.transaction.is_some());
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Ready);
    assert!(sent.try_recv().is_err());
}

fn entry_tick(
    controller: &mut DangKyChienTruong,
    canvas: &mut KhungGame,
    profile: &CauHinhFarm,
    now: Instant,
    minute: u16,
) -> Option<KetQuaTacVu> {
    controller.update_at(
        canvas,
        profile,
        true,
        now,
        Some(GioVietNam { minute, ..clock() }),
    )
}

fn reach_entry_confirmation(
    controller: &mut DangKyChienTruong,
    canvas: &mut KhungGame,
    sent: &Receiver<GoiTin>,
    profile: &CauHinhFarm,
    now: Instant,
) {
    assert!(matches!(
        entry_tick(controller, canvas, profile, now, BATTLE_START),
        Some(KetQuaTacVu::Pending(_))
    ));
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(canvas, NPC, 0, "Chiến Trường");
    entry_tick(
        controller,
        canvas,
        profile,
        now + Duration::from_millis(900),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().data, vec![255, 203, 0, 0]);
    menu(canvas, NPC, 1, "Vào Chiến Trường");
    entry_tick(
        controller,
        canvas,
        profile,
        now + Duration::from_millis(1800),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().data, vec![255, 203, 1, 0]);
}

fn entry_confirmation_dialog(canvas: &mut KhungGame, text: &str) {
    let mut msg = GoiTin::new_out(-32);
    msg.write_short(CONFIRM_ID);
    msg.write_byte(CONFIRM_KIND);
    msg.write_utf(text);
    canvas.handle_server_message(msg);
}

#[test]
fn ct_registration_owned_result_cleanup_preserves_other_dialogs_and_expires() {
    let (mut canvas, sent, profile, now) = scene(27201);
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    let result = "Bạn đã đăng ký tham gia Chiến Trường thành công.";
    notice(&mut canvas, result);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
    );
    assert!(canvas.current_dialog.is_none());
    assert!(controller.history.as_ref().unwrap().1.outcome == KetQuaDangKy::Registered);
    notice(&mut canvas, "Thông báo khác");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(2),
    );
    assert_eq!(
        canvas.current_dialog.as_ref().unwrap().message(),
        "Thông báo khác"
    );
    entry_confirmation_dialog(&mut canvas, result);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(3),
    );
    assert!(canvas
        .current_dialog
        .as_ref()
        .unwrap()
        .server_dialog_meta
        .is_some());
    notice(&mut canvas, result);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
    );
    assert!(canvas.current_dialog.is_none());
    menu(&mut canvas, NPC, 0, "Chiến Trường");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(5),
    );
    assert!(!canvas.menu2.is_show_menu);
    notice(&mut canvas, result);
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(7),
    );
    assert!(
        canvas.current_dialog.is_some(),
        "the 5-second dialog lease has expired"
    );
    canvas.current_dialog = None;
    menu(&mut canvas, NPC, 0, "Chiến Trường");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(14),
    );
    assert!(
        canvas.menu2.is_show_menu,
        "the 12-second menu lease has expired"
    );
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_entry_requires_actual_battle_map_and_can_enter_without_more_gems() {
    let (mut canvas, sent, profile, now) = scene(27202);
    canvas.game.player.gold = 0;
    let mut controller = DangKyChienTruong::default();
    reach_entry_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    entry_confirmation_dialog(&mut canvas, "Bạn muốn tham gia Chiến Trường?");
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().data, vec![57, 196, 45, 1]);
    notice(&mut canvas, "Bạn đã đăng ký tham gia Chiến Trường.");
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(5),
        BATTLE_START,
    );
    let key = canvas.battlefield_record_key().unwrap();
    let record: serde_json::Value =
        serde_json::from_slice(&load_rms(&entry::record_key(&key)).unwrap()).unwrap();
    assert_eq!(record["attempts"], 1, "a notice alone cannot confirm entry");
    canvas.current_dialog = None;
    canvas.load_map.id_map = 53;
    assert!(matches!(entry_tick(&mut controller, &mut canvas, &profile,
        now + Duration::from_secs(6), BATTLE_START), Some(KetQuaTacVu::Pending(text)) if text.contains("đã vào")));
    assert!(
        canvas.game.managed_route_pending,
        "Farm must not immediately walk out of the battle map"
    );
    let record: serde_json::Value =
        serde_json::from_slice(&load_rms(&entry::record_key(&key)).unwrap()).unwrap();
    assert_eq!(record["attempts"], 0);
    assert!(sent.try_recv().is_err());
    canvas.load_map.id_map = 1;
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(7),
        BATTLE_START,
    );
    assert!(sent.try_recv().is_err());
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(17),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().command, 23);
}

#[test]
fn ct_entry_attempt_limit_survives_restart_and_never_means_registered() {
    let (mut canvas, sent, mut profile, now) = scene(27203);
    let mut controller = DangKyChienTruong::default();
    for attempt in 0..3 {
        let started = now + Duration::from_secs(attempt * 28);
        entry_tick(
            &mut controller,
            &mut canvas,
            &profile,
            started,
            BATTLE_START,
        );
        assert_eq!(sent.try_recv().unwrap().command, 23);
        entry_tick(
            &mut controller,
            &mut canvas,
            &profile,
            started + Duration::from_secs(18),
            BATTLE_START,
        );
        entry_tick(
            &mut controller,
            &mut canvas,
            &profile,
            started + Duration::from_secs(27),
            BATTLE_START,
        );
        assert!(sent.try_recv().is_err());
    }
    assert!(!canvas.game.managed_route_pending);
    let key = canvas.battlefield_record_key().unwrap();
    let record: serde_json::Value =
        serde_json::from_slice(&load_rms(&entry::record_key(&key)).unwrap()).unwrap();
    assert_eq!(record["attempts"], 3);
    assert_eq!(record["finished"], true);
    let registration: BanGhiDangKy = serde_json::from_slice(&load_rms(&key).unwrap()).unwrap();
    assert!(registration.outcome == KetQuaDangKy::Ready);
    let mut reopened = DangKyChienTruong::default();
    entry_tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(100),
        BATTLE_START,
    );
    profile
        .options
        .insert("vip_Chiến Trường".into(), false.into());
    entry_tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(101),
        BATTLE_START,
    );
    profile
        .options
        .insert("vip_Chiến Trường".into(), true.into());
    entry_tick(
        &mut reopened,
        &mut canvas,
        &profile,
        now + Duration::from_secs(120),
        BATTLE_START,
    );
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_entry_never_confirms_a_paid_or_unrelated_prompt() {
    for (i, text) in [
        "Bạn muốn đăng ký Chiến Trường với 10 Ngọc?",
        "Bạn muốn tham gia Chiến Trường với 10 Ngọc?",
        "Bạn muốn mua vật phẩm?",
        "Bạn muốn tham gia Chiến Trường với 10 Ruby?",
        "Bạn không thể tham gia Chiến Trường?",
    ]
    .into_iter()
    .enumerate()
    {
        let (mut canvas, sent, profile, now) = scene(27210 + i as i32);
        let mut controller = DangKyChienTruong::default();
        reach_entry_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
        entry_confirmation_dialog(&mut canvas, text);
        entry_tick(
            &mut controller,
            &mut canvas,
            &profile,
            now + Duration::from_secs(4),
            BATTLE_START,
        );
        assert!(sent.try_recv().is_err());
        assert!(canvas.current_dialog.is_some());
        entry_tick(
            &mut controller,
            &mut canvas,
            &profile,
            now + Duration::from_secs(20),
            BATTLE_START,
        );
        assert!(canvas.current_dialog.is_some());
    }
}

#[test]
fn ct_entry_cancellation_and_world_changes_cannot_reuse_old_menus() {
    let (mut canvas, sent, profile, now) = scene(27220);
    let mut controller = DangKyChienTruong::default();
    reach_entry_confirmation(&mut controller, &mut canvas, &sent, &profile, now);
    entry_confirmation_dialog(&mut canvas, "Bạn muốn tham gia Chiến Trường?");
    canvas.perform_command(&LenhGiaoDien::new("Hủy", 30, 0, NoiNhanLenh::MsgDialog));
    assert_eq!(sent.try_recv().unwrap().data, vec![57, 196, 45, 0]);
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(4),
        BATTLE_START,
    );
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(30),
        BATTLE_START,
    );
    assert!(sent.try_recv().is_err());

    let (mut canvas, sent, profile, now) = scene(27221);
    let mut controller = DangKyChienTruong::default();
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(&mut canvas, NPC, 0, "Chiến Trường");
    canvas.server_events.reset();
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
        BATTLE_START,
    );
    assert!(sent.try_recv().is_err());
    assert!(canvas.menu2.is_show_menu);
}

#[test]
fn ct_entry_obeys_time_days_disabled_options_and_other_work() {
    let (mut canvas, sent, mut profile, now) = scene(27230);
    profile
        .options
        .insert("battle_auto_register".into(), false.into());
    let mut controller = DangKyChienTruong::default();
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now,
        BATTLE_START - 1,
    );
    entry_tick(&mut controller, &mut canvas, &profile, now, CLOSE);
    assert!(sent.try_recv().is_err());
    profile
        .options
        .insert("battle_days".into(), serde_json::json!([1]));
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert!(sent.try_recv().is_err());
    profile.options.remove("battle_days");
    profile
        .options
        .insert("battle_auto_enter".into(), false.into());
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert!(sent.try_recv().is_err());
    profile
        .options
        .insert("battle_auto_enter".into(), true.into());
    controller.update_at(
        &mut canvas,
        &profile,
        false,
        now,
        Some(GioVietNam {
            minute: BATTLE_START,
            ..clock()
        }),
    );
    assert!(sent.try_recv().is_err());
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    profile
        .options
        .insert("battle_auto_enter".into(), false.into());
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
        BATTLE_START,
    );
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());

    let (mut canvas, sent, mut profile, now) = scene(27231);
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    profile
        .options
        .insert("battle_auto_register".into(), false.into());
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(2),
    );
    assert!(controller.transaction.is_none());
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
}

#[test]
fn ct_entry_new_request_is_not_closed_by_registration_cleanup() {
    let (mut canvas, sent, profile, now) = scene(27240);
    let mut controller = DangKyChienTruong::default();
    tick(&mut controller, &mut canvas, &profile, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    notice(&mut canvas, "Bạn đã đăng ký tham gia Chiến Trường.");
    tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
    );
    assert!(controller.cleanup.is_some());
    reach_entry_confirmation(
        &mut controller,
        &mut canvas,
        &sent,
        &profile,
        now + Duration::from_secs(2),
    );
    assert!(controller.cleanup.is_none());
}

#[test]
fn ct_entry_failure_notice_releases_ui_and_retry_wait_without_hiding_foreign_prompts() {
    let (mut canvas, sent, profile, now) = scene(27241);
    let mut controller = DangKyChienTruong::default();
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    notice(&mut canvas, "Bạn không thể vào Chiến Trường lúc này.");
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(1),
        BATTLE_START,
    );
    assert!(canvas.current_dialog.is_none());
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(10),
        BATTLE_START,
    );
    assert!(sent.try_recv().is_err());
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(11),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().command, 23);
    notice(&mut canvas, "Thông báo khác");
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_secs(12),
        BATTLE_START,
    );
    assert_eq!(
        canvas.current_dialog.as_ref().unwrap().message(),
        "Thông báo khác"
    );
}

#[test]
fn ct_entry_selects_only_the_free_entry_option_from_a_reordered_menu() {
    let (mut canvas, sent, profile, now) = scene(27242);
    let mut controller = DangKyChienTruong::default();
    entry_tick(&mut controller, &mut canvas, &profile, now, BATTLE_START);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(&mut canvas, NPC, 0, "Chiến Trường");
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_millis(900),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().data, vec![255, 203, 0, 0]);
    let mut msg = GoiTin::new_out(-30);
    msg.write_short(NPC);
    msg.write_byte(1);
    msg.write_byte(2);
    msg.write_utf("Đăng ký với 10 Ngọc");
    msg.write_utf("Vào Chiến Trường");
    msg.write_utf("Chiến Trường");
    canvas.handle_server_message(msg);
    entry_tick(
        &mut controller,
        &mut canvas,
        &profile,
        now + Duration::from_millis(1800),
        BATTLE_START,
    );
    assert_eq!(sent.try_recv().unwrap().data, vec![255, 203, 1, 1]);
}
