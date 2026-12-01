use super::*;

const RETRY: Duration = Duration::from_secs(10);
const MAX_ATTEMPTS: u8 = 3;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub(super) struct BanGhiVaoTran {
    day: u64,
    attempts: u8,
    finished: bool,
}

pub(super) fn record_key(registration_key: &str) -> String {
    format!("{registration_key}_entry")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GiaiDoanVaoTran {
    Root,
    Menu,
    Confirmation,
    Arrival,
}

struct LuotVaoTran {
    key: String,
    day: u64,
    epoch: u64,
    player: i32,
    map: i16,
    area: i8,
    cursor: u64,
    stage: GiaiDoanVaoTran,
    next_at: Instant,
    until: Instant,
}

#[derive(Default)]
pub(super) struct VaoChienTruong {
    transaction: Option<LuotVaoTran>,
    history: Option<(String, BanGhiVaoTran)>,
    retry_at: Option<Instant>,
    inside: bool,
    last_notice: Option<&'static str>,
}

pub(super) fn inside_battle(canvas: &KhungGame) -> bool {
    (53..=61).contains(&canvas.load_map.id_map)
}

fn entry_caption(text: &str) -> bool {
    let text = folded(text);
    !text.chars().any(|ch| ch.is_ascii_digit())
        && ![
            "dang ky", "dang ki", "ngoc", "vang", "xu", "phi", "khong", "chua", "that bai", "huy",
        ]
        .iter()
        .any(|word| text.contains(word))
        && (text.contains("vao chien truong")
            || text.contains("tham gia chien truong")
            || text.contains("quay lai chien truong")
            || matches!(text.as_str(), "vao tran" | "tham gia"))
}

pub(super) fn entry_confirmation(text: &str) -> bool {
    folded(text).contains("chien truong") && entry_caption(text)
}

fn entry_index(options: &[String]) -> Option<i8> {
    let mut candidates = options
        .iter()
        .enumerate()
        .filter(|(_, text)| entry_caption(text));
    let (index, _) = candidates.next()?;
    candidates
        .next()
        .is_none()
        .then(|| i8::try_from(index).ok())
        .flatten()
}

fn entry_failure(text: &str) -> bool {
    let text = folded(text);
    text.contains("chien truong")
        && [
            "chua dang ky",
            "khong dang ky",
            "khong the vao",
            "khong the tham gia",
            "chi co the",
            "da ket thuc",
            "that bai",
        ]
        .iter()
        .any(|pattern| text.contains(pattern))
}

fn close_owned_menu(canvas: &mut KhungGame, tx: &LuotVaoTran) {
    let owned = canvas
        .game
        .pending_dynamic_menu
        .as_ref()
        .is_some_and(|menu| {
            menu.npc_id == NPC && matches!(menu.menu_id, 0 | 1)
            && canvas.server_events.since(tx.cursor).any(|event|
                matches!(event, SuKienMayChu::Menu(npc, id) if *npc == NPC && *id == menu.menu_id))
        });
    if canvas.menu2.is_sv && owned {
        canvas.menu2.do_close_menu();
        canvas.game.pending_dynamic_menu = None;
    }
}

impl VaoChienTruong {
    pub(super) fn active(&self) -> bool {
        self.transaction.is_some() || self.inside
    }

    fn notice(&mut self, text: &'static str) -> Option<KetQuaTacVu> {
        if self.last_notice == Some(text) {
            return None;
        }
        self.last_notice = Some(text);
        Some(KetQuaTacVu::Notice(text))
    }

    fn save(&mut self, key: &str, record: BanGhiVaoTran) -> bool {
        self.history = Some((key.into(), record));
        serde_json::to_vec(&record)
            .ok()
            .is_some_and(|bytes| try_save_rms(&record_key(key), &bytes).is_ok())
    }

    fn load(&mut self, key: &str, day: u64, now: Instant) -> bool {
        if self
            .history
            .as_ref()
            .is_some_and(|(old, record)| old == key && record.day == day)
        {
            return true;
        }
        let mut record: BanGhiVaoTran = match load_rms(&record_key(key)) {
            Some(bytes) => match serde_json::from_slice(&bytes) {
                Ok(record) => record,
                Err(_) => return false,
            },
            None => BanGhiVaoTran::default(),
        };
        if record.day > day {
            return false;
        }
        if record.day < day {
            record = BanGhiVaoTran {
                day,
                ..BanGhiVaoTran::default()
            };
        }
        self.retry_at = (record.attempts > 0).then_some(now + RETRY);
        self.inside = false;
        self.history = Some((key.into(), record));
        true
    }

    pub(super) fn cancel(&mut self, canvas: &mut KhungGame, now: Instant) {
        if let Some(tx) = self.transaction.take() {
            if tx.epoch == canvas.server_events.epoch()
                && tx.player == canvas.game.player.main.id
                && tx.map == canvas.load_map.id_map
                && tx.area == canvas.load_map.area
            {
                close_owned_menu(canvas, &tx);
            }
            canvas.game.managed_route_pending = false;
            self.retry_at = Some(now + RETRY);
        }
        if self.inside {
            canvas.game.managed_route_pending = false;
        }
        self.inside = false;
    }

    fn failed(&mut self, canvas: &mut KhungGame, now: Instant) -> Option<KetQuaTacVu> {
        canvas.game.managed_route_pending = false;
        self.retry_at = Some(now + RETRY);
        let (key, mut record) = self.history.clone()?;
        if record.attempts >= MAX_ATTEMPTS {
            record.finished = true;
            self.save(&key, record);
            return self.notice("CT · đã thử vào lại 3 lần, dừng cho hôm nay");
        }
        self.notice("CT · chưa vào được trận, sẽ thử lại sau 10 giây")
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        may_start: bool,
        now: Instant,
        clock: Option<GioVietNam>,
    ) -> Option<KetQuaTacVu> {
        let enabled = profile
            .options
            .get("battle_auto_enter")
            .and_then(|v| v.as_bool())
            != Some(false);
        let Some(clock) = clock else {
            self.cancel(canvas, now);
            return None;
        };
        if !enabled || !profile.battle_day_allowed(clock.weekday) {
            self.cancel(canvas, now);
            return None;
        }
        if canvas.captcha_active() {
            self.cancel(canvas, now);
            return None;
        }
        let key = canvas.battlefield_record_key()?;
        if !self.load(&key, clock.day, now) {
            self.cancel(canvas, now);
            return self.notice("CT · chưa đọc được trạng thái vào trận, hãy kiểm tra trong game");
        }
        if inside_battle(canvas) {
            self.transaction = None;
            if !self.inside {
                self.save(
                    &key,
                    BanGhiVaoTran {
                        day: clock.day,
                        ..BanGhiVaoTran::default()
                    },
                );
                canvas.game.prepare_managed_travel();
            }
            self.inside = true;
            canvas.game.managed_route_pending = true;
            return Some(KetQuaTacVu::Pending(
                "CT · đã vào trận, giữ nhân vật trong map Chiến Trường",
            ));
        }
        if self.inside {
            self.inside = false;
            self.retry_at = Some(now + RETRY);
        }
        if !(BATTLE_START..CLOSE).contains(&clock.minute) {
            self.cancel(canvas, now);
            return None;
        }
        if let Some(mut tx) = self.transaction.take() {
            if tx.epoch != canvas.server_events.epoch()
                || tx.player != canvas.game.player.main.id
                || tx.map != canvas.load_map.id_map
                || tx.area != canvas.load_map.area
                || tx.key != key
                || tx.day != clock.day
            {
                return self.failed(canvas, now);
            }
            canvas.game.managed_route_pending = true;
            let cancelled = canvas.server_events.since(tx.cursor).any(|event|
                matches!(event, SuKienMayChu::DialogReply(id, kind, 0) if (*id, *kind) == (CONFIRM_ID, CONFIRM_KIND)));
            if cancelled {
                let (_, mut record) = self.history.clone()?;
                record.finished = true;
                self.save(&key, record);
                canvas.game.managed_route_pending = false;
                return self.notice("CT · bạn đã hủy vào trận, dừng cho hôm nay");
            }
            let reply = canvas
                .server_events
                .since(tx.cursor)
                .rev()
                .find_map(|event| {
                    if let SuKienMayChu::Notice(text) = event {
                        if entry_failure(text)
                            || folded(text).contains("chien truong")
                                && registration_reply(text) == Some(KetQuaDangKy::Registered)
                        {
                            return Some((entry_failure(text), text.clone()));
                        }
                    }
                    None
                });
            if let Some((failed, text)) = reply {
                if dismiss_owned_notice(canvas, &text) {
                    canvas.game.add_info_char(&text);
                }
                if failed {
                    close_owned_menu(canvas, &tx);
                    return self.failed(canvas, now);
                }
            }
            if now >= tx.until {
                close_owned_menu(canvas, &tx);
                return self.failed(canvas, now);
            }
            if now >= tx.next_at {
                match tx.stage {
                    GiaiDoanVaoTran::Root | GiaiDoanVaoTran::Menu => {
                        let id = if tx.stage == GiaiDoanVaoTran::Root { 0 } else { 1 };
                        let fresh = canvas.server_events.since(tx.cursor).any(|event|
                            matches!(event, SuKienMayChu::Menu(npc, menu) if (*npc, *menu) == (NPC, id)));
                        if fresh
                            && canvas.current_dialog.is_none()
                            && canvas.menu2.is_show_menu
                            && canvas.menu2.is_sv
                        {
                            let menu = canvas
                                .game
                                .pending_dynamic_menu
                                .as_ref()
                                .filter(|menu| (menu.npc_id, menu.menu_id) == (NPC, id));
                            let index = menu.and_then(|menu| {
                                if id == 0 {
                                    registration_menu_index(0, &menu.options)
                                } else {
                                    entry_index(&menu.options)
                                }
                            });
                            if let Some(index) = index {
                                canvas.menu2.do_close_menu();
                                canvas.game.pending_dynamic_menu = None;
                                tx.cursor = canvas.server_events.cursor();
                                GoiLenhGame::send(
                                    &canvas.session,
                                    GoiLenhGame::build_dynamic_menu(NPC, id, index),
                                );
                                tx.stage = if id == 0 {
                                    GiaiDoanVaoTran::Menu
                                } else {
                                    GiaiDoanVaoTran::Confirmation
                                };
                                tx.next_at =
                                    now + Duration::from_millis(if id == 0 { 900 } else { 1600 });
                            } else if id == 1 {
                                close_owned_menu(canvas, &tx);
                                return self.failed(canvas, now);
                            }
                        }
                    }
                    GiaiDoanVaoTran::Confirmation => {
                        let fresh = canvas.server_events.since(tx.cursor).any(|event|
                            matches!(event, SuKienMayChu::Confirm(id, kind) if (*id, *kind) == (CONFIRM_ID, CONFIRM_KIND)));
                        let owned = canvas.current_dialog.as_ref().is_some_and(|dialog| {
                            dialog.server_dialog_meta == Some((CONFIRM_ID, CONFIRM_KIND))
                                && entry_confirmation(dialog.message())
                        });
                        if fresh && owned {
                            let mut reply = GoiTin::new_out(-32);
                            reply.write_short(CONFIRM_ID);
                            reply.write_byte(CONFIRM_KIND);
                            reply.write_byte(1);
                            canvas.current_dialog = None;
                            tx.cursor = canvas.server_events.cursor();
                            tx.stage = GiaiDoanVaoTran::Arrival;
                            GoiLenhGame::send(&canvas.session, reply);
                        }
                    }
                    GiaiDoanVaoTran::Arrival => {}
                }
            }
            self.transaction = Some(tx);
            return Some(KetQuaTacVu::Pending(
                "CT · đang xin vào trận, chờ máy chủ chuyển map",
            ));
        }
        let record = self.history.as_ref()?.1;
        if record.finished || record.attempts >= MAX_ATTEMPTS {
            return self.notice("CT · đã dừng xin vào trận cho hôm nay");
        }
        // Never turn an entry attempt into another paid registration.
        if let Some(bytes) = load_rms(&key) {
            let Ok(registration) = serde_json::from_slice::<BanGhiDangKy>(&bytes) else {
                return self
                    .notice("CT · chưa đọc được trạng thái đăng ký, hãy kiểm tra trong game");
            };
            if registration.day > clock.day
                || registration.day == clock.day
                    && matches!(registration.outcome, KetQuaDangKy::Cancelled | KetQuaDangKy::Rejected | KetQuaDangKy::IncorrectCode)
            {
                return self.notice("CT · đăng ký đã hủy hoặc bị từ chối, không tự xin vào trận");
            }
        }
        if !may_start
            || !world_controls_available(canvas)
            || canvas.game.chat_bar.is_show
            || canvas.game.is_selling()
            || canvas.captcha_active()
            || canvas.farm_boat.is_some()
            || canvas.awaiting_farm_shop(now)
            || canvas.area_request.is_some_and(|(until, _)| now < until)
            || self.retry_at.is_some_and(|at| now < at)
        {
            return None;
        }
        let next = BanGhiVaoTran {
            attempts: record.attempts + 1,
            ..record
        };
        if !self.save(&key, next) {
            return self.notice("CT · chưa lưu được lượt vào trận, hãy thao tác thủ công");
        }
        self.last_notice = None;
        canvas.game.prepare_managed_travel();
        self.transaction = Some(LuotVaoTran {
            key,
            day: clock.day,
            epoch: canvas.server_events.epoch(),
            player: canvas.game.player.main.id,
            map: canvas.load_map.id_map,
            area: canvas.load_map.area,
            cursor: canvas.server_events.cursor(),
            stage: GiaiDoanVaoTran::Root,
            next_at: now + Duration::from_millis(900),
            until: now + Duration::from_secs(18),
        });
        GoiLenhGame::send(
            &canvas.session,
            GoiLenhGame::build_getlist_from_npc(NPC as i8),
        );
        Some(KetQuaTacVu::Pending("CT · đang mở menu vào trận"))
    }
}
