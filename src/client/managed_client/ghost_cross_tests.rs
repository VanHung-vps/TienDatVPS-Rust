use super::*;
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::game_objects::main_object::{DoiTuongGame, CAT_MONSTER};
use crate::model::item::{VatPham, MauTieuHao};
use crate::ui::captcha::{CT_VERIFY_ID, CT_VERIFY_KIND};

const GHOST: i16 = 309;
const CROSS: i16 = 481;

fn scene(
    checked: bool,
) -> (
    ClientTuDong,
    mpsc::Sender<LenhClient>,
    KhungGame,
    Receiver<GoiTin>,
) {
    let mut canvas = KhungGame::with_server_discovery(300, 300, false);
    canvas.load_demo_map();
    canvas.game.tab_screen.is_show = false;
    let (session, outgoing) = PhienMang::recording();
    canvas.session = session;
    let launch: CauHinhMoGame = serde_json::from_value(serde_json::json!({
        "version": managed::VERSION,
        "username": "fixture", "password": "fixture", "server": "fixture.invalid",
        "slot": 1, "hidden": true, "compact": true, "black": true, "width": 300, "height": 300,
        "farm": {"options": {"show_window_on_captcha": checked}}
    }))
    .unwrap();
    let (tx, rx) = mpsc::channel();
    (ClientTuDong::new(launch, rx), tx, canvas, outgoing)
}

fn spawn_ghost(canvas: &mut KhungGame, owner: &str) {
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(
        i32::from(GHOST),
        1,
        3,
        "Ma".into(),
        100,
        100,
        10,
        1,
    ));
    let mut info = GoiTin::new_out(7);
    info.write_short(GHOST);
    info.write_byte(1);
    info.write_short(100);
    info.write_short(100);
    info.write_int(10);
    info.write_int(10);
    info.write_byte(0);
    info.write_int(-3);
    info.write_utf("");
    info.write_short(-1);
    info.write_byte(1);
    info.write_byte(3);
    info.write_byte(0);
    info.write_utf(owner);
    info.write_long(0);
    info.write_byte(0);
    canvas.handle_server_message(info);
}

fn remove_ghost(canvas: &mut KhungGame) {
    let mut removal = GoiTin::new_out(90);
    removal.write_byte(CAT_MONSTER);
    removal.write_short(GHOST);
    canvas.handle_server_message(removal);
}

fn stock(canvas: &mut KhungGame, id: i16, name: &str, quantity: i16) {
    canvas.game.inven.potion_tem.insert(
        id,
        MauTieuHao {
            id,
            name: name.into(),
            type_potion: 7,
            ..Default::default()
        },
    );
    canvas.game.inven.inventory.push(VatPham {
        id: i32::from(id),
        item_category: 4,
        num_potion: quantity,
        ..Default::default()
    });
}

fn assert_native_use(sent: &Receiver<GoiTin>) {
    let message = sent.try_recv().expect("send the native item action");
    assert_eq!(message.command, 32);
    assert_eq!(message.data, CROSS.to_be_bytes());
    assert!(sent.try_recv().is_err());
}

#[test]
fn ghost_cross_uses_live_item_once_at_thirty_seconds_and_restarts_for_reused_id() {
    let (mut client, _commands, mut canvas, sent) = scene(true);
    stock(&mut canvas, CROSS, "Thánh Giá", 2);
    spawn_ghost(&mut canvas, "knight_rust");
    let (challenge, start) = canvas.active_ghost_challenge().unwrap();

    client.sync_captcha_state(&mut canvas, start + Duration::from_secs(29));
    assert!(!client.take_reveal_window());
    assert!(sent.try_recv().is_err());

    client.sync_captcha_state(&mut canvas, start + Duration::from_secs(30));
    assert_native_use(&sent);
    spawn_ghost(&mut canvas, "knight_rust");
    assert_eq!(canvas.active_ghost_challenge(), Some((challenge, start)));
    client.sync_captcha_state(&mut canvas, start + Duration::from_secs(34));
    assert!(sent.try_recv().is_err());
    assert!(!client.take_reveal_window());
    assert_eq!(canvas.game.inven.inventory[0].num_potion, 2);
    assert!(canvas.captcha_active());
    assert!(client.update(&mut canvas));
    assert!(!client.last_report.as_ref().unwrap().captcha_pending);

    remove_ghost(&mut canvas);
    assert!(client.update(&mut canvas));
    assert!(client.captcha_paused_at.is_none());
    assert!(client.ghost_cross.is_none());
    assert!(!client.take_reveal_window());

    spawn_ghost(&mut canvas, "knight_rust");
    let (next_challenge, next_start) = canvas.active_ghost_challenge().unwrap();
    assert_ne!(next_challenge, challenge);
    client.sync_captcha_state(&mut canvas, next_start + Duration::from_secs(29));
    assert!(sent.try_recv().is_err());
    client.sync_captcha_state(&mut canvas, next_start + Duration::from_secs(30));
    assert_native_use(&sent);

    client.sync_captcha_state(&mut canvas, next_start + Duration::from_secs(35));
    assert!(client.take_reveal_window());
    assert!(client.update(&mut canvas));
    assert!(client.last_report.as_ref().unwrap().captcha_pending);
    assert!(sent.try_recv().is_err());
}

#[test]
fn ghost_cross_keeps_manual_fallback_active_when_stock_changes() {
    let (mut client, _commands, mut canvas, sent) = scene(true);
    stock(&mut canvas, CROSS - 1, "Gói x10 Thánh giá", 1);
    stock(&mut canvas, CROSS, "Thánh giá", 0);
    spawn_ghost(&mut canvas, "knight_rust");
    let (_, start) = canvas.active_ghost_challenge().unwrap();
    assert!(client.update(&mut canvas));
    assert!(client.take_reveal_window());
    assert!(client.last_report.as_ref().unwrap().captcha_pending);

    canvas.game.inven.inventory[1].num_potion = 1;
    client.sync_captcha_state(&mut canvas, start + Duration::from_secs(30));
    assert!(client.update(&mut canvas));
    assert!(client.last_report.as_ref().unwrap().captcha_pending);
    assert!(!client.take_reveal_window());
    assert!(sent.try_recv().is_err());
    assert!(canvas.handle_game_shortcut("t"));
    assert_eq!(sent.try_recv().unwrap().command, -28);

    remove_ghost(&mut canvas);
    assert!(client.update(&mut canvas));
    assert!(!client.last_report.as_ref().unwrap().captcha_pending);
}

#[test]
fn ghost_cross_respects_each_accounts_checkbox_and_ghost_owner() {
    let (mut checked, _on_commands, mut on, on_sent) = scene(true);
    let (mut unchecked, off_commands, mut off, off_sent) = scene(false);
    off.game.player.main.name = "second_account".into();
    stock(&mut on, CROSS, "Thánh giá", 1);
    stock(&mut off, CROSS, "Thánh giá", 1);
    spawn_ghost(&mut on, "knight_rust");
    spawn_ghost(&mut off, "knight_rust");
    assert!(off.active_ghost_challenge().is_none());
    spawn_ghost(&mut off, "second_account");
    assert!(off.active_ghost_challenge().is_some());
    spawn_ghost(&mut off, "knight_rust");
    assert!(off.active_ghost_challenge().is_none());
    spawn_ghost(&mut off, "second_account");
    let (_, start_on) = on.active_ghost_challenge().unwrap();
    let (_, start_off) = off.active_ghost_challenge().unwrap();

    checked.sync_captcha_state(&mut on, start_on + Duration::from_secs(30));
    unchecked.sync_captcha_state(&mut off, start_off + Duration::from_secs(30));
    assert_native_use(&on_sent);
    assert!(off_sent.try_recv().is_err());
    assert!(!unchecked.take_reveal_window());
    assert!(unchecked.update(&mut off));
    let report = unchecked.last_report.as_ref().unwrap();
    assert!(report.detail.contains("Nhập mã"));
    assert!(report.captcha_pending);

    let mut profile = unchecked.launch.farm.clone();
    profile
        .options
        .insert(managed::SHOW_WINDOW_ON_CAPTCHA.into(), true.into());
    off_commands
        .send(LenhClient::Apply(Box::new(profile)))
        .unwrap();
    assert!(unchecked.update(&mut off));
    assert!(unchecked.last_report.as_ref().unwrap().captcha_pending);
    assert!(!unchecked.take_reveal_window());
    unchecked.sync_captcha_state(&mut off, start_off + Duration::from_secs(30));
    assert_native_use(&off_sent);
}

#[test]
fn ghost_cross_defers_at_the_deadline_while_battlefield_verification_is_open() {
    let (mut client, _commands, mut canvas, sent) = scene(true);
    stock(&mut canvas, CROSS, "Thánh giá", 1);
    spawn_ghost(&mut canvas, "knight_rust");
    let (_, start) = canvas.active_ghost_challenge().unwrap();

    let mut form = GoiTin::new_out(-31);
    form.write_short(CT_VERIFY_ID);
    form.write_byte(CT_VERIFY_KIND as i8);
    form.write_utf("Xác minh đăng ký CT");
    form.write_byte(1);
    form.write_utf("Nhập mã xác minh");
    form.write_byte(0);
    form.write_utf("AB12");
    form.write_byte(0);
    canvas.handle_server_message(form);
    assert!(canvas.battlefield_verification_open());
    assert!(client.update(&mut canvas));
    let report = client.last_report.as_ref().unwrap();
    assert!(report.battlefield_verification_pending);
    assert!(!report.captcha_pending);
    let deadline = start + Duration::from_secs(30);
    client.sync_captcha_state(&mut canvas, deadline);
    assert!(canvas.battlefield_verification_open());
    assert!(sent.try_recv().is_err());
    assert!(!client.take_reveal_window());

    canvas.on_escape();
    assert!(!canvas.battlefield_verification_open());
    client.sync_captcha_state(&mut canvas, deadline + Duration::from_secs(1));
    assert_native_use(&sent);
}
