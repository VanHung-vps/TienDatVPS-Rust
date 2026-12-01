use std::time::{Duration, Instant};

use crate::clib::diagnostics;
use crate::game_canvas::KhungGame;
use crate::model::item::{HanhTrang, STORE_TICKET_TYPE};
use crate::net::phase3_service::GoiLenhGame;

use super::{world_controls_available, zone_access::folded};

const USE_DELAY: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct ThanhGiaDietMa {
    pub(super) challenge: u64,
    pub(super) manual_pending: bool,
    use_at: Instant,
    state: TrangThai,
}

enum TrangThai {
    Waiting,
    AwaitingServer(Instant),
    Manual,
}

impl ThanhGiaDietMa {
    pub(super) fn new(challenge: u64, started_at: Instant) -> Self {
        Self {
            challenge,
            manual_pending: false,
            use_at: started_at + USE_DELAY,
            state: TrangThai::Waiting,
        }
    }

    pub(super) fn requires_manual(&mut self, canvas: &KhungGame, now: Instant) -> bool {
        match self.state {
            TrangThai::Manual => return true,
            TrangThai::AwaitingServer(until) => {
                if now < until {
                    return false;
                }
                diagnostics::record(format_args!("ghost cross manual reason=ghost_still_active_after_use"));
                self.state = TrangThai::Manual;
                return true;
            }
            TrangThai::Waiting => {}
        }

        let Some(id) = holy_cross(&canvas.game.inven) else {
            diagnostics::record(format_args!("ghost cross manual reason=cross_unavailable"));
            self.state = TrangThai::Manual;
            return true;
        };
        if now < self.use_at {
            return false;
        }

        // The Java 403 inventory action uses the ID of the individual cross.
        // Only the server can consume it and end the challenge.
        let reason = if !canvas.has_single_live_ghost() {
            "multiple_live_ghosts"
        } else if !world_controls_available(canvas) || canvas.game.chat_bar.is_show || canvas.game.is_selling() {
            "game_controls_busy"
        } else if canvas.session.try_send_message(GoiLenhGame::build_use_potion(id)) {
            diagnostics::record(format_args!("ghost cross queued item={id}"));
            self.state = TrangThai::AwaitingServer(now + REPLY_TIMEOUT);
            return false;
        } else {
            "queue_unavailable"
        };
        diagnostics::record(format_args!("ghost cross manual reason={reason}"));
        self.state = TrangThai::Manual;
        true
    }

    pub(super) fn status(&self) -> &'static str {
        match self.state {
            TrangThai::AwaitingServer(_) => "Diệt Ma · Đã gửi dùng Thánh Giá, chờ máy chủ",
            _ => "Diệt Ma · Đang chờ đến mốc 30 giây để dùng Thánh Giá",
        }
    }
}

fn holy_cross(inventory: &HanhTrang) -> Option<i16> {
    inventory.inventory.iter().find_map(|item| {
        if item.item_category != 4 || item.num_potion <= 0 || item.id < 0 {
            return None;
        }
        let id = i16::try_from(item.id).ok()?;
        let (name, kind) = inventory
            .potion_tem
            .get(&id)
            .map_or((item.item_name.as_str(), item.type_potion), |template| {
                (template.name.as_str(), template.type_potion)
            });
        (kind > 1 && kind != STORE_TICKET_TYPE && folded(name) == "thanh gia").then_some(id)
    })
}
