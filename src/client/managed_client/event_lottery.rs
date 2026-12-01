use std::time::{Duration, Instant};

use knight_client::managed::{
    lottery_reward_index, CauHinhFarm, LOTTERY_EVENT_REWARDS, LOTTERY_NORMAL_REWARDS,
};

use crate::game_canvas::KhungGame;
use crate::net::phase3_service::GoiLenhGame;
use crate::screen::social_screens::{ThaoTacMoLy, KetQuaMoLy as Reply};

use super::{
    task_popup::{self, ThongBaoMoLy},
    within_farm_radius, world_controls_available,
    zone_access::folded,
};

const TOWN: i16 = 1;
const LISA: i8 = -3;
const REPLY_TIMEOUT: Duration = Duration::from_secs(12);
const NORMAL_INDICES: [usize; 6] = [5, 0, 4, 3, 2, 1];
const EVENT_NAMES: [&str; 4] = ["bong bong heo", "mat na cao", "mat na tho", "the kim cuong"];

pub(super) enum KetQuaTacVu {
    Travel,
    Active,
}

#[derive(Default)]
pub(super) struct MoLy {
    request: Option<YeuCau>,
    listed_reward: Option<((i16, i8), usize)>,
    rounds_finished: u64,
    ready_at: Option<Instant>,
    stopped: bool,
    reset_after_round: bool,
    notice: Option<String>,
}

struct YeuCau {
    step: Buoc,
    world: (i16, i8),
    until: Instant,
    answered: Option<(i16, i8)>,
    wait_until: Option<Instant>,
}

#[derive(Clone, Copy)]
enum Buoc {
    LisaMenu,
    Rewards,
    Start { cup_mode: u64 },
    Result { reported_cup: usize },
}

impl Buoc {
    fn started_round(self) -> bool {
        matches!(self, Self::Start { .. } | Self::Result { .. })
    }
}

impl MoLy {
    pub(super) fn active(&self) -> bool {
        self.request.is_some()
    }

    pub(super) fn status(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub(super) fn extend_after_captcha(&mut self, paused: Duration) {
        if let Some(request) = &mut self.request {
            super::shift_instant(&mut request.until, paused);
            super::extend_deadline(&mut request.wait_until, paused);
        }
        super::extend_deadline(&mut self.ready_at, paused);
    }

    pub(super) fn settings_changed(
        &mut self,
        canvas: &mut KhungGame,
        before: &CauHinhFarm,
        after: &CauHinhFarm,
    ) {
        let enabled = before.enabled("lottery") != after.enabled("lottery");
        if enabled
            || before.number("lottery_kind", 0) != after.number("lottery_kind", 0)
            || before.text("lottery_reward") != after.text("lottery_reward")
            || before.number("lottery_rounds", 0) != after.number("lottery_rounds", 0)
        {
            if self
                .request
                .as_ref()
                .is_some_and(|request| request.step.started_round())
            {
                self.reset_after_round = true;
            } else {
                self.reset_progress(canvas);
                if enabled && after.enabled("lottery") {
                    self.stopped = false;
                }
                if !self.stopped {
                    self.notice = None;
                }
            }
        }
    }

    pub(super) fn interrupted(&mut self, canvas: &mut KhungGame) {
        let unresolved = self
            .request
            .take()
            .is_some_and(|request| request.step.started_round());
        canvas.game.lottery_screen.managed_reply = None;
        canvas.game.lottery_screen.managed_result_popup = None;
        canvas.game.lottery_screen.managed_notice = None;
        self.listed_reward = None;
        if unresolved {
            self.stopped = true;
            self.notice = Some("Dừng · lượt mở ly chưa xác nhận kết quả".into());
        }
    }

    pub(super) fn update(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
    ) -> Option<KetQuaTacVu> {
        if let Some(request) = self.request.take() {
            return self.advance(canvas, profile, now, request);
        }
        if self.stopped || !profile.enabled("lottery") || canvas.game.is_selling() {
            return None;
        }
        let limit = profile.number("lottery_rounds", 0).min(99);
        if limit > 0 && self.rounds_finished >= limit {
            return None;
        }
        if self.ready_at.is_some_and(|at| now < at) {
            return Some(KetQuaTacVu::Active);
        }
        let kind = profile.number("lottery_kind", 0);
        let presets = match kind {
            0 => &LOTTERY_NORMAL_REWARDS[..],
            1 => &LOTTERY_EVENT_REWARDS[..],
            _ => return None,
        };
        let name = profile
            .text("lottery_reward")
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(presets[0]);
        let world = (canvas.load_map.id_map, canvas.load_map.area);
        let preset = lottery_reward_index(presets, name);
        let known = if kind == 0 {
            preset.map(|index| NORMAL_INDICES[index])
        } else {
            None
        };
        let reward = known.or_else(|| {
            self.listed_reward
                .filter(|(map, _)| *map == world)
                .map(|(_, index)| index)
        });
        if let Some(reward) = reward {
            return world_controls_available(canvas)
                .then(|| self.start_round(canvas, profile, now, world, reward));
        }
        if kind == 1 {
            if !world_controls_available(canvas) {
                return None;
            }
            if world.0 != TOWN {
                self.notice = Some("Đang về làng gặp Lisa".into());
                return Some(KetQuaTacVu::Travel);
            }
            return self.open_lisa(canvas, now, world);
        }
        // Older profiles could name a custom common reward. Resolve it only from a visible list.
        let screen = &canvas.game.lottery_screen;
        if screen.is_show && screen.section == 0 && !screen.waiting_start && !screen.awaiting_result
        {
            if let Some(reward) = reward_in_list(&canvas.game.social.lottery_rewards, name, None) {
                canvas.game.lottery_screen.is_show = false;
                if world_controls_available(canvas) {
                    self.listed_reward = Some((world, reward));
                    return Some(self.start_round(canvas, profile, now, world, reward));
                }
                canvas.game.lottery_screen.is_show = true;
            }
        }
        self.notice = Some("Mở danh sách Ly thường trong game để tìm quà đã lưu".into());
        None
    }

    fn open_lisa(
        &mut self,
        canvas: &mut KhungGame,
        now: Instant,
        world: (i16, i8),
    ) -> Option<KetQuaTacVu> {
        let game = &mut canvas.game;
        let target = game
            .vec_players
            .iter()
            .find(|npc| npc.is_npc_actor() && !npc.is_remove && npc.get_npc_wire_id() == LISA)
            .map(|npc| (npc.x, npc.y));
        let Some(target) = target else {
            self.notice = Some("Đang chờ Lisa xuất hiện".into());
            return None;
        };
        if !within_farm_radius((game.player.main.x, game.player.main.y), target, 60) {
            game.walk_to_managed_position(&canvas.load_map, target.0, target.1);
            self.notice = Some("Đang tới Lisa".into());
        } else {
            game.cancel_managed_walk();
            GoiLenhGame::send(&canvas.session, GoiLenhGame::build_getlist_from_npc(LISA));
            self.request = Some(YeuCau {
                step: Buoc::LisaMenu,
                world,
                until: now + REPLY_TIMEOUT,
                answered: None,
                wait_until: None,
            });
            self.notice = Some("Đang chờ menu Lisa".into());
        }
        Some(KetQuaTacVu::Active)
    }

    fn advance(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
        mut request: YeuCau,
    ) -> Option<KetQuaTacVu> {
        let reply = canvas.game.lottery_screen.managed_reply;
        match canvas.game.lottery_screen.managed_notice.take() {
            Some(ThongBaoMoLy::Rejected(text))
                if !matches!(reply, Some(Reply::Finished { .. })) =>
            {
                return self.stop(canvas, &format!("Máy chủ báo · {text}"));
            }
            Some(ThongBaoMoLy::Wait) => request.wait_until = Some(now + Duration::from_secs(2)),
            _ => {}
        }
        let current_world = request.world == (canvas.load_map.id_map, canvas.load_map.area);
        if request.step.started_round() && current_world {
            let allow = now < request.until
                && profile.enabled("lottery")
                && !self.reset_after_round
                && !matches!(reply, Some(Reply::Finished { .. }));
            if task_popup::answer_once(
                canvas,
                &mut request.answered,
                allow,
                task_popup::lottery_payment,
            ) {
                self.request = Some(request);
                self.notice = Some("Đã xác nhận lượt mở ly · chờ phản hồi máy chủ".into());
                return Some(KetQuaTacVu::Active);
            }
        }
        match (request.step, reply) {
            (Buoc::Result { reported_cup }, Some(Reply::Finished { won })) => {
                canvas.game.lottery_screen.managed_reply = None;
                if self.reset_after_round {
                    self.reset_progress(canvas);
                } else {
                    self.rounds_finished = self.rounds_finished.saturating_add(1);
                    let delay = profile.number("lottery_delay", 0).min(60_000);
                    self.ready_at = Some(now + Duration::from_millis(delay));
                }
                let result = if won { "Trúng quà" } else { "Không trúng" };
                self.notice = Some(format!("{result} · server báo Ly {}", reported_cup + 1));
                return None;
            }
            (Buoc::Start { cup_mode }, Some(Reply::Started { cup }))
                if current_world
                    && now < request.until
                    && request.wait_until.is_none_or(|at| now >= at)
                    && world_controls_available(canvas) =>
            {
                let choice = match cup_mode {
                    1..=5 => (cup_mode - 1) as usize,
                    6 => cup,
                    _ => crate::model::cres::random_int(5) as usize,
                };
                canvas.game.lottery_screen.managed_reply = Some(Reply::AwaitResult);
                canvas.game.apply_lottery_action(
                    ThaoTacMoLy::PickCup { cup_idx: choice },
                    Some(&canvas.session),
                );
                request.step = Buoc::Result { reported_cup: cup };
                request.until = now + REPLY_TIMEOUT;
                self.notice = Some(format!(
                    "Server báo Ly {} · đã chọn Ly {} · chờ kết quả",
                    cup + 1,
                    choice + 1
                ));
            }
            (Buoc::LisaMenu, _) if canvas.menu2.is_show_menu && canvas.current_dialog.is_none() => {
                if let Some(menu) = canvas.game.pending_dynamic_menu.as_ref().filter(|menu| {
                    menu.npc_id == i16::from(LISA)
                        && request.world == (canvas.load_map.id_map, canvas.load_map.area)
                }) {
                    let Some(index) = menu
                        .options
                        .iter()
                        .position(|label| folded(label) == "mo ly su kien")
                        .and_then(|index| i8::try_from(index).ok())
                    else {
                        return self.stop(canvas, "Lisa chưa có mục Mở ly sự kiện");
                    };
                    let message =
                        GoiLenhGame::build_dynamic_menu(menu.npc_id, menu.menu_id, index);
                    canvas.menu2.do_close_menu();
                    canvas.game.pending_dynamic_menu = None;
                    canvas.game.lottery_screen.managed_reply = Some(Reply::AwaitRewards);
                    GoiLenhGame::send(&canvas.session, message);
                    request.step = Buoc::Rewards;
                    request.until = now + REPLY_TIMEOUT;
                    self.notice = Some("Đang chờ danh sách quà sự kiện".into());
                }
            }
            (Buoc::Rewards, Some(Reply::RewardsReady)) => {
                canvas.game.lottery_screen.managed_reply = None;
                let name = profile
                    .text("lottery_reward")
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or(LOTTERY_EVENT_REWARDS[0]);
                let alias = lottery_reward_index(&LOTTERY_EVENT_REWARDS, name)
                    .map(|index| EVENT_NAMES[index]);
                let Some(index) = reward_in_list(&canvas.game.social.lottery_rewards, name, alias)
                else {
                    return self.stop(
                        canvas,
                        "Quà đã chọn không có hoặc bị trùng trong danh sách sự kiện",
                    );
                };
                self.listed_reward = Some((request.world, index));
                if request.world == (canvas.load_map.id_map, canvas.load_map.area)
                    && world_controls_available(canvas)
                {
                    return Some(self.start_round(canvas, profile, now, request.world, index));
                }
                return None;
            }
            _ => {}
        }
        if now >= request.until || request.world != (canvas.load_map.id_map, canvas.load_map.area) {
            return self.stop(
                canvas,
                if request.step.started_round() {
                    "Dừng · lượt mở ly chưa xác nhận kết quả, kiểm tra rồi tắt/bật lại"
                } else {
                    "Chưa nhận được danh sách Ly sự kiện, tắt/bật để thử lại"
                },
            );
        }
        self.request = Some(request);
        Some(KetQuaTacVu::Active)
    }

    fn start_round(
        &mut self,
        canvas: &mut KhungGame,
        profile: &CauHinhFarm,
        now: Instant,
        world: (i16, i8),
        reward: usize,
    ) -> KetQuaTacVu {
        canvas.game.cancel_managed_walk();
        canvas.game.lottery_screen.managed_notice = None;
        canvas.game.lottery_screen.managed_reply = Some(Reply::AwaitStart { reward });
        canvas.game.apply_lottery_action(
            ThaoTacMoLy::RequestStartDraw { reward_idx: reward },
            Some(&canvas.session),
        );
        self.request = Some(YeuCau {
            step: Buoc::Start {
                cup_mode: profile.number("lottery_cup", 0),
            },
            world,
            until: now + REPLY_TIMEOUT,
            answered: None,
            wait_until: None,
        });
        self.notice = Some("Đã gửi chọn quà · chờ server báo vị trí ly".into());
        KetQuaTacVu::Active
    }

    fn reset_progress(&mut self, canvas: &mut KhungGame) {
        canvas.game.lottery_screen.managed_reply = None;
        canvas.game.lottery_screen.managed_notice = None;
        self.request = None;
        self.listed_reward = None;
        self.rounds_finished = 0;
        self.ready_at = None;
        self.reset_after_round = false;
    }

    fn stop(&mut self, canvas: &mut KhungGame, reason: &str) -> Option<KetQuaTacVu> {
        canvas.game.lottery_screen.managed_reply = None;
        canvas.game.lottery_screen.managed_notice = None;
        self.stopped = true;
        self.notice = Some(reason.into());
        None
    }
}

fn reward_in_list(
    items: &[crate::model::item::VatPham],
    name: &str,
    alias: Option<&str>,
) -> Option<usize> {
    let name = folded(name);
    let find_unique = |predicate: &dyn Fn(&str) -> bool| {
        let mut matches = items
            .iter()
            .enumerate()
            .filter(|(_, item)| predicate(&folded(&item.item_name)));
        let (index, _) = matches.next()?;
        (matches.next().is_none() && index <= i8::MAX as usize).then_some(index)
    };
    find_unique(&|candidate| candidate == name)
        .or_else(|| alias.and_then(|alias| find_unique(&|candidate| candidate.contains(alias))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clib::session_me::{GoiTin, PhienMang};
    use crate::game_canvas::LoaiManHinh;
    use crate::game_objects::main_object::DoiTuongGame;
    use crate::net::phase3_decoder::MenuDongNhan;

    fn packet(canvas: &mut KhungGame, bytes: &[i8]) {
        let mut message = GoiTin::new_out(-91);
        for &byte in bytes {
            message.write_byte(byte);
        }
        canvas.handle_server_message(message);
    }

    fn confirmation(canvas: &mut KhungGame, id: i16, text: &str) {
        let mut message = GoiTin::new_out(-32);
        message.write_short(id);
        message.write_byte(4);
        message.write_utf(text);
        canvas.handle_server_message(message);
    }

    fn notice(canvas: &mut KhungGame, text: &str) {
        let mut message = GoiTin::new_out(37);
        message.write_utf(text);
        message.write_utf("");
        message.write_byte(0);
        canvas.handle_server_message(message);
    }

    fn reward_box(canvas: &mut KhungGame, lottery: i8) {
        let mut message = GoiTin::new_out(78);
        message.write_utf("Bạn nhận được:");
        message.write_byte(1);
        message.write_utf("Đá ba màu");
        message.write_short(12);
        message.write_int(1);
        for field in [7, 0, 0] {
            message.write_byte(field);
        }
        message.write_utf("");
        message.write_byte(0);
        message.write_byte(lottery);
        canvas.handle_server_message(message);
    }

    #[test]
    fn lottery_handles_its_own_confirmation_reward_popup_and_rejection() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        let mut profile = CauHinhFarm::default();
        profile.options.insert("lottery".into(), true.into());
        profile.options.insert("lottery_rounds".into(), 1.into());
        let mut lottery = MoLy::default();
        let now = Instant::now();
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [1, 5]);

        confirmation(&mut canvas, 5, "Bạn có muốn mua vật phẩm với 10 ngọc?");
        lottery.update(&mut canvas, &profile, now);
        assert!(canvas.current_dialog.is_some());
        assert!(sent.try_recv().is_err());
        canvas.current_dialog = None;

        for count in 0..2 {
            confirmation(&mut canvas, 8, "Bạn có muốn dùng 10 ngọc để mở ly?");
            lottery.update(&mut canvas, &profile, now);
            assert!(canvas.current_dialog.is_none());
            if count == 0 {
                let response = sent.try_recv().unwrap();
                assert_eq!((response.command, response.data), (-32, vec![0, 8, 4, 1]));
            }
            assert!(sent.try_recv().is_err());
        }
        packet(&mut canvas, &[1, 5, 0]);
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data[0], 2);

        reward_box(&mut canvas, 1);
        assert!(canvas.current_dialog.is_some());
        packet(&mut canvas, &[2, 1, 0, 1]);
        assert!(canvas.current_dialog.is_none());
        lottery.update(&mut canvas, &profile, now);
        notice(&mut canvas, "Chúc mừng bạn đã trúng Đá ba màu!");
        reward_box(&mut canvas, 1);
        assert!(canvas.current_dialog.is_none());
        reward_box(&mut canvas, 0);
        assert!(canvas.current_dialog.is_some());
        assert!(sent.try_recv().is_err());

        canvas.current_dialog = None;
        let mut lottery = MoLy::default();
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [1, 5]);
        notice(&mut canvas, "Không đủ ngọc để mở ly.");
        assert!(canvas.current_dialog.is_none());
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(
            lottery.status(),
            Some("Máy chủ báo · Không đủ ngọc để mở ly.")
        );
        lottery.update(&mut canvas, &profile, now + Duration::from_secs(20));
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn normal_lottery_starts_in_world_and_waits_for_confirmed_result_and_delay() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_map.id_map = 34;
        let mut profile = CauHinhFarm::default();
        profile.options.insert("lottery".into(), true.into());
        profile.options.insert("lottery_cup".into(), 4.into());
        profile.options.insert("lottery_delay".into(), 500.into());
        let mut lottery = MoLy::default();
        let now = Instant::now();
        lottery.update(&mut canvas, &profile, now);
        let request = sent.try_recv().unwrap();
        assert_eq!(
            (request.command, request.data.as_slice()),
            (-91, &[1, 5][..])
        );
        assert!(!canvas.game.lottery_screen.is_show);
        packet(&mut canvas, &[1, 4, 2]);
        packet(&mut canvas, &[0, 0]);
        lottery.update(&mut canvas, &profile, now);
        assert!(sent.try_recv().is_err());
        packet(&mut canvas, &[1, 5, 2]);
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [2, 3]);
        packet(&mut canvas, &[2, 2, 2, 0]);
        lottery.update(&mut canvas, &profile, now + Duration::from_secs(1));
        assert!(sent.try_recv().is_err());
        packet(&mut canvas, &[2, 0, 2, 0]);
        let finished = now + Duration::from_secs(2);
        lottery.update(&mut canvas, &profile, finished);
        assert_eq!(lottery.status(), Some("Không trúng · server báo Ly 3"));
        lottery.update(&mut canvas, &profile, finished + Duration::from_millis(499));
        assert!(sent.try_recv().is_err());
        lottery.update(&mut canvas, &profile, finished + Duration::from_millis(500));
        assert_eq!(sent.try_recv().unwrap().data, [1, 5]);
        lottery.update(&mut canvas, &profile, finished + Duration::from_secs(13));
        lottery.update(&mut canvas, &profile, finished + Duration::from_secs(30));
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn event_lottery_uses_lisa_live_reward_and_server_cup_then_honors_one_round_limit() {
        let mut canvas = KhungGame::new(300, 300);
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_map.id_map = TOWN;
        canvas.game.vec_players.push(DoiTuongGame::new_npc(
            "Lisa".into(),
            String::new(),
            -3,
            1,
            80,
            80,
            1,
        ));
        canvas.game.player.main.x = 92;
        canvas.game.player.main.y = 80;
        let mut profile = CauHinhFarm::default();
        profile.options.insert("lottery".into(), true.into());
        profile.options.insert("lottery_kind".into(), 1.into());
        profile.options.insert("lottery_cup".into(), 6.into());
        profile.options.insert("lottery_rounds".into(), 1.into());
        let mut lottery = MoLy::default();
        let now = Instant::now();
        lottery.update(&mut canvas, &profile, now);
        let list = sent.try_recv().unwrap();
        assert_eq!((list.command, list.data.as_slice()), (23, &[253][..]));
        canvas.menu2.is_show_menu = true;
        canvas.game.pending_dynamic_menu = Some(MenuDongNhan {
            npc_id: -3,
            menu_id: 12,
            title: String::new(),
            options: vec!["Mở ly thường".into(), "Mở ly sự kiện".into()],
        });
        lottery.update(&mut canvas, &profile, now);
        let menu = sent.try_recv().unwrap();
        assert_eq!(
            (menu.command, menu.data.as_slice()),
            (-30, &[255, 253, 12, 1][..])
        );

        let mut rewards = GoiTin::new_out(-91);
        rewards.write_byte(0);
        rewards.write_byte(2);
        for (id, name) in [(20, "Mặt nạ Thỏ"), (21, "Bong bóng heo (vĩnh viễn)")] {
            rewards.write_byte(3);
            rewards.write_utf(name);
            rewards.write_byte(0);
            rewards.write_short(id);
            rewards.write_byte(0);
            rewards.write_short(1);
            rewards.write_byte(0);
            rewards.write_short(1);
            rewards.write_byte(0);
            rewards.write_byte(0);
        }
        canvas.handle_server_message(rewards);
        assert!(!canvas.game.lottery_screen.is_show);
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [1, 1]);
        packet(&mut canvas, &[1, 1, 4]);
        lottery.update(&mut canvas, &profile, now);
        assert_eq!(sent.try_recv().unwrap().data, [2, 4]);
        packet(&mut canvas, &[2, 1, 0, 4]);
        lottery.update(&mut canvas, &profile, now);
        lottery.interrupted(&mut canvas);
        lottery.update(&mut canvas, &profile, now + Duration::from_secs(30));
        assert_eq!(lottery.status(), Some("Trúng quà · server báo Ly 5"));
        assert!(sent.try_recv().is_err());
    }
}
