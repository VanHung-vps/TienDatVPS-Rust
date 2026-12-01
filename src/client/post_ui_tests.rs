//! Regressions for the F20–F27 UI audit. All network traffic is recorded locally.
use super::*;
use crate::clib::m_image::Anh;
use crate::model::item::VatPham;
use crate::model::rebuild::{VatLieuRen, CheDoRen};
use crate::model::social::{LoaiSuKien, ThaoTacCongDong};
use crate::screen::game_screen::LoaiMenuGame;
use crate::screen::rebuild::{ThaoTacRen, BangRen};
use crate::screen::tab_screen::ThaoTacTab;
use crate::ui::chat::{ChiTietChat, DongTinNhan, ThaoTacChat};
use crate::ui::input_dialog::MucDichNhap;

fn canvas(
    w: i32,
    h: i32,
) -> (
    KhungGame,
    std::sync::mpsc::Receiver<crate::clib::session_me::GoiTin>,
) {
    let mut c = KhungGame::new(w, h);
    let (session, sent) = PhienMang::recording();
    c.session = session;
    c.current_screen = LoaiManHinh::Game;
    (c, sent)
}

fn shot(g: &DoHoa, name: &str) {
    let Ok(root) = std::env::var("KNIGHT_POST_FIX_DIR") else {
        return;
    };
    let path = std::path::PathBuf::from(root).join("screens").join(name);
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

fn render_forge(c: &mut KhungGame) -> DoHoa {
    let mut g = DoHoa::new(c.w, c.h);
    c.game.rebuild_panel.paint(
        &mut g,
        &c.assets,
        &c.fonts,
        &c.game.rebuild,
        &mut c.game.inven,
        0,
        false,
    );
    g
}

fn fixture_material(c: &mut KhungGame, id: i16, have: i16, color: u32) {
    let item = VatPham {
        id: i32::from(id),
        image_id: id,
        item_category: 7,
        item_name: format!("Nguyên liệu {id}"),
        num_potion: have,
        ..Default::default()
    };
    c.game.inven.inventory.push(item.clone());
    c.game.inven.material_tem.insert(id, item);
    // Distinct deterministic icons test data arrival and placement independently of server art.
    c.game.inven.store_loaded_image(
        5500 + id,
        Anh {
            width: 18,
            height: 18,
            pixels: vec![0xFF000000 | color; 18 * 18],
        },
    );
}

#[test]
fn post_ui_all_chat_tabs_remain_visible_and_reachable() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _sent) = canvas(w, h);
        for i in 0..20 {
            c.game
                .msg_chat
                .tabs
                .push(ChiTietChat::new(format!("Player{i}"), 0));
        }
        c.game.msg_chat.is_show = true;
        for selected in 0..c.game.msg_chat.tabs.len() {
            c.game.msg_chat.id_select = selected;
            let tabs = c.game.msg_chat.visible_tabs();
            assert!(tabs.iter().any(|tab| tab.0 == selected));
            assert!(tabs.iter().all(|tab| tab.1 >= c.game.msg_chat.x_dia
                && tab.1 + tab.2 <= c.game.msg_chat.x_dia + c.game.msg_chat.w_dia));
            for (index, x, width) in tabs {
                let y = c.game.msg_chat.y_dia + 10;
                let action = c.game.msg_chat.handle_click(x + width / 2, y, &c.fonts);
                assert_eq!(action, ThaoTacChat::None);
                assert_eq!(c.game.msg_chat.id_select, index);
                c.game.msg_chat.id_select = selected;
            }
        }
        c.game.msg_chat.id_select = 0;
        let mut seen = vec![false; c.game.msg_chat.tabs.len()];
        for _ in 0..20 {
            for (index, _, _) in c.game.msg_chat.visible_tabs() {
                seen[index] = true;
            }
            let chat = &mut c.game.msg_chat;
            chat.handle_click(chat.x_dia + chat.w_dia - 2, chat.y_dia + 10, &c.fonts);
        }
        assert!(
            seen.iter().all(|seen| *seen),
            "paging must not skip any conversation"
        );
        assert_eq!(c.game.msg_chat.id_select, c.game.msg_chat.tabs.len() - 1);
        let mut g = DoHoa::new(w, h);
        c.game.msg_chat.paint(&mut g, &c.assets, &c.fonts, false, 0);
        shot(&g, &format!("chat-last-tab-{w}.png"));
    }
}

#[test]
fn post_ui_chat_wheel_drag_and_arrows_follow_java_history_direction() {
    let (mut c, _sent) = canvas(300, 300);
    c.game.msg_chat.tabs[0].lines = (0..80)
        .map(|n| DongTinNhan {
            text: format!("Tin nhắn {n}"),
            color: 0,
        })
        .collect();
    c.game.msg_chat.is_show = true;
    c.px = 130;
    c.py = 130;
    c.on_scroll(-104);
    assert!(c.game.msg_chat.scroll_line > 0);
    let before = c.game.msg_chat.scroll_line;
    c.game.msg_chat.handle_key(2, &c.fonts);
    assert!(c.game.msg_chat.scroll_line > before);
    c.game.msg_chat.handle_key(8, &c.fonts);
    assert_eq!(c.game.msg_chat.scroll_line, before);
    c.on_scroll(i32::MAX);
    assert_eq!(c.game.msg_chat.scroll_line, 0);
    c.pointer_pressed(130, 110);
    c.pointer_dragged(130, 190);
    c.pointer_released(130, 190);
    c.update();
    assert!(
        c.game.msg_chat.scroll_line > 0,
        "batched drag reaches older messages"
    );
    let previous = c.game.msg_chat.scroll_line;
    c.pointer_pressed(130, 190);
    c.pointer_dragged(130, 110);
    c.pointer_released(130, 110);
    c.update();
    assert!(c.game.msg_chat.scroll_line < previous);
    c.px = 130;
    c.py = 130;
    c.on_scroll(i32::MIN);
    assert_eq!(c.game.msg_chat.scroll_line, c.game.msg_chat.max_scroll());
    let previous = c.game.msg_chat.scroll_line;
    c.start_ok_dialog("Modal owns input");
    c.on_scroll(50);
    assert_eq!(c.game.msg_chat.scroll_line, previous);
}

#[test]
fn post_ui_chat_menu_deletes_only_captured_conversation_and_its_event() {
    let (mut c, sent) = canvas(300, 300);
    for name in ["Alpha", "Beta"] {
        c.game.msg_chat.tabs.push(ChiTietChat::new(name, 0));
        c.game
            .social
            .add_event(name.into(), LoaiSuKien::Chat, "Hello".into(), 0);
    }
    c.game.msg_chat.id_select = 4;
    c.game.msg_chat.is_show = true;
    let chat = &mut c.game.msg_chat;
    let action = chat.handle_click(chat.x_dia + chat.w_dia - 12, chat.y_dia - 14, &c.fonts);
    assert_eq!(action, ThaoTacChat::OpenMenu("Alpha".into()));
    let (x, y) = (
        c.game.msg_chat.x_dia + c.game.msg_chat.w_dia - 12,
        c.game.msg_chat.y_dia - 14,
    );
    c.pointer_pressed(x, y);
    c.pointer_released(x, y);
    c.update();
    assert!(
        c.menu2.is_show_menu,
        "the real pointer dispatch opens the chat menu"
    );
    let _ = sent.try_iter().collect::<Vec<_>>();
    let delete = c
        .menu2
        .menu_items
        .iter()
        .find(|cmd| cmd.caption == "Xóa tab chat")
        .unwrap()
        .clone();
    c.game.msg_chat.id_select = 5;
    c.perform_command(&delete);
    assert!(c.game.msg_chat.is_show);
    assert!(!c.game.msg_chat.tabs.iter().any(|tab| tab.name == "Alpha"));
    assert!(c.game.msg_chat.tabs.iter().any(|tab| tab.name == "Beta"));
    assert!(!c
        .game
        .social
        .events
        .iter()
        .any(|event| event.name_event == "Alpha"));
    assert!(c
        .game
        .social
        .events
        .iter()
        .any(|event| event.name_event == "Beta"));
    c.perform_social_action(ThaoTacCongDong::DeleteChatTab("Tin đến".into()));
    assert_eq!(c.game.msg_chat.tabs[0].name, "Tin đến");
    c.perform_social_action(ThaoTacCongDong::CloseChat);
    assert!(!c.game.msg_chat.is_show);
    assert!(
        sent.try_recv().is_err(),
        "deleting a local chat tab must not send a game transaction"
    );
}

#[test]
fn post_ui_long_chat_inputs_clip_and_show_the_end_without_losing_text() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _sent) = canvas(w, h);
        c.game.chat_bar.is_show = true;
        let mut before = DoHoa::new(w, h);
        before.buffer.fill(0x446688);
        c.game
            .chat_bar
            .paint(&mut before, &c.assets, &c.fonts, w, 0);
        c.game.chat_bar.text = "W".repeat(69) + "Z";
        let mut after = DoHoa::new(w, h);
        after.buffer.fill(0x446688);
        c.game.chat_bar.paint(&mut after, &c.assets, &c.fonts, w, 0);
        let field = &c.game.chat_bar;
        for y in field.y..field.y + field.h {
            for x in field.x + field.w + 1..w {
                let i = (y * w + x) as usize;
                assert_eq!(before.buffer[i], after.buffer[i]);
            }
        }
        assert_eq!(c.game.chat_bar.text.chars().count(), 70);
        shot(&after, &format!("chat-map-long-{w}.png"));
        c.game.msg_chat.is_show = true;
        c.game.msg_chat.id_select = 2;
        let mut before = DoHoa::new(w, h);
        before.buffer.fill(0x446688);
        c.game
            .msg_chat
            .paint(&mut before, &c.assets, &c.fonts, false, 0);
        c.game.msg_chat.tabs[2].reply_text = "W".repeat(69) + "Z";
        let mut after = DoHoa::new(w, h);
        after.buffer.fill(0x446688);
        c.game
            .msg_chat
            .paint(&mut after, &c.assets, &c.fonts, false, 0);
        let chat = &c.game.msg_chat;
        for y in chat.y_dia + chat.h_dia - 24..chat.y_dia + chat.h_dia - 4 {
            for x in chat.x_dia + chat.w_dia + 1..w {
                let i = (y * w + x) as usize;
                assert_eq!(before.buffer[i], after.buffer[i]);
            }
        }
        assert!(before.buffer != after.buffer);
        c.game.msg_chat.backspace();
        assert_eq!(c.game.msg_chat.tabs[2].reply_text, "W".repeat(69));
        shot(&after, &format!("chat-private-long-{w}.png"));
    }
}

#[test]
fn post_ui_forge_drawn_buttons_share_their_click_regions_in_all_modes() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _sent) = canvas(w, h);
        c.game.tab_screen.open_rebuild_tab();
        c.game.tab_screen.select_tab = 1;
        for mode in [
            CheDoRen::Rebuild,
            CheDoRen::ReplacePlus,
            CheDoRen::RebuildWing,
            CheDoRen::KhamNgoc,
            CheDoRen::GhepNgoc,
            CheDoRen::DucLo,
            CheDoRen::Any,
        ] {
            c.game.rebuild.mode = mode;
            let tab = &c.game.tab_screen;
            let buttons = BangRen::buttons(
                &c.game.rebuild,
                w,
                h,
                tab.x_long,
                tab.y_long,
                tab.w_long,
                tab.h_small,
            );
            for (_, expected, x, y) in buttons {
                let actual = c.game.tab_screen.handle_click(
                    x,
                    y,
                    &c.game.player,
                    &c.game.inven,
                    &c.game.skills,
                    &c.game.rebuild,
                    false,
                );
                assert!(
                    matches!(actual,ThaoTacTab::RebuildUiAction(ref action) if *action==expected),
                    "{w}, {mode:?}, expected {expected:?}, got {actual:?}"
                );
            }
        }
        c.game.rebuild.mode = CheDoRen::Rebuild;
        c.game.rebuild.is_dap_nhanh = true;
        let t = &c.game.tab_screen;
        let buttons = BangRen::buttons(
            &c.game.rebuild,
            w,
            h,
            t.x_long,
            t.y_long,
            t.w_long,
            t.h_small,
        );
        assert_eq!(buttons[0].0, "Đập nhanh");
        assert_eq!(buttons[0].1, ThaoTacRen::StartUpgrade { fast: true });
        let mut g = DoHoa::new(w, h);
        c.paint(&mut g);
        shot(&g, &format!("forge-tab-{w}.png"));
        c.game.tab_screen.is_show = false;
        c.game.rebuild_panel.is_show = true;
        let g = render_forge(&mut c);
        shot(&g, &format!("forge-panel-{w}.png"));
        let p = &c.game.rebuild_panel;
        let x = if p.w_info > 0 {
            p.x_info + p.w_info - 8
        } else {
            p.x_begin + p.w_box - 8
        };
        let y = p.y_begin - 18;
        assert_eq!(
            c.game.rebuild_panel.handle_click(x, y, &c.game.rebuild),
            ThaoTacRen::Close
        );
    }
}

#[test]
fn post_ui_wing_uses_seven_native_slots_and_server_requirements() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _sent) = canvas(w, h);
        c.game.rebuild_panel.is_show = true;
        c.game.rebuild.mode = CheDoRen::RebuildWing;
        let before = render_forge(&mut c);
        for id in 0..6 {
            fixture_material(&mut c, id, 2, 0x20AA44 + id as u32 * 4000);
        }
        let wing = VatPham {
            id: 40,
            item_name: "Cánh kiểm tra".into(),
            image_id: 40,
            item_category: 3,
            tier: 9,
            ..Default::default()
        };
        c.game.inven.store_loaded_image(
            2040,
            Anh {
                width: 18,
                height: 18,
                pixels: vec![0xFFFFD020; 18 * 18],
            },
        );
        c.game.rebuild.item_wing = Some(wing);
        c.game.rebuild.data_wing = (0..6)
            .map(|id| VatLieuRen {
                id,
                value_wing: 3,
                ..Default::default()
            })
            .collect();
        c.game.rebuild.num_wing_material_inven = vec![2; 6];
        c.game.rebuild.wing_lv = 42;
        c.game.rebuild.wing_time_use = 7200;
        let p = &c.game.rebuild_panel;
        let positions = BangRen::positions(
            CheDoRen::RebuildWing,
            p.x_begin,
            p.y_begin,
            p.w_box,
            p.h_box,
        );
        assert_eq!(positions.len(), 7);
        assert_eq!(
            positions[6],
            [p.x_begin + p.w_box / 2, p.y_begin + p.h_box / 2]
        );
        assert_eq!(
            BangRen::positions(CheDoRen::ReplacePlus, 0, 0, 166, 186).len(),
            2
        );
        let after = render_forge(&mut c);
        assert!(before.buffer != after.buffer);
        for pos in positions.iter().take(6) {
            assert_ne!(after.buffer[(pos[1] * w + pos[0]) as usize], 0);
        }
        let rows = BangRen::info_lines(&c.game.rebuild, &c.game.inven);
        assert!(rows.iter().any(|row| row.0 == "Lv yêu cầu: 42"));
        assert!(rows.iter().any(|row| row.0.contains("2h")));
        assert_eq!(
            rows.iter()
                .filter(|row| row.0 == "3/2" && row.1 == 6)
                .count(),
            6
        );
        shot(&after, &format!("forge-wing-{w}.png"));
        if w == 300 {
            c.open_game_menu(LoaiMenuGame::RebuildInfo);
            assert!(c.menu2.run_text.as_ref().unwrap().line_colors.contains(&6));
            let mut g = DoHoa::new(w, h);
            c.paint(&mut g);
            shot(&g, "forge-wing-info-300.png");
        }
    }
}

#[test]
fn post_ui_forge_material_requests_and_shortage_colors_follow_loaded_data() {
    let (mut c, _sent) = canvas(420, 380);
    c.game.rebuild_panel.is_show = true;
    c.game.rebuild.item_re = Some(VatPham {
        id: 40,
        item_category: 3,
        tier: 0,
        ..Default::default()
    });
    c.game.rebuild.material_ids = vec![21, 22, 23, 24, 25];
    c.game.rebuild.data_rebuild = vec![VatLieuRen {
        values: vec![3, 2, 1, 1],
        ..Default::default()
    }];
    let before = render_forge(&mut c);
    for id in 21..25 {
        assert!(c.game.inven.pending_material_requests.contains(&id));
    }
    let n = c.game.inven.pending_material_requests.len();
    let _ = render_forge(&mut c);
    assert_eq!(n, c.game.inven.pending_material_requests.len());
    for id in 21..25 {
        fixture_material(
            &mut c,
            id,
            if id == 21 { 1 } else { 10 },
            0x3300FF + id as u32 * 600,
        );
    }
    let after = render_forge(&mut c);
    assert!(before.buffer != after.buffer);
    let rows = BangRen::info_lines(&c.game.rebuild, &c.game.inven);
    assert!(rows.iter().any(|row| row.0.contains("3/1") && row.1 == 6));
    assert!(rows.iter().any(|row| row.0.contains("2/10") && row.1 == 0));
    c.game.rebuild.mode = CheDoRen::Any;
    c.game.rebuild.vec_gem = vec![c.game.inven.material_tem[&21].clone()];
    c.game.rebuild.num_of_gem[0] = "1/3".into();
    c.game.rebuild.num_color[0] = 0;
    assert!(BangRen::info_lines(&c.game.rebuild, &c.game.inven)
        .iter()
        .any(|row| row.0 == "Số lượng: 1/3" && row.1 == 6));
    let missing = render_forge(&mut c);
    c.game.rebuild.num_color[0] = 1;
    let enough = render_forge(&mut c);
    assert!(missing.buffer != enough.buffer);
    shot(&enough, "forge-materials-420.png");
}

#[test]
fn post_ui_compact_forge_information_scrolls_without_changing_npc_mode() {
    let (mut c, _sent) = canvas(300, 300);
    c.game.tab_screen.open_rebuild_tab();
    c.game.tab_screen.select_tab = 1;
    c.game.rebuild.mode = CheDoRen::Any;
    c.game.rebuild.content_show = "Dòng thông tin dài để kiểm tra cuộn. ".repeat(80);
    let action = c.game.tab_screen.handle_click(
        258,
        283,
        &c.game.player,
        &c.game.inven,
        &c.game.skills,
        &c.game.rebuild,
        false,
    );
    assert!(matches!(
        action,
        ThaoTacTab::RebuildUiAction(ThaoTacRen::ShowInfo)
    ));
    c.game
        .apply_rebuild_action(ThaoTacRen::ShowInfo, Some(&c.session));
    let request = c.game.pending_menu_request.take().unwrap();
    c.open_game_menu(request);
    assert!(c.menu2.cmx_lim > 0);
    c.on_scroll(i32::MAX);
    assert_eq!(c.menu2.cmx, c.menu2.cmx_lim);
    assert_eq!(c.game.rebuild.mode, CheDoRen::Any);
}

#[test]
fn post_ui_long_input_forms_scroll_to_the_last_field_and_keep_modal_ownership() {
    for (w, h) in [(300, 300), (420, 380)] {
        let (mut c, _sent) = canvas(w, h);
        c.game.input_dialog.open_multi(
            "Biểu mẫu",
            (0..8).map(|i| format!("Ô nhập {i}")).collect(),
            vec![],
            true,
            "OK",
            MucDichNhap::ServerMoreInfo { id_npc: 1, kind: 1 },
            w,
            h,
            25,
        );
        let f = &c.game.input_dialog;
        let (x, y) = (f.x + 30, f.y + 90);
        c.px = x;
        c.py = y;
        c.on_scroll(i32::MAX);
        assert_eq!(
            c.game.input_dialog.scroll_y,
            c.game.input_dialog.max_scroll_y
        );
        let f = &c.game.input_dialog;
        let last = &f.fields[7];
        let fy = last.y - f.scroll_y + 5;
        assert!(fy < f.y + f.h - 34);
        assert!(fy > f.y + 24);
        c.game.input_dialog.handle_click(x, fy);
        assert_eq!(c.game.input_dialog.focus_idx, 7);
        c.pointer_pressed(x, y);
        c.pointer_dragged(x, y + 80);
        c.pointer_released(x, y + 80);
        c.update();
        assert!(c.game.input_dialog.scroll_y < c.game.input_dialog.max_scroll_y);
        let focus = c.game.input_dialog.focus_idx;
        c.game.input_dialog.handle_click(x, h + 100);
        assert_eq!(c.game.input_dialog.focus_idx, focus);
        c.game.input_dialog.focus_idx = 0;
        for _ in 0..7 {
            c.game.input_dialog.handle_key(8, &c.fonts);
        }
        let f = &c.game.input_dialog;
        assert!(f.fields[7].y + f.fields[7].height - f.scroll_y <= f.y + f.h - 34);
        let mut g = DoHoa::new(w, h);
        c.game
            .input_dialog
            .paint(&mut g, &c.assets, &c.fonts, false, w, h);
        shot(&g, &format!("form-last-field-{w}.png"));
    }
}

#[test]
fn post_ui_wide_forge_information_reaches_the_last_required_material() {
    let (mut c, _sent) = canvas(420, 380);
    c.game.rebuild_panel.is_show = true;
    c.game.rebuild.mode = CheDoRen::RebuildWing;
    for id in 0..6 {
        fixture_material(&mut c, id, 2, 0x55AA00 + id as u32 * 8000);
    }
    c.game.rebuild.data_wing = (0..6)
        .map(|id| VatLieuRen {
            id,
            value_wing: 3,
            ..Default::default()
        })
        .collect();
    c.game.rebuild.num_wing_material_inven = vec![2; 6];
    let first = render_forge(&mut c);
    c.px = c.game.rebuild_panel.x_info + 20;
    c.py = c.game.rebuild_panel.y_info + 35;
    c.on_scroll(i32::MAX);
    assert!(c.game.rebuild_panel.info_scroll > 0);
    let last = render_forge(&mut c);
    assert!(first.buffer != last.buffer);
    shot(&last, "forge-wing-last-material-420.png");
    c.on_scroll(i32::MIN);
    assert_eq!(c.game.rebuild_panel.info_scroll, 0);
    let (x, y) = (c.px, c.py);
    c.pointer_pressed(x, y + 60);
    c.pointer_dragged(x, y);
    c.pointer_released(x, y);
    c.update();
    assert!(c.game.rebuild_panel.info_scroll > 0);
    let scroll = c.game.rebuild_panel.info_scroll;
    c.start_ok_dialog("Modal");
    c.on_scroll(-100);
    assert_eq!(c.game.rebuild_panel.info_scroll, scroll);
}
