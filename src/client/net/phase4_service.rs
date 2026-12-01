use crate::clib::session_me::{GoiTin, PhienMang};
use crate::model::item::MonBan;

/// Outbound TCP packet builders for Phase 4 endgame, social, forge & lottery features
/// matching `netcommand/global/GlobalService.java`.
pub struct GoiLenhPhu;

impl GoiLenhPhu {
    pub fn send(session: &PhienMang, msg: GoiTin) {
        session.send_message(msg);
    }

    /// `cmd 35`: Friend request/accept/delete/list.
    pub fn build_friend(sub: i8, name: &str) -> GoiTin {
        let mut m = GoiTin::new_out(35);
        m.write_byte(sub);
        m.write_utf(name);
        m
    }

    /// `cmd 39`: Register account.
    pub fn build_register(user: &str, pass: &str) -> GoiTin {
        let mut m = GoiTin::new_out(39);
        m.write_utf(user);
        m.write_utf(pass);
        m
    }

    /// `cmd 48`: Party create/invite/accept/kick/leave.
    pub fn build_party(sub: i8, name: &str) -> GoiTin {
        let mut m = GoiTin::new_out(48);
        m.write_byte(sub);
        if !name.is_empty() || matches!(sub, 1 | 2 | 3) {
            m.write_utf(name);
        }
        m
    }

    /// `cmd 36`: Player-to-player trade (`sub 0..=8`).
    pub fn build_buy_sell(sub: i8, name: &str, cat: i8, item_id: i16, gold: i32) -> GoiTin {
        let mut m = GoiTin::new_out(36);
        m.write_byte(sub);
        match sub {
            0 | 1 | 8 | 9 => m.write_utf(name),
            2 | 3 => {
                m.write_byte(cat);
                m.write_short(item_id);
            }
            7 => m.write_int(gold),
            _ => {}
        }
        m
    }

    /// `cmd 49`: Request other player equipment inspection or challenge preview.
    pub fn build_other_player_info(name: &str, kind: i8) -> GoiTin {
        let mut m = GoiTin::new_out(49);
        m.write_utf(name);
        m.write_byte(kind);
        m
    }

    /// `cmd 51`: Switch area/channel.
    pub fn build_change_area(area: i8) -> GoiTin {
        let mut m = GoiTin::new_out(51);
        m.write_byte(area);
        m
    }

    /// `cmd 54`: Request area/channel occupancy list.
    pub fn build_request_area() -> GoiTin {
        GoiTin::new_out(54)
    }

    /// `cmd 55`: Persist RMS slot on server.
    pub fn build_save_rms_server(sub: i8, slot: i8, data: &[u8]) -> GoiTin {
        let mut m = GoiTin::new_out(55);
        m.write_byte(sub);
        m.write_byte(slot);
        m.write_short(data.len() as i16);
        for &b in data {
            m.write_byte(b as i8);
        }
        m
    }

    /// `cmd 56`: Request server ranking / list page (`LIST_TOP`, `LIST_CLAN`, etc.).
    pub fn build_set_page(page: i8) -> GoiTin {
        let mut m = GoiTin::new_out(56);
        m.write_byte(page);
        m
    }

    /// `cmd 60`: Trigger NPC bubble chat by ID.
    pub fn build_chat_npc(npc_id: i8) -> GoiTin {
        let mut m = GoiTin::new_out(60);
        m.write_byte(npc_id);
        m
    }

    /// `cmd 65`: Deposit/withdraw storage chest (`action`, `id`, `cat`, `qty`).
    pub fn build_update_char_chest(action: i8, id: i16, cat: i8, qty: i16) -> GoiTin {
        let mut m = GoiTin::new_out(65);
        m.write_byte(action);
        m.write_short(id);
        m.write_byte(cat);
        m.write_short(qty);
        m
    }

    /// `cmd 44`: Deposit/withdraw pet container or feed pet (`action=4`).
    pub fn build_pet_feed(target: (i16, i8), food_id: i16, category: i8) -> GoiTin {
        let mut message = GoiTin::new_out(45);
        message.write_short(target.0);
        message.write_short(food_id);
        message.write_byte(category);
        message.write_byte(target.1);
        message
    }

    pub fn build_update_pet_container(action: i8, id: i16, cat: i8, qty: i16) -> GoiTin {
        let mut m = GoiTin::new_out(44);
        m.write_byte(action);
        m.write_short(id);
        m.write_byte(cat);
        m.write_short(qty);
        m
    }

    /// `cmd 67`: Equipment enhancement / lucky grass slot (`sub`, `item_id`, `category`).
    pub fn build_rebuild_item(sub: i8, item_id: i16, cat: i8) -> GoiTin {
        let mut m = GoiTin::new_out(67);
        m.write_byte(sub);
        m.write_short(item_id);
        m.write_byte(cat);
        m
    }

    /// `cmd -100`: Socket gem (`KhamNgoc`), merge gems, or drill slot.
    pub fn build_kham_ngoc(sub: i8, n: i16, n2: i16, n3: i16, n4: i16) -> GoiTin {
        let mut m = GoiTin::new_out(-100);
        m.write_byte(sub);
        match sub {
            0 => {
                m.write_short(n);
                m.write_short(n2);
                m.write_short(n3);
                m.write_short(n4);
            }
            1 => m.write_short(n),
            2 => {
                m.write_short(n);
                m.write_short(n2);
            }
            _ => {}
        }
        m
    }

    /// `cmd 73`: Transfer upgrade tier (`Replace_Item`).
    pub fn build_replace_item(sub: i8, item_id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(73);
        m.write_byte(sub);
        m.write_short(item_id);
        m
    }

    /// `cmd 77`: Craft / upgrade wings (`Rebuild_Wing`).
    pub fn build_rebuild_wing(sub: i8, id: i32, val: i16) -> GoiTin {
        let mut m = GoiTin::new_out(77);
        m.write_byte(sub);
        m.write_int(id);
        m.write_short(val);
        m
    }

    /// `cmd -97`: Mount / dismount (`useMount`).
    pub fn build_use_mount(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-97);
        m.write_byte(sub);
        m
    }

    /// `cmd 68`: PvP challenge request / accept.
    pub fn build_thach_dau(sub: i8, target: &str) -> GoiTin {
        let mut m = GoiTin::new_out(68);
        m.write_byte(sub);
        m.write_utf(target);
        m
    }

    /// `cmd 69`: Clan simple subcommand (`NextClan` / `InvenClan`).
    pub fn build_clan_sub(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(69);
        m.write_byte(sub);
        m
    }

    /// `cmd 69`: Clan contribute Xu / Gem (`sub 6 or 7`, `amount`) or leader function (`ChucNang_Clan`).
    pub fn build_clan_int(sub: i8, amount: i32) -> GoiTin {
        let mut m = GoiTin::new_out(69);
        m.write_byte(sub);
        m.write_int(amount);
        m
    }

    /// `cmd 69`: Clan string payload (`Add_And_AnS_MemClan`, `info_Mem_Clan`, `Delete_Mem_Clan`, `Change_Slo_NoiQuy_Clan`).
    pub fn build_clan_utf(sub: i8, text: &str) -> GoiTin {
        let mut m = GoiTin::new_out(69);
        m.write_byte(sub);
        m.write_utf(text);
        m
    }

    /// `cmd 69`: Promote/demote clan member (`PhongCap_Clan`).
    pub fn build_clan_promote(sub: i8, role: i8, name: &str) -> GoiTin {
        let mut m = GoiTin::new_out(69);
        m.write_byte(sub);
        m.write_byte(role);
        m.write_utf(name);
        m
    }

    /// `cmd 71`: World / Server broadcast chat.
    pub fn build_chat_world(msg: &str) -> GoiTin {
        let mut m = GoiTin::new_out(71);
        m.write_utf(msg);
        m
    }

    /// `cmd -91`: Lottery minigame actions.
    pub fn build_lottery_action(sub: i8, arg: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-91);
        m.write_byte(sub);
        if sub == 1 || sub == 2 {
            m.write_byte(arg);
        }
        m
    }

    /// `cmd -31`: Reply multi-input prompt from server.
    pub fn build_more_server_info(id_npc: i16, kind: i16, values: &[String]) -> GoiTin {
        let mut m = GoiTin::new_out(-31);
        m.write_short(id_npc);
        m.write_short(kind);
        m.write_byte(values.len() as i8);
        for v in values {
            m.write_utf(v);
        }
        m
    }

    /// `cmd 37`: Join/leave arena action.
    pub fn build_arena(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(37);
        m.write_byte(sub);
        m
    }

    /// `cmd -98`: Ship boost/action.
    pub fn build_use_ship(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-98);
        m.write_byte(sub);
        m
    }

    /// `cmd -102`: Personal player store buy / open.
    pub fn build_store_buy(item_id: i16, seller_id: i16, cat: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-102);
        m.write_byte(2);
        m.write_short(item_id);
        m.write_short(seller_id);
        m.write_byte(cat);
        m
    }

    pub fn build_store_view(seller_id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(-102);
        m.write_byte(1);
        m.write_short(seller_id);
        m
    }

    pub fn build_store_open(offers: &[MonBan], slogan: &str) -> GoiTin {
        let mut m = GoiTin::new_out(-102);
        m.write_byte(0);
        m.write_byte(offers.len() as i8);
        for offer in offers {
            m.write_short(offer.item_id);
            m.write_int(offer.price);
            m.write_short(offer.quantity);
            m.write_byte(offer.category);
        }
        m.write_utf(slogan);
        m
    }

    pub fn build_store_close() -> GoiTin {
        let mut m = GoiTin::new_out(-102);
        m.write_byte(4);
        m
    }

    /// `cmd -105`: Hop_rac combine action (sub only).
    pub fn build_hop_rac_exec(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-105);
        m.write_byte(sub);
        m
    }

    /// `cmd -105`: Hop_rac put/take/craft item (`Hop_rac(byte, short, byte)`).
    pub fn build_hop_rac_item(sub: i8, item_id: i16, cat: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-105);
        m.write_byte(sub);
        m.write_short(item_id);
        m.write_byte(cat);
        m
    }

    /// `cmd -107`: Use material item.
    pub fn build_use_material(id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(-107);
        m.write_short(id);
        m
    }

    /// `cmd -110`: Request mount info.
    pub fn build_request_mount_info(sub: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-110);
        m.write_byte(sub);
        m
    }

    /// `cmd -53`: Recharge card / giftcode submission.
    pub fn build_nap_tien(kind: i16, values: &[String]) -> GoiTin {
        let mut m = GoiTin::new_out(-53);
        m.write_short(kind);
        m.write_byte(values.len() as i8);
        for v in values {
            m.write_utf(v);
        }
        m
    }
}
