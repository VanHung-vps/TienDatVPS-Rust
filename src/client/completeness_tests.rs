use super::*;
use crate::screen::{game_screen::LoaiMenuGame, tab_screen::{TAB_INFO, TAB_QUEST}};

fn canvas(w: i32, h: i32) -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut canvas = KhungGame::new(w, h);
    canvas.load_demo_map();
    let (session, sent) = PhienMang::recording();
    canvas.session = session;
    canvas.game.player.time_stand = 21;
    (canvas, sent)
}

fn screenshot(canvas: &mut KhungGame, name: &str) {
    if let Ok(dir) = std::env::var("KNIGHT_COMPLETENESS_FIX_DIR") {
        let mut frame = DoHoa::new(canvas.w, canvas.h);
        canvas.paint(&mut frame);
        let file = std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, canvas.w as u32, canvas.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        let pixels: Vec<u8> = frame.buffer.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8]).collect();
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    }
}

#[test]
fn long_events_support_keys_wheel_queued_drag_and_last_row_click() {
    use crate::model::social::{LoaiSuKien, SuKienGame};
    use crate::screen::social_screens::ThaoTacSuKien;
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _) = canvas(w, h);
        c.game.social.events = (0..20).map(|i| SuKienGame::new(i, LoaiSuKien::Chat,
            format!("Sự kiện {i}"), format!("Nội dung {i}"))).collect();
        c.game.event_screen.is_show = true;
        for _ in 0..20 { c.game.handle_phase4_key(8, Some(&c.session), &c.fonts, w, h); }
        let list = &mut c.game.event_screen;
        let last = list.y + 26 + 20 * list.h_item - list.scroll_y;
        assert!(last >= list.y + 26 && last + list.h_item <= list.y + list.h - 8);
        assert_eq!(list.handle_click(list.x - 30, last + 5, 20), ThaoTacSuKien::None);
        assert_eq!(list.handle_click(list.x + 35, last + 5, 20), ThaoTacSuKien::SelectEvent(19));
        list.scroll_y = 0;
        let (x, y) = (list.x + 30, list.y + list.h - 30);
        c.pointer_pressed(x, y); c.pointer_dragged(x, y - 100); c.pointer_released(x, y - 100); c.update();
        assert!(c.game.event_screen.scroll_y > 0);
        c.px = x; c.py = y; c.on_scroll(10_000);
        assert!(c.game.event_screen.scroll_y > 300);
        screenshot(&mut c, &format!("events-last-{w}.png"));
        c.game.social.events.truncate(1); c.update();
        assert_eq!((c.game.event_screen.scroll_y, c.game.event_screen.id_select), (0, 1));
    }
}

#[test]
fn friends_members_and_ranking_reveal_last_row_and_keep_modal_input() {
    for kind in [0, 3, 4] {
        let (mut c, _) = canvas(300, 300);
        c.game.social.seed_demo_social();
        let template = c.game.social.friends[0].clone();
        c.game.social.server_list_kind = kind;
        c.game.social.server_list_entries = (0..20).map(|i| { let mut row = template.clone(); row.name = format!("Thành viên {i}"); row }).collect();
        c.game.server_list_screen.is_show = true;
        for _ in 0..19 { c.game.handle_phase4_key(8, Some(&c.session), &c.fonts, 300, 300); }
        let list = &mut c.game.server_list_screen;
        let last = list.y + 26 + 19 * list.h_item - list.scroll_y;
        assert!(last >= list.y + 26 && last + list.h_item <= list.y + list.h - 30);
        list.scroll_y = 0;
        let (x, y) = (list.x + 20, list.y + list.h - 50);
        c.pointer_pressed(x, y); c.pointer_dragged(x, y - 100); c.pointer_released(x, y - 100); c.update();
        assert!(c.game.server_list_screen.scroll_y > 0);
        c.px = x; c.py = y; c.on_scroll(10_000);
        let scroll = c.game.server_list_screen.scroll_y;
        c.game.input_dialog.is_show = true; c.on_scroll(-10_000);
        assert_eq!(c.game.server_list_screen.scroll_y, scroll);
    }
}

#[test]
fn potential_and_skill_points_require_confirmation_and_revalidate_balance() {
    for (w, h) in [(300, 300), (420, 380)] {
        for kind in [0, 1] {
            let (mut c, sent) = canvas(w, h);
            c.game.player.diem_tiem_nang = 1; c.game.player.diem_ky_nang = 1;
            let id = if kind == 0 { 0 } else {
                let id = c.game.skills.skills.iter().find(|s| s.id > 0 && s.lv_min <= c.game.player.main.lv).unwrap().id;
                c.game.skills.cur_lv_skill[id as usize] = 1; id as i8
            };
            let action = if kind == 0 { ThaoTacTab::PromptStatPoint { stat_id: id } }
                else { ThaoTacTab::PromptSkillPoint { skill_id: id } };
            c.game.apply_tab_action(action, Some(&c.session), &mut c.is_touch);
            let menu = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(menu);
            assert!(sent.try_iter().all(|p| p.command != GoiLenhGame::build_add_base_skill_point(kind, id, Some(1)).command));
            screenshot(&mut c, &format!("confirm-{kind}-{w}.png"));
            let confirm = c.current_dialog.as_ref().unwrap().cmd_list.iter().find(|cmd| cmd.point_target.is_some()).unwrap().clone();
            c.on_escape(); assert!(c.current_dialog.is_none());
            assert!(sent.try_iter().next().is_none());
            c.open_game_menu(LoaiMenuGame::ConfirmPoints { kind, id, points: 1 });
            if kind == 0 { c.game.player.diem_tiem_nang = 0; } else { c.game.player.diem_ky_nang = 0; }
            c.perform_command(&confirm); assert!(sent.try_iter().next().is_none());
            if kind == 0 { c.game.player.diem_tiem_nang = 1; } else { c.game.player.diem_ky_nang = 1; }
            c.perform_command(&confirm);
            let packets: Vec<_> = sent.try_iter().collect();
            let expected = GoiLenhGame::build_add_base_skill_point(kind, id, Some(1));
            assert_eq!(packets.len(), 1); assert_eq!(packets[0].data, expected.data);
        }
    }
}

#[test]
fn potential_benefit_preview_preserves_fractional_percent_and_class_bonuses() {
    let strength = crate::screen::points::potential_gain_text(0, 1, 0);
    assert!(strength.contains("+0.02%") && strength.contains("+0.2%") && strength.contains("Sát thương lửa: +4"));
    let spirit = crate::screen::points::potential_gain_text(3, 10, 2);
    assert!(spirit.contains("Năng lượng: +110") && spirit.contains("+1.8%"));
}

#[test]
fn wide_quest_progress_scroll_and_cancel_are_independent_of_list_selection() {
    let (mut c, sent) = canvas(420, 380);
    c.game.inven.quests_doing_main = vec![crate::model::item::DuLieuNhiemVu {
        id: 777, is_main: true, kind_state: 2, name: "Nhiệm vụ dài".into(),
        str_short_detail: (0..100).map(|i| format!("Dòng mô tả thứ {i}\n")).collect::<String>() + "CUỐI MÔ TẢ", ..Default::default()
    }];
    c.game.tab_screen.open_hero_tabs(TAB_QUEST);
    screenshot(&mut c, "quest-before-420.png");
    let (x, y, _, height) = c.game.tab_screen.quest_detail_rect();
    c.px = x + 10; c.py = y + 20; c.on_scroll(10_000);
    assert!(c.game.tab_screen.quest_detail_scroll > 1000);
    assert_eq!(c.game.tab_screen.scroll_y, 0);
    screenshot(&mut c, "quest-last-420.png");
    c.pointer_pressed(x + 20, y + 5); c.pointer_dragged(x + 20, y + height - 10);
    c.pointer_released(x + 20, y + height - 10); c.update();
    assert!(c.game.tab_screen.quest_detail_scroll < 1400);
    c.game.tab_screen.id_select = 0;
    c.game.apply_tab_action(ThaoTacTab::CancelQuest { id: 777, is_main: true }, Some(&c.session), &mut c.is_touch);
    let menu = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(menu);
    let confirm = c.current_dialog.as_ref().unwrap().cmd_list.iter().find(|cmd| cmd.quest_target.is_some()).unwrap().clone();
    c.game.inven.quests_doing_main.clear(); c.perform_command(&confirm);
    assert!(sent.try_iter().all(|p| p.command != GoiLenhGame::build_quest(777, 0, 2).command));
}

#[test]
fn input_dialog_does_not_scroll_character_tab_beneath_it() {
    let (mut c, _) = canvas(300, 300);
    c.game.tab_screen.open_hero_tabs(TAB_INFO);
    c.game.input_dialog.is_show = true; c.on_scroll(10_000);
    assert_eq!(c.game.tab_screen.scroll_y, 0);
}

#[test]
fn monster_ranged_cast_updates_local_and_remote_targets_and_bonus_colors() {
    let (mut c, _) = canvas(300, 300);
    c.game.vec_players.clear();
    let id = c.game.player.main.id;
    c.game.player.main.x = 100; c.game.player.main.y = 100;
    c.game.add_or_update_object(DoiTuongGame::new_player(700, CAT_PLAYER, "Người khác", 140, 100));
    c.game.add_or_update_object(DoiTuongGame::new_monster(800, 1, 0, "Quái".into(), 120, 100, 1000, 1));
    let mut packet = GoiTin::new_out(10);
    packet.write_byte(1); packet.write_short(800); packet.write_int(900); packet.write_byte(CAT_PLAYER); packet.write_byte(2);
    for (target, last) in [(id, 300), (700, 500)] {
        packet.write_short(target as i16); packet.write_int(50); packet.write_int(last); packet.write_byte(22);
        packet.write_byte(1); packet.write_byte(1); packet.write_int(25);
    }
    c.handle_monster_fire(&packet);
    assert_eq!(c.game.player.main.hp, 300);
    assert_eq!(c.game.find_object_mut(700, CAT_PLAYER).unwrap().hp, 500);
    assert!(c.game.effects.effects.iter().any(|e| e.type_effect == 0 && e.eff_img_id == 32));
    assert_eq!(c.game.effects.numbers.iter().filter(|n| n.str_content == "xuyên giáp").count(), 2);
    let hp = c.game.player.main.hp;
    packet.data.pop(); c.handle_monster_fire(&packet);
    assert_eq!(c.game.player.main.hp, hp);

    let mut legacy = GoiTin::new_out(10);
    legacy.write_byte(1);
    legacy.write_short(800);
    legacy.write_int(880);
    legacy.write_byte(CAT_PLAYER);
    legacy.write_byte(2);
    for (target, last) in [(id, 250), (700, 450)] {
        legacy.write_short(target as i16);
        legacy.write_int(50);
        legacy.write_int(last);
        legacy.write_byte(22);
    }
    c.handle_monster_fire(&legacy);
    assert_eq!(c.game.player.main.hp, 250);
    assert_eq!(c.game.find_object_mut(700, CAT_PLAYER).unwrap().hp, 450);
    assert_eq!(c.game.find_object_mut(800, CAT_MONSTER).unwrap().hp, 880);
}

#[test]
fn bonus_feedback_never_reapplies_hp_and_retains_java_number_colors() {
    let (mut c, _) = canvas(300, 300);
    let caster = (&c.game.player.main).into();
    let target_object = DoiTuongGame::new_monster(800, 1, 0, "Quái".into(), 120, 100, 500, 1);
    let target = (&target_object).into(); c.game.add_or_update_object(target_object);
    let color = c.game.bonus_feedback(caster, target, &[1, 2, 3, 4, 5], &[0, 20, 30, 0, 40]);
    assert_eq!(color, Some(HieuUngSo::COLOR_EFF_CRI));
    assert_eq!(c.game.find_object_mut(800, CAT_MONSTER).unwrap().hp, 500);
    assert!(c.game.effects.numbers.iter().any(|n| n.str_content == "-20" && n.type_num == 3));
    assert!(c.game.effects.numbers.iter().any(|n| n.str_content == "-30" && n.type_num == 4));
    for (kind, image) in [(41, 103), (41, 104), (67, 21), (6, 0)] {
        assert!(c.game.effects.effects.iter().any(|e| e.type_effect == kind && e.eff_img_id == image));
    }
}

#[test]
fn pet_attack_type_dispatch_waits_for_approach_and_emits_once() {
    use crate::game_objects::pet_mount::ThuDongHanh;
    for (kind, effect_id) in [(0, 89), (1, 92), (2, 50), (3, 91), (4, 90), (5, 81), (10, -1)] {
        let (mut c, _) = canvas(300, 300);
        c.game.vec_players.clear();
        c.game.pet = Some(ThuDongHanh::new(0, 0, 3, 100, 100));
        c.game.add_or_update_object(DoiTuongGame::new_monster(800, 1, 0, "Quái".into(), 220, 100, 500, 1));
        let mut packet = GoiTin::new_out(84);
        packet.write_byte(kind); packet.write_short(c.game.player.main.id as i16); packet.write_byte(CAT_MONSTER); packet.write_byte(1);
        packet.write_short(800); packet.write_int(50); packet.write_int(450); packet.write_int(1000); packet.write_int(500);
        c.handle_server_message(packet);
        assert_eq!(c.game.find_object_mut(800, CAT_MONSTER).unwrap().hp, 450);
        assert!(c.game.effects.effects.is_empty());
        for i in 0..16 { c.game.update_phase4(&c.load_map, 300, 300, &c.fonts, i); }
        assert_eq!(c.game.effects.numbers.iter().filter(|n| n.str_content == "-50").count(), 1);
        if effect_id >= 0 { assert!(c.game.effects.effects.iter().any(|e| e.type_effect == effect_id), "pet attack {kind}"); }
        else { assert!(c.game.effects.effects.is_empty()); }
    }
}

#[test]
fn clan_quick_icon_and_character_tab_send_java_clan_id_and_open_on_reply() {
    use crate::game_objects::main_object::BangCuaNhanVat;
    for quick in [false, true] {
        let (mut c, sent) = canvas(300, 300);
        c.game.player.main.my_clan = Some(BangCuaNhanVat { id: 0x12345678, id_icon: 12, short_name: "TEST".into(), chuc_vu: 123 });
        c.game.social.my_clan = None;
        if quick { c.game.handle_phase4_quick_menu(3, &c.load_map, 300, 300, Some(&c.session)); }
        else { c.game.apply_tab_action(ThaoTacTab::OpenClan, Some(&c.session), &mut c.is_touch); }
        let request = sent.try_recv().unwrap();
        assert_eq!(request.command, 69); assert_eq!(request.data, [15, 0x12, 0x34, 0x56, 0x78]);
        assert!(!c.game.clan_screen.is_show);
        let mut reply = GoiTin::new_out(69);
        reply.write_byte(15); reply.write_byte(0); reply.write_byte(0); reply.write_int(0x12345678); reply.write_short(12);
        reply.write_utf("TEST"); reply.write_utf("Bang thử");
        for value in [4, 40, 12, 20, 50] { reply.write_short(value); }
        reply.write_utf("Thủ lĩnh"); reply.write_utf("Khẩu hiệu"); reply.write_utf("Nội quy");
        reply.write_long(10000); reply.write_int(100); reply.write_byte(0);
        c.handle_server_message(reply);
        assert!(c.game.clan_screen.is_show);
        assert_eq!(c.game.social.viewed_clan.as_ref().unwrap().name, "Bang thử");
        assert_eq!(c.game.social.viewed_clan.as_ref().unwrap().chuc_vu, 123);
        screenshot(&mut c, "clan-reply-300.png");
        assert!(sent.try_iter().all(|packet| packet.command != 69));
    }
}

#[test]
fn ranking_clan_click_sends_selected_clan_and_friend_chat_opens_without_sending() {
    let (mut c, sent) = canvas(300, 300);
    c.game.social.seed_demo_social();
    let mut row = c.game.social.friends[0].clone();
    row.is_clan_row = true; row.clan_id = 54321;
    c.game.social.server_list_kind = 2; c.game.social.server_list_entries = vec![row.clone()];
    c.game.server_list_screen.is_show = true;
    c.game.handle_phase4_key(5, Some(&c.session), &c.fonts, 300, 300);
    assert!(sent.try_recv().is_err());
    let request = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(request);
    let command = c.menu2.menu_items.iter().find(|c| c.caption == "Thông tin").unwrap().clone();
    c.perform_command(&command);
    let packet = sent.try_recv().unwrap();
    assert_eq!(packet.command, 69); assert_eq!(packet.data, [15, 0, 0, 0xD4, 0x31]);
    row.is_clan_row = false; row.name = "Bạn thử".into();
    c.game.social.server_list_kind = 0; c.game.social.server_list_entries = vec![row];
    let screen = &c.game.server_list_screen;
    let (x, y) = (screen.x + screen.w - 35, screen.y + 34);
    c.game.handle_phase4_pointer(x, y, &c.load_map, 300, 300, Some(&c.session), &c.fonts);
    assert!(c.game.msg_chat.is_show && !c.game.server_list_screen.is_show);
    assert_eq!(c.game.msg_chat.tabs[c.game.msg_chat.id_select].name, "Bạn thử");
    assert!(sent.try_iter().next().is_none());
}

