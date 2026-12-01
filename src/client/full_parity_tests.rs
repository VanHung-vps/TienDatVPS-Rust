//! Correctness regressions for the v403 audit, using the same offline wire fixtures.
use super::*;
use crate::model::social::{LoaiSuKien, ThaoTacCongDong};
use crate::screen::social_screens::{ThaoTacMayChu, ThaoTacMoLy};
use crate::ui::input_dialog::MucDichNhap;
use crate::net::phase4_service::GoiLenhPhu;
use crate::clib::session_me::GoiTin;
use crate::model::social::{BangHoi, DongMayChu};
use crate::game_objects::main_object::BangCuaNhanVat;

fn canvas() -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut c = KhungGame::new(300, 300);
    let (session, sent) = PhienMang::recording();
    c.session = session;
    (c, sent)
}

#[test]
fn invitations_wait_for_explicit_acceptance() {
    for kind in [LoaiSuKien::KetBan, LoaiSuKien::Party, LoaiSuKien::BuySell, LoaiSuKien::ThachDau, LoaiSuKien::MoiVaoClan] {
        let (mut c, sent) = canvas();
        c.game.social.add_event("Guest".into(), kind, "Invitation".into(), 100);
        c.game.event_screen.is_show = true;
        c.game.event_screen.id_select = 1;
        c.game.handle_phase4_key(5, Some(&c.session), &c.fonts, 300, 300);
        assert!(sent.try_recv().is_err(), "opening {kind:?} must not accept it");
        let request = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(request);
        let dialog = c.current_dialog.as_ref().unwrap();
        assert!(dialog.str_info.iter().any(|line| line.contains("Guest")));
        let accept = dialog.cmd_list.iter().find(|cmd| cmd.caption == "Chấp nhận").unwrap().clone();
        c.perform_command(&accept);
        let outgoing: Vec<_> = sent.try_iter().collect(); assert_eq!(outgoing.len(), 1);
        let expected = match kind {
            LoaiSuKien::KetBan => GoiLenhPhu::build_friend(1, "Guest"),
            LoaiSuKien::Party => GoiLenhPhu::build_party(2, "Guest"),
            LoaiSuKien::BuySell => GoiLenhPhu::build_buy_sell(1, "Guest", 0, 0, 0),
            LoaiSuKien::ThachDau => GoiLenhPhu::build_thach_dau(1, "Guest"),
            LoaiSuKien::MoiVaoClan => GoiLenhPhu::build_clan_utf(11, "Guest"),
            _ => unreachable!(),
        };
        assert_eq!((&outgoing[0].command, &outgoing[0].data), (&expected.command, &expected.data));
        assert!(c.current_dialog.is_none());
        assert!(c.game.pending_dialog_text.is_none() && c.game.pending_menu_request.is_none());
    }
}

#[test]
fn chat_event_focuses_the_sender() {
    let (mut c, sent) = canvas();
    c.game.msg_chat.tabs.clear();
    for name in ["Old conversation", "Guest"] {
        c.game.msg_chat.tabs.push(crate::ui::chat::ChiTietChat::new(name, 0));
    }
    c.game.msg_chat.id_select = 0;
    c.game.social.add_event("Guest".into(), LoaiSuKien::Chat, "Message".into(), 1);
    c.game.event_screen.is_show = true;
    c.game.event_screen.id_select = 1;
    c.game.handle_phase4_key(5, Some(&c.session), &c.fonts, 300, 300);
    assert!(c.game.msg_chat.is_show);
    assert_eq!(c.game.msg_chat.tabs[c.game.msg_chat.id_select].name, "Guest");
    assert!(sent.try_recv().is_err());
}

#[test]
fn world_chat_waits_for_fee_confirmation() {
    let (mut c, sent) = canvas();
    c.game.inven.price_chat_world = 99;
    c.game.submit_input_dialog(MucDichNhap::ChatWorld, vec!["Audit message".into()], Some(&c.session), &c.fonts);
    assert!(sent.try_recv().is_err());
    let request = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(request);
    let dialog = c.current_dialog.as_ref().unwrap();
    assert!(dialog.str_info.join(" ").contains("99"));
    let send = dialog.cmd_list.iter().find(|cmd| cmd.caption == "Chat").unwrap().clone();
    c.perform_command(&send);
    let packet = sent.try_recv().unwrap(); let expected = GoiLenhPhu::build_chat_world("Audit message");
    assert_eq!((packet.command, packet.data), (expected.command, expected.data));
    assert!(sent.try_recv().is_err());
}

#[test]
fn friend_removal_waits_for_confirmation() {
    let (mut c, sent) = canvas();
    c.game.social.friends.push(DongMayChu { name: "Guest".into(), ..Default::default() });
    c.game.social.server_list_entries = c.game.social.friends.clone();
    c.game.apply_server_list_action(ThaoTacMayChu::RemoveFriend("Guest".into()), Some(&c.session));
    assert!(sent.try_recv().is_err()); assert_eq!(c.game.social.friends.len(), 1);
    let request = c.game.pending_menu_request.take().unwrap(); c.open_game_menu(request);
    let confirm = c.current_dialog.as_ref().unwrap().cmd_list.iter().find(|cmd| cmd.caption == "Xóa").unwrap().clone();
    c.perform_command(&confirm);
    let expected = GoiLenhPhu::build_friend(3, "Guest");
    let packet = sent.try_recv().unwrap();
    assert_eq!((packet.command, packet.data), (expected.command, expected.data));
    assert!(c.game.social.friends.is_empty() && c.game.social.server_list_entries.is_empty());
    assert!(c.current_dialog.is_none() && c.game.pending_dialog_text.is_none());
}

fn set_clan(c: &mut KhungGame) {
    c.game.player.main.id = 77;
    c.game.player.main.name = "Guest".into();
    let mut clan = BangHoi::new(123, 12, "LAH", 127);
    clan.coin = 100; clan.gold = 5;
    c.game.player.main.my_clan = Some(BangCuaNhanVat { id: 123, id_icon: 12, short_name: "LAH".into(), chuc_vu: 127 });
    c.game.social.my_clan = Some(clan.clone());
    c.game.social.viewed_clan = Some(clan);
    c.game.social.server_list_kind = 4;
    c.game.social.server_list_entries.push(DongMayChu { name: "Guest".into(), clan_chuc_vu: 127, ..Default::default() });
}

#[test]
fn clan_role_and_removal_update_all_copies() {
    let (mut c, _) = canvas();
    set_clan(&mut c);
    let mut update = GoiTin::new_out(69);
    update.write_byte(19); update.write_short(77); update.write_utf("Guest"); update.write_int(123);
    update.write_utf("Guild name"); update.write_utf("LAH"); update.write_short(12); update.write_byte(122);
    c.handle_server_message(update);
    assert_eq!(c.game.player.main.my_clan.as_ref().unwrap().chuc_vu, 122);
    assert_eq!(c.game.social.my_clan.as_ref().unwrap().chuc_vu, 122);
    assert_eq!(c.game.social.server_list_entries[0].clan_chuc_vu, 122);
    let mut remove = GoiTin::new_out(69);
    remove.write_byte(19); remove.write_short(77); remove.write_utf("Guest"); remove.write_int(-1);
    c.handle_server_message(remove);
    assert!(c.game.player.main.my_clan.is_none());
    assert!(c.game.social.my_clan.is_none());
}

#[test]
fn clan_funds_refresh_the_painted_copy() {
    let (mut c, _) = canvas();
    set_clan(&mut c);
    let mut update = GoiTin::new_out(69);
    update.write_byte(15); update.write_byte(0); update.write_byte(1);
    update.write_long(999); update.write_int(77);
    c.handle_server_message(update);
    let my = c.game.social.my_clan.as_ref().unwrap();
    let painted = c.game.social.viewed_clan.as_ref().unwrap();
    assert_eq!((my.coin, my.gold), (999, 77));
    assert_eq!((painted.coin, painted.gold), (999, 77));
}

fn list_reply() -> GoiTin {
    let mut reply = GoiTin::new_out(56);
    reply.write_byte(1); reply.write_utf("Ranking"); reply.write_byte(1); reply.write_int(999); reply.write_byte(20);
    for i in 0..20 {
        reply.write_utf(&format!("Guest {i}"));
        for value in [0, 0, 0] { reply.write_byte(value); }
        reply.write_short(100); reply.write_byte(0); reply.write_byte(1);
        reply.write_utf("Points"); reply.write_short(-1);
    }
    reply
}

#[test]
fn new_ranking_resets_view_and_preserves_personal_rank() {
    let (mut c, _) = canvas();
    c.handle_server_message(list_reply());
    c.game.server_list_screen.id_select = 18;
    c.game.server_list_screen.scroll_y = 400;
    c.handle_server_message(list_reply());
    assert_eq!(c.game.server_list_screen.id_select, 0);
    assert_eq!(c.game.server_list_screen.scroll_y, 0);
    assert_eq!(c.game.social.server_list_entries.len(), 21);
    assert_eq!(c.game.social.server_list_entries.last().unwrap().rank, 999);
    assert_eq!(c.game.social.server_list_entries[19].rank, -1);
}

#[test]
fn long_clan_rules_are_reachable() {
    let (mut c, _) = canvas();
    set_clan(&mut c);
    let rules = (0..90).map(|i| format!("Rule number {i}. ")).collect::<String>();
    c.game.social.viewed_clan.as_mut().unwrap().noi_quy = rules.clone();
    c.game.clan_screen.open();
    c.game.clan_screen.update_content(&c.game.social, &c.fonts);
    for _ in 0..1000 { c.game.clan_screen.handle_key(8); }
    let panel = &c.game.clan_screen;
    let rule_height = c.fonts.tahoma_7_white.split_font_array(&rules, panel.w - 16).len() as i32 * 12;
    assert!(rule_height <= panel.h - 56 + panel.max_scroll);
    assert_eq!(panel.scroll_y, panel.max_scroll);
    assert!(panel.max_scroll > 90);
}

#[test]
fn combo_resets_attack_cooldowns() {
    let (mut c, _) = canvas();
    c.game.skills.delay_skill[0].start(crate::skill::HOTKEY_SKILL, 9000, 1000);
    c.game.skills.delay_skill[0].is_skill_attack = true;
    let mut packet = GoiTin::new_out(-108);
    packet.write_byte(4); packet.write_int(60000);
    c.handle_server_message(packet);
    assert_eq!(c.game.skills.delay_skill[0].value, 0);
    assert_eq!(c.game.combo_time, 60000);
}

#[test]
fn lottery_waits_for_shuffle_and_authoritative_result() {
    let (mut c, _) = canvas();
    let lottery = &mut c.game.lottery_screen;
    lottery.is_show = true; lottery.section = 1; lottery.is_drawing = true;
    lottery.lucky_cup = 0;
    let (x, y) = (lottery.x + lottery.w / 2 - 52, lottery.y + lottery.h / 2 - 4 - 16);
    assert_eq!(lottery.handle_click(x, y), ThaoTacMoLy::None);
    lottery.is_drawing = false; lottery.draw_started = true;
    assert_eq!(lottery.handle_click(x, y), ThaoTacMoLy::PickCup { cup_idx: 0 });
    assert!(!lottery.is_win && lottery.awaiting_result);
    assert_eq!(lottery.handle_click(x, y), ThaoTacMoLy::None);
}

#[test]
fn lottery_loss_uses_java_position_byte() {
    let (mut c, _) = canvas();
    c.game.lottery_screen.is_show = true; c.game.lottery_screen.awaiting_result = true;
    let mut packet = GoiTin::new_out(-91);
    packet.write_byte(2); packet.write_byte(0); packet.write_byte(1); packet.write_byte(4);
    c.handle_server_message(packet);
    // Java uses the first byte after the loss flag.
    assert!(!c.game.lottery_screen.is_win);
    assert_eq!(c.game.lottery_screen.lucky_cup, 1);
    assert!(c.game.lottery_screen.result_ready);
}

#[test]
fn trade_add_and_remove_use_the_java_side() {
    use crate::net::phase4_decoder::decode_buy_sell;
    let (mut c, _) = canvas();
    let packet = |operation: i8, side: i8, id: i16| {
        let mut p = GoiTin::new_out(0);
        p.write_byte(operation); p.write_byte(side); p.write_byte(4);
        p.write_short(id); p.write_short(id); p.write_short(1);
        p
    };
    // Java operation 2 appends each item to side 1 (the partner).
    for id in [10, 20] {
        decode_buy_sell(&mut packet(2, 1, id).reader(), &c.game.inven, &mut c.game.social);
    }
    assert_eq!(c.game.social.trade.partner_items.iter().flatten().map(|i| i.id).collect::<Vec<_>>(), vec![10,20]);
    assert!(c.game.social.trade.my_items.iter().all(Option::is_none));
    decode_buy_sell(&mut packet(3, 1, 20).reader(), &c.game.inven, &mut c.game.social);
    assert_eq!(c.game.social.trade.partner_items.iter().flatten().map(|i| i.id).collect::<Vec<_>>(), vec![10]);
}

fn screenshot(c: &mut KhungGame, name: &str) {
    if let Ok(dir) = std::env::var("KNIGHT_FULL_FIX_DIR") {
        std::fs::create_dir_all(&dir).unwrap();
        let mut frame = DoHoa::new(c.w, c.h); c.paint(&mut frame);
        let mut encoder = png::Encoder::new(std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap(), c.w as u32, c.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        let pixels: Vec<u8> = frame.buffer.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8]).collect();
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    }
}

#[test]
fn member_actions_keep_the_target_and_revalidate_role_and_viewed_clan() {
    use crate::model::social::MenuCongDong;
    let (mut c, sent) = canvas(); set_clan(&mut c);
    let row = DongMayChu { name: "Member".into(), clan_chuc_vu: 122, is_online: 1, ..Default::default() };
    c.game.social.server_list_entries.push(row.clone());
    c.open_social_menu(MenuCongDong::ListRow { kind: 4, row: row.clone() });
    assert_eq!(c.menu2.menu_items.iter().map(|c| c.caption.as_str()).collect::<Vec<_>>(),
        ["Phong/Hạ cấp", "Đuổi thành viên", "Đóng góp", "Thông tin", "Trò chuyện"]);
    let kick = c.menu2.menu_items.iter().find(|c| c.caption == "Đuổi thành viên").unwrap().clone();
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 122;
    c.perform_command(&kick); assert!(sent.try_recv().is_err());
    c.game.social.my_clan.as_mut().unwrap().chuc_vu = 127;
    c.game.social.server_list_clan_id = Some(888);
    c.perform_command(&kick); assert!(sent.try_recv().is_err());
    c.game.social.server_list_clan_id = Some(123);
    c.perform_command(&kick);
    let packet = sent.try_recv().unwrap(); let expected = GoiLenhPhu::build_clan_utf(18, "Member");
    assert_eq!((packet.command, packet.data), (expected.command, expected.data));
    c.perform_social_action(ThaoTacCongDong::Challenge("Opponent".into()));
    let packet = sent.try_recv().unwrap(); assert_eq!(packet.command, -101);
    assert_eq!(packet.reader().read_byte(), Some(0));
}

#[test]
fn friend_reply_preserves_appearance_and_ranking_rows_use_java_height() {
    let (mut c, _) = canvas();
    let mut packet = GoiTin::new_out(35); packet.write_byte(4); packet.write_utf("Bạn bè"); packet.write_byte(0); packet.write_byte(1);
    packet.write_utf("Friend"); for b in [2,3,4] { packet.write_byte(b); } packet.write_short(90);
    packet.write_byte(1); packet.write_byte(7); packet.write_byte(0); packet.write_byte(1); packet.write_short(12); packet.write_utf("LAH"); packet.write_byte(122);
    c.handle_server_message(packet);
    let row = &c.game.social.friends[0]; let preview = row.preview.as_ref().unwrap();
    assert_eq!((preview.head, preview.eye, preview.hair, row.clan_icon), (2,11,4,12));
    assert_eq!(preview.body, 7);
    let mut list = list_reply(); list.data[0] = 2; c.handle_server_message(list);
    assert_eq!(c.game.server_list_screen.h_item, 70);
}

#[test]
fn reward_box_keeps_large_quantities_and_delays_close_until_reveal() {
    for (w,h) in [(300,300),(420,380)] {
        let (mut c, _) = canvas(); c.resize(w,h); c.current_screen = LoaiManHinh::Game;
        let mut packet = GoiTin::new_out(78); packet.write_utf("Nhận thưởng"); packet.write_byte(30);
        for i in 0..30 { packet.write_utf(&format!("Vật phẩm {i}")); packet.write_short(1); packet.write_int(100000 + i); packet.write_byte(3); packet.write_byte(5); packet.write_byte(2); }
        packet.write_utf("Phần thưởng nhận được"); packet.write_byte(0); packet.write_byte(0);
        c.handle_server_message(packet);
        let dialog = c.current_dialog.as_mut().unwrap();
        assert_eq!(dialog.open_box.as_ref().unwrap().quantities[0], 100000);
        assert!(dialog.cmd_list.is_empty());
        for _ in 0..150 { dialog.update(); }
        assert!(dialog.cmd_list.is_empty()); dialog.update();
        assert_eq!(dialog.open_box.as_ref().unwrap().shown, 30);
        assert_eq!(dialog.cmd_list.len(), 1);
        dialog.scroll_text(i32::MAX); assert!(dialog.text_scroll > 0);
        screenshot(&mut c, &format!("rewards-{w}.png"));
        let dialog = c.current_dialog.as_mut().unwrap(); dialog.scroll_text(i32::MIN);
        screenshot(&mut c, &format!("rewards-first-{w}.png"));
    }
}

#[test]
fn trade_partner_stats_scroll_and_own_covered_controls_without_offering() {
    use crate::model::item::{VatPham, ChiTietThuocTinh};
    for (w,h) in [(300,300),(420,380)] {
        let (mut c, sent) = canvas(); c.resize(w,h); c.load_demo_map();
        c.game.social.trade.active = true; c.game.social.trade.partner_name = "Partner".into(); c.game.buy_sell_screen.open();
        c.game.social.trade.partner_items[0] = Some(VatPham { id: 741, item_category: 3, item_name: "Trang bị kiểm tra".into(), color_name_item: 2,
            minfo: (0..60).map(|i| ChiTietThuocTinh::new(i % 20, i as i32 + 1)).collect(), ..Default::default() });
        let screen = &c.game.buy_sell_screen; let ws = screen.w_slot;
        let (x,y) = (screen.x + screen.w / 2 - 3 * ws + ws / 2, screen.y + 17 + 4 * ws + ws / 2);
        c.game.handle_phase4_pointer(x,y,&c.load_map,w,h,Some(&c.session),&c.fonts);
        let details = c.game.buy_sell_screen.details.as_ref().unwrap();
        assert_eq!(details.item.id,741); assert!(details.limit()>0);
        c.px=details.x+10; c.py=details.y+details.h-10; c.on_scroll(i32::MAX);
        let details = c.game.buy_sell_screen.details.as_ref().unwrap(); assert_eq!(details.scroll,details.limit());
        let (dx,dy)=(details.x+10,details.y+details.h-10);
        c.game.handle_phase4_pointer(dx,dy,&c.load_map,w,h,Some(&c.session),&c.fonts);
        assert!(c.game.buy_sell_screen.details.is_some()); assert!(sent.try_recv().is_err());
        screenshot(&mut c, &format!("trade-stats-{w}.png"));
    }
}

#[test]
fn lottery_shuffles_thirty_times_and_accepts_only_one_result() {
    let (mut c, _) = canvas(); c.load_demo_map(); c.game.tab_screen.is_show = false; let lottery = &mut c.game.lottery_screen;
    lottery.is_show=true; lottery.section=1;
    let (x,y)=(lottery.x+lottery.w/2,lottery.y+lottery.h-20);
    assert_eq!(lottery.handle_click(x,y),ThaoTacMoLy::None); assert!(lottery.is_drawing);
    for _ in 0..1000 { lottery.update(); if !lottery.is_drawing {break;} }
    assert!(!lottery.is_drawing); assert!(lottery.draw_tick > 24);
    let (x,y)=(lottery.x+lottery.w/2-52,lottery.y+lottery.h/2-20);
    assert_eq!(lottery.handle_click(x,y),ThaoTacMoLy::PickCup{cup_idx:0});
    let mut packet=GoiTin::new_out(-91); for b in [2,0,1,4] {packet.write_byte(b);} c.handle_server_message(packet.clone());
    assert_eq!(c.game.lottery_screen.lucky_cup,1); assert!(!c.game.lottery_screen.awaiting_result);
    packet.data[2]=3; c.handle_server_message(packet); assert_eq!(c.game.lottery_screen.lucky_cup,1);
    screenshot(&mut c,"lottery-result-300.png");
}

#[test]
fn arena_marker_and_combo_positioned_effects_decode_without_changing_vitals() {
    let (mut c, _) = canvas(); c.game.player.main.id=77; c.game.player.main.hp=1234;
    let mut p=GoiTin::new_out(-92); for b in [0,1] {p.write_byte(b);} c.handle_server_message(p);
    assert!(c.game.effects.arena_buff_dame);
    let mut p=GoiTin::new_out(-92); p.write_byte(2);p.write_byte(1);p.write_short(77);c.handle_server_message(p);
    assert!(c.game.player.main.arena_no); assert_eq!(c.game.player.main.hp,1234);
    let mut p=GoiTin::new_out(-108);p.write_byte(7);p.write_short(12);p.write_short(88);p.write_short(99);c.handle_server_message(p);
    assert_eq!(c.game.world_data_effects[0].0,12);assert_eq!((c.game.world_data_effects[0].1,c.game.world_data_effects[0].2),(88,99));
    let mut p=GoiTin::new_out(-108);p.write_byte(8);p.write_short(13);p.write_byte(0);p.write_short(77);c.handle_server_message(p);
    assert_eq!(c.game.world_data_effects.len(),2);
}
