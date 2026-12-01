//! Correctness regressions for F34–F40; packets are recorded without a server.
use super::*;
use crate::clib::session_me::GoiTin;
use crate::model::item::VatPham;
use crate::model::social::{LoaiSuKien, BangHoi};
use crate::net::phase4_service::GoiLenhPhu;
use crate::screen::social_screens::{ThaoTacBang, ThaoTacMayChu};
use crate::ui::chat::{ChiTietChat, DongTinNhan};
use crate::ui::input_dialog::MucDichNhap;

fn canvas(w: i32, h: i32) -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut c = KhungGame::new(w, h);
    let (session, sent) = PhienMang::recording();
    c.session = session;
    c.current_screen = LoaiManHinh::Game;
    (c, sent)
}

fn shot(c: &mut KhungGame, name: &str) {
    let mut g = DoHoa::new(c.w, c.h);
    c.paint(&mut g);
    if let Ok(directory) = std::env::var("KNIGHT_FOURTH_FIX_DIR") {
        let path = std::path::Path::new(&directory).join("screens").join(name);
        let mut encoder = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            g.width as u32,
            g.height as u32,
        );
        encoder.set_color(png::ColorType::Rgb);
        let bytes: Vec<_> = g
            .buffer
            .iter()
            .flat_map(|pixel| {
                [
                    ((pixel >> 16) & 255) as u8,
                    ((pixel >> 8) & 255) as u8,
                    (pixel & 255) as u8,
                ]
            })
            .collect();
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }
}

fn trade(c: &mut KhungGame, locked: bool) {
    c.game.social.trade = Default::default();
    c.game.social.trade.active = true;
    c.game.social.trade.partner_name = "Guest".into();
    c.game.social.trade.type_lock = if locked { 2 } else { -1 };
    c.game.social.trade.type_action = -1;
    c.game.buy_sell_screen.open();
    c.game.player.coin = 100;
}

fn resolve_menu(c: &mut KhungGame) {
    if let Some(request) = c.game.pending_menu_request.take() {
        c.open_game_menu(request);
    }
}

fn confirmation(c: &mut KhungGame) -> LenhGiaoDien {
    c.on_enter();
    resolve_menu(c);
    c.current_dialog
        .as_ref()
        .unwrap()
        .cmd_list
        .iter()
        .find(|command| command.caption == "Giao dịch")
        .unwrap()
        .clone()
}

fn assert_packet(actual: GoiTin, expected: GoiTin) {
    assert_eq!(
        (actual.command, actual.data),
        (expected.command, expected.data)
    );
}

#[test]
fn fourth_ui_trade_mouse_confirmation_can_cancel_and_sends_once_after_agreeing() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, sent) = canvas(w, h);
        trade(&mut c, true);
        let screen = &c.game.buy_sell_screen;
        let (x, y) = (screen.x + screen.w / 2, screen.y + screen.h - 15);
        c.pointer_pressed(x, y);
        c.pointer_released(x, y);
        c.update();
        assert!(sent.try_iter().all(|packet| packet.command != 36));
        assert_eq!(c.game.social.trade.type_action, -1);
        shot(&mut c, &format!("trade-confirm-{w}.png"));
        let cancel = c
            .current_dialog
            .as_ref()
            .unwrap()
            .cmd_list
            .last()
            .unwrap()
            .clone();
        c.perform_command(&cancel);
        assert!(c.current_dialog.is_none());
        assert!(sent.try_recv().is_err());
        let agree = confirmation(&mut c);
        c.perform_command(&agree);
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(5, "", 0, 0, 0),
        );
        assert_eq!(c.game.social.trade.type_action, 0);
        c.perform_command(&agree);
        assert!(sent.try_recv().is_err());
    }
}

#[test]
fn fourth_ui_trade_confirmation_rejects_changed_offer_or_reopened_session() {
    for sub in [1, 4, 6, 7, 8] {
        let (mut c, sent) = canvas(300, 300);
        trade(&mut c, true);
        let agree = confirmation(&mut c);
        let mut update = GoiTin::new_out(36);
        update.write_byte(sub);
        match sub {
            1 => update.write_utf("Guest"),
            4 => update.write_byte(2),
            7 | 8 => update.write_int(33),
            _ => {}
        }
        c.handle_server_message(update);
        c.perform_command(&agree);
        assert!(
            sent.try_recv().is_err(),
            "stale agreement after subtype {sub}"
        );
    }
}

#[test]
fn fourth_ui_trade_gold_rejects_negative_and_over_balance_preserving_offer() {
    let (mut c, sent) = canvas(300, 300);
    trade(&mut c, false);
    c.game.social.trade.my_gold = 50;
    for value in ["-1", "101"] {
        c.game.input_dialog.open_single(
            "Số vàng:",
            "Giao dịch",
            true,
            MucDichNhap::TradeGold,
            300,
            300,
            24,
        );
        c.game.input_dialog.fields[0].set_text(value);
        c.game
            .handle_phase4_key(5, Some(&c.session), &c.fonts, 300, 300);
        assert!(sent.try_recv().is_err());
        assert_eq!(c.game.social.trade.my_gold, 50);
        assert_eq!(
            c.game.pending_dialog_text.take().as_deref(),
            Some("Giá trị nhập sai.")
        );
    }
    for (value, amount) in [("0", 0), ("100", 100), ("oops", 0)] {
        c.game.submit_input_dialog(
            MucDichNhap::TradeGold,
            vec![value.into()],
            Some(&c.session),
            &c.fonts,
        );
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(7, "", 0, 0, amount),
        );
    }
    c.game.social.trade.type_lock = 2;
    c.game.submit_input_dialog(
        MucDichNhap::TradeGold,
        vec!["20".into()],
        Some(&c.session),
        &c.fonts,
    );
    assert!(sent.try_recv().is_err());
}

fn select_menu(c: &mut KhungGame, caption: &str) {
    let index = c
        .menu2
        .menu_items
        .iter()
        .position(|command| command.caption == caption)
        .unwrap();
    c.menu2.menu_selected_item = index as i32;
    c.on_enter();
}

#[test]
fn fourth_ui_trade_keyboard_menu_sets_gold_chats_locks_and_confirms() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, sent) = canvas(w, h);
        trade(&mut c, false);
        c.is_touch = false;
        c.game.hud.is_touch_controls = false;
        c.on_soft_menu();
        shot(&mut c, &format!("trade-keyboard-menu-{w}.png"));
        select_menu(&mut c, "Đặt vàng");
        c.game.input_dialog.fields[0].set_text("20");
        c.on_enter();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(7, "", 0, 0, 20),
        );
        c.on_soft_menu();
        select_menu(&mut c, "Chat");
        c.game.input_dialog.fields[0].set_text("Hello");
        c.on_enter();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(9, "Hello", 0, 0, 0),
        );
        c.on_soft_menu();
        select_menu(&mut c, "Khóa");
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(4, "", 0, 0, 0),
        );
        assert_eq!(c.game.social.trade.type_lock, 1);
        let mut both = GoiTin::new_out(36);
        both.write_byte(4);
        both.write_byte(2);
        c.handle_server_message(both);
        let agree = confirmation(&mut c);
        assert!(sent.try_recv().is_err());
        c.perform_command(&agree);
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_buy_sell(5, "", 0, 0, 0),
        );
    }
}

#[test]
fn fourth_ui_trade_tab_and_arrows_reach_buttons_without_altering_inventory() {
    let (mut c, sent) = canvas(300, 300);
    trade(&mut c, false);
    c.game.inven.inventory.push(VatPham {
        id: 7,
        item_category: 3,
        ..Default::default()
    });
    c.on_tab();
    c.game
        .handle_phase4_key(6, Some(&c.session), &c.fonts, 300, 300);
    c.on_enter();
    assert!(c.game.input_dialog.is_show);
    assert!(matches!(
        c.game.input_dialog.purpose,
        MucDichNhap::TradeGold
    ));
    assert!(c.game.social.trade.my_items.iter().all(Option::is_none));
    assert!(sent.try_recv().is_err());
}

fn rewards(c: &mut KhungGame, count: usize) {
    c.game.social.lottery_rewards = (0..count)
        .map(|id| VatPham {
            id: id as i32,
            item_category: 4,
            num_potion: 1,
            ..Default::default()
        })
        .collect();
    c.game.lottery_screen.is_show = true;
    c.game.lottery_screen.section = 0;
    c.game.lottery_screen.reward_count = count;
}

#[test]
fn fourth_ui_lottery_keyboard_completes_round_and_repick_without_duplicate_requests() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, sent) = canvas(w, h);
        rewards(&mut c, 40);
        for _ in 0..10 {
            c.game
                .handle_phase4_key(8, Some(&c.session), &c.fonts, w, h);
        }
        assert_eq!(c.game.lottery_screen.selected_reward_idx, 39);
        assert!(c.game.lottery_screen.grid_scroll > 0);
        shot(&mut c, &format!("lottery-last-reward-{w}.png"));
        c.on_enter();
        c.on_enter();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_lottery_action(1, 39),
        );
        assert!(sent.try_recv().is_err());
        let mut start = GoiTin::new_out(-91);
        start.write_byte(1);
        start.write_byte(39);
        start.write_byte(2);
        c.handle_server_message(start);
        c.on_enter();
        assert!(c.game.lottery_screen.is_drawing);
        c.on_enter();
        assert!(sent.try_recv().is_err());
        for _ in 0..2_000 {
            c.game.lottery_screen.update();
            if !c.game.lottery_screen.is_drawing {
                break;
            }
        }
        assert!(!c.game.lottery_screen.is_drawing);
        assert_eq!(c.game.lottery_screen.focused_cup, Some(0));
        c.game
            .handle_phase4_key(4, Some(&c.session), &c.fonts, w, h);
        assert_eq!(c.game.lottery_screen.focused_cup, Some(4));
        shot(&mut c, &format!("lottery-cup-focus-{w}.png"));
        c.on_enter();
        c.on_enter();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_lottery_action(2, 4),
        );
        assert!(sent.try_recv().is_err());
        let mut result = GoiTin::new_out(-91);
        result.write_byte(2);
        result.write_byte(1);
        result.write_byte(0);
        result.write_byte(4);
        c.handle_server_message(result);
        c.game
            .handle_phase4_key(4, Some(&c.session), &c.fonts, w, h);
        shot(&mut c, &format!("lottery-result-choice-{w}.png"));
        c.on_enter();
        c.on_enter();
        assert_packet(
            sent.try_recv().unwrap(),
            GoiLenhPhu::build_lottery_action(0, 0),
        );
        assert!(sent.try_recv().is_err());
    }
}

#[test]
fn fourth_ui_lottery_continue_and_empty_list_are_guarded() {
    let (mut c, sent) = canvas(300, 300);
    rewards(&mut c, 0);
    for key in [2, 4, 6, 8, 5, 12] {
        c.game
            .handle_phase4_key(key, Some(&c.session), &c.fonts, 300, 300);
    }
    assert!(sent.try_recv().is_err());
    assert!(!c.game.lottery_screen.waiting_start);
    rewards(&mut c, 3);
    c.game.lottery_screen.section = 1;
    c.game.lottery_screen.draw_started = true;
    c.game.lottery_screen.result_ready = true;
    c.game.lottery_screen.selected_reward_idx = 2;
    c.game
        .handle_phase4_key(6, Some(&c.session), &c.fonts, 300, 300);
    c.on_enter();
    c.on_enter();
    assert_packet(
        sent.try_recv().unwrap(),
        GoiLenhPhu::build_lottery_action(1, 2),
    );
    assert!(sent.try_recv().is_err());
    c.game
        .handle_phase4_key(13, Some(&c.session), &c.fonts, 300, 300);
    assert!(!c.game.lottery_screen.is_show);
}

#[test]
fn fourth_ui_reading_event_private_or_clan_chat_clears_only_that_unread_channel() {
    for source in [0, 1, 2] {
        let (mut c, sent) = canvas(300, 300);
        let name = if source == 2 { "Bang hội" } else { "Guest" };
        c.game
            .msg_chat
            .add_new_chat(name, "", "Hello", 0, false, &c.fonts);
        c.game
            .msg_chat
            .add_new_chat("Other", "", "Other", 1, false, &c.fonts);
        c.game
            .social
            .add_event(name.into(), LoaiSuKien::Chat, "Hello".into(), 1);
        c.game
            .social
            .add_event("Other".into(), LoaiSuKien::Chat, "Other".into(), 2);
        let index = c
            .game
            .msg_chat
            .tabs
            .iter()
            .position(|tab| tab.name == name)
            .unwrap();
        c.game.msg_chat.tabs[index].reply_text = "Draft".into();
        if source == 0 {
            c.game.event_screen.is_show = true;
            c.game.event_screen.id_select = c
                .game
                .social
                .events
                .iter()
                .position(|event| event.name_event == name)
                .unwrap() + 1;
            c.game
                .handle_phase4_key(5, Some(&c.session), &c.fonts, 300, 300);
        } else if source == 1 {
            c.game.apply_server_list_action(
                ThaoTacMayChu::PrivateChat(name.into()),
                Some(&c.session),
            );
        } else {
            c.game.social.my_clan = Some(BangHoi::new(1, 1, "LAH", 122));
            c.game
                .apply_clan_action(ThaoTacBang::OpenChatBang, Some(&c.session), 300, 300);
        }
        assert_eq!(c.game.msg_chat.tabs[c.game.msg_chat.id_select].name, name);
        assert!(!c.game.msg_chat.tabs[index].is_new);
        assert_eq!(c.game.msg_chat.tabs[index].reply_text, "Draft");
        assert_eq!(c.game.social.unread_events, 1);
        assert!(
            c.game
                .msg_chat
                .tabs
                .iter()
                .find(|tab| tab.name == "Other")
                .unwrap()
                .is_new
        );
        assert!(sent.try_recv().is_err());
    }
}

fn content(tab: &ChiTietChat) -> String {
    tab.lines
        .iter()
        .flat_map(|line| line.text.chars())
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

#[test]
fn fourth_ui_chat_reflows_original_paragraphs_and_preserves_colors_drafts_and_selection() {
    let (mut c, _sent) = canvas(800, 600);
    let message = "Đi săn quái cùng tổ đội, kiểm tra phần cuối của dòng trò chuyện. ".repeat(6);
    c.game
        .msg_chat
        .add_new_chat("Guest", "Guest: ", &message, 5, true, &c.fonts);
    c.game.msg_chat.add_new_chat(
        "Guest",
        "",
        "Đoạn thứ hai\nDòng riêng giữ nguyên.",
        6,
        false,
        &c.fonts,
    );
    let selected = c.game.msg_chat.id_select;
    let original = c.game.msg_chat.tabs[selected]
        .lines
        .iter()
        .map(|line| (line.text.clone(), line.color))
        .collect::<Vec<_>>();
    let original_content = content(&c.game.msg_chat.tabs[selected]);
    c.game.msg_chat.tabs[selected].reply_text = "Bản nháp".into();
    c.game.msg_chat.is_show = true;
    for (w, h) in [(300, 300), (420, 380), (800, 600)] {
        c.resize(w, h);
        let tab = &c.game.msg_chat.tabs[selected];
        assert_eq!(content(tab), original_content);
        assert_eq!(tab.reply_text, "Bản nháp");
        assert_eq!(c.game.msg_chat.id_select, selected);
        assert!(
            tab.lines
                .iter()
                .all(|line| c.fonts.tahoma_7_white.get_width(&line.text)
                    <= c.game.msg_chat.w_dia - 20)
        );
        assert_eq!(tab.lines.last().unwrap().color, 6);
        assert_eq!(tab.lines.last().unwrap().text, "Dòng riêng giữ nguyên.");
        shot(&mut c, &format!("chat-reflow-{w}.png"));
    }
    assert_eq!(
        c.game.msg_chat.tabs[selected]
            .lines
            .iter()
            .map(|line| (line.text.clone(), line.color))
            .collect::<Vec<_>>(),
        original
    );
}

#[test]
fn fourth_ui_chat_retention_does_not_resurrect_trimmed_long_words_on_resize() {
    let (mut c, _sent) = canvas(300, 300);
    let message = (0..900)
        .map(|i| format!("{i:04}abcdefghij"))
        .collect::<String>();
    c.game
        .msg_chat
        .add_new_chat("Guest", "", &message, 3, true, &c.fonts);
    let selected = c.game.msg_chat.id_select;
    assert_eq!(c.game.msg_chat.tabs[selected].lines.len(), 80);
    let tail = content(&c.game.msg_chat.tabs[selected]);
    assert!(message.ends_with(&tail));
    c.resize(800, 600);
    assert_eq!(content(&c.game.msg_chat.tabs[selected]), tail);
    c.resize(300, 300);
    assert_eq!(content(&c.game.msg_chat.tabs[selected]), tail);
}

#[test]
fn fourth_ui_chat_clips_even_a_legacy_overwide_line_to_its_body() {
    let (mut c, _sent) = canvas(300, 300);
    c.game.msg_chat.is_show = true;
    c.game.msg_chat.id_select = 0;
    c.game.msg_chat.tabs[0].lines = vec![DongTinNhan {
        text: "WW".repeat(100),
        color: 0,
    }];
    let mut rendered = DoHoa::new(300, 300);
    c.game
        .msg_chat
        .paint(&mut rendered, &c.assets, &c.fonts, false, 0);
    c.game.msg_chat.tabs[0].lines.clear();
    let mut empty = DoHoa::new(300, 300);
    c.game
        .msg_chat
        .paint(&mut empty, &c.assets, &c.fonts, false, 0);
    let chat = &c.game.msg_chat;
    let (left, top, right, bottom) = (
        chat.x_dia + 4,
        chat.y_dia + 30,
        chat.x_dia + chat.w_dia - 7,
        chat.y_dia + chat.h_dia - 4,
    );
    let mut changed = 0;
    for y in 0..300 {
        for x in 0..300 {
            if rendered.buffer[(y * 300 + x) as usize] != empty.buffer[(y * 300 + x) as usize] {
                assert!(
                    (left..right).contains(&x) && (top..bottom).contains(&y),
                    "text escaped at {x},{y}"
                );
                changed += 1;
            }
        }
    }
    assert!(changed > 0);
}

#[test]
fn fourth_ui_full_minimap_resizes_during_opening_open_and_closing() {
    for initial_ticks in [2, 20] {
        let (mut c, _sent) = canvas(800, 600);
        c.load_map.map_w = 240;
        c.load_map.map_h = 160;
        c.game.mini_full.open(&c.load_map, 800, 600);
        for _ in 0..initial_ticks {
            c.game.mini_full.update(&c.load_map);
        }
        c.resize(300, 300);
        for _ in 0..20 {
            c.game.mini_full.update(&c.load_map);
            assert!(c.game.mini_full.max_x * 3 <= 280);
            assert!(c.game.mini_full.max_y * 3 <= 272);
        }
        assert_eq!(c.game.mini_full.type_end, 0);
        shot(&mut c, &format!("minimap-resize-{initial_ticks}-300.png"));
        c.resize(420, 380);
        assert!(c.game.mini_full.max_x * 3 <= 400);
        assert!(c.game.mini_full.max_y * 3 <= 352);
        c.game.mini_full.close();
        c.resize(300, 300);
        for _ in 0..20 {
            c.game.mini_full.update(&c.load_map);
        }
        assert!(!c.game.mini_full.is_show);
        c.load_map.map_w = 16;
        c.load_map.map_h = 10;
        c.game.mini_full.open(&c.load_map, 300, 300);
        c.resize(420, 380);
        assert_eq!((c.game.mini_full.max_x, c.game.mini_full.max_y), (16, 10));
    }
}
