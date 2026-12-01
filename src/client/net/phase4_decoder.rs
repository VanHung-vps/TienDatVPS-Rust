use crate::clib::session_me::DocGoiTin;
use crate::game_objects::main_object::{CAT_PLAYER, DoiTuongGame};
use crate::model::item::{HanhTrang, ChiTietThuocTinh, VatPham, CuaHangNpc, LoaiCuaHang};
use crate::model::rebuild::{VatLieuRen, CheDoRen, TrangThaiRen};
use crate::model::social::{
    LoaiSuKien, BangHoi, NhomChoi, ThanhTichBang, ThanhVienNhom, DongMayChu, CongDong,
};
use crate::screen::info_other_player::XemTruocPet;

/// Decodes `cmd 61` (`name_server`): worldmap region names, quest item names & forge material/upgrade table.
pub fn decode_name_server(r: &mut DocGoiTin, world_names: &mut Vec<String>, quest_item_names: &mut Vec<String>, rebuild: &mut TrangThaiRen) {
    let Some(n_map) = r.read_unsigned_byte() else { return };
    world_names.clear();
    for _ in 0..n_map {
        world_names.push(r.read_utf().unwrap_or_default());
    }
    let n_q = r.read_byte().unwrap_or(0).max(0) as usize;
    quest_item_names.clear();
    for _ in 0..n_q {
        quest_item_names.push(r.read_utf().unwrap_or_default());
    }
    let n_mat = r.read_byte().unwrap_or(0).max(0) as usize;
    rebuild.material_ids.clear();
    rebuild.material_names.clear();
    for _ in 0..n_mat {
        if let Some(mid) = r.read_short() {
            rebuild.material_ids.push(mid);
        }
    }
    let n_rows = r.read_byte().unwrap_or(0).max(0) as usize;
    rebuild.data_rebuild.clear();
    for _ in 0..n_rows {
        let Some(lv) = r.read_byte() else { break };
        let coin = r.read_int().unwrap_or(0);
        let gold = r.read_short().unwrap_or(0) as i32;
        let mut values = Vec::with_capacity(4);
        for _ in 0..4 {
            values.push(r.read_byte().unwrap_or(0) as u8);
        }
        rebuild.data_rebuild.push(VatLieuRen {
            lv,
            price_coin: coin,
            price_gold: gold,
            values,
            ..Default::default()
        });
    }
}

pub fn decode_lottery_rewards(r: &mut DocGoiTin, inven: &HanhTrang) -> Option<Vec<VatPham>> {
    let count = usize::try_from(r.read_byte()?).ok()?;
    let mut rewards = Vec::with_capacity(count);
    for _ in 0..count {
        let item = match r.read_byte()? {
            3 => {
                let item_name = r.read_utf()?;
                let class_char_item = r.read_byte()?;
                let id = i32::from(r.read_short()?);
                let type_only_item = r.read_byte()?;
                let image_id = r.read_short()?;
                let tier = r.read_byte()?;
                let lv_item = r.read_short()?;
                let color_name_item = r.read_byte()?;
                let count = usize::try_from(r.read_byte()?).ok()?;
                let mut minfo = Vec::with_capacity(count);
                for _ in 0..count {
                    minfo.push(ChiTietThuocTinh::new(r.read_unsigned_byte()? as usize, r.read_int()?));
                }
                VatPham {
                    item_name, class_char_item, id, type_only_item, image_id, tier,
                    lv_item, color_name_item, minfo, item_category: 3, ..Default::default()
                }
            }
            4 => {
                let id = r.read_short()?;
                let quantity = r.read_short()?;
                let template = inven.potion_tem.get(&id);
                VatPham {
                    id: i32::from(id),
                    image_id: template.map_or(0, |item| item.icon_id),
                    item_name: template.map_or_else(|| format!("Vật phẩm #{id}"), |item| item.name.clone()),
                    num_potion: quantity,
                    item_category: 4,
                    ..Default::default()
                }
            }
            7 => {
                let id = r.read_short()?;
                let quantity = r.read_short()?;
                let mut item = inven.material_tem.get(&id).cloned().unwrap_or_else(|| VatPham {
                    id: i32::from(id),
                    item_name: format!("Nguyên liệu #{id}"),
                    item_category: 7,
                    ..Default::default()
                });
                item.num_potion = quantity;
                item
            }
            _ => return None,
        };
        rewards.push(item);
    }
    Some(rewards)
}

/// Dialogue notification returned by forge/upgrade packets (`cmd 67, 73, 77`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoaiHopCuongHoa {
    NpcInfo(String),
    ReplaceConfirm(String),
}

/// Decodes `cmd 67` (`Rebuild_Item`).
pub fn decode_rebuild_item(r: &mut DocGoiTin, inven: &HanhTrang, rebuild: &mut TrangThaiRen) -> Option<LoaiHopCuongHoa> {
    let sub = r.read_byte()?;
    match sub {
        0 => {
            rebuild.mode = CheDoRen::Rebuild;
            let id = r.read_short()?;
            let cat = r.read_byte()?;
            if cat == 3 {
                rebuild.item_re = inven.find_inventory(3, i32::from(id)).cloned();
            } else {
                rebuild.is_lucky = true;
                rebuild.selected_luck = (cat == 7 && id > 0).then_some(id);
            }
            rebuild.ti_le_may_man = r.read_utf().unwrap_or_default();
        }
        1 => {
            let cat = r.read_byte()?;
            if cat == 3 {
                rebuild.item_re = None;
            } else {
                rebuild.is_lucky = false;
                rebuild.selected_luck = None;
            }
            rebuild.ti_le_may_man = r.read_utf().unwrap_or_default();
        }
        2 | 5 => {
            let result = r.read_byte();
            if let Some(code @ (3 | 4)) = result {
                rebuild.server_result = (rebuild.server_result.0.wrapping_add(1), code);
            }
            rebuild.is_begin_eff = 1;
            rebuild.is_next_rebuild = result.unwrap_or(3);
            rebuild.content_show = r.read_utf().unwrap_or_default();
        }
        3 => {
            return Some(LoaiHopCuongHoa::NpcInfo(r.read_utf().unwrap_or_default()));
        }
        4 => {
            rebuild.mode = CheDoRen::Any;
            let id1 = r.read_short()?;
            let _id2 = r.read_short()?;
            let _info = r.read_utf().unwrap_or_default();
            let cat = r.read_byte()?;
            rebuild.item_re = inven.find_inventory(cat, id1 as i32).cloned().or_else(|| {
                Some(VatPham {
                    id: id1 as i32,
                    item_category: cat,
                    ..Default::default()
                })
            });
        }
        6 => {
            rebuild.item_re = None;
        }
        _ => {}
    }
    None
}

/// Decodes `cmd 73` (`ReplacePlusItem`).
pub fn decode_replace_plus(r: &mut DocGoiTin, inven: &HanhTrang, rebuild: &mut TrangThaiRen) -> Option<LoaiHopCuongHoa> {
    let sub = r.read_byte()?;
    rebuild.mode = CheDoRen::ReplacePlus;
    match sub {
        0 => {
            let id = r.read_short()?;
            let slot = r.read_byte()?;
            if let Some(it) = inven.find_inventory(3, id as i32).cloned() {
                if slot == 1 {
                    rebuild.item_plus = Some(it);
                } else {
                    rebuild.item_free = Some(it);
                }
            }
        }
        1 => {
            let fee = r.read_short().unwrap_or(0);
            if let (Some(a), Some(b)) = (&rebuild.item_plus, &rebuild.item_free) {
                return Some(LoaiHopCuongHoa::ReplaceConfirm(format!(
                    "Bạn muốn chuyển cấp {} qua {}? Phí: {} Ngọc.",
                    a.display_name(),
                    b.display_name(),
                    fee
                )));
            }
        }
        2 => {
            rebuild.content_show = r.read_utf().unwrap_or_default();
            rebuild.is_begin_eff = 1;
        }
        3 => return Some(LoaiHopCuongHoa::NpcInfo(r.read_utf().unwrap_or_default())),
        _ => {}
    }
    None
}

/// Decodes `cmd -100` (`khamNgoc`).
pub fn decode_kham_ngoc(r: &mut DocGoiTin, inven: &HanhTrang, rebuild: &mut TrangThaiRen) {
    rebuild.mode = CheDoRen::KhamNgoc;
    rebuild.is_begin_eff = 1;
    rebuild.is_next_rebuild = r.read_byte().unwrap_or(3);
    rebuild.content_show = r.read_utf().unwrap_or_default();
    rebuild.vec_gem.clear();
    let id = r.read_short().unwrap_or(-1);
    let cat = r.read_byte().unwrap_or(-1);
    if id != -1 && cat == 7 {
        rebuild.item_re = inven.material_tem.get(&id).cloned().or_else(|| {
            Some(VatPham {
                id: id as i32,
                item_category: 7,
                ..Default::default()
            })
        });
    }
}

/// Decodes `cmd 77` (`Rebuild_Wing`).
pub fn decode_rebuild_wing(r: &mut DocGoiTin, inven: &HanhTrang, rebuild: &mut TrangThaiRen) -> Option<(bool, String)> {
    let sub = r.read_byte()?;
    rebuild.mode = CheDoRen::RebuildWing;
    match sub {
        0 => {
            rebuild.wing_is_che_tao = r.read_int().unwrap_or(0);
            rebuild.wing_name = r.read_utf().unwrap_or_default();
            rebuild.wing_price = r.read_int().unwrap_or(0);
            rebuild.wing_lv = r.read_short().unwrap_or(0);
            rebuild.wing_time_use = r.read_int().unwrap_or(0);
            let n = r.read_byte().unwrap_or(0).max(0) as usize;
            rebuild.data_wing.clear();
            rebuild.num_wing_material_inven.clear();
            for _ in 0..n {
                let id = r.read_short().unwrap_or(0);
                let qty = r.read_short().unwrap_or(0);
                let have = inven
                    .find_inventory(7, id as i32)
                    .map(|it| it.num_potion as i32)
                    .unwrap_or(0);
                rebuild.data_wing.push(VatLieuRen { id, value_wing: qty, ..Default::default() });
                rebuild.num_wing_material_inven.push(have);
            }
        }
        1 => {
            let title = r.read_utf().unwrap_or_else(|| "Chế tạo Cánh".into());
            rebuild.item_wing = None;
            return Some((true, title));
        }
        2 => {
            let id = r.read_short().unwrap_or(-1);
            rebuild.item_wing = if id == -1 { None } else { inven.find_inventory(3, id as i32).cloned() };
        }
        4 => return Some((false, r.read_utf().unwrap_or_default())),
        5 => {
            rebuild.content_show = r.read_utf().unwrap_or_default();
            let _id_ok = r.read_short();
            rebuild.is_begin_eff = 1;
        }
        6 => {
            rebuild.item_wing = None;
            rebuild.data_wing.clear();
        }
        _ => {}
    }
    None
}

/// Decodes `cmd -105` (`onHopRac`).
pub fn decode_hop_rac(r: &mut DocGoiTin, inven: &HanhTrang, rebuild: &mut TrangThaiRen) {
    let Some(sub) = r.read_byte() else { return };
    rebuild.mode = CheDoRen::Any;
    match sub {
        0 => {
            rebuild.vec_gem.clear();
            let n = r.read_byte().unwrap_or(0).max(0) as usize;
            let id = r.read_short().unwrap_or(-1);
            for _ in 0..n {
                rebuild.vec_gem.push(inven.material_tem.get(&id).cloned().unwrap_or_else(|| VatPham {
                    id: id as i32,
                    item_category: 7,
                    ..Default::default()
                }));
            }
        }
        1 => rebuild.vec_gem.clear(),
        2 => {
            rebuild.is_begin_eff = 1;
            rebuild.is_next_rebuild = r.read_byte().unwrap_or(3);
            rebuild.content_show = r.read_utf().unwrap_or_default();
            rebuild.vec_gem.clear();
            let id = r.read_short().unwrap_or(-1);
            let cat = r.read_byte().unwrap_or(-1);
            if id != -1 && cat == 7 {
                rebuild.item_re = inven.material_tem.get(&id).cloned();
            }
        }
        4 => {
            let n = r.read_byte().unwrap_or(0).max(0).min(5) as usize;
            rebuild.vec_gem.clear();
            for i in 0..n {
                let id = r.read_short().unwrap_or(-1);
                let qty = r.read_short().unwrap_or(0);
                if id != -1 {
                    rebuild.num_of_gem[i] = format!("{qty}");
                    rebuild.vec_gem.push(inven.material_tem.get(&id).cloned().unwrap_or_else(|| VatPham {
                        id: id as i32,
                        item_category: 7,
                        ..Default::default()
                    }));
                }
            }
        }
        5 => {
            rebuild.is_begin_eff = 1;
            rebuild.item_re = None;
            rebuild.is_next_rebuild = r.read_byte().unwrap_or(3);
            rebuild.content_show = r.read_utf().unwrap_or_default();
            rebuild.vec_gem.clear();
            if let Some(id) = r.read_short() {
                rebuild.item_re = inven.find_inventory(3, id as i32).cloned();
            }
        }
        _ => {}
    }
}

/// Decodes `cmd 35` (`Friend`).
pub fn decode_friend(r: &mut DocGoiTin, social: &mut CongDong) -> Option<String> {
    let sub = r.read_byte()?;
    if sub == 0 {
        let name = r.read_utf().unwrap_or_default();
        social.add_event(name, LoaiSuKien::KetBan, "Lời mời kết bạn".into(), 0);
        return None;
    }
    if sub == 1 || sub == 4 {
        let mut title = "Danh sách Bạn bè".to_string();
        if sub == 4 {
            title = r.read_utf().unwrap_or(title);
            let _ = r.read_byte();
        }
        let n = if sub == 4 { r.read_unsigned_byte().unwrap_or(0) as usize } else { 1 };
        let mut list = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.read_utf().unwrap_or_default();
            let head = r.read_byte().unwrap_or(0);
            let eye = r.read_byte().unwrap_or(0);
            let hair = r.read_byte().unwrap_or(0);
            let lv = r.read_short().unwrap_or(1);
            let wear_n = r.read_byte().unwrap_or(0).max(0) as usize;
            let mut wearing = [-1; 12];
            for _ in 0..wear_n {
                let part = r.read_byte().unwrap_or(-1); let slot = r.read_byte().unwrap_or(-1);
                if let Some(value) = usize::try_from(slot).ok().and_then(|i| wearing.get_mut(i)) { *value = part; }
            }
            let mut preview = DoiTuongGame::new_player(0, 0, &name, 0, 0);
            preview.set_info(i16::from(head), i16::from(eye), i16::from(hair));
            preview.set_wearing_list_char(&wearing);
            let online = r.read_byte().unwrap_or(0);
            let clan_icon = r.read_short().unwrap_or(-1);
            let clan_short = if clan_icon >= 0 {
                let s = r.read_utf().unwrap_or_default();
                let _cv = r.read_byte();
                s
            } else {
                String::new()
            };
            list.push(DongMayChu {
                name,
                info: format!("Lv.{lv}"),
                lv,
                clan_short, clan_icon, preview: Some(preview),
                is_online: online,
                ..Default::default()
            });
        }
        if sub == 1 {
            if let Some(first) = list.first() {
                social.friends.push(first.clone());
                return Some(format!("{} đã chấp nhận kết bạn!", first.name));
            }
        } else {
            social.friends = list.clone();
            social.server_list_kind = 0;
            social.server_list_title = title;
            social.server_list_entries = list;
            social.server_list_open = true;
        }
    }
    None
}

/// Decodes `cmd 48` (`Party`).
pub fn decode_party(r: &mut DocGoiTin, me: &DoiTuongGame, map_id: i32, area: i8, social: &mut CongDong) -> Option<String> {
    let sub = r.read_byte()?;
    match sub {
        0 => {
            social.party = Some(NhomChoi::new(me.name.clone(), me.lv, map_id, area));
            Some("Vừa tạo nhóm thành công!".into())
        }
        1 => {
            let leader = r.read_utf().unwrap_or_default();
            social.add_event(leader, LoaiSuKien::Party, "Mời bạn vào nhóm".into(), 0);
            None
        }
        2 => {
            let count = usize::try_from(r.read_byte()?).ok()?;
            let mut members = Vec::with_capacity(count);
            for _ in 0..count {
                let name = r.read_utf()?;
                let lv = r.read_short()?;
                let map_id = i32::from(r.read_unsigned_byte()?);
                let area = r.read_byte()?;
                let mut member = ThanhVienNhom::new(name, lv, map_id, area);
                if let Some(old) = social.party.as_ref().and_then(|party| {
                    party.members.iter().find(|old| {
                        !old.is_remove && old.id_map == map_id && old.id_area == area
                            && old.name.eq_ignore_ascii_case(&member.name)
                    })
                }) {
                    if let Some((x, y)) = old.position {
                        member.set_position(x, y, old.hp, old.max_hp);
                    }
                }
                members.push(member);
            }
            let leader_name = members.first().map(|leader| leader.name.clone());
            social.party = leader_name.map(|name_main| NhomChoi { name_main, members, is_clear: false });
            None
        }
        3 => {
            social.party = None;
            Some("Bạn đã bị mời khỏi nhóm.".into())
        }
        4 => {
            social.party = None;
            Some("Nhóm đã giải tán.".into())
        }
        5 => {
            social.party = None;
            Some("Bạn đã rời khỏi nhóm.".into())
        }
        _ => None,
    }
}

/// Decodes `cmd 36` (`Buy_Sell` player-to-player trade). Returns `(open_trade_ui, close_notice)`.
pub fn decode_buy_sell(r: &mut DocGoiTin, inven: &HanhTrang, social: &mut CongDong) -> (bool, Option<String>) {
    let Some(sub) = r.read_byte() else { return (false, None) };
    match sub {
        0 => {
            let name = r.read_utf().unwrap_or_default();
            social.add_event(name, LoaiSuKien::BuySell, "Lời mời giao dịch".into(), 0);
            (false, None)
        }
        1 => {
            let partner = r.read_utf().unwrap_or_default();
            social.trade = Default::default();
            social.trade.active = true;
            social.trade.partner_name = partner;
            social.trade.type_lock = -1;
            social.trade.type_action = -1;
            (true, None)
        }
        2 | 3 => {
            let side = r.read_byte().unwrap_or(-1);
            let cat = r.read_byte().unwrap_or(3);
            let id = r.read_short().unwrap_or(0);
            let icon = r.read_short().unwrap_or(0);
            let mut item = VatPham {
                id: id as i32,
                image_id: icon,
                item_category: cat,
                ..Default::default()
            };
            if cat == 4 {
                item.num_potion = r.read_short().unwrap_or(1);
                if let Some(tpl) = inven.potion_tem.get(&id) {
                    item.item_name = tpl.name.clone();
                    item.content = tpl.content.clone();
                }
            } else if cat == 3 {
                item.item_name = r.read_utf().unwrap_or_default();
                item.class_char_item = r.read_byte().unwrap_or(0);
                item.type_only_item = r.read_byte().unwrap_or(0);
                item.lv_item = r.read_short().unwrap_or(1);
                item.tier = r.read_byte().unwrap_or(0);
                let n = r.read_byte().unwrap_or(0).max(0) as usize;
                for _ in 0..n {
                    let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                    let aval = r.read_int().unwrap_or(0);
                    item.minfo.push(ChiTietThuocTinh::new(aid, aval));
                }
            } else if cat == 7 {
                item.num_potion = r.read_short().unwrap_or(1);
                if let Some(m) = inven.material_tem.get(&id) {
                    item.item_name = m.item_name.clone();
                    item.content = m.content.clone();
                }
            }
            let items = match side { 0 => &mut social.trade.my_items, 1 => &mut social.trade.partner_items, _ => return (false, None) };
            if sub == 3 {
                if let Some(slot) = items.iter_mut().find(|slot| slot.as_ref().is_some_and(|it| (it.item_category, it.id) == (cat, i32::from(id)))) {
                    *slot = None;
                }
            } else if let Some(slot) = items.iter_mut().find(|slot| slot.as_ref().is_some_and(|it| (it.item_category, it.id) == (cat, i32::from(id)))) {
                // Replace a locally staged offer when its authoritative echo arrives.
                *slot = Some(item);
            } else if let Some(slot) = items.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(item);
            }
            (false, None)
        }
        4 => {
            social.trade.type_lock = r.read_byte().unwrap_or(0);
            (false, None)
        }
        5 => {
            let st = r.read_byte().unwrap_or(0);
            if st == 0 {
                social.trade.type_action = 0;
                (false, None)
            } else if st == 1 {
                social.trade.type_action = 1;
                (false, None)
            } else {
                social.trade.active = false;
                (false, Some("Giao dịch thành công!".into()))
            }
        }
        6 => {
            social.trade.active = false;
            (false, Some("Giao dịch đã bị hủy.".into()))
        }
        7 => {
            social.trade.partner_gold = r.read_int().unwrap_or(0);
            (false, None)
        }
        8 => {
            social.trade.my_gold = r.read_int().unwrap_or(0);
            (false, None)
        }
        9 => {
            social.trade.chat_partner = r.read_utf().unwrap_or_default();
            (false, None)
        }
        _ => (false, None),
    }
}

/// Decodes `cmd 56` (`List_Server`).
pub fn decode_list_server(r: &mut DocGoiTin, social: &mut CongDong) -> Option<()> {
    let kind = r.read_byte()?;
    let title = r.read_utf()?;
    let page = r.read_byte()?;
    let personal_rank = r.read_int()?;
    let count = r.read_unsigned_byte()? as usize;
    let mut entries = Vec::with_capacity(count);
    if kind == 3 {
        for idx in 0..count {
            let name = r.read_utf()?;
            let id_clan = r.read_int()?;
            let icon = r.read_short()?;
            let short = r.read_utf()?;
            let slogan = r.read_utf()?;
            entries.push(DongMayChu {
                name,
                clan_id: id_clan,
                clan_icon: icon,
                clan_short: short,
                slogan,
                rank: if personal_rank > count as i32 && idx + 1 == count { personal_rank } else { idx as i32 },
                is_clan_row: true,
                is_online: 1,
                ..Default::default()
            });
        }
    } else {
        for idx in 0..count {
            let name = r.read_utf()?;
            let head = r.read_byte()?;
            let eye = r.read_byte()?;
            let hair = r.read_byte()?;
            let lv = r.read_short()?;
            let w_n = r.read_byte()?.max(0) as usize;
            let mut wearing = [-1; 12];
            for _ in 0..w_n {
                let part = r.read_byte()?;
                let slot = r.read_byte()?;
                if let Some(place) = usize::try_from(slot).ok().and_then(|slot| wearing.get_mut(slot)) { *place = part; }
            }
            let online = r.read_byte()?;
            let info = r.read_utf()?;
            let clan_icon = r.read_short()?;
            let mut clan_short = String::new();
            let mut chuc_vu = 122;
            if clan_icon >= 0 {
                clan_short = r.read_utf()?;
                chuc_vu = r.read_byte()?;
            }
            let mut preview = DoiTuongGame::new_player(0, 0, &name, 0, 0);
            preview.set_info(i16::from(head), i16::from(eye), i16::from(hair));
            preview.set_wearing_list_char(&wearing);
            entries.push(DongMayChu {
                name,
                info,
                lv,
                rank: if personal_rank > count as i32 && idx + 1 == count { personal_rank } else { idx as i32 },
                clan_short,
                clan_chuc_vu: chuc_vu,
                clan_icon,
                preview: Some(preview),
                is_online: online,
                ..Default::default()
            });
        }
    }
    if matches!(kind, 1 | 3 | 6) && personal_rank > count as i32 && !entries.is_empty() {
        entries.insert(entries.len() - 1, DongMayChu { name: "...".into(), rank: -1, ..Default::default() });
    }
    social.server_list_kind = kind;
    social.server_list_title = title;
    social.server_list_page = page;
    social.server_list_entries = entries;
    social.server_list_open = true;
    Some(())
}

/// Decodes `cmd 69` (`Clan`). Returns `(open_clan_screen, open_clan_inven_shop, ok_dialog_msg)`.
pub fn decode_clan(r: &mut DocGoiTin, inven: &HanhTrang, social: &mut CongDong) -> (bool, bool, Option<String>) {
    let Some(sub) = r.read_byte() else { return (false, false, None) };
    match sub {
        10 => {
            let name = r.read_utf().unwrap_or_default();
            social.add_event(name, LoaiSuKien::MoiVaoClan, "Lời mời vào Bang hội".into(), 0);
            (false, false, None)
        }
        14 => {
            let name = r.read_utf().unwrap_or_default();
            let lv = r.read_short().unwrap_or(1);
            let cv = r.read_byte().unwrap_or(122);
            let xu = r.read_long().unwrap_or(0);
            let gem = r.read_int().unwrap_or(0);
            (false, false, Some(format!("Thành viên: {name} Lv.{lv}\nChức vụ: {}\nGóp Xu: {xu}\nGóp Ngọc: {gem}", BangHoi::role_name(cv))))
        }
        15 => {
            let mode = r.read_byte().unwrap_or(0);
            let op = r.read_byte().unwrap_or(0);
            match op {
                0 => {
                    let id_clan = r.read_int().unwrap_or(0);
                    let id_icon = r.read_short().unwrap_or(0);
                    let short = r.read_utf().unwrap_or_default();
                    let full = r.read_utf().unwrap_or_default();
                    let lv = r.read_short().unwrap_or(1);
                    let ptlv = r.read_short().unwrap_or(0);
                    let hang = r.read_short().unwrap_or(0);
                    let num_mem = r.read_short().unwrap_or(1);
                    let max_mem = r.read_short().unwrap_or(20);
                    let leader = r.read_utf().unwrap_or_default();
                    let slogan = r.read_utf().unwrap_or_default();
                    let noiquy = r.read_utf().unwrap_or_default();
                    let coin = r.read_long().unwrap_or(0);
                    let gold = r.read_int().unwrap_or(0);
                    let tt_cnt = r.read_byte().unwrap_or(0).max(0) as usize;
                    let mut tts = Vec::with_capacity(tt_cnt);
                    for _ in 0..tt_cnt {
                        let id = r.read_byte().unwrap_or(0);
                        let num = r.read_byte().unwrap_or(0);
                        let name_thanh_tich = r.read_utf().unwrap_or_default();
                        tts.push(ThanhTichBang { id, num, name_thanh_tich });
                    }
                    let mut clan = if mode == 0 {
                        social.my_clan.clone().unwrap_or_else(|| BangHoi::new(id_clan, id_icon, &short, 122))
                    } else {
                        BangHoi::new(id_clan, id_icon, &short, 122)
                    };
                    clan.id_clan = id_clan;
                    clan.id_icon = id_icon;
                    clan.short_name = short.to_uppercase();
                    clan.set_info(full, lv, ptlv, hang, num_mem, max_mem, slogan, noiquy, leader, coin, gold, tts);
                    if mode == 0 {
                        social.my_clan = Some(clan.clone());
                    }
                    social.viewed_clan = Some(clan);
                    social.viewed_clan_mode = mode;
                    (true, false, None)
                }
                1 => {
                    let xu = r.read_long().unwrap_or(0);
                    let gem = r.read_int().unwrap_or(0);
                    if let Some(ref mut c) = social.my_clan {
                        c.coin = xu;
                        c.gold = gem;
                    }
                    if let Some(c) = social.viewed_clan.as_mut().filter(|c| social.my_clan.as_ref().is_some_and(|own| own.id_clan == c.id_clan)) {
                        c.coin = xu; c.gold = gem;
                    }
                    (false, false, None)
                }
                2 => {
                    let nq = r.read_utf().unwrap_or_default();
                    if let Some(ref mut c) = social.my_clan {
                        c.noi_quy = nq.clone();
                    }
                    if let Some(ref mut c) = social.viewed_clan {
                        c.noi_quy = nq;
                    }
                    (false, false, None)
                }
                3 => {
                    let sl = r.read_utf().unwrap_or_default();
                    if let Some(ref mut c) = social.my_clan {
                        c.slogan = sl.clone();
                    }
                    if let Some(ref mut c) = social.viewed_clan {
                        c.slogan = sl;
                    }
                    (false, false, None)
                }
                _ => (false, false, None),
            }
        }
        20 => (false, false, Some(r.read_utf().unwrap_or_default())),
        21 => {
            let cat = r.read_byte().unwrap_or(0);
            if cat == 3 {
                social.clan_members_inventory.clear();
                let n = r.read_short().unwrap_or(0).max(0) as usize;
                for _ in 0..n {
                    let id = r.read_short().unwrap_or(0);
                    let qty = r.read_short().unwrap_or(1);
                    let mut it = inven.potion_tem.get(&id).map(|t| VatPham {
                        id: t.id as i32,
                        image_id: t.icon_id,
                        item_name: t.name.clone(),
                        content: t.content.clone(),
                        price_item: t.price,
                        price_type: t.money_type,
                        item_category: 4,
                        num_potion: qty,
                        ..Default::default()
                    }).unwrap_or_else(|| VatPham {
                        id: id as i32,
                        item_category: 4,
                        num_potion: qty,
                        ..Default::default()
                    });
                    it.num_potion = qty;
                    social.clan_members_inventory.push(it);
                }
                return (false, true, None);
            } else if cat == 2 {
                if let Some(id) = r.read_short() {
                    social.clan_members_inventory.retain(|i| !(i.item_category == 4 && i.id == id as i32));
                }
            } else if cat == 0 {
                if let (Some(id), Some(qty)) = (r.read_short(), r.read_short()) {
                    if let Some(it) = social.clan_members_inventory.iter_mut().find(|i| i.item_category == 4 && i.id == id as i32) {
                        it.num_potion = qty;
                    } else {
                        let it = inven.potion_tem.get(&id).map(|t| VatPham {
                            id: t.id as i32,
                            image_id: t.icon_id,
                            item_name: t.name.clone(),
                            content: t.content.clone(),
                            price_item: t.price,
                            price_type: t.money_type,
                            item_category: 4,
                            num_potion: qty,
                            ..Default::default()
                        }).unwrap_or_else(|| VatPham {
                            id: id as i32,
                            item_category: 4,
                            num_potion: qty,
                            ..Default::default()
                        });
                        social.clan_members_inventory.push(it);
                    }
                }
            }
            (false, false, None)
        }
        _ => (false, false, None),
    }
}

/// Reads the owner's listing refresh (`StoreInfo` subtype 3), starting with its item count.
pub fn decode_own_store_items(r: &mut DocGoiTin, inven: &HanhTrang) -> Option<Vec<VatPham>> {
    let count = r.read_unsigned_byte()? as usize;
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let category = r.read_byte()?;
        let id = r.read_short()?;
        let item = match category {
            3 => {
                let mut item = VatPham {
                    id: i32::from(id), item_name: r.read_utf()?, class_char_item: r.read_byte()?,
                    type_only_item: r.read_byte()?, image_id: r.read_short()?, tier: r.read_byte()?,
                    lv_item: r.read_short()?, color_name_item: r.read_byte()?, item_category: category,
                    ..Default::default()
                };
                for _ in 0..r.read_unsigned_byte()? {
                    item.minfo.push(ChiTietThuocTinh::new(r.read_unsigned_byte()? as usize, r.read_int()?));
                }
                item.can_sell = r.read_byte()?;
                item
            }
            7 => {
                let mut item = inven.material_tem.get(&id).cloned().unwrap_or_else(|| VatPham {
                    id: i32::from(id), item_category: category, item_name: format!("Nguyên liệu #{id}"),
                    ..Default::default()
                });
                item.num_potion = r.read_short()?;
                item.can_sell = r.read_byte()?;
                item.can_trade = r.read_byte()?;
                item.price_item = r.read_long()?;
                item.price_type = 0;
                item
            }
            4 => {
                let qty = r.read_short()?;
                let price = i64::from(r.read_int()?);
                let mut item = VatPham {
                    id: i32::from(id), item_category: category, image_id: id, item_name: format!("Vật phẩm #{id}"),
                    num_potion: qty, price_item: price, price_type: 0, ..Default::default()
                };
                if let Some(template) = inven.potion_tem.get(&id) {
                    item.image_id = template.icon_id;
                    item.item_name.clone_from(&template.name);
                    item.content.clone_from(&template.content);
                    item.type_potion = template.type_potion;
                }
                item
            }
            _ => return None,
        };
        items.push(item);
    }
    Some(items)
}

/// Builds a shop state wrapper from clan/player-stall items cleanly.
pub fn make_shop_state(title: String, items: Vec<VatPham>, kind: LoaiCuaHang, seller: i16) -> CuaHangNpc {
    CuaHangNpc {
        title,
        id_tab: 0,
        raw_tab: 0,
        kind,
        id_seller: seller,
        cmd_name: String::new(),
        is_clan: false,
        is_single_tab: matches!(kind, LoaiCuaHang::ClanShop | LoaiCuaHang::ClanInventory),
        items,
    }
}

/// Decodes `cmd 49` (`other_player_info`, `ReadMessenge.java:3899-4010`).
pub fn decode_other_player_info(
    r: &mut DocGoiTin,
) -> Option<(DoiTuongGame, std::collections::BTreeMap<u8, VatPham>, Option<XemTruocPet>, i8)> {
    let mut obj = DoiTuongGame::default();
    obj.type_object = CAT_PLAYER;
    obj.id = r.read_short()? as i32;
    obj.name = r.read_utf()?;
    obj.clazz = r.read_byte()?;
    let head = i16::from(r.read_byte()?);
    let eye = i16::from(r.read_byte()?);
    let hair = i16::from(r.read_byte()?);
    obj.set_info(head, eye, hair);
    obj.lv = r.read_short()?;
    obj.hp = r.read_int()?;
    obj.max_hp = r.read_int()?;
    obj.type_pk = r.read_byte()?;
    obj.point_pk = r.read_short()?;

    // The record order drives the avatar parts. The slot byte drives the equipment grid.
    let wear_cnt = usize::try_from(r.read_byte()?).ok()?;
    let mut wearing = vec![-1i8; wear_cnt.max(12)];
    let mut equips = std::collections::BTreeMap::new();
    for part in wearing.iter_mut().take(wear_cnt) {
        let slot = r.read_byte()?;
        if slot >= 0 {
            let name = r.read_utf()?;
            let cls = r.read_byte()?;
            let only_ty = r.read_byte()?;
            let icon = r.read_short()?;
            let id_part = r.read_byte()?;
            let tier = r.read_byte()?;
            let lv = r.read_short()?;
            let cname = r.read_byte()?;
            *part = id_part;
            let minfo_n = usize::try_from(r.read_byte()?).ok()?;
            let mut minfo = Vec::with_capacity(minfo_n);
            for _ in 0..minfo_n {
                minfo.push(ChiTietThuocTinh::new(usize::from(r.read_unsigned_byte()?), r.read_int()?));
            }
            let can_sell_other = r.read_byte()?;
            equips.insert(
                slot as u8,
                VatPham {
                    id: slot as i32,
                    id_is_slot: true,
                    item_name: name,
                    image_id: icon,
                    tier,
                    lv_item: lv,
                    color_name_item: cname,
                    class_char_item: cls,
                    type_only_item: only_ty,
                    id_part: id_part as i16,
                    item_category: 3,
                    minfo,
                    can_sell_for_other: can_sell_other,
                    ..Default::default()
                },
            );
        }
    }
    obj.set_wearing_equip(&wearing);
    let clan_icon = r.read_short()?;
    if clan_icon >= 0 {
        let short = r.read_utf()?;
        let cv = r.read_byte()?;
        let _full = r.read_utf()?;
        obj.my_clan = Some(crate::game_objects::main_object::BangCuaNhanVat {
            id: 0,
            id_icon: clan_icon,
            short_name: short,
            chuc_vu: cv,
        });
    }
    let pet_slot = r.read_byte()?;
    let pet_info = if pet_slot >= 0 {
        let pname = r.read_utf()?;
        let pet_cls = r.read_byte()?;
        let pet_lv = r.read_short()?;
        let _pet_pct = r.read_short()?;
        let pet_icon = i16::from(r.read_unsigned_byte()?);
        let pet_img_id = i16::from(r.read_unsigned_byte()?);
        let frame_rows = i32::from(r.read_byte()?);
        let pet_color = r.read_byte()?;
        let _pet_age = r.read_int()?;
        for _ in 0..7 {
            r.read_short()?;
        }
        let pn = usize::try_from(r.read_byte()?).ok()?;
        let mut pet_minfo = Vec::with_capacity(pn);
        for _ in 0..pn {
            pet_minfo.push(ChiTietThuocTinh::with_max_dam(
                usize::from(r.read_unsigned_byte()?), r.read_int()?, r.read_int()?,
            ));
        }
        equips.insert(
            pet_slot as u8,
            VatPham {
                id: pet_slot as i32,
                id_is_slot: true,
                item_name: pname,
                image_id: pet_icon,
                lv_item: pet_lv,
                color_name_item: pet_color,
                class_char_item: pet_cls,
                type_only_item: 14,
                item_category: 9,
                minfo: pet_minfo,
                ..Default::default()
            },
        );
        Some(XemTruocPet {
            image_id: pet_img_id,
            kind: pet_icon,
            frame_rows,
        })
    } else {
        None
    };
    let kind = r.read_byte()?;
    Some((obj, equips, pet_info, kind))
}
