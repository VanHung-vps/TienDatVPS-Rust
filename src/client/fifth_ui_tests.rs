//! Correctness regressions for F41–F45. SessionME records requests without a server.
use super::*;
use crate::model::item::{VatPham, CuaHangNpc};
use crate::model::social::LoaiSuKien;
use crate::net::phase3_service::GoiLenhGame;
use crate::screen::game_screen::LoaiMenuGame;
use crate::ui::chat::ChiTietChat;

fn canvas(w: i32, h: i32) -> (KhungGame, std::sync::mpsc::Receiver<GoiTin>) {
    let mut c = KhungGame::new(w, h);
    let (session, sent) = PhienMang::recording();
    c.session = session;
    c.current_screen = LoaiManHinh::Game;
    c.game.social.events.clear();
    c.game.social.unread_events = 0;
    (c, sent)
}

fn shop(c: &mut KhungGame, color: i8) {
    c.game.inven.inventory = (31..=32).map(|id| VatPham {
        id, item_category: 3, type_only_item: 2, item_name: format!("Áo {id}"),
        color_name_item: color, tier: 0, can_sell: 1, ..Default::default()
    }).collect();
    c.game.inven.active_shop = Some(CuaHangNpc { title: "Cửa hàng".into(), kind: LoaiCuaHang::Normal, id_tab: 1, ..Default::default() });
    c.game.tab_screen.open_shop();
    c.game.tab_screen.select_tab = 0;
}

fn choose_bulk(c: &mut KhungGame, color: i8) {
    c.open_game_menu(LoaiMenuGame::ItemContextMenu { idx: 0 });
    let caption = if color == 0 { "Bán hết đồ trắng +0" } else { "Bán hết đồ xanh +0" };
    c.menu2.menu_selected_item = c.menu2.menu_items.iter().position(|command| command.caption == caption).unwrap() as i32;
    c.on_enter();
}

fn agree(c: &KhungGame) -> LenhGiaoDien {
    c.current_dialog.as_ref().unwrap().cmd_list.iter().find(|command| command.caption == "Bán").unwrap().clone()
}

fn shot(c: &mut KhungGame, name: &str) {
    let Ok(directory) = std::env::var("KNIGHT_FIFTH_FIX_DIR") else { return; };
    let mut g = DoHoa::new(c.w, c.h);
    c.paint(&mut g);
    let path = std::path::Path::new(&directory).join("screens").join(name);
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), g.width as u32, g.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let data: Vec<_> = g.buffer.iter().flat_map(|pixel| [((pixel >> 16) & 255) as u8, ((pixel >> 8) & 255) as u8, (pixel & 255) as u8]).collect();
    encoder.write_header().unwrap().write_image_data(&data).unwrap();
}

fn assert_packet(actual: GoiTin, expected: GoiTin) {
    assert_eq!((actual.command, actual.data), (expected.command, expected.data));
}

#[test]
fn fifth_ui_bulk_sale_requires_agreement_can_cancel_and_sends_each_item_once() {
    for (w,h) in [(300,300),(420,380)] {
        for color in [0,1] {
            let (mut c, sent) = canvas(w,h);
            shop(&mut c, color);
            let mut excluded = c.game.inven.inventory[0].clone(); excluded.id=90; excluded.tier=1;
            c.game.inven.inventory.push(excluded);
            choose_bulk(&mut c, color);
            assert!(sent.try_recv().is_err());
            let text=c.current_dialog.as_ref().unwrap().str_info.join(" ");
            assert!(text.contains("2 đồ"));
            shot(&mut c, &format!("bulk-question-{color}-{w}.png"));
            let cancelled=agree(&c);
            let close=c.current_dialog.as_ref().unwrap().cmd_list.last().unwrap().clone();
            c.perform_command(&close);
            c.perform_command(&cancelled);
            assert!(sent.try_recv().is_err());
            choose_bulk(&mut c, color);
            let yes=agree(&c);
            c.perform_command(&yes);
            for id in [31,32] { assert_packet(sent.try_recv().unwrap(), GoiLenhGame::build_delete_item(3,id,1)); }
            assert!(sent.try_recv().is_err());
            c.perform_command(&yes);
            assert!(sent.try_recv().is_err());
        }
    }
}

#[test]
fn fifth_ui_bulk_sale_captures_items_and_rechecks_upgrade_or_removal_before_sending() {
    let (mut c, sent) = canvas(300,300);
    shop(&mut c,0);
    choose_bulk(&mut c,0);
    let yes=agree(&c);
    c.game.inven.inventory.remove(0);
    c.game.inven.inventory[0].tier=1;
    let mut new=c.game.inven.inventory[0].clone(); new.id=33; new.tier=0;
    c.game.inven.inventory.push(new);
    c.perform_command(&yes);
    assert!(sent.try_recv().is_err());
    c.game.inven.inventory.clear();
    c.open_game_menu(LoaiMenuGame::ConfirmSellMoreItems { color: 0 });
    let dialog=c.current_dialog.as_ref().unwrap();
    assert!(dialog.str_info.join(" ").contains("Không còn"));
    assert!(dialog.cmd_list.iter().all(|command| command.index_menu != 116));
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_resale_price_uses_java_color_level_cap_and_category_rules() {
    let (mut c, _sent)=canvas(300,300);
    c.game.inven.price_sell_item=50; c.game.inven.heso_lv=10; c.game.inven.heso_color=20;
    c.game.inven.max_price_item=200; c.game.inven.price_sell_quest=2; c.game.inven.price_sell_potion=5;
    for (category,color,level,count,price) in [
        (3,0,100,1,1),(3,1,100,1,3),(3,2,0,1,70),(3,2,20,1,200),
        (5,0,0,4,8),(4,0,0,99,5),(7,0,0,99,5),
    ] {
        let item=VatPham { item_category:category,color_name_item:color,lv_item:level,num_potion:count,
            price_item:999999,..Default::default() };
        assert_eq!(item.resale_price(&c.game.inven),price);
    }
    c.game.inven.heso_lv=0; c.game.inven.max_price_item=0;
    let item=VatPham { item_category:3,color_name_item:2,lv_item:100,..Default::default() };
    assert_eq!(item.resale_price(&c.game.inven),0);
}

#[test]
fn fifth_ui_individual_sale_question_shows_resale_price_and_preserves_target() {
    for (w,h) in [(300,300),(420,380)] {
        let (mut c,sent)=canvas(w,h);
        shop(&mut c,1);
        c.game.inven.inventory[0].price_item=999999;
        c.open_confirm_sell_dialog(0);
        let text=c.current_dialog.as_ref().unwrap().str_info.join(" ");
        assert!(text.contains("3 vàng") && !text.contains("999"));
        let yes=agree(&c);
        assert!(sent.try_recv().is_err());
        shot(&mut c,&format!("resale-price-{w}.png"));
        c.game.inven.inventory.swap(0,1);
        c.perform_command(&yes);
        assert_packet(sent.try_recv().unwrap(),GoiLenhGame::build_delete_item(3,31,1));
        assert!(sent.try_recv().is_err());
    }
}

#[test]
fn fifth_ui_inventory_hpmp_respects_shared_cooldown_and_other_potions_keep_working() {
    for typ in [0,1] {
        let (mut c,sent)=canvas(300,300);
        c.game.player.main.hp=10; c.game.player.main.max_hp=1000;
        c.game.player.main.mp=10; c.game.player.main.max_mp=1000;
        c.game.inven.inventory=vec![VatPham { id:17,item_category:4,item_name:"Thuốc".into(),type_potion:typ,num_potion:100,..Default::default() }];
        let now=crate::clib::m_system::current_time_millis();
        c.game.skills.delay_potion[typ as usize].start(crate::skill::HOTKEY_POTION,2000,now);
        for _ in 0..3 { c.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx:0 },Some(&c.session),&mut c.is_touch); }
        assert!(sent.try_recv().is_err());
        c.game.skills.delay_potion[typ as usize].update(now+2001);
        c.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx:0 },Some(&c.session),&mut c.is_touch);
        assert_packet(sent.try_recv().unwrap(),GoiLenhGame::build_use_potion(17));
        c.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx:0 },Some(&c.session),&mut c.is_touch);
        assert!(sent.try_recv().is_err());
        c.game.skills.delay_potion[2].start(crate::skill::HOTKEY_POTION,2000,now);
        c.game.inven.inventory[0].type_potion=2;
        c.game.apply_tab_action(ThaoTacTab::UseInventoryItem { idx:0 },Some(&c.session),&mut c.is_touch);
        assert_packet(sent.try_recv().unwrap(),GoiLenhGame::build_use_potion(17));
    }
}

fn incoming(c:&mut KhungGame,channel:&str,text:&str) {
    let mut packet=GoiTin::new_out(34); packet.write_utf(channel); packet.write_utf(text);
    c.handle_server_message(packet);
}

#[test]
fn fifth_ui_chat_events_update_preview_and_badge_without_duplicates_or_sending() {
    let (mut c,sent)=canvas(300,300);
    c.game.social.add_event("Guest".into(),LoaiSuKien::KetBan,"Kết bạn".into(),0);
    for (channel,count) in [("Guest",2),("Bang hội",3),("Nhóm",4)] {
        incoming(&mut c,channel,"Tin nhắn mới rất dài để kiểm tra nội dung xem trước không vượt chiều rộng");
        assert_eq!(c.game.social.unread_events,count);
        let event=c.game.social.events.iter().find(|event| event.kind==LoaiSuKien::Chat && event.name_event==channel).unwrap();
        assert!(event.is_new && !event.is_remove);
        assert!(c.fonts.tahoma_7_white.get_width(&event.content_event)<=c.game.event_screen.w/2);
        incoming(&mut c,channel,"Nội dung cập nhật");
        assert_eq!(c.game.social.unread_events,count);
        assert_eq!(c.game.social.events.iter().filter(|event|event.kind==LoaiSuKien::Chat && event.name_event==channel).count(),1);
    }
    c.game.open_chat_channel("Guest");
    assert_eq!(c.game.social.unread_events,3);
    assert!(c.game.social.events.iter().find(|event|event.kind==LoaiSuKien::KetBan).unwrap().is_new);
    incoming(&mut c,"Guest","Đến sau khi đã đọc");
    assert_eq!(c.game.social.unread_events,4);
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_blank_and_system_messages_do_not_add_unread_events() {
    let (mut c,sent)=canvas(300,300);
    incoming(&mut c,"Guest"," \n ");
    assert!(!c.game.msg_chat.tabs.iter().any(|tab|tab.name=="Guest"));
    incoming(&mut c,"Tin đến","Thông báo hệ thống");
    assert!(c.game.social.events.is_empty());
    assert_eq!(c.game.social.unread_events,0);
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_java_chat_alternates_once_per_message_and_preserves_colors_on_resize() {
    let (mut c,sent)=canvas(420,380);
    for channel in ["Tin đến","Thủ lĩnh","Bang hội"] {
        let index=c.game.msg_chat.tabs.iter().position(|tab|tab.name==channel).unwrap();
        c.game.msg_chat.tabs[index]=ChiTietChat::new(channel,if channel=="Bang hội"{0}else{1});
        incoming(&mut c,channel,&"Dòng đầu dài có chữ tiếng Việt. ".repeat(12));
        assert!(c.game.msg_chat.tabs[index].lines.iter().all(|line|line.color==0));
        let before=c.game.msg_chat.tabs[index].lines.len();
        incoming(&mut c,channel,"Dòng thứ hai");
        assert!(c.game.msg_chat.tabs[index].lines[before..].iter().all(|line|line.color==5));
        c.game.msg_chat.open_channel(channel);
        shot(&mut c,&format!("chat-colors-{index}-420.png"));
    }
    c.resize(300,300);
    for channel in ["Tin đến","Thủ lĩnh","Bang hội"] {
        let tab=c.game.msg_chat.tabs.iter().find(|tab|tab.name==channel).unwrap();
        assert_eq!(tab.lines.last().unwrap().color,5);
    }
    c.game.msg_chat.open_channel("Bang hội");
    shot(&mut c,"chat-colors-300.png");
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_own_private_reply_is_green_and_clan_reply_uses_shared_alternation() {
    let (mut c,sent)=canvas(300,300);
    incoming(&mut c,"Guest","Chào bạn");
    c.game.open_chat_channel("Guest");
    let index=c.game.msg_chat.id_select;
    c.game.msg_chat.tabs[index].reply_text="Chào lại".into();
    c.on_enter();
    assert_packet(sent.try_recv().unwrap(),GoiLenhGame::build_chat_tab("Guest","Chào lại"));
    assert_eq!(c.game.msg_chat.tabs[index].lines.first().unwrap().color,0);
    assert_eq!(c.game.msg_chat.tabs[index].lines.last().unwrap().color,5);
    shot(&mut c,"chat-own-green-300.png");
    incoming(&mut c,"Bang hội","Tin đầu");
    c.game.open_chat_channel("Bang hội");
    let index=c.game.msg_chat.id_select;
    c.game.msg_chat.tabs[index].reply_text="Tin trả lời".into();
    c.on_enter();
    assert_eq!(c.game.msg_chat.tabs[index].lines.last().unwrap().color,5);
    incoming(&mut c,"Bang hội","Tin tiếp theo");
    assert_eq!(c.game.msg_chat.tabs[index].lines.last().unwrap().color,0);
    assert_packet(sent.try_recv().unwrap(),GoiLenhGame::build_chat_tab("Bang hội","Tin trả lời"));
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_java_guild_channel_stays_in_the_existing_tab() {
    let (mut c, sent) = canvas(300, 300);
    incoming(&mut c, "Bang Hội", "Người chơi: Chào bang");
    assert_eq!(c.game.msg_chat.tabs.len(), 4);
    c.game.open_chat_channel("Bang hội");
    let index = c.game.msg_chat.id_select;
    let tab = &mut c.game.msg_chat.tabs[index];
    assert_eq!(tab.lines[0].text, "Người chơi: Chào bang");
    tab.reply_text = "Chào bang".into();
    c.on_enter();
    assert_packet(sent.try_recv().unwrap(), GoiLenhGame::build_chat_tab("Bang Hội", "Chào bang"));
}

#[test]
fn fifth_ui_event_inbox_opens_the_world_channel_history() {
    let (mut c, sent) = canvas(300, 300);
    let mut notice = GoiTin::new_out(53);
    notice.write_utf("Người chơi: Xin chào");
    notice.write_byte(1);
    c.handle_server_message(notice);
    assert_eq!(c.game.hud.server_banner, "Người chơi: Xin chào");
    assert!(c.game.social.events.is_empty());
    assert_eq!(c.game.social.unread_events, 0);
    incoming(&mut c, "Thủ lĩnh", "Thông báo: ae onl vui");
    c.game.event_screen.is_show = true;
    shot(&mut c, "event-inbox-world-300.png");
    let list = &c.game.event_screen;
    let (x, y) = (list.x + 45, list.y + 32);
    c.game.handle_phase4_pointer(x, y, &c.load_map, 300, 300, Some(&c.session), &c.fonts);
    assert!(!c.game.event_screen.is_show);
    assert!(c.game.msg_chat.is_show);
    let inbox = &c.game.msg_chat.tabs[c.game.msg_chat.id_select];
    assert_eq!(inbox.name, "Tin đến");
    assert!(inbox.lines.iter().any(|line| line.text == "Kênh TG - Người chơi: Xin chào"));
    shot(&mut c, "chat-inbox-world-300.png");
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_plain_server_notices_reach_world_history_without_hp_or_mp_status() {
    let (mut c, sent) = canvas(300, 300);
    let receive_notice = |c: &mut KhungGame, text: &str| {
        let mut packet = GoiTin::new_out(37);
        packet.write_utf(text);
        packet.write_utf("");
        packet.write_byte(0);
        c.handle_server_message(packet);
    };

    receive_notice(&mut c, "Máy chủ sắp mở sự kiện");
    let inbox = &c.game.msg_chat.tabs[0];
    assert_eq!(inbox.lines.last().unwrap().text, "Kênh TG - Máy chủ sắp mở sự kiện");
    let before = inbox.lines.len();
    for text in ["Đã hồi 100 HP", "Không đủ MP", "HP: 100 / MP: 250", "Xin chờ", " Xin Chờ… "] {
        receive_notice(&mut c, text);
        assert_eq!(c.game.msg_chat.tabs[0].lines.len(), before);
        assert_eq!(c.game.msg_chat.inbox_preview, "Máy chủ sắp mở sự kiện");
    }
    let mut banner = GoiTin::new_out(53);
    banner.write_utf("Xin chờ...");
    banner.write_byte(1);
    c.handle_server_message(banner);
    assert_eq!(c.game.msg_chat.tabs[0].lines.len(), before);
    assert_ne!(c.game.hud.server_banner, "Xin chờ...");
    assert!(sent.try_recv().is_err());
}

#[test]
fn fifth_ui_map_chat_and_system_history_share_the_java_color_sequence() {
    let (mut c,sent)=canvas(300,300);
    c.game.msg_chat.tabs[0]=ChiTietChat::new("Tin đến",1);
    let mut popup=GoiTin::new_out(27);
    popup.write_short(c.game.player.main.id as i16); popup.write_byte(CAT_PLAYER); popup.write_utf("Chat trên bản đồ");
    c.handle_server_message(popup);

    let previous_preview = c.game.msg_chat.inbox_preview.clone();
    for message in ["Hồi phục 300 HP", "Hồi phục 250 MP"] {
        let mut notice = GoiTin::new_out(53);
        notice.write_utf(message);
        notice.write_byte(0);
        c.handle_server_message(notice);
        assert_eq!(c.game.info_char_banner.as_ref().map(|(text, _)| text.as_str()), Some(message));
        assert_eq!(c.game.msg_chat.tabs[0].lines.len(), 1);
        assert_eq!(c.game.msg_chat.inbox_preview, previous_preview);
    }

    incoming(&mut c, "Tin đến", "Tin hệ thống");
    let lines=&c.game.msg_chat.tabs[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines.first().unwrap().color,0);
    assert_eq!(lines.last().unwrap().color,5);
    assert!(c.game.social.events.is_empty());
    assert!(sent.try_recv().is_err());
}
