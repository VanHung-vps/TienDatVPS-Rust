use crate::clib::session_me::DocGoiTin;
use crate::model::item::{
    MauTrangBi, HanhTrang, MauThuocTinh, ChiTietThuocTinh, VatPham, DuLieuNhiemVu, CuaHangNpc,
    MauTieuHao, LoaiCuaHang,
};
use crate::skill::{CapKyNang, HieuUngNguoiRaDon, KyNang, BoKyNang};

#[derive(Clone, Debug)]
pub struct DonDanhNhan {
    pub attacker_id: i16,
    pub attacker_type: i8,
    pub target_type: i8,
    pub skill_idx: i8,
    pub targets: Vec<HieuUngNguoiRaDon>,
    pub attacker_hp: i32,
    pub attacker_mp: i32,
    pub extra_type: i8,
    pub extra_dmg: i32,
}

#[derive(Clone, Debug)]
pub struct MenuDongNhan {
    pub npc_id: i16,
    pub menu_id: i8,
    pub title: String,
    pub options: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum TinNpcNhan {
    SpeechBubble { npc_id: i8, text: String },
    OpenShop(CuaHangNpc),
    OpenChest { title: String },
    OpenRebuild { title: String, raw_tab: i8, medal_mats: Vec<(i16, i16)> },
}

#[derive(Clone, Debug)]
pub struct DoRotNhan {
    pub cat: i8,
    pub obj_id: i16,
    pub icon_id: i16,
    pub drop_id: i16,
    pub name: String,
    pub color_name: i8,
    pub owner_id: i16,
}

/// Decodes opcode `25` (`itemTemplate`) matching `ReadMessenge.itemTemplate`.
pub fn decode_item_template(r: &mut DocGoiTin, inven: &mut HanhTrang) {
    let Some(n_potion) = r.read_short() else { return };
    for _ in 0..n_potion.max(0) {
        let Some(id) = r.read_short() else { break };
        let Some(icon_id) = r.read_short() else { break };
        let price = r.read_long().unwrap_or(0);
        let name = r.read_utf().unwrap_or_default();
        let content = r.read_utf().unwrap_or_default();
        let type_potion = r.read_byte().unwrap_or(0);
        let money_type = r.read_byte().unwrap_or(0);
        let sell_potion = r.read_byte().unwrap_or(0);
        let value_potion = r.read_short().unwrap_or(0);
        let can_trade = r.read_boolean().unwrap_or(false);
        inven.potion_tem.insert(
            id,
            MauTieuHao {
                id,
                icon_id,
                price,
                name,
                content,
                type_potion,
                money_type,
                sell_potion,
                value_potion,
                can_trade,
            },
        );
    }

    if let Some(n_attr) = r.read_unsigned_byte() {
        inven.attr_meta.clear();
        for _ in 0..n_attr {
            let name = r.read_utf().unwrap_or_default();
            let color = r.read_byte().unwrap_or(0);
            let is_percent = r.read_byte().unwrap_or(0);
            inven.attr_meta.push(MauThuocTinh {
                name,
                color,
                is_percent,
            });
        }
    }

    if let Some(n_mat) = r.read_short() {
        for _ in 0..n_mat.max(0) {
            let Some(id) = r.read_short() else { break };
            let icon_id = r.read_short().unwrap_or(0);
            let price = r.read_long().unwrap_or(0);
            let name = r.read_utf().unwrap_or_default();
            let content = r.read_utf().unwrap_or_default();
            let type_material = r.read_byte().unwrap_or(0);
            let price_type = r.read_byte().unwrap_or(0);
            let can_sell = r.read_byte().unwrap_or(0);
            let value = r.read_short().unwrap_or(0);
            let can_trade = r.read_byte().unwrap_or(0);
            let color_name = r.read_byte().unwrap_or(0);
            let mut mat = VatPham::new_material(
                id as i32,
                name,
                icon_id,
                7,
                price,
                price_type,
                content,
                value as i32,
                type_material,
                1,
                can_sell,
                can_trade,
            );
            mat.color_name_item = color_name;
            inven.material_tem.insert(id, mat);
        }
    }

    inven.price_sell_potion = r.read_short().unwrap_or(0);
    inven.price_sell_item = r.read_short().unwrap_or(0);
    inven.heso_lv = r.read_short().unwrap_or(0);
    inven.heso_color = r.read_short().unwrap_or(0);
    inven.price_sell_quest = r.read_short().unwrap_or(0);
    inven.max_price_item = r.read_short().unwrap_or(0);
    inven.price_icon_clan = r.read_short().unwrap_or(0);
    inven.price_chat_world = r.read_byte().unwrap_or(5) as i16;

    if let Some(n_pet) = r.read_byte() {
        for _ in 0..n_pet.max(0) {
            if let (Some(id), Some(cls)) = (r.read_short(), r.read_byte()) {
                inven.pet_tem.insert(id, cls);
            }
        }
    }
    if let Some(n_hop) = r.read_byte() {
        for _ in 0..n_hop.max(0) {
            let _ = r.read_short();
        }
    }
    if let Some(p18) = r.read_byte() {
        inven.paint_18_plus = p18;
    }

    // Retroactively hydrate any inventory/chest potions or materials that arrived before `cmd 25`
    for list in [&mut inven.inventory, &mut inven.chest] {
        for item in list.iter_mut() {
            if item.item_category == 4 {
                if let Some(tem) = inven.potion_tem.get(&(item.id as i16)) {
                    item.item_name = tem.name.clone();
                    item.image_id = tem.icon_id;
                    item.content = tem.content.clone();
                    item.price_item = tem.price;
                    item.type_potion = tem.type_potion;
                    item.price_type = tem.money_type;
                }
            } else if item.item_category == 7 {
                if let Some(tem) = inven.material_tem.get(&(item.id as i16)) {
                    item.item_name = tem.item_name.clone();
                    item.image_id = tem.image_id;
                    item.content = tem.content.clone();
                    item.price_item = tem.price_item;
                    item.price_type = tem.price_type;
                    item.value = tem.value;
                    item.type_material = tem.type_material;
                    item.color_name_item = tem.color_name_item;
                }
            }
        }
    }
}

/// Decodes opcode `28` (`get_Item_Tem`).
pub fn decode_get_item_tem(r: &mut DocGoiTin, inven: &mut HanhTrang) {
    let Some(id) = r.read_short() else { return };
    let name = r.read_utf().unwrap_or_default();
    let type_item = r.read_byte().unwrap_or(0);
    let id_part_item = r.read_byte().unwrap_or(0);
    let class_item = r.read_byte().unwrap_or(0);
    let icon_id = r.read_short().unwrap_or(0);
    let n_attr = r.read_byte().unwrap_or(0).max(0) as usize;
    let mut values = Vec::with_capacity(n_attr);
    let mut value_names = Vec::with_capacity(n_attr);
    for _ in 0..n_attr {
        value_names.push(r.read_byte().unwrap_or(0));
        values.push(r.read_int().unwrap_or(0));
    }
    inven.equip_tem.insert(
        id,
        MauTrangBi {
            id,
            name,
            type_item,
            id_part_item,
            class_item,
            icon_id,
            values,
            value_names,
        },
    );
}

/// Decodes opcode `-106` (`Material_Template`).
pub fn decode_material_template(r: &mut DocGoiTin, inven: &mut HanhTrang) {
    let Some(id) = r.read_short() else { return };
    let icon_id = r.read_short().unwrap_or(0);
    let price = r.read_long().unwrap_or(0);
    let name = r.read_utf().unwrap_or_default();
    let content = r.read_utf().unwrap_or_default();
    let type_material = r.read_byte().unwrap_or(0);
    let price_type = r.read_byte().unwrap_or(0);
    let can_sell = r.read_byte().unwrap_or(0);
    let value = r.read_short().unwrap_or(0);
    let can_trade = r.read_byte().unwrap_or(0);
    let color_name = r.read_byte().unwrap_or(0);

    let mut mat = VatPham::new_material(
        id as i32,
        name.clone(),
        icon_id,
        7,
        price,
        price_type,
        content.clone(),
        value as i32,
        type_material,
        1,
        can_sell,
        can_trade,
    );
    mat.color_name_item = color_name;
    inven.material_tem.insert(id, mat);

    for item in &mut inven.inventory {
        if item.item_category == 7 && item.id == id as i32 {
            item.item_name = name.clone();
            item.image_id = icon_id;
            item.price_item = price;
            item.price_type = price_type;
            item.content = content.clone();
            item.value = value as i32;
            item.type_material = type_material;
            item.can_sell = can_sell;
            item.can_trade = can_trade;
            item.color_name_item = color_name;
        }
    }
}

/// Decodes opcode `29` (`Skill_List`) matching `ReadMessenge.Skill_List`.
pub fn decode_skill_list(r: &mut DocGoiTin, skills: &mut BoKyNang) {
    let Some(count) = r.read_byte() else { return };
    let mut parsed = Vec::with_capacity(count.max(0) as usize);
    for _ in 0..count.max(0) {
        let id = r.read_byte().unwrap_or(0) as i32;
        let icon_id = r.read_byte().unwrap_or(0) as i16;
        let name = r.read_utf().unwrap_or_default();
        let type_skill = r.read_byte().unwrap_or(0);
        let range = r.read_short().unwrap_or(60);
        let detail = r.read_utf().unwrap_or_default();
        let type_buff = r.read_byte().unwrap_or(0);
        let sub_eff = r.read_byte().unwrap_or(0);
        let n_lv = r.read_byte().unwrap_or(0).max(0) as usize;
        let mut levels = Vec::with_capacity(n_lv);
        let mut lv_min = 1;
        for lv_idx in 0..n_lv {
            let mp_lost = r.read_short().unwrap_or(0);
            let lv_re = r.read_short().unwrap_or(1);
            if lv_idx == 0 {
                lv_min = lv_re;
            }
            let delay = r.read_int().unwrap_or(600);
            let time_buff = r.read_int().unwrap_or(0);
            let per_sub_eff = r.read_byte().unwrap_or(0);
            let time_sub_eff = r.read_short().unwrap_or(0);
            let plus_hp = r.read_short().unwrap_or(0);
            let plus_mp = r.read_short().unwrap_or(0);
            let n_info = r.read_byte().unwrap_or(0).max(0) as usize;
            let mut minfo = Vec::with_capacity(n_info);
            for _ in 0..n_info {
                let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                let aval = r.read_int().unwrap_or(0);
                minfo.push(ChiTietThuocTinh::new(aid, aval));
            }
            let n_target = r.read_byte().unwrap_or(1);
            let range_lan = r.read_short().unwrap_or(0);
            levels.push(CapKyNang {
                mp_lost,
                lv_re,
                delay,
                time_buff,
                per_sub_eff,
                time_sub_eff,
                plus_hp,
                plus_mp,
                minfo,
                n_target,
                range_lan,
            });
        }
        let perform_dur = r.read_short().unwrap_or(600);
        let type_paint = r.read_byte().unwrap_or(0);
        parsed.push(KyNang {
            id,
            name,
            detail,
            type_skill,
            icon_id,
            type_buff,
            sub_eff,
            range,
            lv_min,
            perform_dur,
            type_paint,
            levels,
        });
    }
    parsed.sort_by_key(|s| (s.lv_min, s.id));
    skills.skills = parsed;
}

fn read_equip_item(r: &mut DocGoiTin, cat: i8) -> Option<VatPham> {
    let item_name = r.read_utf()?;
    let class_char_item = r.read_byte()?;
    let id = r.read_short()? as i32;
    let type_only_item = r.read_byte()?;
    let image_id = r.read_short()?;
    let tier = r.read_byte()?;
    let lv_item = r.read_short()?;
    let color_name_item = r.read_byte()?;
    let can_sell = r.read_byte()?;
    let can_trade = r.read_byte()?;
    let n_info = r.read_byte()?.max(0) as usize;
    let mut minfo = Vec::with_capacity(n_info);
    for _ in 0..n_info {
        let id = r.read_unsigned_byte()? as usize;
        let value = r.read_int()?;
        minfo.push(ChiTietThuocTinh::new(id, value));
    }
    let time_use = r.read_int()?;
    let is_lock = r.read_byte()?;
    let has_fashion = r.read_byte()?;
    let mut time_default_fashion = -1;
    if has_fashion == 1 {
        time_default_fashion = r.read_int().unwrap_or(-1);
        let _ = r.read_utf();
    }
    let can_sell_for_other = r.read_byte().unwrap_or(0);
    Some(VatPham {
        id,
        item_name,
        image_id,
        item_category: cat,
        type_only_item,
        lv_item,
        tier,
        color_name_item,
        class_char_item,
        can_sell,
        can_trade,
        is_lock,
        time_use,
        time_default_fashion,
        can_sell_for_other,
        minfo,
        ..Default::default()
    })
}

fn read_pet_container_item(r: &mut DocGoiTin, category: i8) -> Option<VatPham> {
    let item_name = r.read_utf()?;
    let class_char_item = r.read_byte()?;
    let id = i32::from(r.read_short()?);
    if category == 9 {
        let lv_item = r.read_short()?;
        let experience = r.read_short()?;
        let image_id = i16::from(r.read_unsigned_byte()?);
        let sprite_id = i16::from(r.read_unsigned_byte()?);
        let sprite_rows = i32::from(r.read_byte()?);
        let color_name_item = r.read_byte()?;
        let age = r.read_int()?;
        let growth = r.read_short()?;
        let growth_max = r.read_short()?;
        let strength = r.read_short()?;
        let agility = r.read_short()?;
        let health = r.read_short()?;
        let spirit = r.read_short()?;
        let potential = r.read_short()?;
        let count = r.read_unsigned_byte()? as usize;
        let mut minfo = Vec::with_capacity(count);
        for _ in 0..count {
            minfo.push(ChiTietThuocTinh::with_max_dam(
                r.read_unsigned_byte()? as usize, r.read_int()?, r.read_int()?,
            ));
        }
        return Some(VatPham {
            id, item_name, item_category: 9, type_only_item: 14, class_char_item, lv_item,
            image_id, color_name_item, minfo,
            content: format!(
                "Cấp {lv_item}\nTuổi {age}\nKinh nghiệm {experience}\nTrưởng thành {growth}/{growth_max}\nSức mạnh {strength}\nNhanh nhẹn {agility}\nThể lực {health}\nTinh thần {spirit}\nTiềm năng {potential}"
            ),
            pet_stats: Some(crate::model::item::ChiSoPet {
                age_hours: age, experience, food: growth, food_max: growth_max,
                groups: [strength, agility, health, spirit], group_max: potential,
                sprite_id, sprite_rows,
            }),
            ..Default::default()
        });
    }

    let type_only_item = r.read_byte()?;
    let image_id = r.read_short()?;
    let tier = r.read_byte()?;
    let lv_item = r.read_short()?;
    let color_name_item = r.read_byte()?;
    let can_sell = r.read_byte()?;
    let can_trade = r.read_byte()?;
    let count = r.read_unsigned_byte()? as usize;
    let mut minfo = Vec::with_capacity(count);
    for _ in 0..count {
        minfo.push(ChiTietThuocTinh::new(r.read_unsigned_byte()? as usize, r.read_int()?));
    }
    let time_use = r.read_int()?;
    let is_lock = r.read_byte()?;
    Some(VatPham {
        id, item_name, item_category: 3, type_only_item, class_char_item, lv_item,
        image_id, color_name_item, tier, can_sell, can_trade, minfo, time_use, is_lock,
        ..Default::default()
    })
}

/// Updates the NPC's pet container independently of the inventory and regular chest.
pub fn decode_pet_container(r: &mut DocGoiTin, items: &mut Vec<VatPham>) -> Option<()> {
    let _action = r.read_byte()?;
    let operation = r.read_byte()?;
    let category = r.read_byte()?;
    match operation {
        0 | 1 if matches!(category, 3 | 9) => {
            let _item_category = r.read_byte()?;
            if operation == 0 {
                let count = r.read_unsigned_byte()? as usize;
                let mut replacement = Vec::with_capacity(count);
                for _ in 0..count {
                    replacement.push(read_pet_container_item(r, category)?);
                }
                items.retain(|item| item.item_category != category);
                items.extend(replacement);
            } else {
                let item = read_pet_container_item(r, category)?;
                if let Some(old) = items.iter_mut().find(|old| old.item_category == category && old.id == item.id) {
                    *old = item;
                } else {
                    items.push(item);
                }
            }
        }
        2 => {
            let item_category = r.read_byte()?;
            let id = i32::from(r.read_short()?);
            items.retain(|item| (item.item_category, item.id) != (item_category, id));
        }
        _ => return None,
    }
    Some(())
}

/// Decodes opcode `16` (`charInventory`) / opcode `65` (`CharChest`) -> `update_InVen_Or_Chest`.
/// Returns `Some((coin, gold))` if currency fields were updated (`storage_kind == 0`).
pub fn decode_update_inventory(
    r: &mut DocGoiTin,
    inven: &mut HanhTrang,
    storage_kind: i8,
) -> Option<(i64, i32)> {
    // Exact `ReadMessenge.java:4543-4545`: `if (by == 9) { Player.maxChest = message.reader().readByte(); }`
    if storage_kind == 9 {
        if let Some(mc) = r.read_byte() {
            inven.max_chest = (mc as i16).max(42);
        } else {
            return None;
        }
    }
    let Some(op) = r.read_byte() else { return None }; // 0 full replace by cat, 1 add/update one, 2 remove, 3 update size chest
    let Some(cat) = r.read_byte() else { return None };
    let money = if storage_kind == 0 {
        let coin = r.read_long()?;
        let gold = r.read_int()?;
        Some((coin, gold))
    } else {
        None
    };
    if op == 3 {
        return money;
    }
    let vec = if storage_kind == 9 { &mut inven.chest } else { &mut inven.inventory };

    if op == 0 {
        let mut snapshot = Vec::new();
        let mut material_requests = Vec::new();
        let (item_cat, count) = if matches!(cat, 3 | 4 | 5 | 7) {
            let (Some(item_cat), Some(count)) = (r.read_byte(), r.read_byte()) else { return money };
            (item_cat, count.max(0) as usize)
        } else {
            (cat, 0)
        };
        match cat {
            4 => {
                for _ in 0..count {
                    let Some(id) = r.read_short() else { return money };
                    let num = r.read_short().unwrap_or(1);
                    let can_sell = r.read_byte().unwrap_or(0);
                    let can_trade = r.read_byte().unwrap_or(0);
                    if let Some(tem) = inven.potion_tem.get(&id).cloned() {
                        snapshot.push(Some(VatPham::new_potion(
                            id as i32,
                            tem.icon_id,
                            tem.name,
                            tem.content,
                            num,
                            item_cat,
                            tem.price,
                            tem.type_potion,
                            tem.money_type,
                            can_sell,
                            can_trade,
                        )));
                    } else {
                        snapshot.push(Some(VatPham::new_potion(
                            id as i32,
                            id,
                            format!("Vật phẩm #{id}"),
                            String::new(),
                            num,
                            item_cat,
                            0,
                            0,
                            0,
                            can_sell,
                            can_trade,
                        )));
                    }
                }
            }
            3 => {
                for _ in 0..count {
                    let Some(item) = read_equip_item(r, item_cat) else { return money };
                    snapshot.push(Some(item));
                }
            }
            5 => {
                for _ in 0..count {
                    let Some(id) = r.read_short() else { return money };
                    let name = r.read_utf().unwrap_or_default();
                    let num = r.read_short().unwrap_or(1);
                    let can_sell = r.read_byte().unwrap_or(0);
                    let can_trade = r.read_byte().unwrap_or(0);
                    snapshot.push(Some(VatPham {
                        id: id as i32,
                        item_name: name,
                        image_id: id,
                        num_potion: num,
                        item_category: item_cat,
                        can_sell,
                        can_trade,
                        content: "Vật phẩm nhiệm vụ".into(),
                        ..Default::default()
                    }));
                }
            }
            7 => {
                for _ in 0..count {
                    let Some(id) = r.read_short() else { return money };
                    let num = r.read_short().unwrap_or(1);
                    let can_sell = r.read_byte().unwrap_or(0);
                    let can_trade = r.read_byte().unwrap_or(0);
                    if let Some(tem) = inven.material_tem.get(&id).cloned() {
                        let mut mat = VatPham::new_material(
                            id as i32,
                            tem.item_name,
                            tem.image_id,
                            item_cat,
                            tem.price_item,
                            tem.price_type,
                            tem.content,
                            tem.value,
                            tem.type_material,
                            num,
                            can_sell,
                            can_trade,
                        );
                        mat.color_name_item = tem.color_name_item;
                        snapshot.push(Some(mat));
                    } else {
                        material_requests.push(id);
                        snapshot.push(Some(VatPham::new_material(
                            id as i32,
                            format!("Nguyên liệu #{id}"),
                            id,
                            item_cat,
                            0,
                            0,
                            String::new(),
                            0,
                            0,
                            num,
                            can_sell,
                            can_trade,
                        )));
                    }
                }
            }
            _ => {}
        }
        if storage_kind == 9 {
            vec.retain(|item| item.item_category != cat);
        } else {
            // Full category refreshes update existing bag entries in place.
            vec.retain_mut(|item| {
                if item.item_category != cat {
                    return true;
                }
                let replacement = snapshot.iter_mut().find_map(|incoming| {
                    incoming.take_if(|entry| (entry.item_category, entry.id) == (item.item_category, item.id))
                });
                let Some(replacement) = replacement else { return false };
                *item = replacement;
                true
            });
        }
        vec.extend(snapshot.into_iter().flatten());
        inven.pending_material_requests.extend(material_requests);
    } else if op == 1 {
        match cat {
            4 => {
                let item_cat = r.read_byte().unwrap_or(4);
                let Some(id) = r.read_short() else { return money };
                let num = r.read_short().unwrap_or(1);
                let can_sell = r.read_byte().unwrap_or(0);
                let can_trade = r.read_byte().unwrap_or(0);
                if let Some(existing) = vec.iter_mut().find(|i| i.item_category == item_cat && i.id == id as i32) {
                    existing.num_potion = num;
                    existing.can_sell = can_sell;
                    existing.can_trade = can_trade;
                } else if let Some(tem) = inven.potion_tem.get(&id).cloned() {
                    vec.push(VatPham::new_potion(
                        id as i32,
                        tem.icon_id,
                        tem.name,
                        tem.content,
                        num,
                        item_cat,
                        tem.price,
                        tem.type_potion,
                        tem.money_type,
                        can_sell,
                        can_trade,
                    ));
                } else {
                    vec.push(VatPham::new_potion(
                        id as i32,
                        id,
                        format!("Vật phẩm #{id}"),
                        String::new(),
                        num,
                        item_cat,
                        0,
                        0,
                        0,
                        can_sell,
                        can_trade,
                    ));
                }
            }
            3 => {
                let item_cat = r.read_byte().unwrap_or(3);
                if let Some(item) = read_equip_item(r, item_cat) {
                    if let Some(pos) = vec.iter().position(|i| i.item_category == item_cat && i.id == item.id) {
                        vec[pos] = item;
                    } else {
                        vec.push(item);
                    }
                }
            }
            5 => {
                let item_cat = r.read_byte().unwrap_or(5);
                let Some(id) = r.read_short() else { return money };
                let name = r.read_utf().unwrap_or_default();
                let num = r.read_short().unwrap_or(1);
                let can_sell = r.read_byte().unwrap_or(0);
                let can_trade = r.read_byte().unwrap_or(0);
                if let Some(existing) = vec.iter_mut().find(|i| i.item_category == item_cat && i.id == id as i32) {
                    existing.item_name = name;
                    existing.num_potion = num;
                    existing.can_sell = can_sell;
                    existing.can_trade = can_trade;
                } else {
                    vec.push(VatPham {
                        id: id as i32,
                        item_name: name,
                        image_id: id,
                        num_potion: num,
                        item_category: item_cat,
                        can_sell,
                        can_trade,
                        content: "Vật phẩm nhiệm vụ".into(),
                        ..Default::default()
                    });
                }
            }
            7 => {
                let item_cat = r.read_byte().unwrap_or(7);
                let Some(id) = r.read_short() else { return money };
                let num = r.read_short().unwrap_or(1);
                let can_sell = r.read_byte().unwrap_or(0);
                let can_trade = r.read_byte().unwrap_or(0);
                if let Some(existing) = vec.iter_mut().find(|i| i.item_category == item_cat && i.id == id as i32) {
                    existing.num_potion = num;
                    existing.can_sell = can_sell;
                    existing.can_trade = can_trade;
                } else if let Some(tem) = inven.material_tem.get(&id).cloned() {
                    let mut mat = VatPham::new_material(
                        id as i32,
                        tem.item_name,
                        tem.image_id,
                        item_cat,
                        tem.price_item,
                        tem.price_type,
                        tem.content,
                        tem.value,
                        tem.type_material,
                        num,
                        can_sell,
                        can_trade,
                    );
                    mat.color_name_item = tem.color_name_item;
                    vec.push(mat);
                } else {
                    inven.pending_material_requests.push(id);
                    vec.push(VatPham::new_material(
                        id as i32,
                        format!("Nguyên liệu #{id}"),
                        id,
                        item_cat,
                        0,
                        0,
                        String::new(),
                        0,
                        0,
                        num,
                        can_sell,
                        can_trade,
                    ));
                }
            }
            _ => {}
        }
    } else if op == 2 {
        let item_cat = r.read_byte().unwrap_or(cat);
        if let Some(id) = r.read_short() {
            vec.retain(|i| !(i.item_category == item_cat && i.id == id as i32));
        }
    }
    money
}

pub(crate) fn decode_combat_hits(
    r: &mut DocGoiTin,
    n_targets: usize,
    target_type: i8,
    has_skill: bool,
    trailer_len: usize,
) -> Option<(Vec<HieuUngNguoiRaDon>, u8)> {
    let width = 10 + usize::from(has_skill);
    let hit_bytes = r.available().checked_sub(trailer_len)?;
    // The original layout has no per-target effect count. The extended layout always has one.
    let legacy = hit_bytes == n_targets * width;
    let min_width = width + usize::from(!legacy);
    if hit_bytes < n_targets * min_width {
        return None;
    }

    let mut targets = Vec::with_capacity(n_targets);
    let mut first_skill = 0;
    for index in 0..n_targets {
        let id = r.read_short()?;
        let hp_show = r.read_int()?;
        let hp_last = r.read_int()?;
        if has_skill {
            let skill = r.read_unsigned_byte()?;
            if index == 0 { first_skill = skill; }
        }
        let n_plus = if legacy { 0 } else { usize::from(r.read_unsigned_byte()?) };
        let reserved = (n_targets - index - 1) * min_width + trailer_len;
        if n_plus * 5 > r.available().checked_sub(reserved)? {
            return None;
        }
        let mut m_eff_type_plus = Vec::with_capacity(n_plus);
        let mut m_eff_hp_plus = Vec::with_capacity(n_plus);
        for _ in 0..n_plus {
            m_eff_type_plus.push(r.read_byte()?);
            m_eff_hp_plus.push(r.read_int()?);
        }
        targets.push(HieuUngNguoiRaDon {
            id,
            tem: target_type,
            hp_show,
            hp_last,
            hp_plus: 0,
            m_eff_type_plus,
            m_eff_hp_plus,
        });
    }
    (r.available() == trailer_len).then_some((targets, first_skill))
}

/// Decodes opcode `9` (`fireMonster`) & `6` (`firePK`) -> `Fire_Object`.
pub fn decode_fire_object(
    r: &mut DocGoiTin,
    attacker_type: i8,
    target_type: i8,
) -> Option<DonDanhNhan> {
    let attacker_id = r.read_short()?;
    let skill_idx = r.read_byte()?;
    let n_targets = usize::from(r.read_unsigned_byte()?);
    // The trailer is two 32-bit vitals plus the extra-damage type and value.
    let (targets, _) = decode_combat_hits(r, n_targets, target_type, false, 13)?;
    Some(DonDanhNhan {
        attacker_id,
        attacker_type,
        target_type,
        skill_idx,
        targets,
        attacker_hp: r.read_int()?,
        attacker_mp: r.read_int()?,
        extra_type: r.read_byte()?,
        extra_dmg: r.read_int()?,
    })
}

/// Decodes opcode `-30` (`Dynamic_Menu`).
pub fn decode_dynamic_menu(r: &mut DocGoiTin) -> Option<MenuDongNhan> {
    let npc_id = r.read_short()?;
    let menu_id = r.read_byte()?;
    let count = r.read_byte()?.max(0) as usize;
    let mut options = Vec::with_capacity(count);
    for _ in 0..count {
        options.push(r.read_utf()?);
    }
    let title = r.read_utf().unwrap_or_else(|| "Menu".into());
    Some(MenuDongNhan {
        npc_id,
        menu_id,
        title,
        options,
    })
}

/// Decodes opcode `19` (`ItemDrop`).
pub fn decode_item_drop(r: &mut DocGoiTin) -> Option<DoRotNhan> {
    let cat = r.read_byte()?;
    let obj_id = r.read_short()?;
    let icon_id = r.read_short()?;
    let drop_id = r.read_short()?;
    let name = r.read_utf()?;
    let color_name = if cat == 3 || cat == 4 || cat == 7 {
        r.read_byte().unwrap_or(0)
    } else {
        0
    };
    let owner_id = r.read_short().unwrap_or(-1);
    Some(DoRotNhan {
        cat,
        obj_id,
        icon_id,
        drop_id,
        name,
        color_name,
        owner_id,
    })
}

/// Decodes opcode `23` (`npcInfo` shops, chest, rebuild/gem, & speech bubbles) matching `ReadMessenge.java:120-140, 1620-2017`.
pub fn decode_npc_info(r: &mut DocGoiTin, inven: &mut HanhTrang) -> Option<TinNpcNhan> {
    let title = r.read_utf()?;
    let id_tab = r.read_byte()?;
    if id_tab < 0 {
        return Some(TinNpcNhan::SpeechBubble {
            npc_id: id_tab,
            text: title,
        });
    }
    let count = r.read_short()?.max(0) as usize;
    let mut items = Vec::with_capacity(count);
    let mut id_seller = 0;
    let mut cmd_name = String::new();

    // Exact `ReadMessenge.java:120-140` `by` constants:
    // 0: SHOP_POTION, 1: SHOP_ITEM, 2: SHOP_HAIR, 3: CHEST, 4: SHOP_MATERIAL,
    // 5: REBUILD, 6: SHOP_ICONCLAN_FREE, 7: SHOP_ICONCLAN_VIP, 8: SHOP_POTION_CLAN,
    // 9: REPLACE, 10: WING, 11: PET_KEEPER, 12: TAB_HOP_NGUYEN_LIEU,
    // 13: SHOP_VANTIEU, 14: SHOP_KHAM_NGOC, 15: SHOP_GHEP_NGOC, 16: SHOP_DUC_LO,
    // 17: SHOP_OTHER_PLAYER, 18: SHOP_ANY_NGUYEN_LIEU, 19: SHOP_HOP_AN,
    // 20: SHOP_NANG_CAP_MEDAL, 100: SHOP_ITEM_EVENT
    match id_tab {
        3 => {
            return Some(TinNpcNhan::OpenChest { title });
        }
        5 | 9 | 12 | 14 | 15 | 16 | 18 | 19 | 20 => {
            let mut medal_mats = Vec::new();
            if id_tab == 19 {
                let n_gems = r.read_byte().unwrap_or(0).max(0) as usize;
                for _ in 0..n_gems {
                    let mid = r.read_short().unwrap_or(-1);
                    let mqty = r.read_short().unwrap_or(0);
                    if mid != -1 {
                        medal_mats.push((mid, mqty));
                    }
                }
            }
            return Some(TinNpcNhan::OpenRebuild {
                title,
                raw_tab: id_tab,
                medal_mats,
            });
        }
        // PET_KEEPER (11) -> `ReadMessenge.java:1873-1876` (`INVEN_AND_PET_KEEPER`)
        11 => {
            return Some(TinNpcNhan::OpenShop(CuaHangNpc {
                title,
                id_tab,
                raw_tab: id_tab,
                kind: LoaiCuaHang::InvenAndPetKeeper,
                id_seller: 0,
                cmd_name: String::new(),
                is_clan: false,
                is_single_tab: false,
                items: Vec::new(),
            }));
        }
        // SHOP_POTION (0) & SHOP_POTION_CLAN (8)
        0 | 8 => {
            for _ in 0..count {
                if let Some(pid) = r.read_short() {
                    if let Some(tem) = inven.potion_tem.get(&pid) {
                        items.push(VatPham::new_potion(
                            tem.id as i32,
                            tem.icon_id,
                            tem.name.clone(),
                            tem.content.clone(),
                            1,
                            4,
                            tem.price,
                            tem.type_potion,
                            tem.money_type,
                            0,
                            0,
                        ));
                    } else {
                        items.push(VatPham::new_potion(
                            pid as i32,
                            pid,
                            format!("Bình #{pid}"),
                            String::new(),
                            1,
                            4,
                            0,
                            0,
                            0,
                            0,
                            0,
                        ));
                    }
                }
            }
        }
        // SHOP_ITEM (1), WING (10), SHOP_VANTIEU (13), SHOP_ITEM_EVENT (100) — exact `ReadMessenge.java:2002-2034`
        1 | 10 | 13 | 100 => {
            for _ in 0..count {
                let Some(id) = r.read_short() else { break };
                let name = r.read_utf().unwrap_or_default();
                let clazz = r.read_byte().unwrap_or(0);
                let equip_type = r.read_byte().unwrap_or(0);
                let icon_id = r.read_short().unwrap_or(0);
                let price = r.read_long().unwrap_or(0);
                let lv_item = r.read_short().unwrap_or(1);
                let color = r.read_byte().unwrap_or(0);
                let n_info = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut minfo = Vec::with_capacity(n_info);
                for _ in 0..n_info {
                    let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                    let aval = r.read_int().unwrap_or(0);
                    minfo.push(ChiTietThuocTinh::new(aid, aval));
                }
                let price_type = r.read_byte().unwrap_or(0);
                let mut it = VatPham {
                    id: id as i32,
                    item_name: name,
                    image_id: icon_id,
                    item_category: 3,
                    type_only_item: equip_type,
                    class_char_item: clazz,
                    color_name_item: color,
                    price_item: price,
                    price_type,
                    id_tem: Some(id),
                    lv_item,
                    minfo,
                    ..Default::default()
                };
                if id_tab == 100 {
                    it.dia_hoi_event = r.read_utf().unwrap_or_default();
                }
                items.push(it);
            }
            if id_tab == 100 {
                cmd_name = r.read_utf().unwrap_or_default();
            }
        }
        // SHOP_HAIR (2)
        2 => {
            for _ in 0..count {
                let Some(id) = r.read_short() else { break };
                let name = r.read_utf().unwrap_or_default();
                let icon_id = r.read_short().unwrap_or(0);
                let price = r.read_long().unwrap_or(0);
                let price_type = r.read_byte().unwrap_or(0);
                let n_info = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut minfo = Vec::with_capacity(n_info);
                for _ in 0..n_info {
                    let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                    let aval = r.read_int().unwrap_or(0);
                    minfo.push(ChiTietThuocTinh::new(aid, aval));
                }
                items.push(VatPham {
                    id: id as i32,
                    item_name: name,
                    image_id: icon_id,
                    item_category: 6,
                    price_item: price,
                    price_type,
                    minfo,
                    ..Default::default()
                });
            }
        }
        // SHOP_MATERIAL (4)
        4 => {
            for _ in 0..count {
                if let Some(mid) = r.read_short() {
                    if let Some(mat) = inven.material_tem.get(&mid) {
                        let mut cloned = mat.clone();
                        cloned.num_potion = 1;
                        items.push(cloned);
                    } else {
                        inven.pending_material_requests.push(mid);
                        items.push(VatPham {
                            id: mid as i32,
                            item_name: format!("Nguyên liệu #{mid}"),
                            image_id: mid,
                            item_category: 7,
                            num_potion: 1,
                            ..Default::default()
                        });
                    }
                }
            }
        }
        // SHOP_ICONCLAN_FREE (6) & SHOP_ICONCLAN_VIP (7)
        6 | 7 => {
            let price = if id_tab == 7 { inven.price_icon_clan as i64 } else { 0 };
            for _ in 0..count {
                if let Some(cid) = r.read_short() {
                    items.push(VatPham {
                        id: cid as i32,
                        item_name: format!("Biểu tượng Bang #{cid}"),
                        image_id: cid,
                        item_category: 8,
                        price_item: price,
                        price_type: if id_tab == 7 { 1 } else { 0 },
                        ..Default::default()
                    });
                }
            }
        }
        // SHOP_OTHER_PLAYER (17) — exact `ReadMessenge.java:1752-1824`
        17 => {
            for _ in 0..count {
                let cat = r.read_byte().unwrap_or(3);
                if cat == 3 {
                    let id = r.read_short().unwrap_or(0);
                    let name = r.read_utf().unwrap_or_default();
                    let clazz = r.read_byte().unwrap_or(0);
                    let equip_type = r.read_byte().unwrap_or(0);
                    let icon_id = r.read_short().unwrap_or(0);
                    let tier = r.read_byte().unwrap_or(0);
                    let lv_item = r.read_short().unwrap_or(1);
                    let color = r.read_byte().unwrap_or(0);
                    let n_info = r.read_byte().unwrap_or(0).max(0) as usize;
                    let mut minfo = Vec::with_capacity(n_info);
                    for _ in 0..n_info {
                        let aid = r.read_unsigned_byte().unwrap_or(0) as usize;
                        let aval = r.read_int().unwrap_or(0);
                        minfo.push(ChiTietThuocTinh::new(aid, aval));
                    }
                    let price_type = r.read_byte().unwrap_or(0);
                    items.push(VatPham {
                        id: id as i32,
                        item_name: name,
                        image_id: icon_id,
                        item_category: 3,
                        type_only_item: equip_type,
                        class_char_item: clazz,
                        color_name_item: color,
                        id_tem: Some(id),
                        lv_item,
                        tier,
                        price_type,
                        minfo,
                        ..Default::default()
                    });
                } else if cat == 4 {
                    let pid = r.read_short().unwrap_or(0);
                    let num = r.read_short().unwrap_or(1);
                    let price = r.read_long().unwrap_or(0);
                    if let Some(tem) = inven.potion_tem.get(&pid) {
                        items.push(VatPham::new_potion(
                            tem.id as i32,
                            tem.icon_id,
                            tem.name.clone(),
                            tem.content.clone(),
                            num,
                            4,
                            price,
                            tem.type_potion,
                            0,
                            0,
                            0,
                        ));
                    } else {
                        items.push(VatPham::new_potion(
                            pid as i32,
                            pid,
                            format!("Vật phẩm #{pid}"),
                            String::new(),
                            num,
                            4,
                            price,
                            0,
                            0,
                            0,
                            0,
                        ));
                    }
                } else if cat == 7 {
                    let mid = r.read_short().unwrap_or(0);
                    let num = r.read_short().unwrap_or(1);
                    let cs = r.read_byte().unwrap_or(0);
                    let ct = r.read_byte().unwrap_or(0);
                    let price = r.read_long().unwrap_or(0);
                    if let Some(mat) = inven.material_tem.get(&mid) {
                        let mut cloned = mat.clone();
                        cloned.num_potion = num;
                        cloned.price_item = price;
                        cloned.price_type = 0;
                        cloned.can_sell = cs;
                        cloned.can_trade = ct;
                        items.push(cloned);
                    } else {
                        inven.pending_material_requests.push(mid);
                        items.push(VatPham {
                            id: mid as i32,
                            item_name: format!("Nguyên liệu #{mid}"),
                            image_id: mid,
                            item_category: 7,
                            num_potion: num,
                            price_item: price,
                            can_sell: cs,
                            can_trade: ct,
                            ..Default::default()
                        });
                    }
                }
            }
            id_seller = r.read_short().unwrap_or(0);
        }
        _ => {}
    }

    let is_single_tab = matches!(id_tab, 6 | 7 | 8);
    let kind = match id_tab {
        2 => LoaiCuaHang::Hair,
        6 | 7 => LoaiCuaHang::ClanShop,
        10 => LoaiCuaHang::Wing,
        17 => LoaiCuaHang::OtherPlayer,
        _ => LoaiCuaHang::Normal,
    };

    Some(TinNpcNhan::OpenShop(CuaHangNpc {
        title,
        id_tab,
        raw_tab: id_tab,
        kind,
        id_seller,
        cmd_name,
        is_clan: false,
        is_single_tab,
        items,
    }))
}

/// Decodes opcode `52` (`onReceiveInfoQuest`).
pub fn decode_quest_info(r: &mut DocGoiTin, inven: &mut HanhTrang) -> Option<()> {
    let kind = r.read_unsigned_byte()?.min(3) as usize;
    if kind == 3 { return None; }
    let count = r.read_unsigned_byte()? as usize;
    let mut quests = Vec::with_capacity(count);
    for _ in 0..count {
        quests.push(read_quest(r, kind as u8)?);
    }
    match kind {
        0 => inven.quests_available = quests,
        1 => inven.quests_finish = quests,
        2 => {
            (inven.quests_doing_main, inven.quests_doing_sub) = quests.into_iter().partition(|quest| quest.is_main);
        }
        _ => {}
    }
    inven.quest_snapshots[kind] = inven.quest_snapshots[kind].saturating_add(1);
    Some(())
}

fn read_quest(r: &mut DocGoiTin, kind_state: u8) -> Option<DuLieuNhiemVu> {
    let mut quest = DuLieuNhiemVu {
        id: r.read_short()?,
        is_main: r.read_boolean()?,
        name: r.read_utf()?,
        kind_state,
        ..Default::default()
    };
    match kind_state {
        0 => {
            quest.id_npc_from = i16::from(r.read_byte()?);
            quest.str_detail_talk = r.read_utf()?;
            quest.type_quest = r.read_byte()?;
            quest.str_detail_help = r.read_utf()?;
        }
        1 => {
            quest.id_npc_to = i16::from(r.read_byte()?);
            quest.str_detail_talk = r.read_utf()?;
            quest.str_detail_help = r.read_utf()?;
        }
        2 => {
            quest.type_quest = r.read_byte()?;
            quest.str_short_detail = r.read_utf()?;
            quest.str_detail_help = r.read_utf()?;
            quest.id_npc_to = i16::from(r.read_byte()?);
            match quest.type_quest {
                0 | 1 => {
                    for _ in 0..r.read_unsigned_byte()? {
                        quest.id_targets.push(r.read_short()?);
                        quest.got.push(r.read_short()?);
                        quest.totals.push(r.read_short()?);
                    }
                }
                2 => {
                    quest.id_npc_to = i16::from(r.read_byte()?);
                    quest.str_detail_talk = r.read_utf()?;
                    if !quest.str_detail_talk.is_empty() {
                        quest.str_short_detail.clone_from(&quest.str_detail_talk);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    Some(quest)
}
