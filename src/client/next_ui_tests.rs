//! Correctness regressions for F28–F33. All outgoing messages are recorded locally.
use super::*;
use crate::clib::session_me::GoiTin;
use crate::model::social::{NhomChoi, ThaoTacCongDong};
use crate::screen::game_screen::LoaiMenuGame;
use crate::ui::chat::ChiTietChat;
use crate::ui::input_dialog::MucDichNhap;

fn canvas(w: i32, h: i32) -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut c = KhungGame::new(w, h);
    let (session, sent) = PhienMang::recording();
    c.session = session;
    c.current_screen = LoaiManHinh::Game;
    (c, sent)
}

fn shot(c: &mut KhungGame, name: &str) -> DoHoa {
    let mut g = DoHoa::new(c.w, c.h);
    c.paint(&mut g);
    if let Ok(directory) = std::env::var("KNIGHT_NEXT_FIX_DIR") {
        let path = std::path::PathBuf::from(directory)
            .join("screens")
            .join(name);
        let mut encoder = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            g.width as u32,
            g.height as u32,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let bytes = g
            .buffer
            .iter()
            .flat_map(|p| {
                [
                    ((p >> 16) & 255) as u8,
                    ((p >> 8) & 255) as u8,
                    (p & 255) as u8,
                ]
            })
            .collect::<Vec<_>>();
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }
    g
}

fn party(c: &mut KhungGame, own_leader: bool) {
    c.game.player.main.name = if own_leader { "Leader" } else { "Guest" }.into();
    let mut p = NhomChoi::new("Leader".into(), 111, 1, 0);
    p.add_member("Guest".into(), 20, 1, 0);
    p.set_pos("Guest", 96, 96, 80, 100);
    c.game.social.party = Some(p);
    c.open_game_menu(LoaiMenuGame::PartyDialog);
}

fn click(c: &mut KhungGame, x: i32, y: i32) {
    c.pointer_pressed(x, y);
    c.pointer_released(x, y);
    c.update();
}

fn assert_packet(actual: GoiTin, expected: GoiTin) {
    assert_eq!(
        (actual.command, actual.data),
        (expected.command, expected.data)
    );
}

#[test]
fn next_ui_group_chat_targets_party_and_preserves_private_drafts() {
    for missing in [false, true] {
        let (mut c, sent) = canvas(300, 300);
        party(&mut c, true);
        if missing {
            c.game.msg_chat.tabs.retain(|tab| tab.name != "Nhóm");
        }
        let mut private = ChiTietChat::new("PrivateGuest", 0);
        private.reply_text = "Private draft".into();
        c.game.msg_chat.tabs.push(private);
        c.game.msg_chat.id_select = c.game.msg_chat.tabs.len() - 1;
        c.game.msg_chat.scroll_line = 50;
        let function = c.current_dialog.as_ref().unwrap().cmd_list[0].clone();
        c.perform_command(&function);
        let group = c
            .menu2
            .menu_items
            .iter()
            .find(|cmd| cmd.caption == "Chat nhóm")
            .unwrap()
            .clone();
        c.menu2.do_close_menu();
        c.perform_command(&group);
        let selected = c.game.msg_chat.id_select;
        assert_eq!(c.game.msg_chat.tabs[selected].name, "Nhóm");
        assert_eq!(c.game.msg_chat.scroll_line, 0);
        assert_eq!(
            c.game
                .msg_chat
                .tabs
                .iter()
                .find(|tab| tab.name == "PrivateGuest")
                .unwrap()
                .reply_text,
            "Private draft"
        );
        assert!(
            sent.try_recv().is_err(),
            "opening chat must not send a message"
        );
        c.game.msg_chat.tabs[selected].reply_text = "For party".into();
        c.key_pressed[5] = true;
        c.update();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhGame::build_chat_tab("Nhóm", "For party"),
        );
        let remaining = sent.try_iter().collect::<Vec<_>>();
        assert!(
            remaining.iter().all(|packet| packet.command != 34),
            "opening/sending must not duplicate chat"
        );
        shot(&mut c, "party-chat.png");
    }
}

#[test]
fn next_ui_party_member_pointer_menu_uses_the_captured_name_and_checks_role() {
    for own_leader in [true, false] {
        let (mut c, sent) = canvas(300, 300);
        party(&mut c, own_leader);
        let target = if own_leader { "Guest" } else { "Leader" };
        let row = usize::from(own_leader);
        let d = c.current_dialog.as_ref().unwrap();
        let (x, y) = (
            d.x_dia + 30,
            d.y_dia + c.h_command + 3 + row as i32 * d.h_item + 5,
        );
        click(&mut c, x, y);
        assert!(c.current_dialog.is_none());
        assert!(c.menu2.is_show_menu);
        assert_eq!(c.menu2.name_menu, target);
        assert_eq!(c.menu2.menu_items.len(), if own_leader { 3 } else { 2 });
        assert!(sent.try_recv().is_err());
        shot(
            &mut c,
            if own_leader {
                "party-member-leader.png"
            } else {
                "party-member.png"
            },
        );
        let friend = c
            .menu2
            .menu_items
            .iter()
            .find(|cmd| cmd.caption == "Kết bạn")
            .unwrap()
            .clone();
        c.perform_command(&friend);
        assert_packet(
            sent.try_recv().unwrap(),
            crate::net::phase4_service::GoiLenhPhu::build_friend(0, target),
        );
        assert!(!c.menu2.is_show_menu);
        c.perform_social_action(ThaoTacCongDong::PartyMember {
            name: target.into(),
            choice: 1,
        });
        assert_eq!(c.game.msg_chat.tabs[c.game.msg_chat.id_select].name, target);
        assert!(sent.try_recv().is_err());
        c.game.msg_chat.is_show = false;
        if own_leader {
            c.perform_social_action(ThaoTacCongDong::PartyMember {
                name: target.into(),
                choice: 2,
            });
            assert_packet(
                sent.try_recv().unwrap(),
                crate::net::phase4_service::GoiLenhPhu::build_party(3, target),
            );
            c.game.social.party.as_mut().unwrap().name_main = "Guest".into();
        }
        c.perform_social_action(ThaoTacCongDong::PartyMember {
            name: target.into(),
            choice: 2,
        });
        assert!(
            sent.try_recv().is_err(),
            "stale or nonleader remove action must not send"
        );
        c.game
            .social
            .party
            .as_mut()
            .unwrap()
            .members
            .retain(|member| member.name != target);
        c.perform_social_action(ThaoTacCongDong::PartyMember {
            name: target.into(),
            choice: 0,
        });
        assert!(
            sent.try_recv().is_err(),
            "a departed member cannot receive a stale action"
        );
    }
}

#[test]
fn next_ui_party_function_menu_can_remove_the_selected_member() {
    let (mut c, sent) = canvas(300, 300);
    party(&mut c, true);
    c.current_dialog.as_mut().unwrap().id_select = 1;
    let function = c.current_dialog.as_ref().unwrap().cmd_list[0].clone();
    c.perform_command(&function);
    let remove = c
        .menu2
        .menu_items
        .iter()
        .find(|cmd| cmd.caption.contains("Guest"))
        .unwrap()
        .clone();
    c.perform_command(&remove);
    assert_packet(
        sent.try_recv().unwrap(),
        crate::net::phase4_service::GoiLenhPhu::build_party(3, "Guest"),
    );
}

#[test]
fn next_ui_party_dialog_refreshes_roster_and_keeps_selected_identity() {
    let (mut c, _) = canvas(300, 300);
    party(&mut c, true);
    c.current_dialog.as_mut().unwrap().id_select = 1;
    let mut update = GoiTin::new_out(48);
    update.write_byte(2);
    update.write_byte(3);
    for (name, lv, map, area) in [
        ("NewLeader", 120, 2, 0),
        ("Leader", 111, 1, 0),
        ("Guest", 99, 7, 3),
    ] {
        update.write_utf(name);
        update.write_short(lv);
        update.write_byte(map);
        update.write_byte(area);
    }
    c.handle_phase4_message(&update);
    c.game
        .social
        .party
        .as_mut()
        .unwrap()
        .set_pos("Guest", 10, 20, 25, 300);
    c.update();
    let d = c.current_dialog.as_ref().unwrap();
    assert_eq!(d.party_leader, "NewLeader");
    assert_eq!(d.id_select, 2);
    let member = &d.party_rows[2].1;
    assert_eq!(
        (
            member.lv,
            member.id_map,
            member.id_area,
            member.hp,
            member.max_hp
        ),
        (99, 7, 3, 25, 300)
    );
    shot(&mut c, "party-refreshed.png");
    c.game.social.party = None;
    c.update();
    assert!(c.current_dialog.is_none());
}

#[test]
fn next_ui_long_quest_keeps_actions_visible_and_scrolls_by_wheel_key_and_batched_drag() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, sent) = canvas(w, h);
        let description = (0..45)
            .map(|i| format!("Objective {i}: collect the requested item."))
            .collect::<Vec<_>>()
            .join("\n");
        c.current_dialog = Some(HopThongBao::new_quest(
            &description,
            "Long quest",
            7,
            0,
            1,
            w,
            h,
            c.h_command,
            &c.fonts,
            &c.text,
        ));
        let d = c.current_dialog.as_ref().unwrap();
        assert!(d.h_dia <= h / 2 + 10);
        assert!(d
            .cmd_list
            .iter()
            .all(|cmd| cmd.y_cmd - 15 >= 0 && cmd.y_cmd + 15 <= h));
        let (x, y) = (d.x_dia + 25, d.y_dia + 48);
        let top = shot(&mut c, &format!("quest-top-{w}.png"));
        c.px = x;
        c.py = y;
        c.on_scroll(i32::MAX);
        let maximum = c.current_dialog.as_ref().unwrap().text_scroll;
        assert!(maximum > 0);
        c.key_pressed[2] = true;
        c.update();
        assert!(c.current_dialog.as_ref().unwrap().text_scroll < maximum);
        c.on_scroll(i32::MIN);
        c.pointer_pressed(x, y + 20);
        c.pointer_dragged(x, y);
        c.pointer_released(x, y);
        c.update();
        assert_eq!(c.current_dialog.as_ref().unwrap().text_scroll, 20);
        c.on_scroll(i32::MAX);
        let bottom = shot(&mut c, &format!("quest-bottom-{w}.png"));
        assert_ne!(top.buffer, bottom.buffer);
        let d = c.current_dialog.as_ref().unwrap();
        let accept = d.cmd_list[0].clone();
        assert_eq!(d.quest_meta, Some((7, 1, 0)));
        click(&mut c, accept.x_cmd, accept.y_cmd);
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhGame::build_quest(7, 1, 0),
        );
    }
}

#[test]
fn next_ui_keyboard_confirmation_executes_the_selected_button() {
    for cancel in [true, false] {
        let (mut c, _) = canvas(300, 300);
        c.is_touch = false;
        c.current_dialog = Some(HopThongBao::new_confirm(
            "Exit the client?",
            LenhGiaoDien::new("Exit", 21, 0, NoiNhanLenh::GameScreen),
            "Cancel",
            300,
            300,
            c.h_command,
            &c.fonts,
        ));
        c.key_pressed[6] = true;
        c.update();
        assert_eq!(c.current_dialog.as_ref().unwrap().id_command, 1);
        assert!(c.current_dialog.as_ref().unwrap().cmd_list[1].is_select);
        if !cancel {
            c.key_pressed[4] = true;
            c.update();
        }
        shot(
            &mut c,
            if cancel {
                "confirm-cancel.png"
            } else {
                "confirm-yes.png"
            },
        );
        c.key_pressed[5] = true;
        c.update();
        assert_eq!(c.should_exit, !cancel);
        if cancel {
            assert!(c.current_dialog.is_none());
        }
    }
}

#[test]
fn next_ui_resize_preserves_input_state_and_reaches_the_last_field() {
    for multi in [false, true] {
        let (mut c, _) = canvas(800, 600);
        if multi {
            c.game.input_dialog.open_multi(
                "Long form",
                (0..9).map(|i| format!("Field {i}")).collect(),
                (0..9).map(|i| format!("Value{i}")).collect(),
                true,
                "Send",
                MucDichNhap::ClanGopXu,
                800,
                600,
                c.h_command,
            );
            c.game.input_dialog.focus_idx = 8;
        } else {
            c.game.input_dialog.open_single(
                "Amount",
                "Transfer",
                true,
                MucDichNhap::ClanGopXu,
                800,
                600,
                c.h_command,
            );
            c.game.input_dialog.fields[0].set_text("17");
        }
        c.game.input_dialog.clan_target = Some(123);
        for (w, h) in [(300, 300), (420, 380)] {
            c.resize(w, h);
            let d = &c.game.input_dialog;
            assert!(d.x >= 0 && d.x + d.w <= w && d.y >= 0 && d.y + d.h <= h);
            assert_eq!(d.clan_target, Some(123));
            let field = &d.fields[d.focus_idx];
            assert!(
                field.y - d.scroll_y >= d.y + 24
                    && field.y + field.height - d.scroll_y <= d.y + d.h - 34
            );
            assert_eq!(field.get_text(), if multi { "Value8" } else { "17" });
            shot(&mut c, &format!("resized-form-{multi}-{w}.png"));
        }
    }
}

#[test]
fn next_ui_resize_repositions_dialog_menu_and_customized_character_controls() {
    let (mut c, _) = canvas(800, 600);
    c.start_ok_dialog("This message was opened before shrinking the window.");
    c.resize(300, 300);
    let d = c.current_dialog.as_ref().unwrap();
    assert!(d.x_dia >= 0 && d.x_dia + d.w_dia <= 300 && d.cmd_list[0].y_cmd + 15 <= 300);
    shot(&mut c, "resized-dialog.png");
    c.current_dialog = None;
    c.resize(800, 600);
    c.menu2.start_at(
        (0..25)
            .map(|i| LenhGiaoDien::new(&format!("Entry {i}"), 35, i, NoiNhanLenh::GameScreen))
            .collect(),
        "Menu",
        800,
        600,
        c.h_command,
        true,
        &c.fonts,
        &c.text,
    );
    c.menu2.menu_selected_item = 24;
    c.resize(300, 300);
    assert!(
        c.menu2.menu_x >= 0
            && c.menu2.menu_x + c.menu2.w <= 300
            && c.menu2.menu_y + c.menu2.menu_h <= 300
    );
    let selected_y = c.menu2.menu_y + 3 + 24 * c.menu2.menu_w - c.menu2.cmx;
    assert!(selected_y >= c.menu2.menu_y && selected_y + c.menu2.menu_w <= c.menu2.menu_y + c.menu2.menu_h);
    assert_eq!(c.menu2.normal_item_at(c.menu2.menu_x + 10, selected_y + 10), Some(24));
    c.menu2.scroll(i32::MAX);
    let row_y = c.menu2.menu_y + c.menu2.menu_h - 10;
    assert_eq!(c.menu2.normal_item_at(c.menu2.menu_x + 10, row_y), Some(24));
    shot(&mut c, "resized-menu.png");
    c.menu2.do_close_menu();
    c.resize(800, 600);
    c.load_demo_create_char();
    let screen = c.create_char.as_mut().unwrap();
    screen.tf_name_char.set_text("NewHero");
    screen.select_class = 2;
    screen.vec_default_char[0].hair = 1;
    for (w, h) in [(300, 300), (420, 380)] {
        c.resize(w, h);
        let screen = c.create_char.as_ref().unwrap();
        assert!(screen.cmd_create.x_cmd > 0 && screen.cmd_create.y_cmd + 15 <= h);
        assert!(screen.cmd_back.x_cmd < w && screen.cmd_back.y_cmd + 15 <= h);
        assert_eq!(screen.tf_name_char.get_text(), "NewHero");
        assert_eq!(
            (screen.select_class, screen.vec_default_char[0].hair),
            (2, 1)
        );
        assert!(screen
            .vec_cmd
            .iter()
            .all(|cmd| cmd.x_cmd > 0 && cmd.x_cmd < w && cmd.y_cmd > 0 && cmd.y_cmd < h));
        shot(&mut c, &format!("resized-create-{w}.png"));
    }
}

#[test]
fn next_ui_resize_keeps_colored_npc_readout_actions_and_scroll_reachable() {
    let (mut c, _) = canvas(800, 600);
    c.menu2.start_at_npc(
        vec![LenhGiaoDien::new("Keep action", 35, 123, NoiNhanLenh::GameScreen)],
        "Readout",
        "NPC",
        77,
        12,
        2,
        false,
        0,
        800,
        600,
        c.h_command,
        true,
        &c.fonts,
        &c.text,
    );
    let rows = (0..40)
        .map(|i| {
            (
                format!("Attribute {i}: long text that must remain in its panel"),
                if i % 2 == 0 { 4 } else { 6 },
            )
        })
        .collect::<Vec<_>>();
    c.menu2
        .show_readout(&rows, vec![Some(12), None], false, 800, 600, &c.fonts);
    c.resize(300, 300);
    assert!(
        c.menu2.menu_x >= 0
            && c.menu2.menu_x + c.menu2.w <= 300
            && c.menu2.menu_y + c.menu2.menu_h <= 300
    );
    assert_eq!((c.menu2.id_npc, c.menu2.npc_big_avatar), (77, 12));
    assert_eq!(c.menu2.menu_items[0].sub_index, 123);
    assert!(c
        .menu2
        .menu_items
        .iter()
        .all(|cmd| cmd.y_cmd + cmd.h_img_cmd <= 300));
    assert!(c.menu2.run_text.as_ref().unwrap().line_colors.contains(&4));
    assert!(c.menu2.run_text.as_ref().unwrap().line_colors.contains(&6));
    c.menu2.scroll(i32::MAX);
    assert_eq!(c.menu2.cmx, c.menu2.cmx_lim);
    shot(&mut c, "resized-readout.png");
}
