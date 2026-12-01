use std::time::{Duration, Instant};

use knight_client::managed::{AUTO_CREATE_CHARACTER, NEW_CHARACTER_CLASS};

use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::game_objects::main_object::DoiTuongGame;
use crate::net::global_service::DichVuMang;
use crate::net::server_events::SuKienMayChu;

use super::{folded, ClientTuDong};

const MAX_SUFFIX: u8 = 20;
const RETRY_DELAY: Duration = Duration::from_secs(5);
const RESPONSE_TIME: Duration = Duration::from_secs(15);

pub(super) struct ChoTaoNhanVat {
    pub(super) name: String,
    base_name: String,
    suffix: u8,
    slot: usize,
    class: i8,
    previous_ids: Vec<i32>,
    list_revision: u64,
    notices_after: u64,
    epoch: u64,
    deadline: Instant,
    retry_at: Option<Instant>,
}

impl ChoTaoNhanVat {
    fn send(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let class = self.class;
        let packet = DichVuMang::build_create_char(class, &self.name, class, 8 + class, 0);
        if !canvas.session.try_send_message(packet) {
            return false;
        }
        self.list_revision = canvas.character_list_revision;
        self.notices_after = canvas.server_events.cursor();
        self.deadline = now + RESPONSE_TIME;
        self.retry_at = None;
        canvas.managed_creation_pending = true;
        canvas.start_wait_dialog(&format!("Đang tạo {}…", self.name), None);
        true
    }
}

impl ClientTuDong {
    pub(super) fn update_character_entry(&mut self, canvas: &mut KhungGame, now: Instant) {
        if self.selected {
            return;
        }
        let selecting = canvas.session.is_connected()
            && canvas.character_list_revision > 0
            && matches!(
                canvas.current_screen,
                LoaiManHinh::SelectChar | LoaiManHinh::CreateChar
            );
        if let Some(pending) = self.pending_creation.take() {
            self.update_pending_creation(canvas, pending, selecting, now);
            return;
        }
        if !selecting || canvas.current_dialog.is_some() {
            return;
        }

        let slot = usize::from(self.launch.slot.saturating_sub(1));
        let roster = &canvas.select_char.vec_select_char;
        let create = self.launch.farm.enabled(AUTO_CREATE_CHARACTER);
        if let Some(actor) = roster.get(slot) {
            if create {
                if actor.id == 0 {
                    self.needs_attention = Some("Chưa xác định được nhân vật trong ô đã chọn.".into());
                } else {
                    self.enter_roster_character(canvas, slot, actor.id);
                }
            } else {
                canvas.select_char.select_char = slot as i32;
                canvas.select_char.start_select();
                self.selected = true;
            }
            return;
        }
        if !create {
            self.needs_attention = Some(
                if roster.is_empty() {
                    "Tài khoản chưa có nhân vật"
                } else {
                    "Ô nhân vật đã chọn đang trống"
                }
                .into(),
            );
            return;
        }
        if slot != roster.len() {
            self.needs_attention = Some(format!("Ô trống kế tiếp là ô {}.", roster.len() + 1));
            return;
        }
        let Some(base_name) = self.launch.farm.new_character_name() else {
            self.needs_attention =
                Some("Nhập tên nhân vật mới gồm 6–12 chữ không dấu hoặc chữ số.".into());
            return;
        };
        let Some((suffix, name)) = available_name(base_name, 0, roster) else {
            self.needs_attention = Some("Không tìm được tên trống. Hãy nhập tên khác.".into());
            return;
        };
        let mut pending = ChoTaoNhanVat {
            name,
            base_name: base_name.into(),
            suffix,
            slot,
            class: self.launch.farm.number(NEW_CHARACTER_CLASS, 0).min(3) as i8,
            previous_ids: roster.iter().map(|actor| actor.id).collect(),
            list_revision: 0,
            notices_after: 0,
            epoch: canvas.server_events.epoch(),
            deadline: now,
            retry_at: None,
        };
        if pending.send(canvas, now) {
            self.pending_creation = Some(pending);
        }
    }

    fn update_pending_creation(
        &mut self,
        canvas: &mut KhungGame,
        mut pending: ChoTaoNhanVat,
        selecting: bool,
        now: Instant,
    ) {
        if canvas.server_events.epoch() != pending.epoch {
            self.finish_creation(
                canvas,
                Some("Mất kết nối khi tạo nhân vật. Mở lại nick để kiểm tra danh sách.".into()),
            );
            return;
        }
        let slot = usize::from(self.launch.slot.saturating_sub(1));
        let same_settings = self.launch.farm.enabled(AUTO_CREATE_CHARACTER)
            && self.launch.farm.new_character_name() == Some(pending.base_name.as_str())
            && slot == pending.slot
            && self.launch.farm.number(NEW_CHARACTER_CLASS, 0).min(3) as i8 == pending.class;
        let roster = &canvas.select_char.vec_select_char;
        if selecting && canvas.character_list_revision > pending.list_revision {
            let mut matching = roster
                .iter()
                .enumerate()
                .filter(|(_, actor)| actor.name.eq_ignore_ascii_case(&pending.name));
            if let Some((confirmed_slot, actor)) =
                matching.next().filter(|_| matching.next().is_none())
            {
                if confirmed_slot != pending.slot
                    || actor.id == 0
                    || pending.previous_ids.contains(&actor.id)
                {
                    self.finish_creation(canvas, Some("Danh sách máy chủ chưa xác nhận đúng ô nhân vật. Mở lại nick để kiểm tra.".into()));
                } else if same_settings {
                    let id = actor.id;
                    self.finish_creation(canvas, None);
                    self.enter_roster_character(canvas, slot, id);
                } else {
                    self.finish_creation(
                        canvas,
                        Some("Đã tạo nhân vật. Mở lại nick để dùng cấu hình mới.".into()),
                    );
                }
                return;
            }
        }
        if let Some(retry_at) = pending.retry_at {
            if !same_settings {
                self.finish_creation(
                    canvas,
                    Some("Cấu hình đã đổi. Mở lại nick để dùng tên mới.".into()),
                );
                return;
            }
            if selecting && now >= retry_at {
                if roster.get(slot).is_some() {
                    self.finish_creation(
                        canvas,
                        Some("Ô đã có nhân vật. Mở lại nick để vào đúng ô.".into()),
                    );
                    return;
                }
                let Some((suffix, name)) =
                    available_name(&pending.base_name, pending.suffix + 1, roster)
                else {
                    self.finish_creation(
                        canvas,
                        Some("Đã thử đến hậu tố 20. Hãy nhập tên khác.".into()),
                    );
                    return;
                };
                pending.suffix = suffix;
                pending.name = name;
                if !pending.send(canvas, now) {
                    self.finish_creation(
                        canvas,
                        Some("Chưa gửi được yêu cầu tạo nhân vật. Mở lại nick để kiểm tra.".into()),
                    );
                    return;
                }
            } else if now >= retry_at + RESPONSE_TIME {
                self.finish_creation(canvas, Some("Mất kết nối khi chờ thử tên khác.".into()));
                return;
            }
        } else {
            let notice = canvas
                .server_events
                .since(pending.notices_after)
                .find_map(|event| match event {
                    SuKienMayChu::Notice(text) => creation_notice(text),
                    _ => None,
                });
            match notice {
                Some(BaoTaoNhanVat::Duplicate) if same_settings && pending.suffix < MAX_SUFFIX => {
                    pending.retry_at = Some(now + RETRY_DELAY);
                    canvas.start_wait_dialog("Tên đã tồn tại. Đang chờ thử hậu tố số…", None);
                }
                Some(BaoTaoNhanVat::Duplicate) => {
                    self.finish_creation(
                        canvas,
                        Some("Tên nhân vật đã tồn tại. Kiểm tra tên rồi mở lại nick.".into()),
                    );
                    return;
                }
                Some(BaoTaoNhanVat::Rejected(reason)) => {
                    self.finish_creation(canvas, Some(reason.into()));
                    return;
                }
                None if now >= pending.deadline => {
                    let reason = format!(
                        "Chưa có xác nhận tạo {}. Mở lại nick để kiểm tra danh sách.",
                        pending.name
                    );
                    self.finish_creation(canvas, Some(reason));
                    return;
                }
                None if canvas.current_dialog.is_none() => {
                    canvas.start_wait_dialog("Đang chờ xác nhận tạo nhân vật…", None);
                }
                None => {}
            }
        }
        self.pending_creation = Some(pending);
    }

    fn finish_creation(&mut self, canvas: &mut KhungGame, reason: Option<String>) {
        canvas.managed_creation_pending = false;
        if canvas
            .current_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.is_waiting && dialog.cmd_list.is_empty())
        {
            canvas.current_dialog = None;
        }
        self.needs_attention = reason;
    }

    fn enter_roster_character(&mut self, canvas: &mut KhungGame, slot: usize, id: i32) {
        canvas.select_char.select_char = slot as i32;
        canvas.enter_game_with_character(id);
        self.selected = true;
    }
}

fn available_name(base: &str, from: u8, roster: &[DoiTuongGame]) -> Option<(u8, String)> {
    // The configured base is validated as ASCII before any retry.
    (from..=MAX_SUFFIX).find_map(|number| {
        let name = if number == 0 {
            base.to_owned()
        } else {
            let suffix = number.to_string();
            let prefix = &base[..base.len().min(12 - suffix.len())];
            format!("{prefix}{suffix}")
        };
        let taken = number > 0 && name == base
            || roster
                .iter()
                .any(|actor| actor.name.eq_ignore_ascii_case(&name));
        (!taken).then_some((number, name))
    })
}

enum BaoTaoNhanVat {
    Duplicate,
    Rejected(&'static str),
}

fn creation_notice(text: &str) -> Option<BaoTaoNhanVat> {
    let text = folded(text);
    if text.contains("ten")
        && ["da ton tai", "da duoc su dung", "da co nguoi", "trung"]
            .iter()
            .any(|fragment| text.contains(fragment))
    {
        return Some(BaoTaoNhanVat::Duplicate);
    }
    if text.contains("thao tac qua nhanh") {
        return Some(BaoTaoNhanVat::Rejected(
            "Máy chủ giới hạn tạo nhân vật. Chờ rồi mở lại nick.",
        ));
    }
    if text.contains("khong the tao")
        || text.contains("ten") && (text.contains("khong hop le") || text.contains("ky tu"))
    {
        return Some(BaoTaoNhanVat::Rejected(
            "Máy chủ từ chối tạo nhân vật. Kiểm tra thông báo trong game.",
        ));
    }
    None
}
