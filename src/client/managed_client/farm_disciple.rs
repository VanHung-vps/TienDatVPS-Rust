use std::time::{Duration, Instant};

use knight_client::boss::VaiTro;

use crate::clib::diagnostics::record;
use crate::game_canvas::KhungGame;
use crate::game_objects::main_object::distance;
use crate::net::{phase3_service::GoiLenhGame, server_events::SuKienMayChu};

use super::boss_schedule::vietnam_day;
use super::npc_request::{
    find_oda, oda_in_range, select_oda_training, YeuCauMenu, ViTriGame, ODA_RANGE, ROLE_SETTLE,
};
use super::{folded, walk_farm_hop, world_controls_available, ClientTuDong};

const ODA_MAP: i16 = 1;
const ATTEMPT_LIMIT: Duration = Duration::from_secs(180);
const ROLE_WAIT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct UpDeTu {
    attempt: Option<LuotThu>,
    fallback: bool,
    ready_at: Option<Instant>,
    day: Option<i64>,
    ticket_revision: Option<u64>,
    manual_revisions: Option<(u64, u64)>,
    retry_at: Option<Instant>,
    next_walk: Option<Instant>,
    movement: Option<(ViTriGame, (i32, i32))>,
}

#[derive(Clone, Copy)]
struct LuotThu {
    deadline: Instant,
    step: Buoc,
}

#[derive(Clone, Copy)]
enum Buoc {
    Travel,
    Menu {
        npc: i16,
        request: YeuCauMenu,
        requests: u8,
    },
    RoleAck {
        npc: i16,
        request: YeuCauMenu,
        revision: u64,
    },
}

impl UpDeTu {
    pub(super) fn sync(
        &mut self,
        canvas: &mut KhungGame,
        enabled: bool,
        died: bool,
        now: Instant,
        clock: i64,
    ) {
        if !enabled {
            self.stop(canvas);
            return;
        }

        let day = vietnam_day(clock);
        if self.day.replace(day).is_some_and(|old| old != day) {
            self.fallback = false;
        }
        let ticket_revision = canvas.game.disciple_ticket_use_revision;
        if self
            .ticket_revision
            .replace(ticket_revision)
            .is_some_and(|old| old != ticket_revision)
        {
            self.fallback = false;
            self.retry_at = Some(now + Duration::from_secs(2));
            record(format_args!(
                "farm disciple recheck after manual ticket use request"
            ));
        }
        let manual = (
            canvas.game.manual_movement_revision,
            canvas.game.npc_interaction_revision,
        );
        let manual_changed = self
            .manual_revisions
            .replace(manual)
            .is_some_and(|old| old != manual);
        if manual_changed {
            self.movement = None;
            let give_back = now + Duration::from_secs(8);
            self.retry_at = Some(self.retry_at.map_or(give_back, |at| at.max(give_back)));
        }
        if died || manual_changed || canvas.captcha_active() {
            self.interrupt_travel(canvas);
        }
        match canvas.local_role {
            Some(VaiTro::Disciple) if self.ready_at.is_none() => {
                if self.attempt.is_some_and(|attempt| {
                    matches!(attempt.step, Buoc::RoleAck { revision, .. } if revision == canvas.local_info_revision)
                }) {
                    return;
                }
                self.interrupt_travel(canvas);
                self.attempt = None;
                self.fallback = false;
                self.ready_at = Some(now + ROLE_SETTLE);
                record(format_args!(
                    "farm disciple confirmed from local player info"
                ));
            }
            Some(VaiTro::Main) if self.ready_at.take().is_some() => {
                self.fallback = false;
                record(format_args!(
                    "farm disciple recheck after return to main role"
                ));
            }
            _ => {}
        }
    }

    pub(super) fn awaiting_oda(&self) -> bool {
        self.attempt
            .is_some_and(|attempt| !matches!(attempt.step, Buoc::Travel))
    }

    pub(super) fn interrupt_travel(&mut self, canvas: &mut KhungGame) {
        self.stop_movement(canvas);
        if let Some(attempt) = &mut self.attempt {
            if let Buoc::Menu { npc, request, .. } = attempt.step {
                if !canvas.captcha_active() {
                    request.close_owned_menu(canvas, npc);
                }
                attempt.step = Buoc::Travel;
            }
        }
    }

    pub(super) fn stop(&mut self, canvas: &mut KhungGame) {
        self.interrupt_travel(canvas);
        *self = Self::default();
    }

    pub(super) fn update(
        &mut self,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
    ) -> Option<&'static str> {
        match canvas.local_role {
            Some(VaiTro::Disciple) => {
                return match self.ready_at {
                    None => Some("chờ máy chủ xác nhận vai"),
                    Some(ready) if now < ready => Some("đã đổi vai, chờ nhân vật ổn định"),
                    Some(_) => None,
                };
            }
            Some(VaiTro::Main) => {}
            None => return Some("chờ máy chủ xác nhận nhân vật"),
        }
        if self.fallback {
            return None;
        }

        if let Some(LuotThu {
            step: Buoc::RoleAck { npc, request, .. },
            ..
        }) = self.attempt
        {
            if close_quota_notice(canvas, npc, request) {
                return self.fall_back(client, canvas, now, "Hết thời gian luyện đệ tử");
            }
            return if now >= request.until {
                self.fall_back(client, canvas, now, "Mrs Oda chưa xác nhận đổi vai")
            } else {
                Some("đã chọn Luyện đệ tử, chờ máy chủ đổi vai")
            };
        }
        if self.retry_at.is_some_and(|at| now < at) {
            return None;
        }
        if self.attempt.is_none()
            && world_controls_available(canvas)
            && !canvas.manual_area_open(now)
        {
            client.invalidate_farm_route(canvas, now);
            canvas.game.cancel_managed_walk();
            canvas.farm_stone = Default::default();
            self.attempt = Some(LuotThu {
                deadline: now + ATTEMPT_LIMIT,
                step: Buoc::Travel,
            });
        }
        let Some(attempt) = self.attempt else {
            return Some("chờ thao tác hiện tại");
        };
        if now >= attempt.deadline {
            return self.fall_back(client, canvas, now, "Chưa tới được Mrs Oda");
        }

        let mut requests = 0;
        if let Buoc::Menu {
            npc,
            request,
            requests: sent,
        } = attempt.step
        {
            if request.site == ViTriGame::current(canvas) && now < request.until {
                match select_oda_training(canvas, request, npc) {
                    Some(Ok(())) => {
                        let mut ack = YeuCauMenu::new(canvas, now);
                        ack.until = now + ROLE_WAIT;
                        self.set_step(Buoc::RoleAck {
                            npc,
                            request: ack,
                            revision: canvas.local_info_revision,
                        });
                        return Some("đã chọn Luyện đệ tử, chờ máy chủ đổi vai");
                    }
                    Some(Err(reason)) => return self.fall_back(client, canvas, now, reason),
                    None => return Some("chờ menu Mrs Oda"),
                }
            }
            request.close_owned_menu(canvas, npc);
            if request.site == ViTriGame::current(canvas) {
                if sent >= 3 {
                    return self.fall_back(client, canvas, now, "Chưa nhận được menu Mrs Oda");
                }
                requests = sent;
            } else {
                self.set_step(Buoc::Travel);
            }
        }
        if !world_controls_available(canvas) || canvas.manual_area_open(now) {
            return Some("chờ thao tác hiện tại");
        }
        if self.next_walk.is_some_and(|at| now < at) {
            return Some("đang tới Mrs Oda");
        }
        self.next_walk = Some(now + Duration::from_millis(700));

        if canvas.load_map.id_map != ODA_MAP {
            return Some(self.travel_to_oda_map(client, canvas, now));
        }
        let Some((npc, (x, y))) = find_oda(canvas) else {
            return Some("chờ Mrs Oda ở Làng Sói Trắng");
        };
        let player = &canvas.game.player.main;
        if distance(player.x, player.y, x, y) > ODA_RANGE {
            if canvas
                .game
                .walk_to_managed_farm_position(&canvas.load_map, (x, y), 32)
                .is_ok()
            {
                self.remember_movement(canvas);
            }
            return Some("đang tới gần Mrs Oda");
        }
        self.stop_movement(canvas);
        if !canvas.game.player.pos_trans_road.is_empty() || canvas.game.pending_npc_walk.is_some() {
            return Some("chờ nhân vật dừng cạnh Mrs Oda");
        }
        let request = YeuCauMenu::new(canvas, now);
        if canvas
            .session
            .try_send_message(GoiLenhGame::build_getlist_from_npc(npc))
        {
            self.set_step(Buoc::Menu {
                npc: i16::from(npc),
                request,
                requests: requests + 1,
            });
        }
        Some("đang mở menu Mrs Oda")
    }

    fn set_step(&mut self, step: Buoc) {
        if let Some(attempt) = &mut self.attempt {
            attempt.step = step;
        }
    }

    fn travel_to_oda_map(
        &mut self,
        client: &ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
    ) -> &'static str {
        let town = "làng sói trắng";
        if canvas.farm_stone.can_attempt(&canvas.game) {
            let destinations = client.farm_stone_destinations(canvas, Some(ODA_MAP), town);
            if let Some(notice) = canvas.farm_stone.approach(
                &mut canvas.game,
                &canvas.load_map,
                &canvas.session,
                destinations,
                now,
            ) {
                self.remember_movement(canvas);
                return notice.trim_start_matches("Farm · ");
            }
        }
        let from = canvas.load_map.name_map.trim().to_lowercase();
        if let Some(hop) = client.farm_exit_to(canvas, &from, Some(ODA_MAP), town) {
            if walk_farm_hop(canvas, &hop, now) {
                self.remember_movement(canvas);
            }
        }
        "đang về Làng Sói Trắng gặp Mrs Oda"
    }

    fn remember_movement(&mut self, canvas: &KhungGame) {
        let player = &canvas.game.player;
        if !player.pos_trans_road.is_empty() {
            self.movement = Some((
                ViTriGame::current(canvas),
                (player.x_stop_move, player.y_stop_move),
            ));
        }
    }

    fn stop_movement(&mut self, canvas: &mut KhungGame) {
        let player = &canvas.game.player;
        if self.movement.take()
            == Some((
                ViTriGame::current(canvas),
                (player.x_stop_move, player.y_stop_move),
            ))
        {
            canvas.game.cancel_managed_walk();
        }
    }

    fn fall_back(
        &mut self,
        client: &mut ClientTuDong,
        canvas: &mut KhungGame,
        now: Instant,
        reason: &'static str,
    ) -> Option<&'static str> {
        self.interrupt_travel(canvas);
        self.attempt = None;
        self.fallback = true;
        client.move_notice = Some((
            format!("Up Đệ tử · {reason}, tiếp tục Farm bằng nhân vật chính"),
            now + Duration::from_secs(10),
        ));
        record(format_args!("farm disciple fallback: {reason}"));
        None
    }
}

fn close_quota_notice(canvas: &mut KhungGame, npc: i16, request: YeuCauMenu) -> bool {
    if request.site != ViTriGame::current(canvas) || !oda_in_range(canvas, npc) {
        return false;
    }
    let Some(dialog) = canvas.current_dialog.as_ref() else {
        return false;
    };
    let message = dialog.message();
    let text = folded(message);
    if dialog.is_waiting
        || dialog.server_dialog_meta.is_some()
        || dialog.open_box.is_some()
        || !matches!(dialog.cmd_list.as_slice(), [close] if close.index_menu == -1)
        || !text.contains("de tu")
        || !["het", "khong con", "toi da"]
            .iter()
            .any(|label| text.contains(label))
        || !["gio", "thoi gian"]
            .iter()
            .any(|label| text.contains(label))
        || !canvas
            .server_events
            .since(request.cursor)
            .any(|event| match event {
                SuKienMayChu::Notice(notice) => notice == message,
                SuKienMayChu::MenuNotice(source, notice) => *source == npc && notice == message,
                _ => false,
            })
    {
        return false;
    }
    canvas.current_dialog = None;
    true
}
