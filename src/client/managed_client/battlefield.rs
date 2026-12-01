use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use knight_client::managed::{CauHinhFarm, BATTLE_ENABLED, BATTLE_REGISTRATION_FEE};
use serde::{Deserialize, Serialize};

use crate::clib::rms::{load_rms, try_save_rms};
use crate::clib::session_me::GoiTin;
use crate::game_canvas::{KhungGame, LoaiManHinh};
use crate::game_objects::main_object::AC_DIE;
use crate::net::{phase3_service::GoiLenhGame, server_events::SuKienMayChu};

use super::{world_controls_available, zone_access::folded};

const NPC: i16 = -53;
const CONFIRM_ID: i16 = 14788;
const CONFIRM_KIND: i8 = 45;
const OPEN: u16 = 20 * 60 + 45;
const BATTLE_START: u16 = 21 * 60 + 30;
const CLOSE: u16 = 22 * 60 + 30;

#[path = "battlefield_entry.rs"]
mod entry;
#[path = "tran_chien.rs"]
mod tran_chien;

pub(super) enum KetQuaTacVu {
    Pending(&'static str),
    Notice(&'static str),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
enum KetQuaDangKy {
    #[default]
    Ready,
    Unconfirmed,
    Registered,
    Rejected,
    IncorrectCode,
    Cancelled,
}

impl KetQuaDangKy {
    fn allows_registration(self) -> bool {
        matches!(self, Self::Ready | Self::IncorrectCode)
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
struct BanGhiDangKy {
    day: u64,
    outcome: KetQuaDangKy,
}

// Called synchronously by the native dialog action, before sending its reply.
// Track manual registration too, including when no managed tick sees the form.
pub(crate) fn remember_dialog_reply(
    canvas: &mut KhungGame,
    id: i16,
    kind: i8,
    choice: i8,
) -> bool {
    if (id, kind) == (CONFIRM_ID, CONFIRM_KIND)
        && matches!(choice, 0 | 1)
        && canvas
            .current_dialog
            .as_ref()
            .is_some_and(|dialog| entry::entry_confirmation(dialog.message()))
    {
        canvas
            .server_events
            .push(SuKienMayChu::DialogReply(id, kind, choice));
        return true;
    }
    if (id, kind) != (CONFIRM_ID, CONFIRM_KIND)
        || !matches!(choice, 0 | 1)
        || !canvas
            .current_dialog
            .as_ref()
            .is_some_and(|dialog| registration_prompt(&dialog.message()))
    {
        return true;
    }
    let (Some(key), Some(clock)) = (
        canvas.battlefield_record_key(),
        vietnam_time(SystemTime::now()),
    ) else {
        return false;
    };
    let previous = load_rms(&key).and_then(|bytes| serde_json::from_slice::<BanGhiDangKy>(&bytes).ok());
    let record = if choice == 1 {
        BanGhiDangKy {
            day: clock.day,
            outcome: KetQuaDangKy::Unconfirmed,
        }
    } else {
        // Cancelling a later dialog cannot erase an earlier possible payment.
        previous
            .filter(|record| record.day >= clock.day && !record.outcome.allows_registration())
            .unwrap_or(BanGhiDangKy {
                day: clock.day,
                outcome: KetQuaDangKy::Cancelled,
            })
    };
    let Ok(bytes) = serde_json::to_vec(&record) else {
        return false;
    };
    if try_save_rms(&key, &bytes).is_err() {
        return false;
    }
    canvas
        .server_events
        .push(SuKienMayChu::DialogReply(id, kind, choice));
    true
}

#[derive(Default)]
pub(super) struct DangKyChienTruong {
    transaction: Option<LuotDangKy>,
    history: Option<(String, BanGhiDangKy)>,
    retry_at: Option<Instant>,
    last_notice: Option<&'static str>,
    entry: entry::VaoChienTruong,
    combat: tran_chien::TranChien,
    cleanup: Option<DonHopThoai>,
}

struct DonHopThoai {
    epoch: u64,
    player: i32,
    map: i16,
    area: i8,
    text: String,
    dialog_until: Instant,
    ui_until: Instant,
    cursor: u64,
}

fn dismiss_owned_notice(canvas: &mut KhungGame, text: &str) -> bool {
    let owned = canvas.current_dialog.as_ref().is_some_and(|dialog| {
        dialog.dlg_type == crate::ui::msg_dialog::DLG_NORMAL
            && !dialog.is_waiting
            && dialog.server_dialog_meta.is_none()
            && dialog.quest_meta.is_none()
            && dialog.link.is_empty()
            && dialog.cmd_list.len() == 1
            && dialog.cmd_list[0].index_menu == -1
            && dialog.message() == text
    });
    if owned {
        canvas.current_dialog = None;
    }
    owned
}

impl DonHopThoai {
    fn new(canvas: &KhungGame, text: &str, now: Instant) -> Self {
        Self {
            epoch: canvas.server_events.epoch(),
            player: canvas.game.player.main.id,
            map: canvas.load_map.id_map,
            area: canvas.load_map.area,
            text: text.into(),
            dialog_until: now + Duration::from_secs(5),
            ui_until: now + Duration::from_secs(12),
            cursor: canvas.server_events.cursor(),
        }
    }

    fn update(&self, canvas: &mut KhungGame, now: Instant) -> bool {
        if now >= self.ui_until
            || self.epoch != canvas.server_events.epoch()
            || self.player != canvas.game.player.main.id
            || self.map != canvas.load_map.id_map
            || self.area != canvas.load_map.area
        {
            return false;
        }
        if now < self.dialog_until {
            dismiss_owned_notice(canvas, &self.text);
        }
        let owned_menu = canvas.game.pending_dynamic_menu.as_ref().is_some_and(|menu| {
            menu.npc_id == NPC && matches!(menu.menu_id, 0 | 1)
                && registration_menu_index(menu.menu_id, &menu.options).is_some()
                && canvas.server_events.since(self.cursor).any(|event|
                    matches!(event, SuKienMayChu::Menu(npc, id) if *npc == NPC && *id == menu.menu_id))
        });
        if canvas.current_dialog.is_none() && canvas.menu2.is_sv && owned_menu {
            canvas.menu2.do_close_menu();
            canvas.game.pending_dynamic_menu = None;
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GiaiDoan {
    Menu0,
    Menu1,
    Confirmation,
    Verification,
}

struct LuotDangKy {
    key: String,
    day: u64,
    epoch: u64,
    player: i32,
    map: i16,
    area: i8,
    cursor: u64,
    stage: GiaiDoan,
    next_at: Instant,
    until: Instant,
    confirmed: bool,
}

#[derive(Clone, Copy)]
struct GioVietNam {
    day: u64,
    weekday: u64,
    minute: u16,
}

fn vietnam_time(time: SystemTime) -> Option<GioVietNam> {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs()
        .checked_add(7 * 3600)?;
    let day = seconds / 86400;
    Some(GioVietNam {
        day,
        weekday: (day + 3) % 7 + 1,
        minute: ((seconds % 86400) / 60) as u16,
    })
}

fn scheduled(profile: &CauHinhFarm, clock: GioVietNam) -> bool {
    profile.battle_day_allowed(clock.weekday)
        && profile
            .battle_registration_minute()
            .is_some_and(|start| clock.minute >= start.max(OPEN))
        && clock.minute < BATTLE_START
}

impl DangKyChienTruong {
    pub(super) fn cancel(&mut self, canvas: &mut KhungGame, now: Instant) {
        self.entry.cancel(canvas, now);
        if !canvas.session.is_connected() || matches!(canvas.current_screen, LoaiManHinh::Login | LoaiManHinh::SelectChar) {
            self.combat.clear(canvas);
        } else if canvas.current_screen != LoaiManHinh::LoadMap {
            self.combat.suspend(canvas);
        }
        self.cleanup = None;
        if self.transaction.take().is_some() {
            canvas.game.managed_route_pending = false;
            self.retry_at = Some(now + Duration::from_secs(60));
        }
    }

    fn notice(&mut self, message: &'static str) -> Option<KetQuaTacVu> {
        if self.last_notice == Some(message) {
            return None;
        }
        self.last_notice = Some(message);
        Some(KetQuaTacVu::Notice(message))
    }

    fn save(&mut self, key: &str, day: u64, outcome: KetQuaDangKy) -> bool {
        let record = BanGhiDangKy { day, outcome };
        // Retain uncertainty in memory even when disk writing fails.
        self.history = Some((key.into(), record));
        let Ok(bytes) = serde_json::to_vec(&record) else {
            return false;
        };
        try_save_rms(key, &bytes).is_ok()
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        may_start: bool,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        self.update_at(
            canvas,
            profile,
            may_start,
            now,
            vietnam_time(SystemTime::now()),
        )
    }

    pub(super) fn update_match(
        &mut self, canvas: &mut KhungGame, profile: &CauHinhFarm, now: Instant,
    ) -> Option<&'static str> {
        if !profile.enabled(BATTLE_ENABLED) || !entry::inside_battle(canvas) {
            self.combat.clear(canvas);
            return None;
        }
        let clock = vietnam_time(SystemTime::now());
        let _ = self.update_at(canvas, profile, false, now, clock);
        Some(self.combat.update(canvas, profile, now, clock))
    }

    fn update_at(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        may_start: bool,
        now: Instant,
        clock: Option<GioVietNam>,
    ) -> Option<KetQuaTacVu> {
        if !profile.enabled(BATTLE_ENABLED) {
            self.cancel(canvas, now);
            self.last_notice = None;
            return None;
        }
        let ready = canvas.current_screen == LoaiManHinh::Game
            && canvas.session.is_connected()
            && canvas.game.player.main.action != AC_DIE;
        if !ready {
            self.cancel(canvas, now);
            return None;
        }
        if self.transaction.is_some()
            && profile
                .options
                .get("battle_auto_register")
                .and_then(|v| v.as_bool())
                == Some(false)
        {
            self.cancel(canvas, now);
        }
        if self.entry.active() {
            self.cleanup = None;
        }
        if let Some(cleanup) = self.cleanup.as_ref() {
            if !cleanup.update(canvas, now) {
                self.cleanup = None;
            }
        }
        if self.transaction.is_none() {
            if let Some(work) = self.entry.update(canvas, profile, may_start, now, clock) {
                return Some(work);
            }
        }
        if let Some(mut tx) = self.transaction.take() {
            let same_session = tx.epoch == canvas.server_events.epoch()
                && tx.player == canvas.game.player.main.id
                && tx.map == canvas.load_map.id_map
                && tx.area == canvas.load_map.area
                && canvas.battlefield_record_key().as_deref() == Some(&tx.key);
            if !same_session {
                canvas.game.managed_route_pending = false;
                self.retry_at = Some(now + Duration::from_secs(60));
                return self.notice("CT · phiên đăng ký đã dừng, kiểm tra kết quả trong game");
            }
            canvas.game.managed_route_pending = true;
            let manual_choice = canvas
                .server_events
                .since(tx.cursor)
                .rev()
                .find_map(|event| match event {
                    SuKienMayChu::DialogReply(id, kind, choice)
                        if (*id, *kind) == (CONFIRM_ID, CONFIRM_KIND) =>
                    {
                        Some(*choice)
                    }
                    _ => None,
                });
            if manual_choice == Some(0) {
                canvas.game.managed_route_pending = false;
                self.retry_at = Some(now + Duration::from_secs(60));
                return self.notice("CT · bạn đã hủy xác nhận, không tự đăng ký lại hôm nay");
            }
            if manual_choice == Some(1) && !tx.confirmed {
                self.history = Some((
                    tx.key.clone(),
                    BanGhiDangKy {
                        day: tx.day,
                        outcome: KetQuaDangKy::Unconfirmed,
                    },
                ));
                tx.confirmed = true;
                tx.stage = GiaiDoan::Verification;
                tx.until = now + Duration::from_secs(18);
            }
            let mut submitted = false;
            let mut reply = None;
            for event in canvas.server_events.since(tx.cursor) {
                match event {
                    SuKienMayChu::BattlefieldCodeSubmitted => submitted = true,
                    SuKienMayChu::Notice(text) => {
                        if !tx.confirmed && !folded(text).contains("chien truong") {
                            continue;
                        }
                        let Some(outcome) = registration_reply(text) else { continue };
                        if outcome == KetQuaDangKy::IncorrectCode && !(tx.confirmed && submitted) {
                            continue;
                        }
                        reply = Some((outcome, text));
                    }
                    _ => {}
                }
            }
            if let Some((outcome, text)) = reply {
                let text = text.clone();
                let success = outcome == KetQuaDangKy::Registered;
                let retry = outcome == KetQuaDangKy::IncorrectCode;
                let saved = !(success || tx.confirmed) || self.save(&tx.key, tx.day, outcome);
                crate::clib::diagnostics::record(format_args!(
                    "ct registration result={outcome:?} submitted={submitted} saved={saved}",
                ));
                canvas.game.managed_route_pending = false;
                self.retry_at = (!retry).then(|| now + Duration::from_secs(60));
                if (success || retry) && canvas.game.input_dialog.purpose.is_battlefield_verification() {
                    canvas.game.input_dialog.is_show = false;
                }
                if !success {
                    canvas.game.add_info_char(&text);
                }
                let cleanup = DonHopThoai::new(canvas, &text, now);
                cleanup.update(canvas, now);
                self.cleanup = Some(cleanup);
                return self.notice(if !saved {
                    "CT · có phản hồi nhưng chưa lưu được kết quả, kiểm tra game"
                } else if success {
                    "CT · máy chủ xác nhận đã đăng ký"
                } else if retry {
                    "CT · mã xác minh sai, đăng ký lại trong khung giờ mở"
                } else {
                    "CT · máy chủ từ chối đăng ký, kiểm tra thông báo trong game"
                });
            }
            if canvas.battlefield_verification_open() {
                if !tx.confirmed {
                    self.save(&tx.key, tx.day, KetQuaDangKy::Unconfirmed);
                    tx.confirmed = true;
                }
                tx.stage = GiaiDoan::Verification;
                tx.until = now + Duration::from_secs(18);
                self.transaction = Some(tx);
                return Some(KetQuaTacVu::Pending("CT · chờ bạn nhập mã xác minh trong game"));
            }
            if now >= tx.until {
                canvas.game.managed_route_pending = false;
                self.retry_at = Some(now + Duration::from_secs(60));
                return self.notice(if tx.confirmed {
                    "CT · chưa rõ kết quả; giữ nguyên trạng thái để tránh đăng ký lặp"
                } else {
                    "CT · chưa nhận đủ menu đăng ký, sẽ thử lại sau 60 giây"
                });
            }
            if now >= tx.next_at {
                match tx.stage {
                    GiaiDoan::Menu0 | GiaiDoan::Menu1 => {
                        let menu_id = if tx.stage == GiaiDoan::Menu0 { 0 } else { 1 };
                        let fresh = canvas.server_events.since(tx.cursor).any(|event|
                            matches!(event, SuKienMayChu::Menu(id, menu) if *id == NPC && *menu == menu_id));
                        if fresh
                            && canvas.current_dialog.is_none()
                            && canvas.menu2.is_show_menu
                            && canvas.menu2.is_sv
                        {
                            if let Some(menu) = canvas
                                .game
                                .pending_dynamic_menu
                                .as_ref()
                                .filter(|menu| menu.npc_id == NPC && menu.menu_id == menu_id)
                            {
                                if let Some(index) = registration_menu_index(menu_id, &menu.options) {
                                    let message =
                                        GoiLenhGame::build_dynamic_menu(NPC, menu_id, index);
                                    canvas.menu2.do_close_menu();
                                    canvas.game.pending_dynamic_menu = None;
                                    tx.cursor = canvas.server_events.cursor();
                                    GoiLenhGame::send(&canvas.session, message);
                                    tx.stage = if menu_id == 0 {
                                        GiaiDoan::Menu1
                                    } else {
                                        GiaiDoan::Confirmation
                                    };
                                    tx.next_at = now
                                        + Duration::from_millis(if menu_id == 0 {
                                            900
                                        } else {
                                            1600
                                        });
                                }
                            }
                        }
                    }
                    GiaiDoan::Confirmation => {
                        let fresh = canvas.server_events.since(tx.cursor).any(|event|
                            matches!(event, SuKienMayChu::Confirm(id, kind) if *id == CONFIRM_ID && *kind == CONFIRM_KIND));
                        let owned = canvas.current_dialog.as_ref().is_some_and(|dialog| {
                            dialog.server_dialog_meta == Some((CONFIRM_ID, CONFIRM_KIND))
                                && registration_confirmation(&dialog.message())
                        });
                        if fresh
                            && owned
                            && canvas.wallet_ready
                            && canvas.game.player.gold >= BATTLE_REGISTRATION_FEE
                        {
                            // A manual reply can precede this tick, even if its journal
                            // entry was displaced by a burst of other server messages.
                            if let Some(bytes) = load_rms(&tx.key) {
                                let previous = serde_json::from_slice::<BanGhiDangKy>(&bytes);
                                if previous.as_ref().map_or(true, |record| {
                                    record.day >= tx.day && !record.outcome.allows_registration()
                                }) {
                                    canvas.game.managed_route_pending = false;
                                    return self.notice(
                                        "CT · đã có trạng thái đăng ký; hãy kiểm tra trong game",
                                    );
                                }
                            }
                            // Write before the fee confirmation. A crash must not authorize a second payment.
                            if !self.save(&tx.key, tx.day, KetQuaDangKy::Unconfirmed) {
                                canvas.game.managed_route_pending = false;
                                return self.notice("CT · chưa lưu được trạng thái; hãy xác nhận thủ công trong game");
                            }
                            let mut reply = GoiTin::new_out(-32);
                            reply.write_short(CONFIRM_ID);
                            reply.write_byte(CONFIRM_KIND);
                            reply.write_byte(1);
                            tx.cursor = canvas.server_events.cursor();
                            tx.confirmed = true;
                            tx.stage = GiaiDoan::Verification;
                            tx.until = now + Duration::from_secs(18);
                            canvas.current_dialog = None;
                            GoiLenhGame::send(&canvas.session, reply);
                        }
                    }
                    GiaiDoan::Verification => {}
                }
            }
            let message = if tx.stage == GiaiDoan::Verification {
                "CT · chờ mã xác minh hoặc phản hồi từ máy chủ"
            } else if tx.stage == GiaiDoan::Confirmation {
                "CT · chờ xác nhận đăng ký 10 Ngọc"
            } else {
                "CT · đang mở menu đăng ký"
            };
            self.transaction = Some(tx);
            return Some(KetQuaTacVu::Pending(message));
        }

        let clock = clock?;
        if profile.battle_registration_minute().is_none() {
            return self.notice("CT · giờ đăng ký không hợp lệ, dùng HH:mm");
        }
        if !scheduled(profile, clock) {
            return None;
        }
        if profile
            .options
            .get("battle_auto_register")
            .and_then(|v| v.as_bool())
            == Some(false)
        {
            return None;
        }
        let key = canvas.battlefield_record_key()?;
        {
            let mut record = match load_rms(&key) {
                Some(bytes) => match serde_json::from_slice(&bytes) {
                    Ok(record) => record,
                    Err(_) => {
                        return self.notice(
                            "CT · không đọc được trạng thái cũ, hãy kiểm tra đăng ký thủ công",
                        )
                    }
                },
                None => BanGhiDangKy::default(),
            };
            // Re-read manual actions before starting another transaction. Keep
            // the in-memory guard if an earlier automatic disk write failed.
            if let Some((previous_key, previous)) = self.history.as_ref() {
                if previous_key == &key
                    && (previous.day > record.day
                        || previous.day == record.day && record.outcome == KetQuaDangKy::Ready)
                {
                    record = *previous;
                }
            }
            self.history = Some((key.clone(), record));
        }
        let record = &mut self.history.as_mut()?.1;
        if record.day > clock.day {
            return self.notice("CT · đồng hồ máy lùi ngày, hãy kiểm tra giờ Việt Nam");
        }
        if record.day < clock.day {
            *record = BanGhiDangKy {
                day: clock.day,
                outcome: KetQuaDangKy::Ready,
            };
        }
        match record.outcome {
            KetQuaDangKy::Registered => return self.notice("CT · hôm nay đã đăng ký, chờ giờ vào trận"),
            KetQuaDangKy::Unconfirmed => {
                return self.notice("CT · kết quả đăng ký chưa rõ; hãy kiểm tra trong game")
            }
            KetQuaDangKy::Rejected => {
                return self.notice("CT · lần đăng ký đã bị từ chối; hãy kiểm tra trong game")
            }
            KetQuaDangKy::Cancelled => {
                return self.notice("CT · bạn đã hủy xác nhận, không tự đăng ký lại hôm nay")
            }
            KetQuaDangKy::Ready | KetQuaDangKy::IncorrectCode => {}
        }
        if !may_start
            || !world_controls_available(canvas)
            || canvas.game.chat_bar.is_show
            || canvas.game.is_selling()
            || canvas.captcha_active()
            || !canvas.wallet_ready
            || (53..=61).contains(&canvas.load_map.id_map)
            || canvas.farm_boat.is_some()
            || canvas.awaiting_farm_shop(now)
            || canvas.area_request.is_some_and(|(until, _)| now < until)
            || self.retry_at.is_some_and(|due| now < due)
        {
            return None;
        }
        if canvas.game.player.gold < BATTLE_REGISTRATION_FEE {
            return self.notice("CT · cần ít nhất 10 Ngọc để đăng ký");
        }
        crate::clib::diagnostics::record(format_args!("ct registration started retry={}", record.outcome == KetQuaDangKy::IncorrectCode));
        canvas.game.prepare_managed_travel();
        self.cleanup = None;
        self.last_notice = None;
        self.transaction = Some(LuotDangKy {
            key,
            day: clock.day,
            epoch: canvas.server_events.epoch(),
            player: canvas.game.player.main.id,
            map: canvas.load_map.id_map,
            area: canvas.load_map.area,
            cursor: canvas.server_events.cursor(),
            stage: GiaiDoan::Menu0,
            next_at: now + Duration::from_millis(900),
            until: now + Duration::from_secs(18),
            confirmed: false,
        });
        GoiLenhGame::send(
            &canvas.session,
            GoiLenhGame::build_getlist_from_npc(NPC as i8),
        );
        Some(KetQuaTacVu::Pending("CT · đang mở menu đăng ký"))
    }
}

fn registration_menu_index(menu: i8, options: &[String]) -> Option<i8> {
    let labels = options.iter().map(|option| folded(option)).collect::<Vec<_>>();
    let selectable = |text: &str| {
        !["thong tin", "huong dan", "huy", "khong", "chua", "da dang"].iter().any(|word| text.contains(word))
    };
    let mut matching = labels.iter().enumerate().filter(|(_, text)| {
        selectable(text) && if menu == 0 {
            text.contains("chien truong")
        } else {
            text.contains("dang ky") || text.contains("dang ki")
        }
    });
    if let Some((index, _)) = matching.next() {
        return if matching.next().is_none() { i8::try_from(index).ok() } else { None };
    }
    if menu != 1 { return None; }
    // Older menus label registration as “Tham gia” before the match starts.
    let mut legacy = labels.iter().enumerate().filter(|(_, text)| {
        matches!(text.as_str(), "tham gia" | "tham gia chien truong" | "tham gia ct")
    });
    let (index, _) = legacy.next()?;
    if legacy.next().is_some() { return None; }
    i8::try_from(index).ok()
}

fn registration_prompt(text: &str) -> bool {
    let text = folded(text);
    text.contains("chien truong") && (text.contains("dang ky") || text.contains("dang ki"))
}

fn registration_confirmation(text: &str) -> bool {
    if !registration_prompt(text) {
        return false;
    }
    let text = folded(text);
    let tokens: Vec<_> = text
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let fee = BATTLE_REGISTRATION_FEE.to_string();
    tokens
        .windows(2)
        .any(|pair| pair[0] == fee && pair[1] == "ngoc")
        || tokens.iter().any(|word| *word == format!("{fee}ngoc"))
}

fn registration_reply(text: &str) -> Option<KetQuaDangKy> {
    let text = folded(text);
    let mentions_code = ["captcha", "capcha", "ma xac minh", "ma xac nhan", "ma dang ky"]
        .iter()
        .any(|pattern| text.contains(pattern));
    let incorrect = text.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| word == "sai")
        || ["khong dung", "khong chinh xac", "khong hop le"].iter().any(|pattern| text.contains(pattern));
    let short_rejection = matches!(text.trim_matches(|ch: char| !ch.is_ascii_alphanumeric()), "sai ma" | "ma sai" | "nhap sai ma" | "ma khong dung" | "ma khong chinh xac" | "ma khong hop le");
    if (mentions_code && incorrect) || short_rejection {
        return Some(KetQuaDangKy::IncorrectCode);
    }
    if [
        "chua dang ky",
        "khong dang ky",
        "khong the dang ky",
        "chi co the dang ky",
        "khong du ngoc",
    ]
    .iter()
    .any(|pattern| text.contains(pattern))
    {
        Some(KetQuaDangKy::Rejected)
    } else if text.contains("dang ky thanh cong") || text.contains("da dang ky tham gia") {
        Some(KetQuaDangKy::Registered)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "battlefield_tests.rs"]
mod tests;
