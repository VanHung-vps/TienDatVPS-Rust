use super::*;
use crate::model::social::BangHoi;
use crate::net::phase4_service::GoiLenhPhu;
use crate::screen::game_screen::LoaiMenuGame;
use crate::screen::social_screens::{ThaoTacBang, ThaoTacMayChu};

fn canvas(w: i32, h: i32, role: i8) -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut c = KhungGame::new(w, h);
    c.load_demo_map();
    let (session, sent) = PhienMang::recording();
    c.session = session;
    let mut clan = BangHoi::new(0x12345678, 12, "LAH", role);
    clan.name = "Bang kiểm tra".into();
    c.game.social.my_clan = Some(clan.clone());
    c.game.social.viewed_clan = Some(clan);
    c.game.social.viewed_clan_mode = 0;
    c.game.clan_screen.open();
    c.game.player.time_stand = 21;
    (c, sent)
}

// Demo-world updates may request sprite resources (-52); retain all gameplay packets.
fn packets(sent: &std::sync::mpsc::Receiver<GoiTin>) -> Vec<GoiTin> {
    sent.try_iter().filter(|message| message.command != -52).collect()
}

fn sole_packet(sent: &std::sync::mpsc::Receiver<GoiTin>) -> GoiTin {
    let mut outgoing = packets(sent);
    assert_eq!(outgoing.len(), 1, "Expected one gameplay packet: {:?}", outgoing.iter().map(|m| m.command).collect::<Vec<_>>());
    outgoing.remove(0)
}

fn click(c: &mut KhungGame, x: i32, y: i32) {
    c.pointer_pressed(x, y); c.pointer_released(x, y); c.update();
}

fn open_menu(c: &mut KhungGame) {
    let panel = &c.game.clan_screen;
    let (x, y) = (panel.x + panel.w / 2, panel.y + panel.h - 17);
    click(c, x, y);
    assert!(c.menu2.is_show_menu);
}

fn choose(c: &mut KhungGame, caption: &str) {
    let command = c.menu2.menu_items.iter().find(|cmd| cmd.caption == caption).unwrap().clone();
    c.menu2.do_close_menu(); c.perform_command(&command); c.update();
}

fn screenshot(c: &mut KhungGame, name: &str) {
    if let Ok(dir) = std::env::var("KNIGHT_CLAN_MENU_QA_DIR") {
        let mut frame = DoHoa::new(c.w, c.h);
        c.paint(&mut frame);
        let path = std::path::Path::new(&dir).join(name);
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, c.w as u32, c.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        let pixels: Vec<u8> = frame.buffer.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8]).collect();
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    }
}

fn list_reply(kind: i8, page: i8, count: i8) -> GoiTin {
    let mut reply = GoiTin::new_out(56);
    reply.write_byte(kind); reply.write_utf("Thành viên kiểm tra");
    reply.write_byte(page); reply.write_int(i32::from(count)); reply.write_byte(count);
    for i in 0..count {
        reply.write_utf(&format!("Thành viên {i}"));
        if kind == 3 {
            reply.write_int(i32::from(i)); reply.write_short(1); reply.write_utf("LAH"); reply.write_utf("Khẩu hiệu");
        } else {
            for value in [0, 0, 0] { reply.write_byte(value); }
            reply.write_short(100); reply.write_byte(0); reply.write_byte(1);
            reply.write_utf("Cấp độ: Đại hiệp sĩ"); reply.write_short(12);
            reply.write_utf("LAH"); reply.write_byte(122);
        }
    }
    reply
}

#[test]
fn guild_members_never_send_ranking_page_requests_and_can_scroll_to_last_member() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, sent) = canvas(w, h, 122);
        for kind in [3, 4, 5] {
            for page in [0, 1, 99, -1] {
                c.handle_server_message(list_reply(kind, page, 20));
                assert_eq!(c.game.social.server_list_page, page);
                let list = &c.game.server_list_screen;
                let (left, right, y) = (list.x + 36, list.x + list.w - 36, list.y + list.h - 16);
                click(&mut c, left, y); click(&mut c, right, y);
                // The dispatch guard must also reject stale/queued page actions.
                c.game.apply_server_list_action(ThaoTacMayChu::PrevPage, Some(&c.session));
                c.game.apply_server_list_action(ThaoTacMayChu::NextPage, Some(&c.session));
                assert!(packets(&sent).is_empty(), "kind={kind} page={page}");
                assert_eq!(c.game.social.server_list_kind, kind);
            }
        }
        c.handle_server_message(list_reply(4, 99, 20));
        let list = &c.game.server_list_screen;
        c.px = list.x + 30; c.py = list.y + 60; c.on_scroll(10000);
        let list = &c.game.server_list_screen;
        let last_y = list.y + 26 + 19 * list.h_item - list.scroll_y;
        assert!(last_y + list.h_item <= list.y + list.h - 30);
        screenshot(&mut c, &format!("members-last-{w}.png"));
        let x = c.game.server_list_screen.x + 35;
        click(&mut c, x, last_y + 8);
        assert!(packets(&sent).is_empty());
        choose(&mut c, "Thông tin");
        let inspect = sole_packet(&sent);
        let expected = GoiLenhPhu::build_other_player_info("Thành viên 19", 0);
        assert_eq!((inspect.command, inspect.data), (expected.command, expected.data));
        assert!(packets(&sent).is_empty());
    }
}

#[test]
fn guild_fix_preserves_signed_ranking_pages_and_friend_controls() {
    let (mut c, sent) = canvas(300, 300, 122);
    for kind in [1, 6] {
        for (page, previous, next) in [(-128, Some(127), None), (-3, Some(2), None),
            (-1, Some(0), None), (0, None, Some(1)), (1, Some(0), Some(2)),
            (99, None, None), (127, Some(126), Some(-128))] {
            c.handle_server_message(list_reply(kind, page, 0));
            assert_eq!(c.game.social.server_list_page, page);
            for (action, expected) in [(ThaoTacMayChu::PrevPage, previous), (ThaoTacMayChu::NextPage, next)] {
                c.game.apply_server_list_action(action, Some(&c.session));
                if let Some(expected) = expected {
                    let packet = sole_packet(&sent);
                    assert_eq!((packet.command, packet.data), (56, vec![expected as u8]));
                }
                assert!(packets(&sent).is_empty());
            }
        }
    }
    c.handle_server_message(list_reply(0, 99, 1));
    let list = &mut c.game.server_list_screen;
    let y = list.y + list.h - 16;
    assert_eq!(list.handle_click(list.x + 36, y, &c.game.social), ThaoTacMayChu::RefreshFriends);
    assert_eq!(list.handle_click(list.x + list.w - 36, y, &c.game.social), ThaoTacMayChu::RemoveFriend("Thành viên 0".into()));
    c.game.social.server_list_entries.clear(); c.game.social.friends.clear();
    assert_eq!(list.handle_click(list.x + list.w - 36, y, &c.game.social), ThaoTacMayChu::None);
}

#[test]
fn guild_menu_uses_java_order_roles_and_native_scrollable_frame() {
    for (w, h) in [(300, 300), (420, 380)] {
        for role in 122..=127 {
            let (mut c, sent) = canvas(w, h, role);
            open_menu(&mut c);
            let mut expected = vec!["Danh sách thành viên", "Thông tin bản thân", "Chat Bang"];
            if role >= 125 { expected.extend(["Chức năng", "Hành Trang Bang hội"]); }
            expected.extend(["Góp vàng", "Góp ngọc"]);
            if role != 127 { expected.push("Rời Bang"); }
            assert_eq!(c.menu2.menu_items.iter().map(|cmd| cmd.caption.as_str()).collect::<Vec<_>>(), expected);
            assert!(c.menu2.menu_items.iter().all(|cmd| cmd.clan_target == Some(0x12345678)));
            assert_eq!(c.menu2.name_menu, "Chức năng");
            assert_eq!(c.menu2.menu_w, 32);
            assert!(c.menu2.menu_x >= 0 && c.menu2.menu_x + c.menu2.w <= w);
            if role == 126 {
                screenshot(&mut c, &format!("guild-menu-{w}.png"));
                c.px = c.menu2.menu_x + 30; c.py = c.menu2.menu_y + 30; c.on_scroll(10000);
                assert_eq!(c.menu2.cmx, c.menu2.cmx_lim);
                screenshot(&mut c, &format!("guild-menu-last-{w}.png"));
                let (x, y) = (c.menu2.menu_x + c.menu2.w / 2,
                    c.menu2.menu_y + 7 * c.menu2.menu_w - c.menu2.cmx + c.menu2.menu_w / 2);
                click(&mut c, x, y);
                assert!(c.current_dialog.as_ref().is_some_and(|dialog| dialog.cmd_list.iter().any(|cmd| cmd.index_menu == 66)));
                c.on_escape(); assert!(c.current_dialog.is_none());
            } else {
                c.on_escape(); assert!(!c.menu2.is_show_menu && c.game.clan_screen.is_show);
            }
            assert!(packets(&sent).is_empty());
        }
    }
}

#[test]
fn guild_chief_functions_are_nested_and_deputies_request_members_directly() {
    for role in [125, 126, 127] {
        let (mut c, sent) = canvas(300, 300, role);
        open_menu(&mut c); choose(&mut c, "Chức năng");
        if role == 127 {
            assert_eq!(c.menu2.menu_items.iter().map(|cmd| cmd.caption.as_str()).collect::<Vec<_>>(),
                ["Phong/Hạ cấp", "Thay đổi khẩu hiệu", "Thay đổi nội quy", "Thay đổi thông báo"]);
            screenshot(&mut c, "guild-chief-functions.png");
            choose(&mut c, "Phong/Hạ cấp");
        }
        let request = sole_packet(&sent);
        assert_eq!((request.command, request.data), (69, vec![13, 0x12, 0x34, 0x56, 0x78]));
        assert!(packets(&sent).is_empty());
    }
}

#[test]
fn guild_chat_selects_clan_tab_and_viewed_clan_button_requests_members() {
    let (mut c, sent) = canvas(300, 300, 122);
    open_menu(&mut c); choose(&mut c, "Chat Bang");
    assert!(c.game.msg_chat.is_show && !c.game.clan_screen.is_show);
    assert_eq!(c.game.msg_chat.tabs[c.game.msg_chat.id_select].name, "Bang hội");
    assert!(packets(&sent).is_empty());
    c.game.msg_chat.is_show = false; c.game.social.viewed_clan_mode = 1;
    c.game.social.viewed_clan = Some(BangHoi::new(987, 2, "TEST", 122));
    c.game.clan_screen.open();
    screenshot(&mut c, "guild-viewed-members-button.png");
    let panel = &c.game.clan_screen;
    let (x, y) = (panel.x + panel.w / 2, panel.y + panel.h - 17);
    click(&mut c, x, y);
    assert!(!c.menu2.is_show_menu);
    let request = sole_packet(&sent);
    assert_eq!((request.command, request.data), (69, vec![13, 0, 0, 3, 219]));
    assert!(packets(&sent).is_empty());
}

#[test]
fn guild_commands_and_confirmation_revalidate_identity_and_role() {
    let (mut c, sent) = canvas(300, 300, 127);
    open_menu(&mut c); choose(&mut c, "Chức năng");
    let edit = c.menu2.menu_items.iter().find(|cmd| cmd.caption == "Thay đổi khẩu hiệu").unwrap().clone();
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 122;
    c.perform_command(&edit); assert!(!c.game.input_dialog.is_show);
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 127;
    c.menu2.do_close_menu(); c.perform_command(&edit);
    assert!(c.game.input_dialog.is_show);
    let purpose = c.game.input_dialog.purpose.clone();
    c.game.social.my_clan.as_mut().unwrap().id_clan = 7;
    c.game.submit_input_dialog(purpose, vec!["Khẩu hiệu".into()], Some(&c.session), &c.fonts);
    assert!(packets(&sent).is_empty());
    c.game.input_dialog.is_show = false; c.game.social.my_clan.as_mut().unwrap().id_clan = 0x12345678;
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 122;
    c.open_game_menu(LoaiMenuGame::ClanMenu { clan_id: 0x12345678, functions: false });
    choose(&mut c, "Rời Bang");
    let leave = c.current_dialog.as_ref().unwrap().cmd_list.iter().find(|cmd| cmd.index_menu == 66).unwrap().clone();
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 127;
    c.perform_command(&leave); assert!(packets(&sent).is_empty());
    c.game.social.viewed_clan_mode = 1;
    c.perform_command(&edit); assert!(!c.game.input_dialog.is_show);
}

#[test]
fn guild_contribution_and_chief_edits_use_java_commands_after_prompt() {
    for (index, expected, value) in [(5, 6, "123"), (6, 7, "12"), (8, 16, "Khẩu hiệu"),
        (9, 17, "Nội quy"), (10, 2, "Thông báo")] {
        let (mut c, sent) = canvas(300, 300, 127);
        c.game.apply_clan_action(ThaoTacBang::from_menu_index(index).unwrap(), Some(&c.session), 300, 300);
        assert!(packets(&sent).is_empty());
        let purpose = c.game.input_dialog.purpose.clone();
        c.game.submit_input_dialog(purpose, vec![value.into()], Some(&c.session), &c.fonts);
        let request = sole_packet(&sent);
        assert_eq!(request.command, 69); assert_eq!(request.data[0], expected);
        assert!(packets(&sent).is_empty());
    }
}
