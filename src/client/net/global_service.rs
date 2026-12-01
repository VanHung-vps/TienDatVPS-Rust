use crate::clib::session_me::{GoiTin, PhienMang};

pub struct DichVuMang;

impl DichVuMang {
    #[allow(clippy::too_many_arguments)]
    pub fn login(
        session: &PhienMang,
        username: &str,
        password: &str,
        version: &str,
        zoom_level: i8,
        device: i8,
        char_id: i32,
        area: i8,
        is_qwerty: bool,
        index_res: i8,
        index_info_login: i8,
        low_graphic: bool,
        index_char_par: i16,
        package_name: &str,
    ) {
        let mut m = GoiTin::new_out(1);
        m.write_utf(username);
        m.write_utf(password);
        m.write_utf(version);
        m.write_utf("0");
        m.write_utf("0");
        m.write_utf("0");
        m.write_byte(zoom_level);
        m.write_byte(device);
        m.write_int(char_id);
        m.write_byte(area);
        m.write_byte(if is_qwerty { 1 } else { 0 });
        m.write_byte(index_res);
        m.write_byte(index_info_login);
        m.write_byte(if low_graphic { 1 } else { 0 });
        m.write_short(index_char_par);
        m.write_utf(package_name);
        session.send_message(m);
    }

    pub fn send_cmd_server(session: &PhienMang, cmd: i8) {
        let m = GoiTin::new_out(cmd);
        session.send_message(m);
    }

    pub fn select_char(session: &PhienMang, by: i8, char_id: i32) {
        let mut m = GoiTin::new_out(13);
        m.write_byte(by);
        m.write_int(char_id);
        session.send_message(m);
    }

    pub fn create_char(
        session: &PhienMang,
        clazz: i8,
        name: &str,
        hair: i8,
        eye: i8,
        head: i8,
    ) {
        session.send_message(Self::build_create_char(clazz, name, hair, eye, head));
    }

    pub(crate) fn build_create_char(clazz: i8, name: &str, hair: i8, eye: i8, head: i8) -> GoiTin {
        let mut m = GoiTin::new_out(14);
        m.write_byte(clazz);
        m.write_utf(name);
        m.write_byte(hair);
        m.write_byte(eye);
        m.write_byte(head);
        m
    }

    pub fn player_move(session: &PhienMang, x: i16, y: i16) {
        let mut m = GoiTin::new_out(4);
        m.write_short(x);
        m.write_short(y);
        session.send_message(m);
    }

    pub fn char_info(session: &PhienMang, id: i16) {
        let mut m = GoiTin::new_out(5);
        m.write_short(id);
        session.send_message(m);
    }

    pub fn new_npc_info(session: &PhienMang, id: i16) {
        let mut m = GoiTin::new_out(-44);
        m.write_short(id);
        session.send_message(m);
    }

    pub fn monster_info(session: &PhienMang, id: i16) {
        let mut m = GoiTin::new_out(7);
        m.write_short(id);
        session.send_message(m);
    }

    pub fn ok_change_map(session: &PhienMang) {
        let m = GoiTin::new_out(12);
        session.send_message(m);
    }

    pub fn load_image(session: &PhienMang, id: i16) {
        let mut m = GoiTin::new_out(-51);
        m.write_short(id);
        session.send_message(m);
    }

    pub fn load_image_data_part_char(session: &PhienMang, part_type: i8, id: i16) {
        let mut m = GoiTin::new_out(-52);
        m.write_byte(part_type);
        m.write_short(id);
        session.send_message(m);
    }

    pub fn save_rms_server(session: &PhienMang, type_op: i8, id: i8, data: Option<&[u8]>) {
        let mut m = GoiTin::new_out(55);
        m.write_byte(type_op);
        m.write_byte(id);
        if let Some(bytes) = data {
            m.write_short(bytes.len() as i16);
            for &b in bytes {
                m.write_byte(b as i8);
            }
        } else {
            m.write_short(0);
        }
        session.send_message(m);
    }
}
