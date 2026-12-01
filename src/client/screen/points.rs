use crate::clib::session_me::PhienMang;
use crate::net::phase3_service::GoiLenhGame;
use super::game_screen::ManChoi;

pub(crate) fn potential_gain_text(stat: i8, points: i16, clazz: i8) -> String {
    let n = i32::from(points);
    let percent = |base: i32| {
        let value = base * n;
        let decimals = format!("{:02}", value % 100).trim_end_matches('0').to_owned();
        if decimals.is_empty() { format!("+{}%", value / 100) }
        else { format!("+{}.{}%", value / 100, decimals) }
    };
    match stat {
        0 => {
            let mut text = format!("Chí mạng: {}\nTất cả sát thương: {}", percent(2), percent(20));
            if matches!(clazz, 0 | 1) {
                text.push_str(&format!("\nSát thương vật lý: +{}\nSát thương {}: +{}", 4 * n,
                    if clazz == 0 { "lửa" } else { "độc" }, 4 * n));
            }
            text
        }
        1 => format!("Né đòn: {}\nPhòng thủ: {}\nPhòng thủ: +{}", percent(2), percent(10),
            if matches!(clazz, 1 | 3) { 22 * n } else { 20 * n }),
        2 => {
            let mut text = format!("Phản sát thương: {}\nMáu: +{}", percent(2),
                match clazz { 0 => 320 * n, 2 => 310 * n, _ => 300 * n });
            if clazz == 2 { text.push_str(&format!("\nNăng lượng: +{n}")); }
            text
        }
        3 => {
            let mut text = format!("Xuyên giáp: {}\nNăng lượng: +{}", percent(2),
                if matches!(clazz, 2 | 3) { 11 * n } else { 10 * n });
            if matches!(clazz, 2 | 3) {
                let element = if clazz == 2 { "băng" } else { "điện" };
                text.push_str(&format!("\nSát thương vật lý: +{}\nSát thương {element}: +{}\nSát thương vật lý: {}\nSát thương {element}: {}",
                    4 * n, 4 * n, percent(18), percent(18)));
            }
            text
        }
        _ => String::new(),
    }
}

impl ManChoi {
    pub(crate) fn point_limit(&self, kind: i8, id: i8) -> i16 {
        match kind {
            0 if (0..4).contains(&id) => self.player.diem_tiem_nang.max(0),
            1 if id > 0 => self.skill_point_limit(i32::from(id)),
            _ => 0,
        }
    }

    pub(crate) fn spend_confirmed_points(&mut self, kind: i8, id: i8, count: i16, session: Option<&PhienMang>) {
        if count <= 0 || count > self.point_limit(kind, id) {
            self.pending_dialog_text = Some("Số điểm hiện tại không đủ.".into());
            return;
        }
        if let Some(session) = session.filter(|s| s.is_connected()) {
            GoiLenhGame::send(session, GoiLenhGame::build_add_base_skill_point(kind, id, Some(count)));
        } else if kind == 0 {
            self.player.diem_tiem_nang -= count;
            self.player.tiem_nang[0][id as usize] += i32::from(count);
        } else {
            if let Some(level) = self.skills.cur_lv_skill.get_mut(id as usize) {
                self.player.diem_ky_nang -= count;
                *level += i32::from(count);
            }
        }
    }
}
