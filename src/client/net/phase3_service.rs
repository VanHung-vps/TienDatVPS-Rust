use std::io::Cursor;

use crate::clib::rms;
use crate::clib::session_me::{GoiTin, PhienMang};
use crate::clib::m_image::Anh;

/// Decodes a PNG buffer from RMS cache (`image{req_id}`) into an `MImage` without network I/O.
pub fn decode_png_mimage(bytes: &[u8]) -> Option<Anh> {
    let mut dec = png::Decoder::new(Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let w = info.width as usize;
    let h = info.height as usize;
    let mut pixels = vec![0u32; w * h];
    match info.color_type {
        png::ColorType::Rgba => {
            for (i, ch) in raw.chunks_exact(4).enumerate() {
                pixels[i] = ((ch[3] as u32) << 24)
                    | ((ch[0] as u32) << 16)
                    | ((ch[1] as u32) << 8)
                    | (ch[2] as u32);
            }
        }
        png::ColorType::Rgb => {
            for (i, ch) in raw.chunks_exact(3).enumerate() {
                pixels[i] = 0xFF00_0000
                    | ((ch[0] as u32) << 16)
                    | ((ch[1] as u32) << 8)
                    | (ch[2] as u32);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (i, ch) in raw.chunks_exact(2).enumerate() {
                let g = ch[0] as u32;
                pixels[i] = ((ch[1] as u32) << 24) | (g << 16) | (g << 8) | g;
            }
        }
        png::ColorType::Grayscale => {
            for (i, &g) in raw.iter().enumerate() {
                let g = g as u32;
                pixels[i] = 0xFF00_0000 | (g << 16) | (g << 8) | g;
            }
        }
        _ => return None,
    }
    Some(Anh {
        width: w as i32,
        height: h as i32,
        pixels,
    })
}

pub fn load_rms_image(req_id: i16) -> Option<Anh> {
    let key = format!("image{req_id}");
    rms::load_rms(&key).and_then(|bytes| decode_png_mimage(&bytes))
}

/// Phase 3 packet builders & senders matching `netcommand/global/GlobalService.java`.
pub struct GoiLenhGame;

impl GoiLenhGame {
    /// GlobalService.Mon_Capchar sends the hotkey value (1/3/5/7/9), not ASCII.
    pub fn build_ghost_key(key: u8) -> Option<GoiTin> {
        if !matches!(key, 1 | 3 | 5 | 7 | 9) { return None; }
        let mut message = GoiTin::new_out(-28);
        message.write_byte(key as i8);
        Some(message)
    }

    pub fn build_fire_monster(targets: &[i16], skill_id: i8) -> GoiTin {
        let mut m = GoiTin::new_out(9);
        m.write_byte(skill_id);
        m.write_byte(targets.len() as i8);
        for &id in targets {
            m.write_short(id);
        }
        m
    }

    pub fn build_fire_pk(targets: &[i16], skill_id: i8) -> GoiTin {
        let mut m = GoiTin::new_out(6);
        m.write_byte(skill_id);
        m.write_byte(targets.len() as i8);
        for &id in targets {
            m.write_short(id);
        }
        m
    }

    pub fn build_buff_more(skill_id: i8, target_type: i8, targets: &[i16]) -> GoiTin {
        let mut m = GoiTin::new_out(40);
        m.write_byte(skill_id);
        m.write_byte(target_type);
        m.write_byte(targets.len() as i8);
        for &id in targets {
            m.write_short(id);
        }
        m
    }

    pub fn build_getlist_from_npc(npc_id: i8) -> GoiTin {
        let mut m = GoiTin::new_out(23);
        m.write_byte(npc_id);
        m
    }

    pub fn build_dynamic_menu(npc_id: i16, menu_id: i8, index: i8) -> GoiTin {
        let mut m = GoiTin::new_out(-30);
        m.write_short(npc_id);
        m.write_byte(menu_id);
        m.write_byte(index);
        m
    }

    /// `cmd 52`: Accept or turn in quest (`GlobalService.quest(short id, byte main_sub, byte typeQuest)`).
    pub fn build_quest(id_quest: i16, main_sub: i8, nhantra: i8) -> GoiTin {
        let mut m = GoiTin::new_out(52);
        m.write_short(id_quest);
        m.write_byte(nhantra);
        m.write_byte(main_sub);
        m
    }

    pub fn build_buy_item(id_tab: i8, id_item: i16, amount: i16) -> GoiTin {
        let mut m = GoiTin::new_out(24);
        m.write_byte(id_tab);
        m.write_short(id_item);
        m.write_short(amount);
        m
    }

    pub fn build_use_item(item_id: i8, slot: i8) -> GoiTin {
        let mut m = GoiTin::new_out(11);
        m.write_byte(item_id);
        m.write_byte(slot);
        m
    }

    pub fn build_use_potion(potion_id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(32);
        m.write_short(potion_id);
        m
    }

    pub fn build_delete_item(cat: i8, item_id: i16, typ: i8) -> GoiTin {
        let mut m = GoiTin::new_out(18);
        m.write_byte(cat);
        m.write_short(item_id);
        m.write_byte(typ);
        m
    }

    pub fn build_get_item_map(drop_id: i16, cat: i8) -> GoiTin {
        let mut m = GoiTin::new_out(20);
        m.write_short(drop_id);
        m.write_byte(cat);
        m
    }

    pub fn build_add_base_skill_point(kind: i8, id: i8, amount: Option<i16>) -> GoiTin {
        let mut m = GoiTin::new_out(22);
        m.write_byte(kind);
        m.write_byte(id);
        if let Some(a) = amount {
            m.write_short(a);
        }
        m
    }

    pub fn build_get_item_tem(item_id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(28);
        m.write_short(item_id);
        m
    }

    pub fn build_request_material_tem(mat_id: i16) -> GoiTin {
        let mut m = GoiTin::new_out(-106);
        m.write_short(mat_id);
        m
    }

    pub fn build_gohome(typ: i8) -> GoiTin {
        let mut m = GoiTin::new_out(31);
        m.write_byte(typ);
        m
    }

    pub fn build_chat_popup(text: &str) -> GoiTin {
        let mut m = GoiTin::new_out(27);
        m.write_utf(text);
        m
    }

    pub fn build_chat_tab(target_name: &str, text: &str) -> GoiTin {
        let mut m = GoiTin::new_out(34);
        m.write_utf(target_name);
        m.write_utf(text);
        m
    }

    pub fn build_chat_world(text: &str) -> GoiTin {
        let mut m = GoiTin::new_out(71);
        m.write_utf(text);
        m
    }

    pub fn build_set_pk(pk_mode: i8) -> GoiTin {
        let mut m = GoiTin::new_out(42);
        m.write_byte(pk_mode);
        m
    }

    pub fn build_item_more_info(cat: i8, slot: i8) -> GoiTin {
        let mut m = GoiTin::new_out(21);
        m.write_byte(cat);
        m.write_byte(slot);
        m
    }

    pub fn send(session: &PhienMang, msg: GoiTin) {
        session.send_message(msg);
    }
}
