use super::*;
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::game_objects::main_object::DoiTuongGame;
use crate::map::load_map::{CongDoiMap, T_MAP_NORMAL, T_MAP_STAND};
use crate::net::phase3_service::GoiLenhGame;

pub(super) fn scene() -> (
    KhungGame,
    ClientTuDong,
    Receiver<GoiTin>,
    mpsc::Sender<LenhClient>,
    Instant,
) {
    let mut canvas = KhungGame::with_server_discovery(300, 300, false);
    canvas.load_demo_map();
    let (session, sent) = PhienMang::recording();
    canvas.session = session;
    canvas.wallet_ready = true;
    canvas.load_map.id_map = 1;
    canvas.load_map.area = 0;
    canvas.load_map.map_w = 50;
    canvas.load_map.map_h = 50;
    canvas.load_map.max_w_map = 50 * W_TILE;
    canvas.load_map.max_h_map = 50 * W_TILE;
    canvas.load_map.map_type = vec![T_MAP_NORMAL; 2500];
    canvas.load_map.vec_point_change.clear();
    canvas.game.vec_players.clear();
    canvas.game.inven.active_drops.clear();
    canvas.game.is_map_lang = false;
    canvas.game.player.main.x = 96;
    canvas.game.player.main.y = 120;
    canvas.game.player.main.to_x = 96;
    canvas.game.player.main.to_y = 120;
    canvas.game.skills.level_tab = 0;
    canvas.game.skills.cur_lv_skill[0] = 1;
    canvas.game.skills.hotkeys[0][0].set_hotkey(0, crate::skill::HOTKEY_SKILL, 0);
    let (commands, receiver) = mpsc::channel();
    let launch: CauHinhMoGame = serde_json::from_value(serde_json::json!({
        "version": 1, "username": "fixture", "password": "fixture", "server": "fixture.invalid",
        "slot": 1, "hidden": true, "compact": false, "width": 300, "height": 300,
        "farm": {"attack": true, "attack_range": 80,
            "options": {"farm_mode": 1, "saved_position": "Làng Sói Trắng|96:120"}}
    }))
    .unwrap();
    let mut client = ClientTuDong::new(launch, receiver);
    client.farm_positions = farm_positions(&client.launch.farm);
    apply_profile(&mut canvas, &client.launch.farm);
    (canvas, client, sent, commands, Instant::now())
}

pub(super) fn doubar_menu(npc: i16, menu: i8, title: &str, options: &[&str]) -> GoiTin {
    let mut packet = GoiTin::new_out(-30);
    packet.write_short(npc);
    packet.write_byte(menu);
    packet.write_byte(options.len() as i8);
    for option in options { packet.write_utf(option); }
    packet.write_utf(title);
    packet
}

pub(super) fn local_player(canvas: &mut KhungGame, name: &str, level: i16) {
    canvas.game.player.is_new_player = true;
    canvas.handle_server_message(local_player_packet(1, name, level));
}

fn local_player_packet(id: i16, name: &str, level: i16) -> GoiTin {
    let mut packet = GoiTin::new_out(3);
    packet.write_short(id);
    packet.write_utf(name);
    for value in [100, 100, 100, 100] {
        packet.write_int(value);
    }
    for _ in 0..5 {
        packet.write_byte(0);
    }
    packet.write_short(level);
    packet.write_short(0);
    packet
}

pub(super) fn place_doubar(canvas: &mut KhungGame) {
    canvas.game.vec_players.push(DoiTuongGame {
        id: -22,
        type_object: crate::game_objects::main_object::CAT_NPC,
        name_giaotiep: "Doubar".into(),
        x: 104,
        y: 120,
        ..DoiTuongGame::default()
    });
}

#[test]
fn login_reports_preserve_the_server_rejection_after_the_popup_closes() {
    let (mut canvas, mut client, _sent, _commands, _) = scene();
    canvas.current_screen = LoaiManHinh::Login;
    for (message, expected) in [
        ("Tên tài khoản hoặc mật khẩu không hợp lệ.", LoiKetNoi::InvalidCredentials),
        ("Máy chủ đang bảo trì. Vui lòng quay lại sau.", LoiKetNoi::LoginRejected),
    ] {
        let mut packet = GoiTin::new_out(2);
        packet.write_utf(message);
        canvas.handle_server_message(packet);
        canvas.current_dialog = None;
        assert!(client.update(&mut canvas));
        let report = client.last_report.as_ref().unwrap();
        assert_eq!(report.phase, TrangThaiPhien::NeedsAttention);
        assert_eq!(report.connection_problem, Some(expected));
        assert_eq!(report.detail, message);
    }

    let mut characters = GoiTin::new_out(13);
    characters.write_byte(0);
    canvas.handle_server_message(characters);
    assert!(client.update(&mut canvas));
    assert_eq!(client.last_report.as_ref().unwrap().connection_problem, None);
}

#[test]
fn mine_selection_uses_only_the_matching_ticket_without_a_saved_position() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    let profile = &mut client.launch.farm;
    profile.options.insert("farm_mode".into(), 3.into());
    for (map, _) in managed::FARM_MINES {
        profile.options.insert(managed::MINE_DESTINATION.into(), map.into());
        assert!(farm_positions(profile).is_empty());
        let mut ticket_farm = FarmVe::default();
        canvas.game.inven.inventory = ["Hang động", "Đồi cát", "Thảo nguyên", "Đồi cỏ"]
            .into_iter().enumerate().map(|(index, name)| crate::model::item::VatPham {
                id: 100 + index as i32,
                item_category: 4,
                num_potion: 1,
                item_name: format!("Vé vào {name} (Khóa) x10"),
                ..Default::default()
            }).collect();
        assert!(ticket_farm.update(&mut canvas, profile, None, now).is_some());
        let packet = sent.try_recv().unwrap();
        assert_eq!((packet.command, packet.data), (32, vec![0, (map + 12) as u8]));
        assert!(ticket_farm.update(&mut canvas, profile, None, now).is_some());
        assert!(sent.try_recv().is_err());
        canvas.load_map.id_map = map;
        assert!(ticket_farm.update(&mut canvas, profile, None, now).is_none());
        canvas.load_map.id_map = 1;
    }
}

#[test]
fn mine_purchase_uses_selected_ticket_and_ignores_other_shop_items() {
    use crate::model::item::{VatPham, CuaHangNpc};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    let profile = &mut client.launch.farm;
    for (key, value) in [
        ("farm_mode", 3.into()),
        (managed::MINE_DESTINATION, 89.into()),
        ("mine_ticket", true.into()),
        ("mine_count", 3.into()),
    ] { profile.options.insert(key.into(), value); }
    canvas.game.player.coin = 250;
    canvas.game.vec_players.push(DoiTuongGame {
        id: -3,
        type_object: crate::game_objects::main_object::CAT_NPC,
        x: 104,
        y: 120,
        ..Default::default()
    });
    let mut ticket_farm = FarmVe::default();
    ticket_farm.update(&mut canvas, profile, None, now);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (23, vec![253]));
    canvas.handle_server_message(doubar_menu(-3, 7, "Cửa hàng", &["Mua vé"]));
    ticket_farm.update(&mut canvas, profile, None, now);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (-30, vec![255, 253, 7, 0]));
    canvas.game.inven.active_shop = Some(CuaHangNpc {
        id_tab: 5,
        items: ["Vé vào khu Hang động", "Vé vào khu Đồi cát giả", "Vé vào khu Đồi cát"]
            .into_iter().enumerate().map(|(index, name)| VatPham {
                item_name: name.into(),
                id: 110 + index as i32,
                item_category: 4,
                price_item: 100,
                price_type: 0,
                ..Default::default()
            }).collect(),
        ..Default::default()
    });
    canvas.game.tab_screen.is_show = true;
    ticket_farm.update(&mut canvas, profile, None, now);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (24, vec![5, 0, 112, 0, 2]));
    assert!(sent.try_recv().is_err());
}

#[test]
fn doubar_reads_the_shared_boss_once_and_reports_only_matching_schedule_rows() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    place_doubar(&mut canvas);
    client.launch.farm.options.insert(knight_client::boss::DISCIPLE.into(), true.into());
    for key in ["boss_main_doubar_0", "boss_disciple_doubar_0", "boss_disciple_doubar_2"] {
        client.launch.farm.options.insert(key.into(), true.into());
    }
    canvas.boss_schedule.configure(&client.launch.farm, now - Duration::from_secs(1));
    let assert_packet = |command, expected: &[u8]| {
        let packet = sent.try_recv().unwrap();
        assert_eq!(packet.command, command);
        assert_eq!(packet.data, expected);
    };
    assert!(client.update(&mut canvas));
    assert!(canvas.game.managed_boss_reading);
    assert_packet(23, &[234]);

    canvas.handle_server_message(doubar_menu(-35, 5, "NPC khác", &["Thông tin boss"]));
    assert!(canvas.menu2.is_show_menu);
    assert_eq!(canvas.game.pending_dynamic_menu.take().unwrap().npc_id, -35);
    canvas.menu2.do_close_menu();

    let root = || doubar_menu(-22, 5, "Doubar", &["Mua vật phẩm", "Thông tin boss"]);
    let list = || doubar_menu(259, 6, "Boss", &["Xà nữ", "Dê Bạc", "Đóng"]);
    for index in [1, 0] {
        canvas.handle_server_message(root());
        assert!(!canvas.menu2.is_show_menu);
        assert!(client.update(&mut canvas));
        assert_packet(-30, &[255, 234, 5, 1]);
        canvas.handle_server_message(list());
        assert!(!canvas.menu2.is_show_menu);
        assert!(client.update(&mut canvas));
        assert_packet(-30, &[1, 3, 6, index]);
        let rows = if index == 1 {
            doubar_menu(260, 7, "Lịch", &["Xà nữ: 10:20:30. Map khác K1",
                "Dê Bạc: 9:05:2. Làng Sói Trắng K 3", "Dê Bạc: 10:00:00. Map K6"])
        } else {
            doubar_menu(260, 7, "Chưa có lịch boss", &["Đóng"])
        };
        canvas.handle_server_message(rows);
        assert!(!canvas.menu2.is_show_menu);
        assert!(client.update(&mut canvas));
        if index == 1 { assert_packet(23, &[234]); }
    }

    let schedule = client.last_report.as_ref().unwrap().boss_schedule.as_ref().unwrap();
    assert_eq!(schedule.rows, [knight_client::boss::DongLichBoss {
        boss: 0, time: "09:05:02".into(), zone: 3, map: "Làng Sói Trắng".into(),
    }]);
    assert!(!canvas.game.managed_boss_reading);
    assert!(sent.try_recv().is_err());

    let recheck = now + Duration::from_secs(310);
    let clock = crate::clib::m_system::current_time_millis();
    assert!(!canvas.boss_schedule.needs_travel(recheck, clock));
    assert!(canvas.boss_schedule.needs_travel(recheck, clock + 86_400_000));
}

#[test]
fn doubar_reads_saved_disciple_bosses_only_with_the_role_enabled() {
    use knight_client::boss::{KetQuaDoBoss, DISCIPLE, HUNT_ENABLED};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    place_doubar(&mut canvas);
    for key in [HUNT_ENABLED, "boss_main_doubar_0", "boss_disciple_doubar_0", "boss_disciple_doubar_9"] {
        client.launch.farm.options.insert(key.into(), true.into());
    }
    let assert_packet = |command, data: &[u8]| {
        let packet = sent.try_recv().unwrap();
        assert_eq!((packet.command, packet.data.as_slice()), (command, data));
    };
    for enabled in [false, true] {
        let at = now + Duration::from_secs(u64::from(enabled));
        client.launch.farm.options.insert(DISCIPLE.into(), enabled.into());
        canvas.boss_schedule.configure(&client.launch.farm, at - Duration::from_secs(1));
        client.update_farm_actions(&mut canvas, false, at);
        for option in 0..=u8::from(enabled) {
            assert_packet(23, &[234]);
            canvas.handle_server_message(doubar_menu(-22, 5, "Doubar", &["Thông tin boss"]));
            client.update_farm_actions(&mut canvas, false, at);
            assert_packet(-30, &[255, 234, 5, 0]);
            canvas.handle_server_message(doubar_menu(259, 6, "Boss", &["Dê Bạc", "Quỷ một mắt"]));
            client.update_farm_actions(&mut canvas, false, at);
            assert_packet(-30, &[1, 3, 6, option]);
            let row = ["Dê Bạc: 15:06:45. Cổng thiên đàng K1", "Quỷ một mắt: 18:34:57. Đầm Lầy K4"][usize::from(option)];
            canvas.handle_server_message(doubar_menu(260, 7, "Lịch", &[row]));
            client.update_farm_actions(&mut canvas, false, at);
        }
        assert!(sent.try_recv().is_err());
        let schedule = canvas.boss_schedule.report().unwrap();
        assert!(schedule.rows.iter().any(|row| row.boss == 0));
        assert_eq!(schedule.rows.iter().any(|row| row.boss == 9), enabled);
    }

    canvas.boss_schedule.record_check(9, 4, KetQuaDoBoss::Alive);
    client.launch.farm.options.insert(DISCIPLE.into(), false.into());
    canvas.boss_schedule.configure(&client.launch.farm, now + Duration::from_secs(2));
    let schedule = canvas.boss_schedule.report().unwrap();
    assert!(schedule.rows.iter().all(|row| row.boss == 0));
    assert!(schedule.zone_checks.is_empty());
    assert!(client.launch.farm.enabled("boss_disciple_doubar_9"));
}

#[test]
fn doubar_yields_to_manual_input_world_changes_and_disconnects() {
    for interruption in ["manual npc", "manual movement", "area", "timeout", "disconnect"] {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        place_doubar(&mut canvas);
        client.launch.farm.options.insert("boss_doubar_0".into(), true.into());
        canvas.boss_schedule.configure(&client.launch.farm, now - Duration::from_secs(1));
        assert!(client.update(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().command, 23);
        match interruption {
            "manual npc" => {
                canvas.game.start_npc_interaction(-22, crate::game_objects::main_object::CAT_NPC, Some(&canvas.session));
                assert_eq!(sent.try_recv().unwrap().command, 23);
            }
            "manual movement" => canvas.game.request_manual_movement(),
            "area" => canvas.load_map.area = 2,
            "timeout" => client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(9)),
            "disconnect" => canvas.session.close(),
            _ => unreachable!(),
        }
        canvas.handle_server_message(doubar_menu(-22, 5, "Doubar", &["Thông tin boss"]));
        assert!(canvas.menu2.is_show_menu, "{interruption}");
        assert!(client.update(&mut canvas));
        assert!(!canvas.game.managed_boss_reading, "{interruption}");
        assert!(sent.try_recv().is_err(), "{interruption}");
    }
}

const NEW_NAME: &str = "TanBinh01";

fn enable_new_character(client: &mut ClientTuDong) {
    client.launch.farm.options.insert(managed::AUTO_CREATE_CHARACTER.into(), true.into());
    client.launch.farm.options.insert(managed::NEW_CHARACTER_NAME.into(), format!(" {NEW_NAME} ").into());
    client.launch.farm.options.insert(managed::NEW_CHARACTER_CLASS.into(), 2.into());
}

fn roster(canvas: &mut KhungGame, characters: &[(i32, &str)]) {
    let mut packet = GoiTin::new_out(13);
    packet.write_byte(characters.len() as i8);
    for &(id, name) in characters {
        packet.write_int(id);
        packet.write_utf(name);
        for byte in [0, 2, 10, 0] { packet.write_byte(byte); }
        packet.write_short(1);
        for byte in [2, 0, 0] { packet.write_byte(byte); }
        packet.write_short(-1);
    }
    canvas.handle_server_message(packet);
}

#[test]
fn managed_creation_sends_the_configured_name_once_and_enters_the_confirmed_id() {
    let (mut canvas, mut client, sent, _, now) = scene();
    enable_new_character(&mut client);
    roster(&mut canvas, &[]);
    client.update_character_entry(&mut canvas, now);
    let create = sent.try_recv().unwrap();
    assert_eq!(create.command, 14);
    let mut payload = create.reader();
    assert_eq!(payload.read_byte(), Some(2));
    assert_eq!(payload.read_utf().as_deref(), Some(NEW_NAME));
    assert_eq!((payload.read_byte(), payload.read_byte(), payload.read_byte()), (Some(2), Some(10), Some(0)));

    let manual = canvas.create_char.as_ref().unwrap().cmd_create.clone();
    canvas.perform_command(&manual);
    canvas.on_enter();
    client.update_character_entry(&mut canvas, now);
    assert!(sent.try_recv().is_err());

    let mut malformed = GoiTin::new_out(13);
    malformed.write_byte(1);
    malformed.write_int(902);
    malformed.write_utf(NEW_NAME);
    canvas.handle_server_message(malformed);
    assert_eq!(canvas.character_list_revision, 1);
    client.update_character_entry(&mut canvas, now);
    roster(&mut canvas, &[(903, "OtherChar")]);
    client.update_character_entry(&mut canvas, now);
    roster(&mut canvas, &[(902, NEW_NAME), (904, NEW_NAME)]);
    client.update_character_entry(&mut canvas, now);
    assert!(sent.try_recv().is_err());
    assert!(canvas.managed_creation_pending);

    roster(&mut canvas, &[(902, NEW_NAME)]);
    client.update_character_entry(&mut canvas, now);
    assert!(canvas.current_screen == LoaiManHinh::LoadMap);
    assert!(!canvas.managed_creation_pending);
    let enter = sent.try_recv().unwrap();
    assert_eq!(enter.command, 13);
    let mut payload = enter.reader();
    assert_eq!(payload.read_byte(), Some(0));
    assert_eq!(payload.read_int(), Some(902));
}

#[test]
fn managed_creation_reports_conflicts_timeouts_and_changed_settings() {
    let scenarios = [
        "slot", "rejected", "timeout", "disabled", "edited", "wrong slot", "prior ID", "disconnect",
    ];
    for scenario in scenarios {
        let (mut canvas, mut client, sent, _, now) = scene();
        enable_new_character(&mut client);
        let initial = match scenario {
            "prior ID" => &[(910, "Existing")][..],
            _ => &[],
        };
        if matches!(scenario, "slot" | "prior ID") { client.launch.slot = 2; }
        roster(&mut canvas, initial);
        client.update_character_entry(&mut canvas, now);
        if scenario == "slot" {
            assert!(client.needs_attention.is_some(), "{scenario}");
            assert!(sent.try_recv().is_err(), "{scenario}");
            continue;
        }
        assert_eq!(sent.try_recv().unwrap().command, 14);
        match scenario {
            "rejected" => {
                let mut error = GoiTin::new_out(37);
                error.write_utf("Tên nhân vật không hợp lệ");
                canvas.handle_server_message(error);
            }
            "disabled" => {
                client.launch.farm.options.insert(managed::AUTO_CREATE_CHARACTER.into(), false.into());
                roster(&mut canvas, &[(911, NEW_NAME)]);
            }
            "edited" => {
                client.launch.farm.options.insert(managed::NEW_CHARACTER_NAME.into(), "AnotherName".into());
                roster(&mut canvas, &[(911, NEW_NAME)]);
            }
            "wrong slot" => roster(&mut canvas, &[(910, "Existing"), (911, NEW_NAME)]),
            "prior ID" => roster(&mut canvas, &[(912, "Existing"), (910, NEW_NAME)]),
            "disconnect" => {
                canvas.server_events.reset();
                roster(&mut canvas, &[(911, NEW_NAME)]);
            }
            _ => {}
        }
        let elapsed = if scenario == "timeout" { 15 } else { 1 };
        client.update_character_entry(&mut canvas, now + Duration::from_secs(elapsed));
        assert!(client.needs_attention.is_some(), "{scenario}");
        assert!(!canvas.managed_creation_pending, "{scenario}");
        assert!(sent.try_recv().is_err(), "{scenario}");
    }
}

#[test]
fn managed_creation_adds_a_suffix_only_after_a_duplicate_and_respects_the_length_limit() {
    let (mut canvas, mut client, sent, _, now) = scene();
    enable_new_character(&mut client);
    let name = "NhanVatABCDE";
    client.launch.farm.options.insert(managed::NEW_CHARACTER_NAME.into(), name.into());
    roster(&mut canvas, &[]);
    client.update_character_entry(&mut canvas, now);
    let first = sent.try_recv().unwrap();
    let mut reader = first.reader();
    assert_eq!(reader.read_byte(), Some(2));
    assert_eq!(reader.read_utf().as_deref(), Some(name));

    let mut error = GoiTin::new_out(37);
    error.write_utf("Tên nhân vật đã tồn tại");
    canvas.handle_server_message(error);
    client.update_character_entry(&mut canvas, now);
    client.update_character_entry(&mut canvas, now + Duration::from_secs(4));
    assert!(sent.try_recv().is_err());
    client.update_character_entry(&mut canvas, now + Duration::from_secs(5));
    let retry = sent.try_recv().unwrap();
    assert_eq!(retry.command, 14);
    let mut reader = retry.reader();
    assert_eq!(reader.read_byte(), Some(2));
    assert_eq!(reader.read_utf().as_deref(), Some("NhanVatABCD1"));

    roster(&mut canvas, &[(987, "NhanVatABCD1")]);
    client.update_character_entry(&mut canvas, now + Duration::from_secs(6));
    let enter = sent.try_recv().unwrap();
    assert_eq!(enter.command, 13);
    assert_eq!(&enter.data[1..], &987_i32.to_be_bytes());
    assert!(client.needs_attention.is_none());
}

fn quest_world(canvas: &mut KhungGame, client: &mut ClientTuDong, sent: &Receiver<GoiTin>, level: i16) {
    enable_new_character(client);
    canvas.game.player.main.id = 4110 + i32::from(level);
    canvas.enter_game_with_character(canvas.game.player.main.id);
    canvas.current_screen = LoaiManHinh::Game;
    sent.try_iter().for_each(drop);
    canvas.game.player.main.name = NEW_NAME.into();
    canvas.game.player.main.lv = level;
    canvas.level_progress = Some((level as u16, None));
}

fn quest_list(canvas: &mut KhungGame, kind: i8, row: Option<(i16, i8, i8)>) {
    let mut packet = GoiTin::new_out(52);
    packet.write_byte(kind);
    packet.write_byte(i8::from(row.is_some()));
    if let Some((id, npc, objective_kind)) = row {
        packet.write_short(id);
        packet.write_boolean(true);
        packet.write_utf("Nhiệm vụ thử");
        match kind {
            0 => {
                packet.write_byte(npc);
                packet.write_utf("Nhận");
                packet.write_byte(objective_kind);
                packet.write_utf("Chi tiết");
            }
            1 => {
                packet.write_byte(npc);
                packet.write_utf("Trả");
                packet.write_utf("Chi tiết");
            }
            2 => {
                packet.write_byte(objective_kind);
                packet.write_utf("Mục tiêu");
                packet.write_utf("Chi tiết");
                packet.write_byte(npc);
                packet.write_byte(2);
                for (target, progress, total) in [(31, 1, 3), (32, 0, 2)] {
                    packet.write_short(target);
                    packet.write_short(progress);
                    packet.write_short(total);
                }
            }
            _ => unreachable!(),
        }
    }
    canvas.handle_server_message(packet);
}

#[test]
fn new_character_story_requires_fresh_acceptance_and_finishes_into_farm() {
    let (mut canvas, mut client, sent, _, now) = scene();
    quest_world(&mut canvas, &mut client, &sent, 40);
    quest_list(&mut canvas, 0, Some((11, 8, 1)));
    assert!(client.update_main_quest(&mut canvas, now));
    assert!(sent.try_recv().is_err(), "wait for all three snapshots");
    quest_list(&mut canvas, 1, None);
    quest_list(&mut canvas, 2, None);

    assert!(client.update_main_quest(&mut canvas, now));
    let open = sent.try_recv().unwrap();
    assert_eq!(open.command, 23);
    assert_eq!(open.reader().read_byte(), Some(8));
    menu(&mut canvas, 9, 0, &["Nhiệm vụ"]);
    assert!(client.update_main_quest(&mut canvas, now + Duration::from_millis(800)));
    assert!(canvas.menu2.is_show_menu, "preserve an unrelated NPC's menu");
    assert!(sent.try_recv().is_err());
    menu(&mut canvas, 8, 0, &["Nhiệm vụ"]);
    let now = now + Duration::from_secs(1);
    assert!(client.update_main_quest(&mut canvas, now));
    let accept = sent.try_recv().unwrap();
    assert_eq!(accept.data, GoiLenhGame::build_quest(11, 0, 0).data);
    assert!(!canvas.menu2.is_show_menu);
    assert!(client.update_main_quest(&mut canvas, now + Duration::from_millis(800)));
    assert!(sent.try_recv().is_err(), "a stale snapshot cannot confirm acceptance");

    quest_list(&mut canvas, 0, None);
    quest_list(&mut canvas, 1, Some((11, 8, 1)));
    let now = now + Duration::from_secs(1);
    assert!(client.update_main_quest(&mut canvas, now));
    let mut npc = DoiTuongGame::new_player(8, 2, "NPC thử", 96, 120);
    npc.is_person = 1;
    canvas.game.add_or_update_object(npc);
    let now = now + Duration::from_secs(1);
    assert!(client.update_main_quest(&mut canvas, now));
    let turn_in = sent.try_recv().unwrap();
    assert_eq!(turn_in.command, 52);
    assert_eq!(turn_in.data, GoiLenhGame::build_quest(11, 0, 1).data);
    assert!(client.update_main_quest(&mut canvas, now + Duration::from_secs(1)));
    quest_list(&mut canvas, 1, None);
    assert!(client.update_main_quest(&mut canvas, now + Duration::from_secs(2)));
    assert!(!client.update_main_quest(&mut canvas, now + Duration::from_secs(3)));
    assert!(canvas.session.is_connected());
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
}

#[test]
fn starter_quest_waits_for_the_npc_and_uses_the_native_intro_packets() {
    let (mut canvas, mut client, sent, _, now) = scene();
    quest_world(&mut canvas, &mut client, &sent, 1);
    canvas.load_map.id_map = 0;
    for kind in 0..=2 { quest_list(&mut canvas, kind, None); }
    canvas.start_ok_dialog("Hành trình của bạn bắt đầu ở đây. Hãy tìm NPC có dấu nhiệm vụ để nhận việc.");
    assert!(client.update_main_quest(&mut canvas, now));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_iter().all(|packet| packet.command != 52));

    let npc = DoiTuongGame::new_player(0, 2, "Mẹ", 96, 120);
    canvas.game.add_or_update_object(npc);
    let now = now + Duration::from_secs(1);
    assert!(client.update_main_quest(&mut canvas, now));
    let request = sent.try_recv().unwrap();
    assert_eq!(request.command, 52);
    assert_eq!(request.data, GoiLenhGame::build_quest(0, 0, 0).data);
    let _ = sent.try_recv().unwrap(); // Starter RMS acknowledgment.
    quest_list(&mut canvas, 2, Some((0, 0, 1)));
    assert!(client.update_main_quest(&mut canvas, now + Duration::from_secs(1)));
    assert!(sent.try_recv().is_err());
}

#[test]
fn occupied_slot_resumes_its_quests_or_farm_independent_of_the_configured_name() {
    for (quest, needs_story) in [(Some((3, 8, 1)), true), (Some((12, 8, 1)), false), (None, false)] {
        let (mut canvas, mut client, sent, _, now) = scene();
        enable_new_character(&mut client);
        client.launch.slot = 2;
        roster(&mut canvas, &[(912, NEW_NAME), (913, "Existing")]);
        client.update_character_entry(&mut canvas, now);
        let enter = sent.try_recv().unwrap();
        assert_eq!(enter.command, 13);
        assert_eq!(&enter.data[1..], &913_i32.to_be_bytes());
        sent.try_iter().for_each(drop);
        canvas.current_screen = LoaiManHinh::Game;
        canvas.game.player.main.id = 913;
        canvas.game.player.main.name = "Existing".into();
        canvas.game.player.main.lv = 60;
        canvas.level_progress = Some((60, None));
        quest_list(&mut canvas, 0, quest);
        quest_list(&mut canvas, 1, None);
        quest_list(&mut canvas, 2, None);
        assert_eq!(client.update_main_quest(&mut canvas, now), needs_story);
        if needs_story { assert_eq!(sent.try_recv().unwrap().command, 23); }
        assert!(sent.try_recv().is_err());
    }
}

#[test]
fn main_quest_uses_native_progress_and_preserves_the_farm_level_gates() {
    use crate::game_objects::main_object::CAT_MONSTER;
    use crate::model::item::DoRot;

    let (mut canvas, mut client, sent, _, now) = scene();
    quest_world(&mut canvas, &mut client, &sent, 12);
    quest_list(&mut canvas, 0, Some((4, 6, 1)));
    quest_list(&mut canvas, 1, None);
    quest_list(&mut canvas, 2, Some((2, 6, 1)));
    assert!(!client.update_main_quest(&mut canvas, now));
    assert!(sent.try_recv().is_err());

    canvas.game.player.main.lv = 13;
    canvas.load_map.id_map = 6;
    canvas.game.player.main.x = 336;
    canvas.game.player.main.y = 408;
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(91, 31, 0, "Cây".into(), 355, 408, 100, 1));
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(92, 49, 0, "Cây quái vật".into(), 340, 408, 100, 1));
    assert!(client.update_main_quest(&mut canvas, now));
    assert_eq!(canvas.game.auto_combat_target(336, 408), Some(91));
    let doing = &canvas.game.inven.quests_doing_main[0];
    assert_eq!((doing.got.as_slice(), doing.totals.as_slice()), (&[1, 0][..], &[3, 2][..]));
    let local = canvas.game.player.main.id as i16;
    for (killer, monster) in [(local, 92), (local + 1, 91), (local, 91), (local, 91)] {
        let mut packet = GoiTin::new_out(17);
        packet.write_short(killer);
        packet.write_short(monster);
        canvas.handle_server_message(packet);
    }
    assert_eq!(canvas.game.inven.quests_doing_main[0].got, [2, 0]);
    assert!(canvas.game.find_object_mut(91, CAT_MONSTER).unwrap().is_die);

    quest_list(&mut canvas, 2, Some((2, 6, 0)));
    for (drop_id, category, collector) in [(101, 7, local), (102, 5, local + 1), (103, 5, local), (103, 5, local)] {
        if drop_id != 103 || canvas.game.inven.active_drops.iter().all(|drop| drop.id != drop_id) {
            canvas.game.inven.active_drops.push(DoRot::new(
                drop_id, category, "Vật phẩm".into(), 340, 408, 1200, 1200, 31, 0,
            ));
        }
        let mut packet = GoiTin::new_out(20);
        packet.write_byte(category);
        packet.write_short(drop_id as i16);
        packet.write_short(collector);
        canvas.handle_server_message(packet);
    }
    assert_eq!(canvas.game.inven.quests_doing_main[0].got, [2, 0]);
}

#[test]
fn level_hold_uses_own_server_exp_and_closes_at_the_exact_target() {
    let (mut canvas, mut client, _sent, commands, _) = scene();
    let mut farm = client.launch.farm.clone();
    farm.attack = false;
    farm.options.insert(managed::LEVEL_HOLD.into(), serde_json::json!({
        "enabled": true, "level": 131, "exp_tenths": 955,
    }));
    commands.send(LenhClient::Apply(Box::new(farm))).unwrap();

    let actor_id = canvas.game.player.main.id as i16;
    let mut initial = GoiTin::new_out(3);
    initial.write_short(actor_id);
    initial.write_utf("fixture");
    for _ in 0..4 { initial.write_int(100); }
    for _ in 0..5 { initial.write_byte(0); }
    initial.write_short(130);
    initial.write_short(998);
    canvas.handle_server_message(initial);
    assert!(client.update(&mut canvas), "less than the target level cannot stop the tab");
    assert_eq!(client.last_report.as_ref().unwrap().character.as_ref().unwrap().exp_tenths, Some(998));

    let mut advanced = GoiTin::new_out(33);
    advanced.write_short(actor_id);
    advanced.write_byte(131u8 as i8);
    canvas.handle_server_message(advanced);
    assert_eq!(canvas.level_progress, Some((131, None)));
    assert!(!client.stop_at_level(&mut canvas), "the last level's EXP must not be reused");

    let exp_packet = |id, tenths| {
        let mut packet = GoiTin::new_out(30);
        packet.write_short(id);
        packet.write_short(tenths);
        packet.write_int(15);
        packet
    };
    canvas.handle_server_message(exp_packet(actor_id + 1, 999));
    assert!(!client.stop_at_level(&mut canvas), "another player's EXP cannot stop this tab");
    canvas.handle_server_message(exp_packet(actor_id, 954));
    assert!(!client.stop_at_level(&mut canvas));
    canvas.handle_server_message(exp_packet(actor_id, 955));
    assert!(!client.update(&mut canvas));
    assert!(!canvas.session.is_connected());
    let report = client.last_report.as_ref().unwrap();
    assert_eq!(report.phase, TrangThaiPhien::LevelHeld);
    assert!(report.detail.contains("level 131 · 95,5% EXP"));
}

#[test]
fn level_hold_checks_the_config_applied_to_an_already_online_tab() {
    let (mut canvas, mut client, _sent, commands, _) = scene();
    canvas.game.player.main.lv = 71;
    canvas.level_progress = Some((71, None));
    assert!(!client.stop_at_level(&mut canvas), "the default is off");

    let mut farm = client.launch.farm.clone();
    farm.options.insert(managed::LEVEL_HOLD.into(), serde_json::json!({
        "enabled": true, "level": 70, "exp_tenths": 999,
    }));
    commands.send(LenhClient::Apply(Box::new(farm))).unwrap();
    assert!(!client.update(&mut canvas), "already exceeding the target counts even before an EXP update");
    assert!(!canvas.session.is_connected());
}

fn menu(canvas: &mut KhungGame, npc: i16, id: i8, options: &[&str]) {
    let mut message = GoiTin::new_out(-30);
    message.write_short(npc);
    message.write_byte(id);
    message.write_byte(options.len() as i8);
    for option in options {
        message.write_utf(option);
    }
    message.write_utf("Nguyên liệu");
    canvas.handle_server_message(message);
}

fn root(canvas: &mut KhungGame) {
    menu(
        canvas,
        -99,
        7,
        &[
            "Thuê bảo hộ",
            "Nguyên liệu",
            "Tháo thú cưỡi",
            "Tháo cánh thời trang",
        ],
    );
}

fn market_ticket() -> crate::model::item::VatPham {
    crate::model::item::VatPham {
        id: 51, item_category: 4, type_potion: crate::model::item::STORE_TICKET_TYPE,
        num_potion: 3, ..Default::default()
    }
}

fn update_market_listing(canvas: &mut KhungGame, open: bool) {
    let mut ack = GoiTin::new_out(-102);
    ack.write_byte(if open { 1 } else { 2 });
    ack.write_short(canvas.game.player.main.id as i16);
    if open { ack.write_utf("KhuMuaBan"); }
    canvas.handle_server_message(ack);
}

fn market_store_roster(canvas: &mut KhungGame, venue: NoiBan, ids: &[i16]) {
    let mut listing = GoiTin::new_out(-102);
    listing.write_byte(3);
    listing.write_byte(ids.len() as i8);
    for &id in ids {
        listing.write_byte(venue.category());
        listing.write_short(id);
        if venue == NoiBan::Equipment {
            listing.write_utf(&format!("Kiếm {id}"));
            listing.write_byte(0);
            listing.write_byte(0);
            listing.write_short(1);
            listing.write_byte(0);
            listing.write_short(1);
            listing.write_byte(0);
            listing.write_byte(0);
            listing.write_byte(1);
        } else {
            listing.write_short(4);
            listing.write_byte(1);
            listing.write_byte(1);
            listing.write_long(8300);
        }
    }
    canvas.handle_server_message(listing);
}

#[test]
fn market_opens_equipment_stall_and_restocks_after_list_and_close_confirmations() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    canvas.load_map.id_map = NoiBan::Equipment.map();
    canvas.load_map.name_map = "Khu mua bán".into();
    canvas.game.inven.inventory.push(market_ticket());
    canvas.game.inven.inventory.extend((101..=113).map(|id| VatPham {
        id, item_category: 3, item_name: format!("Kiếm {id}"), ..Default::default()
    }));
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::RESTOCK.into(), true.into());
    options.insert(market_settings::RESTOCK_REMAINING.into(), 11.into());
    options.insert(market_settings::STORE_NAME.into(), "Đồ ngon A".into());
    options.insert(NoiBan::Equipment.fields().stock.into(), (101..=113).map(|id| format!("{id}|1.200"))
        .collect::<Vec<_>>().join("\n").into());

    assert!(client.update_market(&mut canvas, now));
    let packet = sent.try_recv().unwrap();
    assert_eq!(packet.command, -102);
    let mut fields = packet.reader();
    assert_eq!((fields.read_byte(), fields.read_byte()), (Some(0), Some(12)));
    for id in 101..=112 {
        assert_eq!((fields.read_short(), fields.read_int(), fields.read_short(), fields.read_byte()),
            (Some(id), Some(1200), Some(1), Some(3)));
    }
    assert_eq!(fields.read_utf().as_deref(), Some("Đồ ngon A"));
    assert_eq!(fields.available(), 0, "the store name is the final field");
    assert!(canvas.game.managed_route_pending);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(1)));
    assert!(sent.try_recv().is_err());

    update_market_listing(&mut canvas, true);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(2)));
    assert!(sent.try_recv().is_err(), "wait for the store list instead of treating it as empty");
    let retained: Vec<_> = (101..=111).collect();
    market_store_roster(&mut canvas, NoiBan::Equipment, &retained);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(3)));
    let close = sent.try_recv().unwrap();
    assert_eq!((close.command, close.data.as_slice()), (-102, &[4][..]));

    let mut confirm = GoiTin::new_out(-32);
    confirm.write_short(123);
    confirm.write_byte(1);
    confirm.write_utf("Bạn muốn ngừng bán không?");
    canvas.handle_server_message(confirm);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(4)));
    let reply = sent.try_recv().unwrap();
    assert_eq!((reply.command, reply.data.as_slice()), (-32, &[0, 123, 1, 1][..]));
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(5)));
    assert!(sent.try_recv().is_err());

    let delayed_item = canvas.game.inven.inventory.remove(1);
    update_market_listing(&mut canvas, false);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(6)));
    client.launch.farm.options.insert(NoiBan::Equipment.fields().stock.into(),
        (101..=113).map(|id| format!("{id}|2.400")).collect::<Vec<_>>().join("\n").into());
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(7)));
    assert!(sent.try_recv().is_err(), "wait for unsold stock to return before reopening");
    canvas.game.inven.inventory.push(delayed_item);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(8)));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((packet.command, fields.read_byte(), fields.read_byte()), (-102, Some(0), Some(12)));
    for id in retained.into_iter().chain([113]) {
        let price = if id == 113 { 2400 } else { 1200 };
        assert_eq!((fields.read_short(), fields.read_int(), fields.read_short(), fields.read_byte()),
            (Some(id), Some(price), Some(1), Some(3)));
    }
}

#[test]
fn materials_market_waits_for_empty_and_rechecks_extra_stock_and_ticket() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    let venue = NoiBan::Materials;
    canvas.load_map.id_map = venue.map();
    canvas.game.inven.inventory.extend((1..=11).map(|id| VatPham {
        id, item_category: 7, item_name: format!("Nguyên liệu {id}"), num_potion: 6, ..Default::default()
    }));
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::RESTOCK.into(), true.into());
    options.insert("market_restock_at".into(), 10.into());
    options.insert(market_settings::VENUE.into(), 1.into());
    options.insert(venue.fields().stock.into(), (1..=11).map(|id| {
        format!("#{id}|4|8300|Nguyên liệu {id}")
    }).collect::<Vec<_>>().join("\n").into());
    canvas.game.inven.inventory.push(market_ticket());

    let at = |seconds| now + Duration::from_secs(seconds);
    assert!(client.update_market(&mut canvas, at(0)));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((packet.command, fields.read_byte(), fields.read_byte()), (-102, Some(0), Some(10)));
    for id in 1..=10 {
        assert_eq!((fields.read_short(), fields.read_int(), fields.read_short(), fields.read_byte()),
            (Some(id), Some(8300), Some(4), Some(7)));
    }
    update_market_listing(&mut canvas, true);
    market_store_roster(&mut canvas, venue, &[2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert!(client.update_market(&mut canvas, at(1)));
    assert!(sent.try_recv().is_err(), "legacy thresholds must not override the default of zero");

    market_store_roster(&mut canvas, venue, &[]);
    canvas.game.inven.inventory[10].num_potion = 3;
    assert!(client.update_market(&mut canvas, at(2)));
    assert!(sent.try_recv().is_err(), "extra stock must meet the saved lot quantity");
    canvas.game.inven.inventory[10].num_potion = 6;
    canvas.game.inven.inventory.pop();
    assert!(client.update_market(&mut canvas, at(3)));
    assert!(client.farm_notice.contains("thiếu vé treo lại"));
    assert!(sent.try_recv().is_err(), "an empty stall should wait for a valid ticket");

    canvas.game.inven.inventory.push(market_ticket());
    assert!(client.update_market(&mut canvas, at(4)));
    assert_eq!(sent.try_recv().unwrap().data, [4]);
    assert!(client.update_market(&mut canvas, at(5)));
    assert!(sent.try_recv().is_err(), "do not send a second close immediately");
    assert!(client.update_market(&mut canvas, at(19)));
    assert_eq!(sent.try_recv().unwrap().data, [4]);
    assert!(client.update_market(&mut canvas, at(40)));
    assert!(sent.try_recv().is_err(), "one retry is the limit until the close acknowledgment");

    update_market_listing(&mut canvas, false);
    assert!(client.update_market(&mut canvas, at(41)));
    assert!(client.update_market(&mut canvas, at(42)));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((fields.read_byte(), fields.read_byte(), fields.read_short(), fields.read_int(), fields.read_short()),
        (Some(0), Some(1), Some(11), Some(8300), Some(4)));
}

#[test]
fn market_history_uses_server_receipts_for_a_unique_lot_once_even_after_close() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let venue = NoiBan::Materials;
    canvas.load_map.id_map = venue.map();
    canvas.game.inven.inventory.push(market_ticket());
    for (id, name) in [(40, "Tinh tú"), (41, "Thạch anh"), (42, "Thạch anh")] {
        canvas.game.inven.inventory.push(VatPham {
            id, item_category: 7, item_name: name.into(), num_potion: 20, ..Default::default()
        });
    }
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::VENUE.into(), 1.into());
    options.insert(venue.fields().stock.into(), "#40|4|8.300|Tinh tú\n#41|5|300|Thạch anh\n#42|8|300|Thạch anh".into());
    assert!(client.update_market(&mut canvas, now));
    sent.try_recv().unwrap();
    update_market_listing(&mut canvas, true);

    let notify = |canvas: &mut KhungGame, tab: &str, text: &str| {
        let mut notice = GoiTin::new_out(34);
        notice.write_utf(tab);
        notice.write_utf(text);
        canvas.handle_server_message(notice);
    };
    let sale = "Bán thành công Tinh tú với giá 8.300 vàng.";
    notify(&mut canvas, "Bang hội", sale);
    notify(&mut canvas, "Tin đến", "Đăng bán đồ thành công");
    notify(&mut canvas, "Tin đến", "Bán thành công Thạch anh với giá 300 vàng.");
    client.market.observe_sales(&canvas, now + Duration::from_secs(1));
    assert_eq!(client.market.history.gold, 0, "player chat and ambiguous sales add no revenue");

    market_store_roster(&mut canvas, venue, &[41, 42]);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(2)));
    assert_eq!(client.market.history.gold, 0, "a roster change alone is not a sale receipt");
    update_market_listing(&mut canvas, false);
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(3)));
    notify(&mut canvas, "Tin đến", sale);
    notify(&mut canvas, "Tin đến", sale);
    client.market.observe_sales(&canvas, now + Duration::from_secs(4));
    client.market.observe_sales(&canvas, now + Duration::from_secs(5));
    let history = &client.market.history;
    assert_eq!((history.lots, history.gold), (1, 8300));
    assert_eq!((history.recent[0].name.as_str(), history.recent[0].quantity), ("Tinh tú", 4));

    canvas.server_events.reset();
    client.market.disconnect();
    notify(&mut canvas, "Tin đến", sale);
    client.market.observe_sales(&canvas, now + Duration::from_secs(6));
    assert_eq!((client.market.history.lots, client.market.history.gold), (1, 8300));

    assert!(client.update_market(&mut canvas, now + Duration::from_secs(7)));
    sent.try_recv().unwrap();
    update_market_listing(&mut canvas, true);
    market_store_roster(&mut canvas, venue, &[40, 41, 42]);
    notify(&mut canvas, "Tin đến", sale);
    client.market.observe_sales(&canvas, now + Duration::from_secs(8));
    assert_eq!(client.market.history.gold, 8300, "a replay must not count against a newly listed lot");
    market_store_roster(&mut canvas, venue, &[41, 42]);
    notify(&mut canvas, "Tin đến", sale);
    client.market.observe_sales(&canvas, now + Duration::from_secs(9));
    assert_eq!((client.market.history.lots, client.market.history.gold), (2, 16_600));
}

#[test]
fn materials_market_checks_ticket_map_quantity_and_unique_names_before_sending() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    let venue = NoiBan::Materials;
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::VENUE.into(), 1.into());
    options.insert(venue.fields().stock.into(), "Tinh tú|6|90.000".into());
    let material = |id| VatPham {
        id, item_category: 7, num_potion: 5, item_name: "Tinh tú".into(), ..Default::default()
    };
    canvas.game.inven.inventory.push(material(25));
    canvas.load_map.id_map = venue.map();
    assert!(client.update_market(&mut canvas, now));
    assert!(client.farm_notice.contains("Thiếu vé"));
    canvas.game.inven.inventory.push(market_ticket());
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(1)));
    assert!(client.farm_notice.contains("đủ số lượng"));
    canvas.game.inven.inventory[0].num_potion = 10;
    canvas.game.inven.inventory.push(material(26));
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(2)));
    assert!(sent.try_recv().is_err(), "ambiguous material names must never be posted");
    canvas.game.inven.inventory.pop();

    canvas.load_map.id_map = NoiBan::Equipment.map();
    canvas.load_map.vec_point_change.push(portal("Chợ Nguyên Liệu"));
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(3)));
    assert!(sent.try_recv().is_err(), "still on the equipment map");
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    canvas.game.cancel_managed_walk();
    canvas.load_map.id_map = venue.map();
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(4)));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((packet.command, fields.read_byte(), fields.read_byte()), (-102, Some(0), Some(1)));
    assert_eq!((fields.read_short(), fields.read_int(), fields.read_short(), fields.read_byte()),
        (Some(25), Some(90_000), Some(6), Some(7)));
}

#[test]
fn market_scan_reads_cached_inventory_and_rechecks_the_scanned_item_name() {
    use crate::model::item::VatPham;
    let (mut canvas, mut client, sent, commands, now) = scene();
    canvas.load_map.id_map = NoiBan::Materials.map();
    canvas.game.inven.inventory.extend([market_ticket(), VatPham {
        id: 45, item_category: 7, num_potion: 12, item_name: "Tinh tú".into(), ..Default::default()
    }, VatPham {
        id: 52, item_category: 3, is_lock: 1, item_name: "Giáp khóa".into(), ..Default::default()
    }]);
    client.launch.farm.attack = false;
    commands.send(LenhClient::ScanMarketInventory(7)).unwrap();
    assert!(client.update(&mut canvas));
    assert!(sent.try_recv().is_err(), "inventory is read from the cache");
    let snapshot = client.market.snapshot(&canvas.game.inven);
    assert_eq!(snapshot.tickets, 3);
    assert_eq!(snapshot.items.len(), 2);
    let material = &snapshot.items[0];
    assert_eq!((material.id, material.name.as_str(), material.quantity), (45, "Tinh tú", 12));
    assert!(snapshot.items[1].locked);
    let reply = market_settings::PhanHoiHanhTrang { version: managed::VERSION, inventory_request: 7, inventory: Ok(snapshot) };
    let json = serde_json::to_string(&reply).unwrap();
    let decoded: market_settings::PhanHoiHanhTrang = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.inventory, reply.inventory);
    assert_eq!(decoded.inventory_request, 7);

    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::VENUE.into(), 1.into());
    options.insert(NoiBan::Materials.fields().stock.into(), "#45|6|90.000|Tinh tú".into());
    canvas.game.inven.inventory[1].item_name = "Thạch anh".into();
    assert!(client.update_market(&mut canvas, now));
    assert!(sent.try_recv().is_err(), "an item with the same ID and a different name must not be sold");
    canvas.game.inven.inventory[1].item_name = "Tinh tú".into();
    assert!(client.update_market(&mut canvas, now + Duration::from_secs(1)));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((packet.command, fields.read_byte(), fields.read_byte(), fields.read_short()),
        (-102, Some(0), Some(1), Some(45)));
}

#[test]
fn a_named_market_buyer_disables_public_listing_and_uses_the_direct_trade_invite() {
    use crate::game_objects::main_object::CAT_PLAYER;
    use crate::model::item::VatPham;
    let (mut canvas, mut client, sent, commands, now) = scene();
    canvas.load_map.id_map = NoiBan::Equipment.map();
    canvas.game.inven.inventory.extend([market_ticket(), VatPham {
        id: 75, item_category: 3, item_name: "Kiếm".into(), ..Default::default()
    }]);
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(NoiBan::Equipment.fields().stock.into(), "75|1000".into());
    options.insert(market_settings::BUYER_NAME.into(), "BanBe".into());
    assert!(!client.update_market(&mut canvas, now));
    assert!(sent.try_recv().is_err(), "private mode must never send the public listing packet");

    canvas.game.vec_players.push(DoiTuongGame::new_player(200, CAT_PLAYER, "BanBe2", 100, 121));
    assert!(client.invite_market_buyer(&canvas).contains("Chưa thấy"));
    assert!(sent.try_recv().is_err());
    canvas.game.vec_players.push(DoiTuongGame::new_player(201, CAT_PLAYER, "BanBe", 100, 122));
    commands.send(LenhClient::InviteMarketBuyer).unwrap();
    assert!(client.update(&mut canvas));
    let packet = sent.try_recv().unwrap();
    let mut fields = packet.reader();
    assert_eq!((packet.command, fields.read_byte(), fields.read_utf().as_deref(), fields.available()),
        (36, Some(0), Some("BanBe"), 0));
    assert!(sent.try_recv().is_err(), "send the invite only, with confirmation left to the game");
}

#[test]
fn market_travel_checks_the_other_stone_for_the_selected_market() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    canvas.load_map.id_map = 33;
    canvas.load_map.name_map = "Thành Phố Kho Báu".into();
    add_travel_stone(&mut canvas, 105, 120);
    let mut second = DoiTuongGame::new_npc("Đá dịch chuyển cao cấp".into(), "".into(), -32, -22, 148, 120, 1);
    second.is_npc_server = true;
    canvas.game.vec_players.push(second);
    canvas.game.inven.inventory.extend([market_ticket(), VatPham {
        id: 25, item_category: 7, num_potion: 6, item_name: "Tinh tú".into(), ..Default::default()
    }]);
    let options = &mut client.launch.farm.options;
    options.insert(market_settings::ENABLED.into(), true.into());
    options.insert(market_settings::VENUE.into(), 1.into());
    options.insert(NoiBan::Materials.fields().stock.into(), "Tinh tú|6|90.000".into());

    client.update_farm_actions(&mut canvas, false, now);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (23, vec![(-21i8) as u8]));
    menu(&mut canvas, -21, 0, &["Khu mua bán - Trang bị"]);
    assert!(sent.try_recv().is_err());

    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(1));
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (23, vec![(-22i8) as u8]));
    menu(&mut canvas, -32, 5, &["Khu mua bán - Trang bị", "Chợ Nguyên Liệu (map 136)"]);
    expect_menu(&sent, -32, 5, 1);
    assert!(sent.try_recv().is_err());
}

#[test]
fn managed_ship_speed_sends_once_per_trip() {
    let (mut canvas, mut client, sent, _commands, _) = scene();
    let start = |canvas: &mut KhungGame, seconds| {
        let mut packet = GoiTin::new_out(-98);
        packet.write_byte(0);
        packet.write_short(seconds);
        canvas.handle_server_message(packet);
    };
    let requests = || sent.try_iter().filter(|packet| packet.command == -98)
        .map(|packet| packet.data).collect::<Vec<_>>();
    canvas.load_map.id_map = 19;
    canvas.game.player.gold = 0;
    start(&mut canvas, 120);
    assert!(client.update(&mut canvas));
    assert_eq!(requests(), [vec![2]]);

    start(&mut canvas, 115);
    assert!(client.update(&mut canvas));
    assert!(requests().is_empty());

    canvas.show_login();
    canvas.load_map.id_map = 67;
    start(&mut canvas, 120);
    assert!(client.update(&mut canvas));
    assert_eq!(requests(), [vec![2]]);
}

#[test]
fn auto_pull_requests_eligible_server_drops_across_the_current_map() {
    let (mut canvas, mut client, sent, _, _) = scene();
    canvas.game.player.main.id = 7;
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(
        99, 1, 0, "Quái".into(), 1_000, 120, 1_000, 1,
    ));
    client.launch.farm.attack = false;
    client.launch.farm.loot_color = 3;
    let announce = |canvas: &mut KhungGame, id, category, monster, owner, color| {
        let mut packet = GoiTin::new_out(19);
        packet.write_byte(category);
        packet.write_short(monster);
        packet.write_short(1);
        packet.write_short(id);
        packet.write_utf("Vật phẩm");
        packet.write_byte(color);
        if let Some(owner) = owner {
            packet.write_short(owner);
        }
        canvas.handle_server_message(packet);
    };
    announce(&mut canvas, 80, 7, 99, Some(7), 0);
    announce(&mut canvas, 81, 7, 99, Some(77), 0);
    announce(&mut canvas, 82, 7, 98, None, 0);
    announce(&mut canvas, 84, 3, 99, None, 2);
    announce(&mut canvas, 85, 7, 98, Some(77), 0);
    let tick = |canvas: &mut KhungGame, frame| {
        canvas.game.update(
            &canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session),
            300, 300, false, &canvas.fonts, frame,
        );
    };
    let pickup_requests = || sent.try_iter()
        .filter(|packet| packet.command == 20)
        .map(|packet| packet.data)
        .collect::<Vec<_>>();
    let request = |id| GoiLenhGame::build_get_item_map(id, 7).data;

    tick(&mut canvas, 0);
    assert!(pickup_requests().is_empty(), "the profile has pickup turned off");
    canvas.game.auto_get_item_enabled = true;
    tick(&mut canvas, 1);
    assert!(pickup_requests().is_empty(), "native auto-pickup is local");

    client.launch.farm.loot = true;
    apply_profile(&mut canvas, &client.launch.farm);
    assert!(!canvas.game.pickup_nearest_drop(Some(&canvas.session)));
    for frame in 2..5 {
        tick(&mut canvas, frame);
    }
    assert_eq!(pickup_requests(), [request(80), request(82)]);
    let unknown = canvas.game.inven.active_drops.iter().find(|drop| drop.id == 82).unwrap();
    assert!(unknown.ground_position().is_none());
    assert!(!unknown.is_remove && !unknown.is_run_attack);

    // A repeat announcement with a position must carry over the distant attempt.
    announce(&mut canvas, 80, 7, 99, Some(7), 0);
    announce(&mut canvas, 82, 7, 99, None, 0);
    for frame in 5..50 {
        tick(&mut canvas, frame);
    }
    assert!(pickup_requests().is_empty(), "do not repeat distant requests after timeout");
    assert_eq!(canvas.game.inven.active_drops.len(), 5);
    let positioned = canvas.game.inven.active_drops.iter().find(|drop| drop.id == 82).unwrap();
    assert!(positioned.ground_position().is_some());

    let mut ack = GoiTin::new_out(20);
    ack.write_byte(7);
    ack.write_short(82);
    ack.write_short(7);
    canvas.handle_server_message(ack);
    assert!(canvas.game.inven.active_drops.iter().any(|drop| drop.id == 82 && drop.is_run_attack));

    canvas.game.player.main.x = 1_000;
    canvas.game.player.main.to_x = 1_000;
    tick(&mut canvas, 50);
    tick(&mut canvas, 51);
    let mut nearby = pickup_requests();
    nearby.sort();
    assert_eq!(nearby, [request(80), request(81)], "the ordinary nearby pickup can retry");

    canvas.game.remove_change_map();
    tick(&mut canvas, 52);
    assert!(canvas.game.inven.active_drops.is_empty());
    assert!(pickup_requests().is_empty());
}

#[test]
fn amp348_move_to_map_follows_multiple_live_portals() {
    let (mut canvas, mut client, _, _, now) = scene();
    let portal = |name: &str, x, y| CongDoiMap {
        name: name.into(), x, y, x2: x, y2: y, dis: 1, f: 1, vx: 1, vy: 0,
    };
    canvas.load_map.vec_point_change = vec![portal("Bìa Rừng", 216, 120)];
    client.start_manual_trip(&mut canvas, "Hang Lửa", now);
    assert!(client.update_manual_trip(&mut canvas, false, now));
    assert_eq!(canvas.game.player.x_stop_move, 216);

    canvas.game.player.pos_trans_road.clear();
    canvas.load_map.id_map = 3;
    canvas.load_map.name_map = "Bìa Rừng".into();
    canvas.load_map.vec_point_change = vec![portal("Hang Lửa", 240, 120)];
    let second = now + Duration::from_millis(100);
    assert!(client.update_manual_trip(&mut canvas, false, second));
    assert_eq!(canvas.game.player.x_stop_move, 240);

    canvas.load_map.id_map = 4;
    canvas.load_map.name_map = "Hang Lửa".into();
    assert!(!client.update_manual_trip(&mut canvas, false, second));
    assert!(client.move_notice.unwrap().0.contains("Đã tới Hang Lửa"));
}

#[test]
fn amp348_uses_available_items_in_configured_order() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    settings.options.insert("use".into(), true.into());
    settings.options.insert("use_list".into(), "Không có\nKeo Sua\nNước phép".into());
    settings.options.insert("use_delay".into(), 1_000.into());
    canvas.game.inven.inventory = vec![
        VatPham { id: 20, item_name: "Nước phép".into(), item_category: 7, num_potion: 2, ..Default::default() },
        VatPham { id: 10, item_name: "Kẹo sữa".into(), item_category: 4, type_potion: 3, num_potion: 3, ..Default::default() },
    ];
    for (millis, expected) in [(0, Some((32, vec![0, 10]))), (500, None), (1_000, Some((-107, vec![0, 20]))), (2_000, Some((32, vec![0, 10])))] {
        client.farm_automation.update(&mut canvas, settings, true, now + Duration::from_millis(millis));
        if let Some((_, ref payload)) = expected {
            canvas.game.inven.inventory.iter_mut()
                .find(|item| item.id == i32::from(payload[1])).unwrap().num_potion -= 1;
        }
        assert_eq!(sent.try_recv().ok().map(|msg| (msg.command, msg.data)), expected);
    }
}

#[test]
fn amp348_equip_waits_for_the_snapshot_and_upgrades_the_weaker_ring() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    for (key, value) in [
        ("equip", true.into()), ("equip_limit_names", true.into()), ("equip_names", "Nhan da".into()),
        ("drop", true.into()), ("drop_list", "Nhẫn đá +2 [Khóa]".into()),
    ] {
        settings.options.insert(key.into(), value);
    }
    canvas.game.player.main.lv = 25;
    let ring = |id, lv| VatPham {
        id, lv_item: lv, item_category: 3, class_char_item: 4, type_only_item: 4,
        item_name: "Nhẫn đá +2 [Khóa]".into(), tier: 2, image_id: 25, ..Default::default()
    };
    canvas.game.inven.inventory = vec![ring(42, 15), ring(43, 60), ring(44, 10)];
    let mut automation = farm::TuDongFarm::default();
    automation.update(&mut canvas, settings, true, now);
    assert!(sent.try_recv().is_err());

    canvas.game.inven.equipment_ready = true;
    canvas.game.inven.equip_player.insert(3, ring(3, 11));
    canvas.game.inven.equip_player.insert(9, ring(9, 18));
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(1));
    let msg = sent.try_recv().unwrap();
    assert_eq!((msg.command, msg.data), (11, vec![42, 3]));
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(2));
    assert!(sent.try_recv().is_err());

    canvas.game.inven.equip_player.insert(3, ring(3, 15));
    canvas.game.inven.inventory.remove(0);
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(3));
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(4));
    assert!(sent.try_recv().is_err());
}

fn item_confirmation(id: i16, text: &str) -> GoiTin {
    let mut packet = GoiTin::new_out(-32);
    packet.write_short(id);
    packet.write_byte(4);
    packet.write_utf(text);
    packet
}

#[test]
fn auto_equipment_selects_by_level_class_and_tier_and_answers_its_bind_popup_once() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    settings.options.insert("equip".into(), true.into());
    canvas.game.player.main.lv = 25;
    canvas.game.player.main.clazz = 0;
    canvas.game.inven.equipment_ready = true;
    let gear = |id, level, class, color, tier| VatPham {
        id, item_category: 3, lv_item: level, class_char_item: class, color_name_item: color, tier,
        type_only_item: 0, item_name: format!("Trang bị {id}"), ..Default::default()
    };
    canvas.game.inven.inventory = vec![
        gear(46, 26, 0, 4, 5), gear(45, 25, 1, 4, 5), gear(40, 24, 0, 4, 5),
        gear(41, 25, 4, 1, 2), gear(42, 25, 0, 1, 3),
    ];
    let automation = &mut client.farm_automation;
    automation.update(&mut canvas, settings, true, now);
    let request = sent.try_recv().unwrap();
    assert_eq!(request.command, 11);
    assert_eq!(request.data[0], 42);
    canvas.handle_server_message(item_confirmation(71, "Bạn có muốn mua vật phẩm này?"));
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(250));
    assert!(canvas.current_dialog.is_some());
    assert!(sent.try_recv().is_err());
    canvas.current_dialog = None;

    let bind = "Vật phẩm sẽ bị khóa khi sử dụng. Bạn có muốn sử dụng vật phẩm này không?";
    for elapsed in [500, 750] {
        canvas.handle_server_message(item_confirmation(72, bind));
        automation.update(&mut canvas, settings, false, now + Duration::from_millis(elapsed));
        assert!(canvas.current_dialog.is_none());
    }
    let reply = sent.try_recv().unwrap();
    assert_eq!((reply.command, reply.data), (-32, vec![0, 72, 4, 1]));
    assert!(sent.try_recv().is_err());
    let worn = canvas.game.inven.inventory.pop().unwrap();
    canvas.game.inven.equip_player.insert(request.data[1], worn);
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(1));
    automation.update(&mut canvas, settings, true, now + Duration::from_secs(2));
    assert!(sent.try_recv().is_err());
}

#[test]
fn auto_use_picker_rule_matches_the_category_and_handles_the_owned_result() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    let potion = VatPham {
        item_category: 4, id: 41, item_name: "Kẹo sữa".into(), num_potion: 3, type_potion: 3,
        ..Default::default()
    };
    let material = VatPham { item_category: 7, id: 42, ..potion.clone() };
    canvas.game.inven.inventory = vec![material, potion];
    let items = farm::automation_items(&canvas.game.inven);
    let rule = &items.iter().find(|item| item.rule.category == 4 && item.usable).unwrap().rule;
    settings.options.insert("use".into(), true.into());
    settings.options.insert("use_items".into(), serde_json::json!([rule]));
    let automation = &mut client.farm_automation;
    automation.update(&mut canvas, settings, true, now);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (32, vec![0, 41]));
    canvas.handle_server_message(item_confirmation(73, "Bạn có muốn sử dụng Kẹo sữa không?"));
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(300));
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (-32, vec![0, 73, 4, 1]));
    assert!(canvas.current_dialog.is_none());
    canvas.game.inven.inventory[1].num_potion -= 1;
    let mut notice = GoiTin::new_out(37);
    notice.write_utf("Sử dụng thành công");
    notice.write_utf("");
    notice.write_byte(0);
    canvas.handle_server_message(notice);
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(600));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_recv().is_err());
}

#[test]
fn auto_use_closes_box_rewards_only_after_the_selected_box_is_consumed() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    settings.options.insert("use".into(), true.into());
    settings.options.insert("use_list".into(), "Hộp giấy".into());
    canvas.game.inven.inventory.push(VatPham {
        id: 43, item_category: 3, item_name: "Hộp giấy".into(), ..Default::default()
    });
    let automation = &mut client.farm_automation;
    automation.update(&mut canvas, settings, true, now);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (11, vec![43, 0]));
    let mut reward = GoiTin::new_out(78);
    reward.write_utf("Bạn nhận được:");
    reward.write_byte(1);
    reward.write_utf("Vé");
    reward.write_short(1);
    reward.write_int(1);
    for value in [7, 0, 0] { reward.write_byte(value); }
    reward.write_utf("");
    reward.write_byte(0);
    reward.write_byte(0);
    canvas.handle_server_message(reward);
    for _ in 0..12 { canvas.current_dialog.as_mut().unwrap().update(); }
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(500));
    assert!(canvas.current_dialog.is_some());
    canvas.game.inven.inventory.clear();
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(750));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_recv().is_err());
}

#[test]
fn auto_discard_confirms_only_the_selected_unlocked_variant_in_the_same_world() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    let settings = &mut client.launch.farm;
    let gear = VatPham {
        id: 31, item_category: 3, item_name: "Áo vải".into(), lv_item: 12, tier: 1,
        color_name_item: 1, ..Default::default()
    };
    canvas.game.inven.inventory = vec![
        VatPham { id: 30, color_name_item: 4, ..gear.clone() },
        VatPham { id: 32, is_lock: 1, ..gear.clone() },
        gear,
    ];
    let items = farm::automation_items(&canvas.game.inven);
    let rule = &items.iter().find(|item| item.rule.color == 1 && item.discardable).unwrap().rule;
    settings.options.insert("drop".into(), true.into());
    settings.options.insert("drop_items".into(), serde_json::json!([rule]));
    let automation = &mut client.farm_automation;
    automation.update(&mut canvas, settings, true, now);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (18, vec![3, 0, 31, 0]));
    canvas.handle_server_message(item_confirmation(74, "Bạn muốn bỏ Áo giáp +1?"));
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(300));
    assert!(canvas.current_dialog.take().is_some());
    assert!(sent.try_recv().is_err());

    canvas.handle_server_message(item_confirmation(75, "Bạn muốn bỏ Áo vải?"));
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(600));
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (-32, vec![0, 75, 4, 1]));
    assert!(canvas.current_dialog.is_none());
    canvas.server_events.reset();
    canvas.handle_server_message(item_confirmation(75, "Bạn muốn bỏ Áo vải?"));
    automation.update(&mut canvas, settings, false, now + Duration::from_millis(900));
    assert!(canvas.current_dialog.is_some());
    assert!(sent.try_recv().is_err());
}

#[test]
fn amp348_guild_quest_waits_for_complete_server_receipts() {
    let (mut canvas, mut client, sent, _, now) = scene();
    client.launch.farm.options.insert(guild_quest::ENABLED.into(), true.into());
    canvas.game.player.main.my_clan = Some(crate::game_objects::main_object::BangCuaNhanVat {
        id: 1, id_icon: 0, short_name: "Bang".into(), chuc_vu: 0,
    });
    canvas.game.player.main.x = guild_quest::QUEST_NPC.0;
    canvas.game.player.main.y = guild_quest::QUEST_NPC.1;
    canvas.load_map.id_map = guild_quest::QUEST_MAP;
    let quest_packet = |kind: i8, available: bool| {
        let mut msg = GoiTin::new_out(52);
        msg.write_byte(kind);
        msg.write_byte(i8::from(available));
        if available {
            msg.write_short(-23);
            msg.write_byte(0);
            msg.write_utf("Nhiệm vụ bang Ngọc");
            msg.write_byte(-1);
            msg.write_utf("");
            if kind == 0 { msg.write_byte(1); }
            msg.write_utf("");
        }
        msg
    };
    canvas.handle_server_message(quest_packet(0, true));
    canvas.handle_server_message(quest_packet(1, false));
    assert!(!client.update_guild_quest(&mut canvas, true, now));
    assert!(sent.try_recv().is_err());
    canvas.handle_server_message(quest_packet(2, false));
    assert!(client.update_guild_quest(&mut canvas, true, now));
    let accepted = sent.try_recv().unwrap();
    assert_eq!((accepted.command, accepted.data), (52, vec![3, 233, 0, 1]));
    assert!(client.update_guild_quest(&mut canvas, true, now + Duration::from_secs(1)));
    assert!(sent.try_recv().is_err());

    canvas.handle_server_message(quest_packet(1, true));
    assert!(client.update_guild_quest(&mut canvas, true, now + Duration::from_secs(2)));
    let submitted = sent.try_recv().unwrap();
    assert_eq!((submitted.command, submitted.data), (52, vec![3, 233, 1, 1]));
    let mut broken = GoiTin::new_out(52);
    broken.write_byte(1);
    broken.write_byte(1);
    broken.write_short(-23);
    canvas.handle_server_message(broken);
    assert!(client.update_guild_quest(&mut canvas, true, now + Duration::from_secs(3)));
    assert!(sent.try_recv().is_err());

    canvas.handle_server_message(quest_packet(1, false));
    assert!(!client.update_guild_quest(&mut canvas, true, now + Duration::from_secs(4)));
    assert!(client.move_notice.unwrap().0.contains("đã hoàn thành"));
    assert!(sent.try_recv().is_err());
}

fn materials(canvas: &mut KhungGame, white_closed: bool, stars_closed: bool) {
    menu(
        canvas,
        -125,
        -125,
        &[
            if stars_closed {
                "Mở nguyên liệu Tinh tú"
            } else {
                "Đóng nguyên liệu Tinh tú"
            },
            "Đóng nguyên liệu mề đay xanh",
            if white_closed {
                "Mở nguyên liệu mề đay trắng"
            } else {
                "Đóng nguyên liệu mề đay trắng"
            },
            "Đóng",
        ],
    );
}

fn notice(canvas: &mut KhungGame, text: &str) {
    let mut message = GoiTin::new_out(37);
    message.write_utf(text);
    message.write_utf("");
    message.write_byte(0);
    canvas.handle_server_message(message);
}

fn expect_menu(sent: &Receiver<GoiTin>, npc: i16, menu: i8, index: i8) {
    let message = sent.try_recv().expect("missing native menu request");
    assert_eq!(message.command, -30);
    let mut reader = message.reader();
    assert_eq!(reader.read_short(), Some(npc));
    assert_eq!(reader.read_byte(), Some(menu));
    assert_eq!(reader.read_byte(), Some(index));
}

fn query(
    client: &mut ClientTuDong,
    canvas: &mut KhungGame,
    sent: &Receiver<GoiTin>,
    now: Instant,
) {
    client.update_farm_actions(canvas, false, now);
    let message = sent.try_recv().unwrap();
    assert_eq!((message.command, message.data), (-91, vec![5]));
    assert!(canvas.game.managed_route_pending);
    assert!(!canvas.menu2.is_show_menu);
}

fn toggle_white(
    client: &mut ClientTuDong,
    canvas: &mut KhungGame,
    sent: &Receiver<GoiTin>,
    now: Instant,
) {
    query(client, canvas, sent, now);
    root(canvas);
    client.update_farm_actions(canvas, false, now + Duration::from_millis(300));
    expect_menu(sent, -99, 7, 1);
    materials(canvas, false, false);
    client.update_farm_actions(canvas, false, now + Duration::from_millis(600));
    expect_menu(sent, -125, -125, 2);
}

#[test]
fn farm_start_material_acknowledgements_do_not_require_ok_and_resume_combat() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("medal".into(), true.into());
    client
        .launch
        .farm
        .options
        .insert("stars".into(), true.into());
    toggle_white(&mut client, &mut canvas, &sent, now);
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu mề đay TRẮNG khi đánh quái đã được ĐÓNG.",
    );
    assert!(
        canvas.current_dialog.is_none(),
        "owned plain acknowledgement must not block Farm"
    );
    query(
        &mut client,
        &mut canvas,
        &sent,
        now + Duration::from_millis(900),
    );
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1200));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, false);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1500));
    expect_menu(&sent, -125, -125, 0);
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu Tinh tú khi đánh quái đã được ĐÓNG",
    );
    assert!(canvas.current_dialog.is_none());
    query(
        &mut client,
        &mut canvas,
        &sent,
        now + Duration::from_millis(1800),
    );
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(2100));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, true);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(2400));
    assert!(!canvas.game.managed_route_pending);
    assert!(canvas.game.auto_combat_engaged);
    assert!(!canvas.menu2.is_show_menu && canvas.current_dialog.is_none());
    assert!(
        sent.try_recv().is_err(),
        "matching state must not be toggled again"
    );
    assert_combat_starts(&mut canvas, &sent);
}

fn assert_combat_starts(canvas: &mut KhungGame, sent: &Receiver<GoiTin>) {
    let actor = &canvas.game.player.main;
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(
        27101,
        1,
        0,
        "Quái".into(),
        actor.x + 24,
        actor.y,
        10000,
        1,
    ));
    for tick in 0..45 {
        canvas.game.update(
            &canvas.load_map,
            &canvas.world_imgs.mount_templates,
            Some(&canvas.session),
            300,
            300,
            false,
            &canvas.fonts,
            tick,
        );
    }
    assert!(
        sent.try_iter().any(|message| message.command == 9),
        "Auto must emit an actual attack without a manual tap"
    );
}

#[test]
fn farm_start_materials_resync_after_relogin_with_signed_actor_id_and_no_inventory() {
    let (mut canvas, mut client, sent, _, now) = scene();
    for key in ["medal", "stars"] {
        client.launch.farm.options.insert(key.into(), true.into());
    }
    query(&mut client, &mut canvas, &sent, now);
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(300));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, true);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(600));
    assert!(sent.try_recv().is_err());

    let character_id = 100_001;
    let actor_id = character_id as i16;
    canvas.enter_game_with_character(character_id);
    canvas.handle_server_message(local_player_packet(actor_id, "fixture", 99));
    let mut arrival = GoiTin::new_out(12);
    arrival.write_short(1);
    arrival.write_short(4);
    arrival.write_short(5);
    arrival.write_short(0);
    arrival.write_utf("Làng Sói Trắng");
    arrival.write_short(0);
    arrival.write_byte(-1);
    arrival.write_short(0);
    arrival.write_byte(0);
    canvas.handle_server_message(arrival);
    sent.try_iter().for_each(drop);
    assert!(actor_id < 0 && canvas.game.player.main.id == i32::from(actor_id));
    assert!(canvas.entered_selected_character());
    assert!(!canvas.wallet_ready);

    let returned = now + Duration::from_secs(2);
    canvas.farm_shop_until = Some(returned + Duration::from_secs(1));
    canvas.farm_boat = Some((returned + Duration::from_secs(2), YeuCauDiTau::Departing));
    client.update_farm_actions(&mut canvas, false, returned);
    client.update_farm_actions(&mut canvas, false, returned + Duration::from_secs(1));
    assert!(sent.try_recv().is_err(), "leave live travel and shop requests alone");

    let ready = returned + Duration::from_secs(2);
    toggle_white(&mut client, &mut canvas, &sent, ready);
    materials(&mut canvas, true, false);
    client.update_farm_actions(&mut canvas, false, ready + Duration::from_millis(900));
    expect_menu(&sent, -125, -125, 0);
    materials(&mut canvas, true, true);
    client.update_farm_actions(&mut canvas, false, ready + Duration::from_millis(1200));
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
}

#[test]
fn farm_start_materials_resume_from_the_visible_native_submenu() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    canvas.wallet_ready = false;
    for key in ["medal", "stars"] {
        client.launch.farm.options.insert(key.into(), true.into());
    }
    let native_menu = |canvas: &mut KhungGame, closed: bool| {
        menu(canvas, -125, -125, &[
            if closed { "Mở rớt nguyên liệu mề đay trắng" } else { "Đóng rớt nguyên liệu mề đay trắng" },
            "Đóng rớt nguyên liệu mề đay vàng",
            "Đóng rớt nguyên liệu mề đay tím",
            "Đóng rớt nguyên liệu mề đay xanh",
            "Đóng rớt nguyên liệu tinh tú",
            "Đóng rớt lửa tinh tú",
        ]);
    };
    native_menu(&mut canvas, false);
    assert!(canvas.menu2.is_show_menu);
    client.update_farm_actions(&mut canvas, false, now);
    expect_menu(&sent, -125, -125, 0);
    assert!(!canvas.menu2.is_show_menu);

    let mut notice = GoiTin::new_out(53);
    notice.write_utf("Chức năng rớt nguyên liệu mề đay trắng đã được đóng.");
    notice.write_byte(0);
    canvas.handle_server_message(notice);
    query(&mut client, &mut canvas, &sent, now + Duration::from_millis(300));
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(600));
    expect_menu(&sent, -99, 7, 1);
    native_menu(&mut canvas, true);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(900));
    expect_menu(&sent, -125, -125, 4);
    assert!(sent.try_recv().is_err());
}

#[test]
fn farm_start_already_closed_materials_are_not_reopened_and_unchecking_restores_open() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("medal".into(), true.into());
    query(&mut client, &mut canvas, &sent, now);
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(300));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, false);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(600));
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
    client
        .launch
        .farm
        .options
        .insert("medal".into(), false.into());
    query(
        &mut client,
        &mut canvas,
        &sent,
        now + Duration::from_secs(1),
    );
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1300));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, false);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1600));
    expect_menu(&sent, -125, -125, 2);
}

#[test]
fn farm_start_keeps_unowned_failed_and_confirmation_dialogs_visible() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    let text = "Chức năng rớt nguyên liệu mề đay TRẮNG khi đánh quái đã được ĐÓNG";
    notice(&mut canvas, text);
    assert!(canvas.current_dialog.is_some());
    canvas.current_dialog = None;
    client
        .launch
        .farm
        .options
        .insert("medal".into(), true.into());
    toggle_white(&mut client, &mut canvas, &sent, now);
    notice(
        &mut canvas,
        "Chưa đóng nguyên liệu mề đay trắng, không thành công",
    );
    assert!(canvas.current_dialog.is_some());
    canvas.current_dialog = None;
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu mề đay trắng thất bại, chưa được đóng",
    );
    assert!(canvas.current_dialog.is_some());
    canvas.current_dialog = None;
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu mề đay trắng thất bại, trạng thái trước đó đã được ĐÓNG",
    );
    assert!(canvas.current_dialog.is_some());
    canvas.current_dialog = None;
    let mut confirm = GoiTin::new_out(-32);
    confirm.write_short(123);
    confirm.write_byte(1);
    confirm.write_utf(text);
    canvas.handle_server_message(confirm);
    assert_eq!(
        canvas.current_dialog.as_ref().unwrap().server_dialog_meta,
        Some((123, 1))
    );
    assert!(
        sent.try_recv().is_err(),
        "never auto-accept a server confirmation"
    );
    canvas.current_dialog = None;
    canvas.server_events.reset();
    notice(&mut canvas, text);
    assert!(
        canvas.current_dialog.is_some(),
        "a stale session cannot hide a new notice"
    );
}

#[test]
fn farm_start_material_timeout_releases_the_route_without_repeating_a_toggle() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("medal".into(), true.into());
    toggle_white(&mut client, &mut canvas, &sent, now);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(9));
    assert!(!canvas.game.managed_route_pending);
    assert!(sent.try_recv().is_err());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(20));
    assert!(sent.try_recv().is_err());
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu mề đay TRẮNG khi đánh quái đã được ĐÓNG",
    );
    assert!(
        canvas.current_dialog.is_some(),
        "expired notices are not owned"
    );
}

#[test]
fn farm_start_checkbox_changes_wait_for_readback_before_restoring_materials() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("medal".into(), true.into());
    toggle_white(&mut client, &mut canvas, &sent, now);
    client
        .launch
        .farm
        .options
        .insert("medal".into(), false.into());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(900));
    assert!(
        sent.try_recv().is_err(),
        "do not reverse an unconfirmed toggle"
    );
    notice(
        &mut canvas,
        "Chức năng rớt nguyên liệu mề đay trắng khi đánh quái đã được ĐÓNG",
    );
    assert!(canvas.current_dialog.is_none());
    query(
        &mut client,
        &mut canvas,
        &sent,
        now + Duration::from_millis(1200),
    );
    root(&mut canvas);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1500));
    expect_menu(&sent, -99, 7, 1);
    materials(&mut canvas, true, false);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(1800));
    expect_menu(&sent, -125, -125, 2);
    // Some servers reply with the updated submenu rather than an OK notice.
    materials(&mut canvas, false, false);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(2100));
    assert!(!canvas.game.managed_route_pending);
    assert!(!canvas.menu2.is_show_menu);
    assert!(sent.try_recv().is_err());
}

#[test]
fn farm_start_material_reply_from_a_previous_world_is_left_visible() {
    for change_area in [false, true] {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        client
            .launch
            .farm
            .options
            .insert("medal".into(), true.into());
        toggle_white(&mut client, &mut canvas, &sent, now);
        if change_area {
            canvas.load_map.area += 1;
        } else {
            canvas.load_map.id_map += 1;
        }
        notice(
            &mut canvas,
            "Chức năng rớt nguyên liệu mề đay trắng khi đánh quái đã được ĐÓNG",
        );
        assert!(canvas.current_dialog.is_some());
        client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(900));
        assert!(
            sent.try_recv().is_err(),
            "a foreign dialog must block requests"
        );
        canvas.current_dialog = None;
        query(
            &mut client,
            &mut canvas,
            &sent,
            now + Duration::from_millis(1200),
        );
    }
}

fn portal(name: &str) -> CongDoiMap {
    CongDoiMap {
        x: 240,
        y: 120,
        x2: 240,
        y2: 120,
        dis: 0,
        f: 0,
        vx: 0,
        vy: 0,
        name: name.into(),
    }
}

#[test]
fn farm_start_saved_map_names_find_a_route_without_visiting_intermediate_maps() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("saved_position".into(), "Bờ Biển|240:240".into());
    client.farm_positions = farm_positions(&client.launch.farm);
    canvas
        .load_map
        .vec_point_change
        .push(portal("Đến Cánh Đồng Sói"));
    client.observe_map(&canvas);
    client.update_farm_actions(&mut canvas, false, now);
    assert!(canvas.game.managed_route_pending);
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert!(client.farm_notice.contains("cánh đồng sói"));
    assert_eq!(client.farm_positions[0].map_id, Some(11));
}

#[test]
fn farm_start_winter_routes_resolve_wrapped_names_and_reject_unknown_portals() {
    let (mut canvas, client, _sent, _commands, _) = scene();
    canvas.load_map.id_map = 93;
    canvas.load_map.name_map = "Thị trấn mùa đông".into();
    canvas
        .load_map
        .vec_point_change
        .push(portal("Đến Thung lũng băng giá"));
    assert!(
        matches!(client.farm_exit_to(&canvas, "thị trấn mùa đông", Some(98), "Trạm núi tuyết"),
        Some(ChangFarm::Portal(name)) if name == "đến thung lũng băng giá")
    );
    canvas.load_map.vec_point_change[0].name = "Mê cung không rõ".into();
    assert!(client
        .farm_exit_to(&canvas, "thị trấn mùa đông", Some(98), "Trạm núi tuyết")
        .is_none());
}

#[test]
fn farm_start_refreshes_late_portals_and_rearms_qltk_without_resetting_the_route() {
    let (mut canvas, mut client, _sent, _commands, _) = scene();
    client
        .launch
        .farm
        .options
        .insert("saved_position".into(), "Bờ Biển|240:240".into());
    assert!(client.update(&mut canvas));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    canvas
        .load_map
        .vec_point_change
        .push(portal("Cánh Đồng Sói"));
    canvas.game.pause_auto_combat();
    client.next_walk = Instant::now();
    assert!(client.update(&mut canvas));
    assert!(canvas.game.auto_fire_engaged());
    assert!(!canvas.game.hud.is_auto_fire);
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    let path = canvas.game.player.pos_trans_road.clone();
    client.update_farm_actions(&mut canvas, false, Instant::now());
    assert_eq!(canvas.game.player.pos_trans_road, path);
}

#[test]
fn farm_start_inside_field_attacks_even_when_the_exact_marker_is_blocked() {
    use crate::screen::game_screen::LoaiMenuGame;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("saved_position".into(), "Làng Sói Trắng|144:144".into());
    client.farm_positions = farm_positions(&client.launch.farm);
    canvas.load_map.map_type[6 * 50 + 6] = T_MAP_STAND;
    canvas.game.player.main.x = 120;
    canvas.game.player.main.y = 156;
    canvas.game.pause_auto_combat();
    client.update_farm_actions(&mut canvas, false, now);
    assert!(!canvas.game.managed_route_pending);
    assert!(canvas.game.auto_fire_engaged());
    assert!(canvas.game.player.pos_trans_road.is_empty());
    canvas.open_game_menu(LoaiMenuGame::AutoMenu);
    assert!(canvas.menu2.menu_items.iter().any(|entry| entry.caption == "Bật Tự động đánh"));
    canvas.menu2.do_close_menu();
    assert_combat_starts(&mut canvas, &sent);
}

#[test]
fn farm_start_level_route_centers_before_attacking() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "13-14|1|4|3:5");
    client.launch.farm.attack_range = 40;
    apply_profile(&mut canvas, &client.launch.farm);
    canvas.game.player.main.lv = 13;
    canvas.game.player.main.x = 106;
    canvas.game.player.main.y = 120;
    canvas.game.add_or_update_object(DoiTuongGame::new_monster(
        27102,
        1,
        0,
        "Quái".into(),
        60,
        120,
        10000,
        1,
    ));

    client.update_farm_actions(&mut canvas, false, now);
    assert!(canvas.game.managed_route_pending);
    assert_eq!(canvas.game.player.pos_trans_road, vec![(3, 5)]);
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (72, 120));

    for tick in 0..65 {
        canvas.game.update(
            &canvas.load_map,
            &canvas.world_imgs.mount_templates,
            Some(&canvas.session),
            300,
            300,
            false,
            &canvas.fonts,
            tick,
        );
        client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(tick as u64 * 50));
    }
    assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (72, 120));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    let sent_packets: Vec<_> = sent.try_iter().map(|message| (message.command, message.data)).collect();
    assert!(sent_packets.iter().any(|(command, _)| *command == 9),
        "fight at the center: sent={sent_packets:?}, pending_route={}, target={:?}",
        canvas.game.managed_route_pending, canvas.game.auto_combat_target(72, 120));
}

#[test]
fn farm_start_walks_to_a_reachable_point_when_the_marker_tile_is_blocked() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    client
        .launch
        .farm
        .options
        .insert("saved_position".into(), "Làng Sói Trắng|360:360".into());
    client.farm_positions = farm_positions(&client.launch.farm);
    canvas.load_map.map_type[15 * 50 + 15] = T_MAP_STAND;
    client.update_farm_actions(&mut canvas, false, now);
    assert!(canvas.game.managed_route_pending);
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    let destination = (
        canvas.game.player.x_stop_move,
        canvas.game.player.y_stop_move,
    );
    assert!(within_farm_radius(destination, (360, 360), 80));
    assert_eq!(
        canvas.load_map.get_tile(destination.0, destination.1),
        T_MAP_NORMAL
    );
    for _ in 0..180 {
        canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, None);
    }
    assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), destination);
    assert!(canvas.game.player.pos_trans_road.is_empty());
}

fn level_route(client: &mut ClientTuDong, route: &str) {
    client.launch.farm.options.insert("farm_mode".into(), 0.into());
    client.launch.farm.options.insert("route".into(), route.into());
    client.farm_positions = farm_positions(&client.launch.farm);
}

#[test]
fn farm_start_level_route_leaves_a_tile_center_and_reaches_the_spot() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    level_route(&mut client, "43-43|25|4|41:10");
    canvas.load_map.id_map = 25;
    let start = (972, 420);
    let player = &mut canvas.game.player.main;
    player.lv = 43;
    (player.x, player.y) = start;

    client.update_farm_actions(&mut canvas, false, now);
    canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, None);
    assert_ne!((canvas.game.player.main.x, canvas.game.player.main.y), start);
    for _ in 0..120 {
        canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, None);
    }
    assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (984, 240));
    assert!(canvas.game.player.pos_trans_road.is_empty());
}

#[test]
fn farm_start_level_route_follows_connected_tiles_around_a_wall() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    level_route(&mut client, "13-14|1|4|11:5");
    client.launch.farm.attack_range = 30;
    apply_profile(&mut canvas, &client.launch.farm);
    canvas.game.player.main.lv = 13;
    for y in 0..11 {
        canvas.load_map.map_type[y * 50 + 8] = T_MAP_STAND;
    }

    client.update_farm_actions(&mut canvas, false, now);
    let mut from = (4i32, 5i32);
    for &(x, y) in &canvas.game.player.pos_trans_road {
        assert_eq!((from.0 - x).abs() + (from.1 - y).abs(), 1);
        from = (x, y);
    }
    assert_eq!(from, (11, 5));
    for _ in 0..320 {
        canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, None);
    }
    assert_eq!((canvas.game.player.main.x, canvas.game.player.main.y), (264, 120));
    assert!(canvas.game.player.pos_trans_road.is_empty());
}

#[test]
fn farm_start_level_up_replaces_the_old_field_path_immediately() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    level_route(&mut client, "7,8,1,1,18:4\n9,10,1,1,14:39");
    canvas.game.player.main.lv = 8;
    client.update_farm_route(&mut canvas, now);
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (432, 96));
    // Reproduce a segment already in progress when the character gains a level.
    canvas.game.player.main.vx = 3;
    canvas.game.player.main.to_x = 108;
    canvas.game.player.main.lv = 9;
    client.update_farm_route(&mut canvas, now + Duration::from_millis(20));
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (336, 936));
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert_eq!(canvas.game.player.main.vx, 0);
    assert!(canvas.game.managed_route_pending);
    assert_eq!(canvas.game.managed_farm_anchor, Some((336, 936)));
    let path = canvas.game.player.pos_trans_road.clone();
    client.update_farm_route(&mut canvas, now + Duration::from_millis(40));
    assert_eq!(canvas.game.player.pos_trans_road, path, "do not restart an unchanged destination every frame");
}

#[test]
fn farm_start_applying_level_mode_discards_the_saved_field_path() {
    let (mut canvas, mut client, _sent, commands, now) = scene();
    canvas.game.player.main.lv = 13;
    client.launch.farm.options.insert("saved_position".into(), "Làng Sói Trắng|720:720".into());
    assert!(client.update(&mut canvas));
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (720, 720));
    let mut profile = client.launch.farm.clone();
    profile.options.insert("farm_mode".into(), 0.into());
    profile.options.insert("route".into(), "13,14,1,1,11:7".into());
    commands.send(LenhClient::Apply(Box::new(profile))).unwrap();
    assert!(client.update(&mut canvas));
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (264, 168));
    assert_eq!(canvas.game.managed_farm_anchor, Some((264, 168)));
    client.update_farm_route(&mut canvas, now + Duration::from_secs(3));
    assert_eq!(canvas.game.managed_farm_anchor, Some((264, 168)));
}

#[test]
fn farm_start_level_route_changes_map_before_channel_and_uses_one_based_channels() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "7-8|4|4|18:4\\\n13-14|7|4|11:7");
    client.launch.farm.options.insert("zone".into(), true.into());
    client.launch.farm.options.insert("zone_mode".into(), 1.into());
    canvas.game.player.main.lv = 13;
    canvas.load_map.vec_point_change.push(portal("Cánh Đồng Sói"));
    client.observe_map(&canvas);
    client.update_farm_route(&mut canvas, now);
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert!(sent.try_recv().is_err(), "first travel to the map, not its channel in another map");
    canvas.load_map.id_map = 7;
    canvas.load_map.area = 0;
    canvas.game.player.pos_trans_road.clear();
    client.update_farm_route(&mut canvas, now);
    assert!(canvas.game.managed_route_pending);
    assert!(canvas.game.player.pos_trans_road.is_empty());
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (54, vec![]));
    canvas.farm_area_reply = Some(vec![0, 0, 0, 0]);
    client.update_farm_route(&mut canvas, now + Duration::from_millis(20));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![3]), "displayed Khu 4 is wire area 3");
    canvas.load_map.area = 3;
    client.next_walk = now;
    client.update_farm_route(&mut canvas, now + Duration::from_millis(40));
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (264, 168));
}

#[test]
fn farm_start_walks_to_the_area_sign_before_switching() {
    for (mode, target_area) in [(0, 4), (1, 3), (2, 2)] {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        for (key, value) in [
            ("zone", true.into()), ("zone_choice", mode.into()), ("zone_fixed", 3.into()),
            ("saved_position", "Làng Sói Trắng|4|96:120".into()),
        ] {
            client.launch.farm.options.insert(key.into(), value);
        }
        client.farm_positions = farm_positions(&client.launch.farm);
        let mut sign = DoiTuongGame::new_npc("Khu".into(), "".into(), -43, -43, 384, 120, 1);
        sign.is_object_npc = true;
        canvas.game.vec_players.push(sign);
        client.update_farm_route(&mut canvas, now);
        assert_eq!(sent.try_recv().unwrap().command, 54);

        reply_with_area_statuses(&mut canvas, &[2, 1, 1, 1, 0]);
        client.update_farm_route(&mut canvas, now + Duration::from_millis(20));
        assert!(sent.try_recv().is_err(), "mode {mode}: wait until within reach of the sign");
        assert!(canvas.game.managed_route_pending);
        assert!(!canvas.game.player.pos_trans_road.is_empty());
        assert!(client.farm_notice.contains("bảng Khu"));

        let player = &mut canvas.game.player;
        (player.main.x, player.main.y) = (360, 120);
        player.pos_trans_road.clear();
        client.update_farm_route(&mut canvas, now + Duration::from_millis(40));
        let switch = sent.try_recv().unwrap();
        assert_eq!((switch.command, switch.data), (51, vec![target_area]), "mode {mode}");
        client.update_farm_route(&mut canvas, now + Duration::from_millis(60));
        assert!(sent.try_recv().is_err(), "wait for the server to confirm the switch");
    }
}

#[test]
fn farm_start_returns_to_the_exact_center_even_after_moving_inside_the_inner_ring() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    let center = (96, 120);
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(canvas.game.managed_farm_anchor, Some(center));
    canvas.game.request_manual_movement();
    let actor = &mut canvas.game.player.main;
    (actor.x, actor.y) = (120, 120);
    (actor.to_x, actor.to_y) = (actor.x, actor.y);
    assert!(within_farm_radius((actor.x, actor.y), center, 80));
    assert!(within_farm_radius((actor.x, actor.y), center, farm_inner_radius(80)));

    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(20));
    let player = &canvas.game.player;
    assert!(canvas.game.managed_route_pending);
    assert!(!player.pos_trans_road.is_empty());
    assert_eq!((player.x_stop_move, player.y_stop_move), center);
}

#[test]
fn assigning_learned_skills_replaces_potion_shortcuts_but_keeps_auto_recovery() {
    use crate::model::item::VatPham;
    use crate::skill::{KyNang, HOTKEY_POTION, HOTKEY_SKILL, SKILL_ACTIVE};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    client.launch.farm.attack = false;
    client.launch.farm.heal = true;
    client.launch.farm.options.insert("hotkeys".into(), true.into());
    canvas.game.skills.skills = [5, 3, 1, 4, 2].into_iter().map(|id| {
        canvas.game.skills.cur_lv_skill[id as usize] = 1;
        KyNang { id, type_skill: SKILL_ACTIVE, ..KyNang::default() }
    }).collect();
    canvas.game.inven.inventory = [0, 1].map(|kind| VatPham {
        id: 42 + i32::from(kind), item_category: 4, type_potion: kind,
        num_potion: 10, ..Default::default()
    }).to_vec();
    let tab = &mut canvas.game.skills.hotkeys[0];
    tab[3].set_hotkey(43, HOTKEY_POTION, 1);
    tab[4].set_hotkey(42, HOTKEY_POTION, 0);
    apply_profile(&mut canvas, &client.launch.farm);
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(canvas.game.skills.hotkeys[0].map(|key| (key.kind, key.id)), [
        (HOTKEY_SKILL, 0), (HOTKEY_SKILL, 1), (HOTKEY_SKILL, 2),
        (HOTKEY_SKILL, 3), (HOTKEY_SKILL, 4),
    ]);

    canvas.game.player.main.hp = 1;
    canvas.game.player.main.mp = 1;
    canvas.game.update(
        &canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session),
        300, 300, false, &canvas.fonts, 1,
    );
    let hp = GoiLenhGame::build_use_potion(42);
    let mp = GoiLenhGame::build_use_potion(43);
    let used: Vec<_> = sent.try_iter().filter(|packet| packet.command == hp.command)
        .map(|packet| packet.data).collect();
    assert_eq!(used, [hp.data, mp.data]);
    assert!(canvas.game.skills.hotkeys[0].iter().all(|key| key.kind == HOTKEY_SKILL));
}

#[test]
fn managed_farm_rotates_eligible_monsters_between_attacks_when_enabled() {
    use crate::game_objects::main_object::CAT_MONSTER;
    use crate::skill::{KyNang, SKILL_ACTIVE};

    let (mut canvas, mut client, sent, _, _) = scene();
    client.launch.farm.options.insert("rotate_targets".into(), true.into());
    client.launch.farm.options.insert("prefer".into(), "Sói Trắng".into());
    client.launch.farm.options.insert("ignore".into(), "bỏ qua".into());
    apply_profile(&mut canvas, &client.launch.farm);
    canvas.game.skills.skills = vec![
        KyNang { id: 0, type_skill: SKILL_ACTIVE, range: 110, ..KyNang::default() },
    ];
    for (id, name, x) in [
        (90, "Sói Xám", 110),
        (40, "Sói Trắng", 150),
        (20, "Sói Trắng", 120),
        (30, "Sói Trắng bỏ qua", 115),
        (35, "Sói Trắng", 125),
        (37, "Sói Trắng", 230),
    ] {
        let mut monster = DoiTuongGame::new_monster(id, 1, 0, name.into(), x, 120, 1_000, 1);
        if id == 35 {
            monster.mark_monster_dead(crate::clib::m_system::current_time_millis());
        }
        canvas.game.add_or_update_object(monster);
    }

    let mut frame = 0;
    let next_attack = |canvas: &mut KhungGame, frame: &mut i32, target| {
        let game = &mut canvas.game;
        game.skills.last_time_ms = 0;
        game.skills.last_time_attack_ms = 0;
        game.skills.delay_skill[0] = Default::default();
        let expected = GoiLenhGame::build_fire_monster(&[target], 0);
        for _ in 0..60 {
            game.update(
                &canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session),
                300, 300, false, &canvas.fonts, *frame,
            );
            *frame += 1;
            if let Some(pending) = &game.pending_attack {
                assert_eq!(pending.target_id, i32::from(target));
                assert_eq!(game.obj_focus, Some((i32::from(target), CAT_MONSTER)));
            }
            if let Some(attack) = sent.try_iter().find(|packet| packet.command == expected.command) {
                assert_eq!(attack.data, expected.data);
                return;
            }
        }
        panic!("expected an attack on monster {target}");
    };
    for target in [20, 40, 90, 20] {
        next_attack(&mut canvas, &mut frame, target);
    }

    client.launch.farm.options.insert("rotate_targets".into(), false.into());
    apply_profile(&mut canvas, &client.launch.farm);
    next_attack(&mut canvas, &mut frame, 20);
    next_attack(&mut canvas, &mut frame, 20);
}

#[test]
fn managed_farm_overlaps_windup_but_sends_only_after_the_shared_cooldown() {
    use crate::clib::m_system::current_time_millis;
    use crate::game_objects::main_object::AC_FIRE;
    use crate::skill::{KyNang, HOTKEY_SKILL, SKILL_ACTIVE};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    client.update_farm_actions(&mut canvas, false, now);
    canvas.game.skills.skills = vec![
        KyNang { id: 5, type_skill: SKILL_ACTIVE, range: 110, perform_dur: 4_000, ..KyNang::default() },
        KyNang { id: 1, type_skill: SKILL_ACTIVE, range: 110, ..KyNang::default() },
    ];
    let game = &mut canvas.game;
    game.skills.cur_lv_skill[5] = 1;
    game.skills.cur_lv_skill[1] = 1;
    game.skills.hotkeys[0][0].set_hotkey(5, HOTKEY_SKILL, 0);
    game.skills.hotkeys[0][1].set_hotkey(1, HOTKEY_SKILL, 0);
    game.add_or_update_object(DoiTuongGame::new_monster(91, 1, 0, "Quái".into(), 150, 120, 10_000, 1));

    let mut frame = 0;
    let tick = |game: &mut crate::screen::game_screen::ManChoi, frame: &mut i32| {
        game.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session),
            300, 300, false, &canvas.fonts, *frame);
        *frame += 1;
    };
    let first = GoiLenhGame::build_fire_monster(&[91], 5);
    let attacks = || sent.try_iter().filter(|packet| packet.command == first.command)
        .map(|packet| packet.data).collect::<Vec<_>>();
    let mut initial = Vec::new();
    for _ in 0..40 {
        tick(game, &mut frame);
        initial = attacks();
        if !initial.is_empty() { break; }
    }
    assert_eq!(initial, [first.data]);
    assert_eq!(game.player.main.action, AC_FIRE, "the first hit leaves a visual recovery tail");
    assert!(game.pending_attack.is_none());

    game.skills.last_time_ms = current_time_millis() - 3_720;
    assert!(!game.skills.skill_send_ready(current_time_millis()));
    tick(game, &mut frame);
    assert_eq!(game.pending_attack.as_ref().map(|cast| cast.skill_id), Some(1));
    assert_eq!(game.player.main.fplash, 0, "the next wind-up starts during recovery");

    game.skills.last_time_ms = current_time_millis();
    for _ in 0..25 { tick(game, &mut frame); }
    assert!(attacks().is_empty(), "the queued hit may not send early");
    assert_eq!(game.pending_attack.as_ref().map(|cast| cast.skill_id), Some(1));

    game.skills.last_time_ms = current_time_millis() - 4_001;
    tick(game, &mut frame);
    let second = GoiLenhGame::build_fire_monster(&[91], 1);
    assert_eq!(attacks(), [second.data]);
}

#[test]
fn farm_start_ranged_mode_casts_at_1000_pixels_from_the_center() {
    use crate::skill::{KyNang, HOTKEY_SKILL, SKILL_ACTIVE};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    client.launch.farm.options.insert("ranged_attack".into(), true.into());
    apply_profile(&mut canvas, &client.launch.farm);
    client.update_farm_actions(&mut canvas, false, now);
    let game = &mut canvas.game;
    assert_eq!(game.managed_attack_range, Some(1000));
    game.skills.skills = vec![
        KyNang { id: 0, type_skill: SKILL_ACTIVE, range: 32, ..KyNang::default() },
        KyNang { id: 1, type_skill: SKILL_ACTIVE, range: 110, ..KyNang::default() },
    ];
    game.skills.cur_lv_skill[1] = 1;
    game.skills.hotkeys[0][1].set_hotkey(1, HOTKEY_SKILL, 0);
    game.add_or_update_object(DoiTuongGame::new_monster(92, 1, 0, "Ngoài tầm".into(), 1097, 120, 10000, 1));
    assert_eq!(game.auto_combat_target(96, 120), None);
    game.add_or_update_object(DoiTuongGame::new_monster(91, 1, 0, "Trong tầm".into(), 1096, 120, 10000, 1));
    game.skills.last_time_ms = crate::clib::m_system::current_time_millis();
    game.skills.last_time_attack_ms = game.skills.last_time_ms;
    game.skills.limit_time_att = 60_000;
    game.skills.global_cooldown = 2_000;
    game.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session), 300, 300, false, &canvas.fonts, 0);
    assert!(game.pending_attack.is_none(), "do not start the swing until it can send a skill");
    game.skills.last_time_ms = 0;
    game.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session), 300, 300, false, &canvas.fonts, 1);
    let cast = game.pending_attack.as_ref().unwrap();
    assert_eq!(cast.skill_id, 1);
    assert!(cast.swing_started);
    assert!(game.player.pos_trans_road.is_empty());
    for tick in 2..30 {
        game.update(&canvas.load_map, &canvas.world_imgs.mount_templates, Some(&canvas.session), 300, 300, false, &canvas.fonts, tick);
    }
    let expected = GoiLenhGame::build_fire_monster(&[91], 1);
    assert!(sent.try_iter().any(|message| message.command == expected.command && message.data == expected.data));
    assert_eq!((game.player.main.x, game.player.main.y), (96, 120));
    assert!(game.player.pos_trans_road.is_empty());
}

#[test]
fn farm_start_unmatched_level_waits_instead_of_fighting_on_the_old_field() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    level_route(&mut client, "7,8,1,1,18:4");
    canvas.game.player.main.lv = 8;
    client.update_farm_route(&mut canvas, now);
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    canvas.game.player.main.lv = 9;
    client.update_farm_route(&mut canvas, now + Duration::from_millis(20));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    assert!(canvas.game.managed_route_pending, "do not silently farm an unconfigured level");
    assert_eq!(canvas.game.managed_farm_anchor, None);
    assert!(client.farm_notice.contains("cấp 9"));
}

#[test]
fn farm_start_java_level_table_uses_tiles_without_forcing_its_legacy_area() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "7-8|4|4|18:4\\\n13-14|7|4|11:7");
    canvas.load_map.id_map = 7;
    canvas.load_map.area = 5;
    canvas.game.player.main.lv = 13;
    client.update_farm_route(&mut canvas, now);
    assert_eq!(canvas.game.managed_farm_anchor, Some((264, 168)));
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (264, 168));
    assert!(sent.try_recv().is_err(), "unchecked Đổi khu must preserve the actual channel");
    assert!(!client.farm_notice.contains("chuyển sang khu"));
    // Enabling the policy must not require another login to take effect.
    client.launch.farm.options.insert("zone".into(), true.into());
    client.launch.farm.options.insert("zone_mode".into(), 1.into());
    client.update_farm_route(&mut canvas, now + Duration::from_millis(20));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    assert_eq!(sent.try_recv().unwrap().command, 54);
    assert!(client.farm_notice.contains("chuyển sang khu 4"));
}

#[test]
fn farm_start_manual_area_sign_opens_list_with_automatic_switching_disabled() {
    use crate::game_objects::main_object::CAT_NPC;
    use crate::screen::game_screen::LoaiMenuGame;

    let (mut canvas, mut client, sent, _, now) = scene();
    let area_sign = DoiTuongGame {
        id: 90,
        type_object: CAT_NPC,
        name: "Khu".into(),
        is_object_npc: true,
        ..DoiTuongGame::default()
    };
    canvas.game.vec_players.push(area_sign);
    client.launch.farm.options.insert("zone".into(), false.into());
    client.launch.farm.options.insert("saved_position".into(), "Làng Sói Trắng|4|96:120".into());
    client.farm_positions = farm_positions(&client.launch.farm);
    client.update_farm_route(&mut canvas, now);
    assert!(sent.try_recv().is_err());

    assert!(canvas.request_area_list(false, now));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    canvas.game.start_npc_interaction(90, CAT_NPC, Some(&canvas.session));
    let request = canvas.game.pending_menu_request.take().unwrap();
    assert!(matches!(request, LoaiMenuGame::AreaList));
    canvas.open_game_menu(request);
    assert_eq!(sent.try_recv().unwrap().command, 54);

    canvas.handle_server_message(GoiTin::new_in(54, vec![2, 0]));
    assert!(!canvas.menu2.is_show_menu);
    assert!(canvas.manual_area_open(now));

    let mut list = GoiTin::new_out(54);
    list.write_byte(2);
    for status in [0, 1] {
        list.write_byte(status);
        list.write_byte(0);
    }
    list.write_utf("Khu 1");
    list.write_utf("Khu 2");
    canvas.handle_server_message(list);
    assert!(canvas.menu2.is_show_menu);
    assert!(canvas.farm_area_reply.is_none());
    assert_eq!(canvas.menu2.menu_items.len(), 2);
    let selected = canvas.menu2.menu_items[1].clone();
    canvas.perform_command(&selected);
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![1]));
}

#[test]
fn farm_start_least_populated_policy_checks_on_arrival_at_the_farm_map() {
    for mode in [0, 1] {
        let (mut canvas, mut client, sent, _commands, _) = scene();
        if mode == 0 {
            level_route(&mut client, "13-14|1|4|11:7");
        } else {
            client.launch.farm.options.insert("saved_position".into(), "Làng Sói Trắng|4|264:168".into());
            client.farm_positions = farm_positions(&client.launch.farm);
        }
        client.launch.farm.options.insert("zone".into(), true.into());
        client.launch.farm.options.insert("zone_mode".into(), 0.into());
        canvas.game.player.main.lv = 13;
        canvas.load_map.id_map = 2;
        canvas.load_map.name_map = "Map trung chuyển".into();
        assert!(client.update(&mut canvas));
        assert!(sent.try_recv().is_err(), "mode {mode}: wait for the farm map");

        canvas.load_map.id_map = 1;
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        canvas.load_map.area = 5;
        assert!(client.update(&mut canvas));
        assert!(canvas.game.managed_route_pending);
        assert!(!canvas.game.player.pos_trans_road.is_empty());
        assert_eq!(sent.try_recv().unwrap().command, 54);

        reply_with_area_statuses(&mut canvas, &[1, 0, 9, 9, 9, 8]);
        assert!(client.update(&mut canvas));
        let change = sent.try_recv().unwrap();
        assert_eq!((change.command, change.data), (51, vec![0]), "mode {mode}: choose the least populated eligible area");
    }
}

#[test]
fn farm_start_least_populated_keeps_the_confirmed_area_for_the_visit() {
    let (mut canvas, mut client, sent, _commands, _) = scene();
    level_route(&mut client, "98-99|64|3|4:5");
    client.launch.farm.options.insert("zone".into(), true.into());
    canvas.load_map.id_map = 64;
    canvas.load_map.area = 2;
    canvas.game.player.main.lv = 99;

    assert!(client.update(&mut canvas));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 1, 2, 2, 2, 0, 2]);
    assert!(client.update(&mut canvas));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![6]));

    let mut acknowledgement = GoiTin::new_out(51);
    acknowledgement.write_byte(6);
    acknowledgement.write_short(5);
    acknowledgement.write_short(5);
    canvas.handle_server_message(acknowledgement);
    assert!(canvas.current_screen == LoaiManHinh::LoadMap);
    assert!(client.update(&mut canvas));
    canvas.current_screen = LoaiManHinh::Game;
    assert!(client.update(&mut canvas));
    assert_eq!(canvas.load_map.area, 6);
    assert!(sent.try_recv().is_err(), "the area acknowledgement must not trigger another poll");
    assert!(!canvas.game.player.pos_trans_road.is_empty(), "Farm walks back to the spot");

    let recheck = Instant::now() + Duration::from_secs(30);
    client.update_farm_route(&mut canvas, recheck);
    assert!(sent.try_recv().is_err(), "do not poll while Farm is still walking back");
    canvas.game.cancel_managed_walk();
    canvas.game.player.main.x = 96;
    canvas.game.player.main.to_x = 96;
    client.update_farm_route(&mut canvas, recheck);
    assert!(sent.try_recv().is_err(), "the settled Farm spot must not start another area poll");
    assert!(client.farm_notice.contains("khu 7"));
}

#[test]
fn farm_start_least_populated_policy_checks_again_after_off_and_on_in_one_update() {
    for toggle_attack in [false, true] {
        let (mut canvas, mut client, sent, commands, _) = scene();
        client.launch.farm.options.insert("zone".into(), true.into());
        assert!(client.update(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[2, 0, 2]);
        assert!(client.update(&mut canvas));
        assert!(sent.try_recv().is_err());

        let enabled = client.launch.farm.clone();
        let mut disabled = enabled.clone();
        if toggle_attack {
            disabled.attack = false;
        } else {
            disabled.options.insert("zone".into(), false.into());
        }
        commands.send(LenhClient::Apply(Box::new(disabled))).unwrap();
        commands.send(LenhClient::Apply(Box::new(enabled))).unwrap();
        assert!(client.update(&mut canvas));
        assert_eq!(sent.try_recv().unwrap().command, 54);
        reply_with_area_statuses(&mut canvas, &[2, 0, 1]);
        assert!(client.update(&mut canvas));
        let change = sent.try_recv().unwrap();
        assert_eq!((change.command, change.data), (51, vec![2]));
    }
}

#[test]
fn farm_area_reenable_drains_a_stale_reply_and_cancels_a_walk_to_the_sign() {
    let (mut canvas, mut client, sent, commands, _) = scene();
    let mut on = client.launch.farm.clone();
    on.options.insert("zone".into(), true.into());
    let mut off = on.clone();
    off.options.insert("zone".into(), false.into());
    let mut sign = DoiTuongGame::new_npc("Khu".into(), "".into(), -43, -43, 384, 120, 1);
    sign.is_object_npc = true;
    canvas.game.vec_players.push(sign);

    let apply = |client: &mut ClientTuDong, canvas: &mut KhungGame, profile: &CauHinhFarm| {
        commands.send(LenhClient::Apply(Box::new(profile.clone()))).unwrap();
        assert!(client.update(canvas));
    };
    apply(&mut client, &mut canvas, &on);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    apply(&mut client, &mut canvas, &off);
    apply(&mut client, &mut canvas, &on);
    assert!(sent.try_recv().is_err());
    assert!(canvas.game.player.pos_trans_road.is_empty());

    reply_with_area_statuses(&mut canvas, &[2, 0, 1]);
    assert!(client.update(&mut canvas));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    assert!(canvas.game.player.pos_trans_road.is_empty(), "the stale reply cannot start a walk");
    reply_with_area_statuses(&mut canvas, &[2, 0, 1]);
    assert!(client.update(&mut canvas));
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert!(sent.try_recv().is_err(), "the sign is still too far away");

    let player = &mut canvas.game.player;
    player.main.vx = 4;
    player.main.to_x = 144;
    apply(&mut client, &mut canvas, &off);
    let player = &canvas.game.player;
    assert!(player.pos_trans_road.is_empty());
    assert_eq!((player.main.vx, player.main.to_x), (0, 96));
    apply(&mut client, &mut canvas, &on);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 2]);
    assert!(client.update(&mut canvas));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    assert!(sent.try_recv().is_err());
}

#[test]
fn clearing_the_saved_spot_stops_its_active_route() {
    let (mut canvas, mut client, _sent, commands, _) = scene();
    client.launch.farm.options.insert("saved_position".into(), "Làng Sói Trắng | 384:120".into());
    client.launch.farm.options.insert("saved_map_id".into(), 1.into());
    assert!(client.update(&mut canvas));
    assert!(!canvas.game.player.pos_trans_road.is_empty());

    let mut cleared = client.launch.farm.clone();
    cleared.options.remove("saved_position");
    cleared.options.remove("saved_map_id");
    commands.send(LenhClient::Apply(Box::new(cleared))).unwrap();
    assert!(client.update(&mut canvas));
    assert!(client.farm_positions.is_empty());
    assert!(canvas.game.player.pos_trans_road.is_empty());
    assert_eq!(canvas.game.managed_farm_anchor, Some((96, 120)));
}

#[test]
fn manual_trip_blocks_internal_live_exits_and_keeps_outdoor_routes() {
    let (mut canvas, mut client, _sent, _commands, now) = scene();
    for name in ["Cửa đông", "Chiến trường", "Đấu Trường", "Khu mua bán", "Map 88"] {
        canvas.load_map.vec_point_change.push(portal(name));
        client.start_manual_trip(&mut canvas, name, now);
        assert!(client.manual_trip.is_none(), "blocked destination {name}");
    }
    canvas.load_map.vec_point_change.push(portal("Cánh Đồng Sói"));
    client.start_manual_trip(&mut canvas, "Cánh Đồng Sói", now);
    assert!(client.update_manual_trip(&mut canvas, false, now));
    assert!(!canvas.game.player.pos_trans_road.is_empty());
}

#[test]
fn in_place_revival_uses_the_item_menu_at_one_second_or_gold_at_ten_for_pk() {
    use crate::game_objects::main_object::{CAT_MONSTER, CAT_PLAYER};
    use crate::model::item::VatPham;

    for killed_by_pk in [false, true] {
        let (mut canvas, mut client, sent, _commands, now) = scene();
        client.launch.farm.options.insert("revive_mode".into(), 2.into());
        client.launch.farm.options.insert("revive_delay".into(), 1.into());
        canvas.game.inven.inventory.push(VatPham {
            item_name: "Hồi sinh tại chỗ (Khóa)".into(), item_category: 4, num_potion: 1,
            ..VatPham::default()
        });
        let killer = 818;
        let actor = DoiTuongGame::new_player(i32::from(killer), CAT_PLAYER, "Đồ sát", 96, 120);
        canvas.game.vec_players.push(actor);
        let mut set_pk = GoiTin::new_out(42);
        set_pk.write_short(killer);
        set_pk.write_byte(0);
        canvas.handle_server_message(set_pk);
        let mut death = GoiTin::new_out(41);
        death.write_short(canvas.game.player.main.id as i16);
        death.write_short(killer);
        death.write_short(19);
        death.write_byte(if killed_by_pk { CAT_PLAYER } else { CAT_MONSTER });
        canvas.handle_server_message(death);
        assert_eq!(canvas.local_death_by_pk, killed_by_pk);
        client.update_farm_actions(&mut canvas, true, now);

        let delay = Duration::from_secs(if killed_by_pk { 10 } else { 1 });
        client.update_farm_actions(&mut canvas, true, now + delay - Duration::from_millis(1));
        assert!(sent.try_recv().is_err());
        client.update_farm_actions(&mut canvas, true, now + delay);
        let request = sent.try_recv().unwrap();
        let expected = if killed_by_pk { (31, vec![1]) } else { (-30, vec![255, 205, 0, 0]) };
        assert_eq!((request.command, request.data), expected);

        menu(&mut canvas, -51, 7, &["Dùng vật phẩm hồi sinh", "Hồi sinh bằng vàng", "Hồi sinh bằng ngọc"]);
        client.update_farm_actions(&mut canvas, true, now + delay + Duration::from_millis(10));
        let selection = sent.try_recv().unwrap();
        assert_eq!((selection.command, selection.data), (-30, vec![255, 205, 7, u8::from(killed_by_pk)]));

        let confirm = |text| {
            let mut packet = GoiTin::new_out(-32);
            packet.write_short(65);
            packet.write_byte(0);
            packet.write_utf(text);
            packet
        };
        canvas.handle_server_message(confirm("Bạn có muốn hồi sinh bằng ngọc không?"));
        client.update_farm_actions(&mut canvas, true, now + delay + Duration::from_millis(20));
        assert!(sent.try_recv().is_err());
        let text = if killed_by_pk { "Bạn có muốn hồi sinh bằng vàng không?" }
            else { "Bạn có muốn hồi sinh tại chỗ không?" };
        canvas.handle_server_message(confirm(text));
        client.update_farm_actions(&mut canvas, true, now + delay + Duration::from_millis(30));
        let response = sent.try_recv().unwrap();
        assert_eq!((response.command, response.data), (-32, vec![0, 65, 0, 1]));
        canvas.handle_server_message(confirm(text));
        client.update_farm_actions(&mut canvas, true, now + delay + Duration::from_secs(1));
        assert!(sent.try_recv().is_err(), "send each revival step once");
    }
}

#[test]
fn trade_revival_goes_home_immediately_and_waits_for_gems() {
    for (mode, delay, kind) in [
        (managed::HoiSinhBuon::Home, 0, 0),
        (managed::HoiSinhBuon::Gems, 7, 1),
    ] {
        let (mut canvas, mut client, sent, _, now) = scene();
        canvas.game.player.main.action = AC_DIE;
        canvas.local_death_by_pk = true;
        let options = &mut client.launch.farm.options;
        options.insert(managed::TRADE_REVIVE_MODE.into(), (mode as u8).into());
        options.insert("trade_revive_seconds".into(), 23.into());
        options.insert("trade_revive_home_seconds".into(), 5.into());
        options.insert(managed::HoiSinhBuon::Gems.seconds_key().unwrap().into(), 7.into());
        let deadline = now + Duration::from_secs(delay);
        client.update_farm_actions(&mut canvas, true, now);
        assert!(sent.try_recv().is_err(), "Buôn is disabled");
        client.launch.farm.options.insert(managed::TRADE_ENABLED.into(), true.into());

        if kind == 1 {
            client.update_farm_actions(&mut canvas, true, deadline - Duration::from_millis(1));
            assert!(sent.try_recv().is_err(), "gem revival waits for its configured delay");
            canvas.game.player.gold = 0;
            client.update_farm_actions(&mut canvas, true, deadline);
            assert!(sent.try_recv().is_err());
            canvas.game.player.gold = 10;
        }
        client.update_farm_actions(&mut canvas, true, deadline);
        let request = sent.try_recv().unwrap();
        assert_eq!((request.command, request.data), (31, vec![kind]));
        client.update_farm_actions(&mut canvas, true, deadline);
        assert!(sent.try_recv().is_err(), "send the request once per death");
        if kind == 0 { continue; }

        let native_options = ["Dùng vật phẩm hồi sinh", "Hồi sinh bằng vàng", "Hồi sinh bằng ngọc"];
        menu(&mut canvas, -52, 7, &native_options);
        client.update_farm_actions(&mut canvas, true, deadline);
        assert!(sent.try_recv().is_err());
        menu(&mut canvas, -51, 7, &native_options);
        client.update_farm_actions(&mut canvas, true, deadline);
        let selection = sent.try_recv().unwrap();
        assert_eq!((selection.command, selection.data), (-30, vec![255, 205, 7, 2]));

        for (question, expected) in [
            ("Bạn có muốn hồi sinh tại chỗ mất 100 vàng?", false),
            ("Bạn có muốn hồi sinh tại chỗ không?", false),
            ("Bạn có muốn hồi sinh tại chỗ mất 5 ngọc?", true),
            ("Bạn có muốn hồi sinh tại chỗ mất 5 ngọc?", false),
        ] {
            let mut packet = GoiTin::new_out(-32);
            packet.write_short(65);
            packet.write_byte(0);
            packet.write_utf(question);
            canvas.handle_server_message(packet);
            client.update_farm_actions(&mut canvas, true, deadline);
            if expected {
                let response = sent.try_recv().unwrap();
                assert_eq!((response.command, response.data), (-32, vec![0, 65, 0, 1]));
            } else {
                assert!(sent.try_recv().is_err());
            }
        }
    }
}

#[test]
fn trade_revival_uses_the_native_item_menu_after_its_own_delay() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _, now) = scene();
    canvas.game.player.main.action = AC_DIE;
    canvas.local_death_by_pk = true;
    let mode = managed::HoiSinhBuon::Item;
    let options = &mut client.launch.farm.options;
    options.insert(managed::TRADE_ENABLED.into(), true.into());
    options.insert(managed::TRADE_REVIVE_MODE.into(), (mode as u8).into());
    options.insert(mode.seconds_key().unwrap().into(), 3.into());

    let deadline = now + Duration::from_secs(3);
    client.update_farm_actions(&mut canvas, true, now);
    client.update_farm_actions(&mut canvas, true, deadline);
    assert!(sent.try_recv().is_err());
    assert!(client.farm_notice.contains("thiếu vật phẩm Hồi sinh tại chỗ"));

    canvas.game.inven.inventory.push(VatPham {
        item_name: "Hồi sinh tại chỗ (Khóa)".into(), item_category: 4, num_potion: 1,
        ..VatPham::default()
    });
    client.update_farm_actions(&mut canvas, true, deadline - Duration::from_millis(1));
    assert!(sent.try_recv().is_err());
    client.update_farm_actions(&mut canvas, true, deadline);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (-30, vec![255, 205, 0, 0]));

    let native_options = ["Hồi sinh bằng ngọc", "Dùng vật phẩm hồi sinh", "Hồi sinh bằng vàng"];
    menu(&mut canvas, -51, 7, &native_options);
    client.update_farm_actions(&mut canvas, true, deadline);
    let selection = sent.try_recv().unwrap();
    assert_eq!((selection.command, selection.data), (-30, vec![255, 205, 7, 1]));

    for (question, expected) in [
        ("Bạn có muốn hồi sinh bằng ngọc không?", false),
        ("Bạn có muốn hồi sinh bằng vàng không?", false),
        ("Bạn có muốn hồi sinh bằng vật phẩm không?", true),
        ("Bạn có muốn hồi sinh bằng vật phẩm không?", false),
    ] {
        let mut packet = GoiTin::new_out(-32);
        packet.write_short(65);
        packet.write_byte(0);
        packet.write_utf(question);
        canvas.handle_server_message(packet);
        client.update_farm_actions(&mut canvas, true, deadline);
        if expected {
            let response = sent.try_recv().unwrap();
            assert_eq!((response.command, response.data), (-32, vec![0, 65, 0, 1]));
        } else {
            assert!(sent.try_recv().is_err());
        }
    }
}

#[test]
fn trade_revival_off_does_not_delegate_to_farm() {
    let (mut canvas, mut client, sent, _, now) = scene();
    canvas.game.player.main.action = AC_DIE;
    let options = &mut client.launch.farm.options;
    options.insert(managed::TRADE_ENABLED.into(), true.into());
    options.insert("revive_mode".into(), 1.into());
    client.update_farm_actions(&mut canvas, true, now);
    let later = now + Duration::from_secs(60);
    client.update_farm_actions(&mut canvas, true, later);
    assert!(sent.try_recv().is_err());
    assert_eq!(client.farm_notice, "Buôn · hồi sinh đang tắt");

    client.launch.farm.options.insert(managed::TRADE_ENABLED.into(), false.into());
    client.update_farm_actions(&mut canvas, true, later);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (31, vec![0]));
}

#[test]
fn farm_start_trade_route_skips_the_reserved_area_and_reports_ties() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "43-43|25|4|41:10");
    client.launch.farm.options.insert("zone".into(), true.into());
    canvas.load_map.id_map = 25;
    let actor = &mut canvas.game.player.main;
    actor.lv = 43;
    (actor.x, actor.y) = (984, 240);

    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    assert!(client.farm_notice.contains("đang kiểm tra khu ít người"));
    let mut list = GoiTin::new_out(54);
    list.write_byte(6);
    for status in [2, 0, 2, 2, 2, 0] {
        list.write_byte(status);
        list.write_byte(0);
    }
    canvas.handle_server_message(list);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(20));
    assert!(sent.try_recv().is_err());
    assert!(client.farm_notice.contains("đã kiểm tra 6 khu, giữ khu 1"));

    client.reset_farm_area(&mut canvas, now + Duration::from_millis(30));
    canvas.farm_area_reply = Some(vec![2, 0, 1, 2, 2, 0]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(40));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![2]));
    assert!(client.farm_notice.contains("đang chuyển khu 3"));
}

fn add_travel_stone(canvas: &mut KhungGame, x: i16, y: i16) {
    let mut stone = DoiTuongGame::new_npc("Đá dịch chuyển".into(), "".into(), -21, -21, x, y, 1);
    stone.is_npc_server = true;
    stone.is_person = 0;
    canvas.game.vec_players.push(stone);
}

const DISCIPLE_CLOCK: i64 = 12 * 3_600_000;

fn setup_disciple(client: &mut ClientTuDong, canvas: &mut KhungGame) {
    client.launch.farm.options.insert(managed::FARM_DISCIPLE.into(), true.into());
    canvas.load_map.name_map = "Làng Sói Trắng".into();
    canvas.game.vec_players.push(DoiTuongGame {
        id: -14,
        name: "Mrs. Oda".into(),
        type_object: crate::game_objects::main_object::CAT_NPC,
        x: 105,
        y: 120,
        ..Default::default()
    });
    local_player(canvas, "fixture", 88);
}

fn disciple_farm_tick(client: &mut ClientTuDong, canvas: &mut KhungGame, now: Instant, clock: i64) {
    client.sync_farm_actor(canvas, now);
    client.farm_disciple.sync(canvas, client.launch.farm.farms_as_disciple(), false, now, clock);
    client.update_farm_actions(canvas, false, now);
}

#[test]
fn farm_disciple_awaits_fresh_role_and_uses_stone_for_the_disciple_level() {
    let (mut canvas, mut client, sent, _, now) = scene();
    setup_disciple(&mut client, &mut canvas);
    level_route(&mut client, "43-43|25|4|7:8\n88-88|1|4|4:5");
    canvas.load_map.vec_point_change.push(portal("Cánh Đồng Sói"));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (23, vec![242]));

    canvas.handle_server_message(doubar_menu(-15, 9, "NPC khác", &["Luyện đệ tử"]));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    assert!(canvas.menu2.is_show_menu);
    assert!(sent.try_recv().is_err());
    canvas.handle_server_message(doubar_menu(-14, 9, "Mrs Oda", &["Vật phẩm", "Luyện đệ tử"]));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    expect_menu(&sent, -14, 9, 1);

    add_travel_stone(&mut canvas, 120, 120);
    assert!(canvas.farm_stone.approach(
        &mut canvas.game, &canvas.load_map, &canvas.session, vec!["đích cũ".into()], now,
    ).is_some());
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(&mut canvas, -21, 4, &["Không có đường"]);
    assert!(canvas.farm_stone.attempted_any());
    canvas.game.player.pos_trans_road.push((8, 5));
    local_player(&mut canvas, "fixture", 88);
    let change_at = now + Duration::from_secs(2);
    disciple_farm_tick(&mut client, &mut canvas, change_at, DISCIPLE_CLOCK);
    assert!(client.farm_notice.contains("chờ máy chủ đổi vai"));
    assert!(canvas.farm_stone.attempted_any());
    assert!(!canvas.game.player.pos_trans_road.is_empty());
    assert!(sent.try_recv().is_err());

    local_player(&mut canvas, "fixture_ĐT", 43);
    assert!(canvas.game.player.pos_trans_road.is_empty());
    assert!(!canvas.farm_stone.attempted_any());
    let stone = canvas.game.vec_players.pop().unwrap();
    disciple_farm_tick(&mut client, &mut canvas, change_at, DISCIPLE_CLOCK);
    assert!(client.farm_notice.contains("chờ nhân vật ổn định"));
    let travel_at = change_at + Duration::from_secs(1);
    disciple_farm_tick(&mut client, &mut canvas, travel_at, DISCIPLE_CLOCK);
    assert!(client.farm_notice.contains("chờ Đá dịch chuyển"));
    assert!(canvas.game.player.pos_trans_road.is_empty());
    canvas.game.vec_players.push(stone);
    disciple_farm_tick(&mut client, &mut canvas, travel_at + Duration::from_millis(500), DISCIPLE_CLOCK);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (23, vec![235]));
    menu(&mut canvas, -21, 4, &["Làng Sói Trắng", "Rừng Chết"]);
    expect_menu(&sent, -21, 4, 1);

    let mut confirm = GoiTin::new_out(-32);
    confirm.write_short(25);
    confirm.write_byte(1);
    confirm.write_utf("Bạn có muốn dịch chuyển đến Rừng Chết không?");
    canvas.handle_server_message(confirm);
    let reply = sent.try_recv().unwrap();
    assert_eq!((reply.command, reply.data), (-32, vec![0, 25, 1, 1]));
    let target = client.farm_route_target.as_ref().unwrap().spot.as_ref().unwrap();
    assert_eq!((target.map_id, target.x, target.y), (Some(25), 7 * W_TILE, 8 * W_TILE));
}

#[test]
fn farm_disciple_falls_back_and_rechecks_after_native_ticket_and_natural_return() {
    use crate::model::item::VatPham;
    use crate::screen::tab_screen::ThaoTacTab;

    let (mut canvas, mut client, sent, _, now) = scene();
    setup_disciple(&mut client, &mut canvas);
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    canvas.handle_server_message(doubar_menu(-14, 9, "Mrs Oda", &["Luyện đệ tử"]));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    expect_menu(&sent, -14, 9, 0);

    let quota = "Bạn đã hết thời gian luyện đệ tử.";
    canvas.start_ok_dialog(quota);
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    assert!(canvas.current_dialog.is_some(), "only a fresh server notice belongs to the request");
    canvas.handle_server_message(doubar_menu(-14, 9, quota, &[]));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    assert!(canvas.current_dialog.is_none());
    assert!(client.move_notice.as_ref().unwrap().0.contains("Hết thời gian luyện đệ tử"));
    let later = now + Duration::from_secs(20);
    disciple_farm_tick(&mut client, &mut canvas, later, DISCIPLE_CLOCK);
    assert!(canvas.game.managed_farm_anchor.is_some());
    assert!(sent.try_recv().is_err());

    canvas.game.inven.inventory.push(VatPham {
        id: 141, item_category: 4, type_potion: 2, num_potion: 1,
        item_name: "Vé luyện đệ tử [Khóa]".into(),
        ..Default::default()
    });
    canvas.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx: 0 }, Some(&canvas.session), &mut false);
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (32, vec![0, 141]));
    disciple_farm_tick(&mut client, &mut canvas, later, DISCIPLE_CLOCK);
    assert!(sent.try_recv().is_err());
    let retry = later + Duration::from_secs(2);
    disciple_farm_tick(&mut client, &mut canvas, retry, DISCIPLE_CLOCK);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    local_player(&mut canvas, "fixture_dt", 43);
    disciple_farm_tick(&mut client, &mut canvas, retry, DISCIPLE_CLOCK);
    local_player(&mut canvas, "fixture", 88);
    disciple_farm_tick(&mut client, &mut canvas, retry + Duration::from_secs(2), DISCIPLE_CLOCK);
    let request = sent.try_recv().unwrap();
    assert_eq!((request.command, request.data), (23, vec![242]));
}

#[test]
fn farm_disciple_role_timeout_retries_only_on_a_new_vietnam_day() {
    let (mut canvas, mut client, sent, _, now) = scene();
    setup_disciple(&mut client, &mut canvas);
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    canvas.handle_server_message(doubar_menu(-14, 9, "Mrs Oda", &["Luyện đệ tử"]));
    disciple_farm_tick(&mut client, &mut canvas, now, DISCIPLE_CLOCK);
    expect_menu(&sent, -14, 9, 0);
    let timeout = now + Duration::from_secs(31);
    disciple_farm_tick(&mut client, &mut canvas, timeout, DISCIPLE_CLOCK);
    disciple_farm_tick(&mut client, &mut canvas, timeout + Duration::from_secs(1), DISCIPLE_CLOCK);
    assert!(sent.try_recv().is_err());
    disciple_farm_tick(&mut client, &mut canvas, timeout + Duration::from_secs(2), DISCIPLE_CLOCK + 5 * 3_600_000);
    assert_eq!(sent.try_recv().unwrap().command, 23);
}

#[test]
fn farm_start_approaches_the_stone_and_picks_the_exact_farm_map() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "43-43|25|4|41:10");
    canvas.game.player.main.lv = 43;
    add_travel_stone(&mut canvas, 288, 120);
    canvas.load_map.map_type[5 * 50 + 12] = T_MAP_STAND;
    canvas.load_map.vec_point_change.push(portal("Cánh Đồng Sói"));

    client.update_farm_actions(&mut canvas, false, now);
    assert!(client.farm_notice.contains("đang tới Đá dịch chuyển"));
    assert!(sent.try_recv().is_err());
    for _ in 0..120 {
        canvas.game.player.update(&canvas.load_map, &canvas.world_imgs.mount_templates, None);
    }
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(2));
    let request = sent.try_recv().expect("stone NPC request");
    assert_eq!((request.command, request.data), (23, vec![(-21i8) as u8]));

    menu(&mut canvas, -21, 3, &["Dịch chuyển", "Xem thông tin"]);
    expect_menu(&sent, -21, 3, 0);
    menu(&mut canvas, -21, 4, &["Hang Sói Quỷ", "Dịch chuyển đến Rừng Chết (cấp 43)"]);
    expect_menu(&sent, -21, 4, 1);
    assert!(!canvas.menu2.is_show_menu);

    let mut confirm = GoiTin::new_out(-32);
    confirm.write_short(25);
    confirm.write_byte(1);
    confirm.write_utf("Bạn có muốn dịch chuyển đến Rừng Chết không?");
    canvas.handle_server_message(confirm);
    let reply = sent.try_recv().unwrap();
    assert_eq!((reply.command, reply.data), (-32, vec![0, 25, 1, 1]));
}

#[test]
fn farm_start_tries_the_second_stone_when_the_first_has_no_usable_destination() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    canvas.load_map.id_map = 33;
    canvas.load_map.name_map = "Thành Phố Kho Báu".into();
    level_route(&mut client, "43-43|25|4|41:10");
    canvas.game.player.main.lv = 43;
    add_travel_stone(&mut canvas, 105, 120);
    let mut second = DoiTuongGame::new_npc(
        "Đá dịch chuyển cao cấp".into(), "".into(), -32, -22, 148, 120, 1,
    );
    second.is_npc_server = true;
    second.is_person = 0;
    canvas.game.vec_players.push(second);

    client.update_farm_actions(&mut canvas, false, now);
    let request = sent.try_recv().expect("nearest stone");
    assert_eq!((request.command, request.data), (23, vec![(-21i8) as u8]));
    menu(&mut canvas, -21, 0, &["Thung lũng Tuần Lộc"]);
    assert!(sent.try_recv().is_err());
    assert!(!canvas.menu2.is_show_menu);

    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(2));
    let request = sent.try_recv().expect("second stone");
    assert_eq!((request.command, request.data), (23, vec![(-22i8) as u8]));
    menu(&mut canvas, -32, 4, &["Danh sách bản đồ"]);
    expect_menu(&sent, -32, 4, 0);
    menu(&mut canvas, -32, 5, &["Rừng Chết", "Đấu Trường"]);
    expect_menu(&sent, -32, 5, 0);
    assert!(!canvas.menu2.is_show_menu);
}

#[test]
fn farm_leaves_the_port_for_the_saved_spot_after_the_boat_lands() {
    for gate_is_walkable in [true, false] {
        let (mut canvas, mut client, sent, _, now) = scene();
        level_route(&mut client, "98-99|64|7|15:6");
        canvas.game.player.main.lv = 99;
        canvas.load_map.id_map = 19;
        canvas.handle_ship_status(0, 30);
        assert!(canvas.current_screen == LoaiManHinh::Sailing);

        let mut arrival = GoiTin::new_out(12);
        arrival.write_short(67);
        arrival.write_short(4);
        arrival.write_short(5);
        arrival.write_short(0);
        arrival.write_utf("Thành phố cảng");
        arrival.write_short(0);
        arrival.write_byte(-1);
        arrival.write_short(0);
        arrival.write_byte(1);
        arrival.write_short(240);
        arrival.write_short(120);
        arrival.write_utf("Khu bờ tây");
        canvas.handle_server_message(arrival);
        assert!(canvas.ship_landing);
        assert!(canvas.current_screen == LoaiManHinh::Game);
        sent.try_iter().for_each(drop);

        add_travel_stone(&mut canvas, 105, 120);
        if !gate_is_walkable {
            canvas.load_map.map_type[5 * 50 + 10] = T_MAP_STAND;
        }
        client.update_farm_actions(&mut canvas, false, now);
        if gate_is_walkable {
            assert!(client.farm_notice.contains("đang tới cổng khu bờ tây"));
            assert_eq!((canvas.game.player.x_stop_move, canvas.game.player.y_stop_move), (240, 120));
            assert!(sent.try_recv().is_err(), "continue through the gate without asking the stone");
        } else {
            assert_eq!(sent.try_recv().unwrap().command, 23, "fall back to the stone when the gate is blocked");
        }
    }
}

#[test]
fn farm_start_walks_through_a_gate_when_the_stone_lacks_a_destination() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    level_route(&mut client, "43-43|25|4|41:10");
    canvas.game.player.main.lv = 43;
    add_travel_stone(&mut canvas, 120, 120);
    canvas.load_map.vec_point_change.push(portal("Cánh Đồng Sói"));

    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().command, 23);
    menu(&mut canvas, -21, 0, &["Thung lũng Tuần Lộc"]);
    assert!(!canvas.menu2.is_show_menu);
    assert!(sent.try_recv().is_err());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(2));
    assert!(client.farm_notice.contains("đang tới cổng cánh đồng sói"));
    assert!(!canvas.game.player.pos_trans_road.is_empty());
}

pub(super) fn reply_with_area_statuses(canvas: &mut KhungGame, statuses: &[i8]) {
    let mut list = GoiTin::new_out(54);
    list.write_byte(statuses.len() as i8);
    for &status in statuses {
        list.write_byte(status);
        list.write_byte(0);
    }
    canvas.handle_server_message(list);
}

#[test]
fn farm_start_avoids_configured_areas_even_when_the_current_area_is_quieter() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client.launch.farm.options.insert("zone".into(), true.into());
    client.launch.farm.options.insert("zone_avoid".into(), "1; 2, 3  6".into());
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[0, 0, 0, 2, 1, 0]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(30));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![4]));
}

#[test]
fn farm_start_custom_area_honors_the_avoid_list() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    for (key, value) in [("zone", true.into()), ("zone_choice", 2.into()), ("zone_fixed", 4.into())] {
        client.launch.farm.options.insert(key.into(), value);
    }
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 0, 2]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(30));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![3]));
    assert!(!client.zone_access.active());

    client.launch.farm.options.insert("zone_avoid".into(), "4".into());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(60));
    assert!(sent.try_recv().is_err());
    assert!(client.farm_notice.contains("bỏ qua khu 4"));
}

pub(super) fn confirm_farm_area(canvas: &mut KhungGame, area: i8) {
    let mut change = GoiTin::new_out(51);
    change.write_byte(area);
    change.write_short(4);
    change.write_short(5);
    canvas.handle_server_message(change);
    canvas.current_screen = LoaiManHinh::Game;
}

#[test]
fn farm_start_returns_to_the_custom_area_after_the_last_zone_two_visit() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    for (key, value) in [
        ("zone", true.into()),
        ("zone_choice", 2.into()),
        ("zone2", 1.into()),
        ("zone2_count", 1.into()),
        ("zone_fixed", 4.into()),
    ] {
        client.launch.farm.options.insert(key.into(), value);
    }
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 0, 2]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(20));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![AREA_TWO as u8]));
    menu(&mut canvas, -10, 3, &["Dùng Ngọc", "Dùng vé Tyche"]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(40));
    expect_menu(&sent, -10, 3, 1);
    assert_eq!(client.zone_access.entered, 0);

    confirm_farm_area(&mut canvas, AREA_TWO);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(60));
    assert_eq!(client.zone_access.entered, 1);
    assert!(sent.try_recv().is_err(), "finish the final paid visit before switching");
    assert!(!canvas.game.managed_route_pending);

    confirm_farm_area(&mut canvas, 0);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(80));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 0, 2]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(100));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![3]));
    assert!(client.farm_notice.contains("hết lượt Khu 2"));

    confirm_farm_area(&mut canvas, 3);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(120));
    assert!(sent.try_recv().is_err());
    assert!(!canvas.game.managed_route_pending);
    assert_eq!(client.zone_access.entered, 1);
}

#[test]
fn farm_start_after_zone_two_uses_the_saved_area_only_when_switching_is_enabled() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    for (key, value) in [
        ("zone", false.into()),
        ("zone_choice", 1.into()),
        ("zone2", 2.into()),
        ("zone_fixed", 4.into()),
        ("saved_position", "Làng Sói Trắng|3|96:120".into()),
    ] {
        client.launch.farm.options.insert(key.into(), value);
    }
    client.farm_positions = farm_positions(&client.launch.farm);
    client.zone_access.entered = 1;
    client.update_farm_actions(&mut canvas, false, now);
    assert!(sent.try_recv().is_err());
    assert_eq!(canvas.game.managed_farm_anchor, Some((96, 120)));
    assert!(!canvas.game.managed_route_pending);

    client.launch.farm.options.insert("zone".into(), true.into());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(20));
    assert_eq!(sent.try_recv().unwrap().command, 54);
    reply_with_area_statuses(&mut canvas, &[2, 0, 2, 0, 0]);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(40));
    let change = sent.try_recv().unwrap();
    assert_eq!((change.command, change.data), (51, vec![2]));

    confirm_farm_area(&mut canvas, 2);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_millis(60));
    assert!(sent.try_recv().is_err());
    assert_eq!(canvas.game.managed_farm_anchor, Some((96, 120)));
}

#[test]
fn farm_start_exhausted_zone_two_is_skipped_when_selected_as_the_custom_area() {
    let (mut canvas, mut client, sent, _commands, now) = scene();
    client.launch.farm.options.insert("zone".into(), true.into());
    client.launch.farm.options.insert("zone_choice".into(), 2.into());
    client.launch.farm.options.insert("zone2".into(), 2.into());
    client.launch.farm.options.insert("zone_fixed".into(), 2.into());
    client.zone_access.entered = 1;
    client.update_farm_actions(&mut canvas, false, now);
    assert!(sent.try_recv().is_err());
    assert!(client.farm_notice.contains("bỏ qua khu 2"));
}

#[test]
fn farm_start_pet_feeds_only_selected_lock_group_and_candy() {
    use crate::model::item::{MauThuocTinh, ChiTietThuocTinh, VatPham, ChiSoPet};

    let (mut canvas, mut client, sent, _commands, now) = scene();
    let inventory = &mut canvas.game.inven;
    inventory.equip_player.clear();
    inventory.equip_player.insert(14, VatPham {
        id: 301, item_category: 9, type_only_item: 14,
        pet_stats: Some(ChiSoPet {
            age_hours: 0, experience: 0, food: 20, food_max: 100,
            groups: [0; 4], group_max: 100, sprite_id: 0, sprite_rows: 1,
        }),
        ..VatPham::default()
    });
    inventory.attr_meta = ["+ Sức mạnh", "Tinh thần"].into_iter()
        .map(|name| MauThuocTinh { name: name.into(), ..MauThuocTinh::default() }).collect();
    let equipment = |id, lock, group| VatPham {
        id, item_category: 3, type_only_item: 3, is_lock: lock, color_name_item: 1,
        minfo: vec![ChiTietThuocTinh::new(group, 10)], ..VatPham::default()
    };
    let consumable = |id, name: &str| VatPham {
        id, item_name: name.into(), item_category: 4, num_potion: 1, ..VatPham::default()
    };
    inventory.inventory = vec![
        equipment(11, 0, 0), equipment(12, 1, 1), equipment(13, 1, 0),
        consumable(14, "Kẹo sữa"), consumable(15, "Kẹo bạc hà"), consumable(16, "Bình HP"),
    ];
    for (key, value) in [
        ("pet", true.into()), ("pet_lock", 1.into()), ("pet_blue", true.into()),
        ("pet_str", true.into()), ("pet_mint", true.into()),
    ] {
        client.launch.farm.options.insert(key.into(), value);
    }

    client.update_farm_actions(&mut canvas, false, now);
    let feed = sent.try_recv().unwrap();
    assert_eq!((feed.command, feed.data), (45, vec![1, 45, 0, 13, 3, 1]));
    canvas.game.inven.inventory.retain(|item| item.item_category != 3);
    canvas.game.inven.equip_player.get_mut(&14).unwrap().pet_stats.as_mut().unwrap().food = 25;
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(6));
    assert!(sent.try_recv().is_err(), "unlocked candy is excluded in locked-only mode");

    client.launch.farm.options.insert("pet_lock".into(), 0.into());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(7));
    let feed = sent.try_recv().unwrap();
    assert_eq!((feed.command, feed.data), (45, vec![1, 45, 0, 15, 4, 1]));

    let result = "+20 điểm cho ăn, +7";
    let mut notice = GoiTin::new_out(37);
    notice.write_utf(result);
    notice.write_utf("");
    notice.write_byte(0);
    canvas.handle_server_message(notice.clone());
    assert_eq!(canvas.current_dialog.as_ref().unwrap().message(), result);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(8));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_recv().is_err(), "wait for the pet stats after the candy receipt");

    canvas.game.inven.equip_player.get_mut(&14).unwrap().pet_stats.as_mut().unwrap().food = 45;
    canvas.game.inven.inventory.retain(|item| item.id != 15);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(9));
    canvas.handle_server_message(notice);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(10));
    assert!(canvas.current_dialog.is_some(), "leave the receipt alone without a pending auto feed");
    assert!(sent.try_recv().is_err());
}

#[test]
fn pet_checks_the_threshold_and_stops_feeding_after_rejection() {
    use crate::model::item::{VatPham, ChiSoPet};
    use crate::screen::tab_screen::TAB_INVEN;

    let (mut canvas, mut client, sent, _, now) = scene();
    canvas.game.tab_screen.open_hero_tabs(TAB_INVEN);
    canvas.game.inven.equip_player.insert(14, VatPham {
        id: 301, item_category: 9, type_only_item: 14,
        pet_stats: Some(ChiSoPet {
            food: 90, food_max: 100, age_hours: 0, experience: 0,
            groups: [0; 4], group_max: 100, sprite_id: 0, sprite_rows: 1,
        }),
        ..Default::default()
    });
    add_pet_food(&mut canvas, 30, 1);
    add_pet_food(&mut canvas, 31, 0);
    for key in ["pet", "pet_blue", "pet_str", "pet_spi", "pet_vit", "pet_dex"] {
        client.launch.farm.options.insert(key.into(), true.into());
    }
    client.launch.farm.options.insert("pet_threshold".into(), 4.into());
    client.update_farm_actions(&mut canvas, false, now);
    assert_eq!(sent.try_recv().unwrap().data, [1, 45, 0, 31, 3, 1]);

    canvas.start_ok_dialog("Thông báo khác");
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(1));
    assert!(canvas.current_dialog.is_some());
    canvas.start_ok_dialog("+5 điểm cho ăn, +1 điểm vào nhóm Khéo léo, +1.100 xp.");
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(2));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_recv().is_err(), "wait for server growth");

    canvas.game.inven.equip_player.get_mut(&14).unwrap().pet_stats.as_mut().unwrap().food = 95;
    canvas.game.inven.inventory.retain(|item| item.id != 31);
    add_pet_food(&mut canvas, 32, 0);
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(3));
    assert!(sent.try_recv().is_err(), "pet is above the feeding threshold");

    canvas.game.inven.equip_player.get_mut(&14).unwrap().pet_stats.as_mut().unwrap().food = 90;
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(4));
    assert_eq!(sent.try_recv().unwrap().data, [1, 45, 0, 32, 3, 1]);
    assert!(canvas.game.tab_screen.is_show);

    add_pet_food(&mut canvas, 33, 0);
    canvas.start_ok_dialog("Không thể cho ăn");
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(5));
    assert!(canvas.current_dialog.is_none());
    assert!(sent.try_recv().is_err());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(70));
    assert!(sent.try_recv().is_err(), "a refused pet does not receive a different item");

    let pet = canvas.game.inven.equip_player.get_mut(&14).unwrap();
    pet.item_name = "Pet khác".into();
    pet.id = 302;
    pet.pet_stats.as_mut().unwrap().food = 100;
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(71));
    assert!(sent.try_recv().is_err(), "never feed a full pet");

    canvas.game.inven.equip_player.get_mut(&14).unwrap().pet_stats.as_mut().unwrap().food = 90;
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(72));
    assert_eq!(sent.try_recv().unwrap().data, [1, 46, 0, 32, 3, 1]);
}

fn add_pet_food(canvas: &mut KhungGame, id: i32, tier: i8) {
    canvas.game.inven.inventory.push(crate::model::item::VatPham {
        id, tier, item_category: 3, color_name_item: 1, type_only_item: 3, ..Default::default()
    });
}

#[cfg(windows)]
#[test]
fn attendance_uses_one_return_scroll_then_captures_the_own_rank_from_the_server_list() {
    let (mut canvas, mut client, sent, _, now) = scene();
    canvas.game.player.main.id = 9914;
    canvas.game.player.main.name = "NickDiemDanh".into();
    canvas.enter_game_with_character(9914);
    canvas.current_screen = LoaiManHinh::Game;
    sent.try_iter().for_each(drop);
    canvas.load_map.id_map = 10;
    canvas.game.is_map_lang = false;
    canvas.game.inven.inventory.push(crate::model::item::VatPham {
        id: 142, item_category: 4, num_potion: 2, ..Default::default()
    });
    client.launch.farm.options.insert("daily_enabled".into(), true.into());
    assert!(client.update_attendance(&mut canvas, now));
    let scroll = sent.try_recv().unwrap();
    assert_eq!(scroll.command, 32);
    assert_eq!(scroll.reader().read_short(), Some(142));
    assert!(client.update_attendance(&mut canvas, now + Duration::from_secs(2)));
    assert!(sent.try_recv().is_err());
    canvas.load_map.id_map = 33;
    let now = now + Duration::from_secs(3);
    assert!(client.update_attendance(&mut canvas, now));
    let attendance = sent.try_recv().unwrap();
    assert_eq!(attendance.command, -30);
    assert_eq!(attendance.data, GoiLenhGame::build_dynamic_menu(-32, 0, 6).data);

    let mut result = GoiTin::new_out(56);
    result.write_byte(6);
    result.write_utf("Danh sách thi đấu");
    result.write_byte(0);
    result.write_int(0);
    result.write_byte(1);
    result.write_utf("NickDiemDanh");
    for _ in 0..3 { result.write_byte(0); }
    result.write_short(60);
    result.write_byte(0);
    result.write_byte(1);
    result.write_utf("");
    result.write_short(-1);
    canvas.handle_server_message(result);
    assert!(canvas.game.server_list_screen.is_show);
    assert!(!client.attendance.waiting(&mut canvas, now + Duration::from_secs(1)));
    assert!(!canvas.game.server_list_screen.is_show);
    assert!(!client.update_attendance(&mut canvas, now + Duration::from_secs(2)));
    let path = crate::clib::rms::local_rms_dir().join(managed::ATTENDANCE_LOG_FILE);
    let log = std::fs::read_to_string(path).unwrap();
    assert!(log.lines().filter_map(|line| serde_json::from_str::<managed::DongDiemDanh>(line).ok())
        .any(|entry| entry.character == "NickDiemDanh" && entry.rank == Some(1)));
}

#[test]
fn farm_start_mount_uses_the_preset_or_the_saved_custom_name() {
    use crate::model::item::VatPham;

    let (mut canvas, mut client, sent, _commands, now) = scene();
    canvas.game.player.main.id_horse = -1;
    canvas.game.player.main.type_mount = -1;
    canvas.game.inven.inventory = [(62, "Ngựa Nâu"), (64, "Ngựa Trắng [Khóa]")].into_iter()
        .map(|(id, name)| VatPham::new_potion(id, id as i16, name.into(), String::new(), 1, 4, 0, 3, 0, 0, 0))
        .collect();
    client.launch.farm.options.insert("mount".into(), true.into());
    client.launch.farm.options.insert("mount_names".into(), "Ngựa Nâu".into());
    client.update_farm_actions(&mut canvas, false, now);
    let custom = sent.try_recv().unwrap();
    assert_eq!((custom.command, custom.data), (32, vec![0, 62]));

    client.launch.farm.options.insert("mount_kind".into(), 0.into());
    client.update_farm_actions(&mut canvas, false, now + Duration::from_secs(31));
    let preset = sent.try_recv().unwrap();
    assert_eq!((preset.command, preset.data), (32, vec![0, 64]));
}
