use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, BufRead};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use knight_client::boss::VaiTro;
use knight_client::managed::{self, TacVuDangChay, NhanVat, LenhClient, LoiKetNoi, CauHinhFarm, CauHinhMoGame, TrangThaiPhien, BaoCao};
use knight_client::map_catalog::{is_world_destination, map_name as static_farm_map_name};
use knight_client::market::{self as market_settings, NoiBan};

use crate::game_canvas::{YeuCauKhu, KhungGame, LoaiManHinh};
use crate::game_objects::main_object::{distance, AC_DIE};
use crate::map::load_map::{BanDo, T_MAP_NORMAL, T_MAP_SLOW, W_TILE};
use crate::net::phase4_service::GoiLenhPhu;
use crate::screen::game_screen::{ManChoi, MucTieuNhiemVu};

mod farm;
mod farm_disciple;
mod farm_stone;
mod material_drops;
mod attendance;
mod boss_hunt;
mod boss_schedule;
mod character_creation;
pub(crate) mod battlefield;
mod dungeon;
mod event_lottery;
mod equipment;
mod forge;
mod ghost_cross;
#[cfg(test)]
mod ghost_cross_tests;
mod guild_quest;
mod main_quest;
mod market;
mod revival;
mod ticket_farm;
mod item_popup;
mod npc_request;
pub(crate) mod task_popup;
mod zone_access;
use attendance::DiemDanh;
use boss_hunt::SanBoss;
use battlefield::DangKyChienTruong;
use dungeon::PhoBan;
use event_lottery::MoLy;
use farm::{TuDongFarm, PHARMACY_MAP};
use forge::CuongHoa;
use ghost_cross::ThanhGiaDietMa;
use guild_quest::NhiemVuBang;
use market::QuanLyGianHang;
use revival::LanChet;
use ticket_farm::FarmVe;
use zone_access::{VaoKhuHai, AREA_TWO};
pub(crate) use farm::YeuCauDiTau;
pub(crate) use boss_schedule::DocLichBoss;
pub(crate) use farm_stone::DaDichChuyen;
pub(crate) use material_drops::DongBoRotNguyenLieu;
pub(crate) use zone_access::folded;

#[derive(Clone)]
enum ChangFarm {
    Portal(String),
    Boat,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DuongFarm {
    Walking((i32, i32)),
    Settled((i32, i32)),
    Blocked(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CheDoKhuFarm {
    Disabled,
    LeastPopulated,
    Route,
    Fixed(Option<i8>),
}

impl CheDoKhuFarm {
    fn for_profile(profile: &CauHinhFarm) -> Self {
        if !profile.enabled("zone") { return Self::Disabled; }
        match profile.farm_zone_choice() {
            1 => Self::Route,
            2 => Self::Fixed(profile.fixed_farm_area()),
            _ => Self::LeastPopulated,
        }
    }

    fn target(self, route_area: Option<i8>) -> Option<i8> {
        match self {
            Self::Route => route_area,
            Self::Fixed(area) => area,
            _ => None,
        }
    }
}

#[derive(PartialEq, Eq)]
struct TuyenFarm {
    mode: u64,
    spot: Option<BaiFarm>,
    area_mode: CheDoKhuFarm,
    avoided: BTreeSet<i8>,
}

struct DoiKhuFarm {
    map: i16,
    area: i8,
    areas_checked: usize,
    sent: bool,
    walk_destination: Option<(i32, i32)>,
    least_populated: bool,
}

const FARM_AREA_POLL_INTERVAL: Duration = Duration::from_secs(20);

pub struct ClientTuDong {
    pub launch: CauHinhMoGame,
    commands: Receiver<LenhClient>,
    selected: bool,
    pending_creation: Option<character_creation::ChoTaoNhanVat>,
    online: bool,
    activity: Option<TacVuDangChay>,
    needs_attention: Option<String>,
    last_report: Option<BaoCao>,
    next_report: Instant,
    apply_farm: bool,
    last_world: Option<(i16, i8)>,
    farm_actor: Option<(i32, VaiTro)>,
    farm_role_stone_grace: Option<Instant>,
    farm_positions: Vec<BaiFarm>,
    farm_route_target: Option<TuyenFarm>,
    farm_walk: Option<DuongFarm>,
    next_walk: Instant,
    next_area: Instant,
    farm_area_feedback: Option<String>,
    farm_area_move: Option<DoiKhuFarm>,
    farm_area_settled: bool,
    observed_maps: BTreeMap<i16, String>,
    observed_exits: BTreeMap<String, Vec<String>>,
    farm_notice: String,
    farm_automation: TuDongFarm,
    farm_disciple: farm_disciple::UpDeTu,
    boss_hunt: SanBoss,
    attendance: DiemDanh,
    battlefield: DangKyChienTruong,
    zone_access: VaoKhuHai,
    ticket_farm: FarmVe,
    forge: CuongHoa,
    guild_quest: NhiemVuBang,
    main_quest: main_quest::LamChinhTuyen,
    market: QuanLyGianHang,
    dungeon: PhoBan,
    death: Option<LanChet>,
    lottery: MoLy,
    manual_trip: Option<ChuyenDiTay>,
    move_notice: Option<(String, Instant)>,
    captcha_paused_at: Option<Instant>,
    ghost_cross: Option<ThanhGiaDietMa>,
    captcha_window_shown: bool,
    reveal_window: bool,
}

struct ChuyenDiTay {
    name: String,
    normalized: String,
    current_map: i16,
    deadline: Instant,
    next_walk: Instant,
}

impl ClientTuDong {
    pub fn receive() -> io::Result<Self> {
        let mut stdin = io::BufReader::new(io::stdin());
        let mut initial = String::new();
        stdin.read_line(&mut initial)?;
        let launch: CauHinhMoGame = serde_json::from_str(&initial)?;
        if launch.version != managed::VERSION
            || !(1..=3).contains(&launch.slot)
            || launch.username.is_empty()
            || launch.password.is_empty()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Yêu cầu mở tab không hợp lệ",
            ));
        }
        let (tx, commands) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdin.lines().map_while(Result::ok) {
                if let Ok(command) = serde_json::from_str(&line) {
                    if tx.send(command).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Self::new(launch, commands))
    }

    pub(crate) fn new(launch: CauHinhMoGame, commands: Receiver<LenhClient>) -> Self {
        Self {
            launch,
            commands,
            selected: false,
            pending_creation: None,
            online: false,
            activity: None,
            needs_attention: None,
            last_report: None,
            next_report: Instant::now(),
            apply_farm: true,
            last_world: None,
            farm_actor: None,
            farm_role_stone_grace: None,
            farm_positions: Vec::new(),
            farm_route_target: None,
            farm_walk: None,
            next_walk: Instant::now(),
            next_area: Instant::now(),
            farm_area_feedback: None,
            farm_area_move: None,
            farm_area_settled: false,
            observed_maps: BTreeMap::new(),
            observed_exits: BTreeMap::new(),
            farm_notice: String::new(),
            farm_automation: TuDongFarm::default(),
            farm_disciple: farm_disciple::UpDeTu::default(),
            boss_hunt: SanBoss::default(),
            attendance: DiemDanh::default(),
            battlefield: DangKyChienTruong::default(),
            zone_access: VaoKhuHai::default(),
            ticket_farm: FarmVe::default(),
            forge: CuongHoa::default(),
            guild_quest: NhiemVuBang::default(),
            main_quest: main_quest::LamChinhTuyen::default(),
            market: QuanLyGianHang::default(),
            dungeon: PhoBan::default(),
            death: None,
            lottery: MoLy::default(),
            manual_trip: None,
            move_notice: None,
            captcha_paused_at: None,
            ghost_cross: None,
            captcha_window_shown: false,
            reveal_window: false,
        }
    }

    pub fn take_reveal_window(&mut self) -> bool {
        std::mem::take(&mut self.reveal_window)
    }

    fn sync_captcha_state(&mut self, canvas: &mut KhungGame, now: Instant) {
        if let Some((challenge, started_at)) = canvas.active_ghost_challenge() {
            self.captcha_paused_at.get_or_insert(started_at);
            let ghost = self.ghost_cross.get_or_insert_with(|| ThanhGiaDietMa::new(challenge, started_at));
            if ghost.challenge != challenge {
                *ghost = ThanhGiaDietMa::new(challenge, started_at);
                self.captcha_window_shown = false;
                self.reveal_window = false;
            }
            let automatic = self.launch.farm.show_window_on_captcha();
            let needs_manual = automatic && !canvas.battlefield_verification_open()
                && ghost.requires_manual(canvas, now);
            // Keep a manual alert open across setting changes until the ghost ends.
            ghost.manual_pending |= !automatic || needs_manual;
            if !automatic {
                self.captcha_window_shown = false;
                self.reveal_window = false;
            } else if needs_manual && !self.captcha_window_shown {
                self.captcha_window_shown = true;
                self.reveal_window = true;
            }
        } else {
            self.ghost_cross = None;
            self.captcha_window_shown = false;
            self.reveal_window = false;
            if let Some(paused_at) = self.captcha_paused_at.take() {
                let paused = now.saturating_duration_since(paused_at);
                crate::clib::diagnostics::record(format_args!("ghost ended elapsed_ms={}", paused.as_millis()));
                self.resume_after_captcha(canvas, paused, now);
            }
        }
    }

    fn resume_after_captcha(&mut self, canvas: &mut KhungGame, paused: Duration, now: Instant) {
        self.next_walk = now;
        if let Some(trip) = &mut self.manual_trip {
            shift_instant(&mut trip.deadline, paused);
            trip.next_walk = now;
        }
        self.farm_automation.resume_after_captcha(paused);
        self.forge.extend_after_captcha(paused);
        self.guild_quest.extend_after_captcha(paused);
        self.dungeon.extend_after_captcha(paused);
        self.ticket_farm.extend_after_captcha(paused);
        self.zone_access.extend_after_captcha(paused);
        self.lottery.extend_after_captcha(paused);
        self.attendance.extend_after_captcha(paused);
        canvas.farm_stone.extend_after_captcha(paused);
    }

    pub fn start(&mut self, canvas: &mut KhungGame) {
        canvas.suppress_managed_auto_summary();
        self.send(TrangThaiPhien::Opening, "");
        canvas.session.set_proxy(self.launch.proxy.clone());
        canvas.low_graphic = self.launch.compact;
        let server = canvas.sys.find_server(&self.launch.server);
        canvas.show_login();
        let Some(server) = server else {
            self.needs_attention = Some("Máy chủ không có trong danh sách của client".into());
            return;
        };
        canvas.index_server = server as i32;
        canvas.show_login();
        canvas.login.tf_username.set_text(&self.launch.username);
        canvas.login.tf_password.set_text(&self.launch.password);
        canvas.connect_and_login(self.launch.username.clone(), self.launch.password.clone());
    }

    pub(crate) fn stop_at_level(&mut self, canvas: &mut KhungGame) -> bool {
        if !canvas.session.is_connected() || canvas.current_screen != LoaiManHinh::Game {
            return false;
        }
        let Some((level, exp)) = canvas.level_progress else { return false };
        let target = self.launch.farm.level_hold();
        if !target.reached(level, exp) {
            return false;
        }
        let progress = exp.map(|value| format!(" · {} EXP", managed::format_exp(value))).unwrap_or_default();
        self.send(TrangThaiPhien::LevelHeld, &format!("Giữ level · đã thoát ở level {level}{progress}"));
        canvas.session.close();
        true
    }

    pub fn update(&mut self, canvas: &mut KhungGame) -> bool {
        canvas.suppress_managed_auto_summary();
        self.market.observe_sales(canvas, Instant::now());
        loop {
            match self.commands.try_recv() {
                Ok(LenhClient::Apply(profile)) => {
                    let area_mode = CheDoKhuFarm::for_profile(&profile);
                    let avoided = profile.avoided_farm_areas();
                    if area_mode != CheDoKhuFarm::for_profile(&self.launch.farm)
                        || avoided != self.launch.farm.avoided_farm_areas()
                        || (profile.attack != self.launch.farm.attack && area_mode != CheDoKhuFarm::Disabled)
                        || profile.enabled(market_settings::ENABLED) != self.launch.farm.enabled(market_settings::ENABLED)
                        || NoiBan::from_profile(&profile) != NoiBan::from_profile(&self.launch.farm)
                    {
                        self.reset_farm_area(canvas, Instant::now());
                        crate::clib::diagnostics::record(format_args!(
                            "area automatic settings enabled={} mode={} fixed={:?} avoided={:?}",
                            profile.enabled("zone"), profile.farm_zone_choice(),
                            profile.fixed_farm_area().map(|area| i16::from(area) + 1),
                            avoided.iter().map(|area| i16::from(*area) + 1).collect::<Vec<_>>(),
                        ));
                    }
                    self.forge.settings_changed(canvas, &self.launch.farm, &profile);
                    self.lottery.settings_changed(canvas, &self.launch.farm, &profile);
                    self.farm_automation.settings_changed(&self.launch.farm, &profile);
                    self.guild_quest.settings_changed(&self.launch.farm, &profile);
                    self.launch.farm = *profile;
                    self.apply_farm = true;
                }
                Ok(LenhClient::MoveToMap(name)) => {
                    let now = Instant::now();
                    self.boss_hunt.cancel(canvas);
                    self.farm_disciple.interrupt_travel(canvas);
                    if is_world_destination(&name) {
                        self.battlefield.cancel(canvas, now);
                    }
                    self.start_manual_trip(canvas, &name, now);
                }
                Ok(LenhClient::ScanMarketInventory(inventory_request)) => {
                    let inventory = if canvas.current_screen == LoaiManHinh::Game && canvas.session.is_connected() {
                        let mut snapshot = self.market.snapshot(&canvas.game.inven);
                        snapshot.automation_items = farm::automation_items(&canvas.game.inven);
                        Ok(snapshot)
                    } else {
                        Err("Nhân vật đang tải map hoặc chưa vào game.".into())
                    };
                    let reply = market_settings::PhanHoiHanhTrang { version: managed::VERSION, inventory_request, inventory };
                    let _ = managed::write_line(io::stdout().lock(), &reply);
                }
                Ok(LenhClient::InviteMarketBuyer) => {
                    let now = Instant::now();
                    let notice = self.invite_market_buyer(canvas);
                    self.move_notice = Some((format!("Khu mua bán · {notice}"), now + Duration::from_secs(8)));
                }
                Ok(LenhClient::Stop) | Err(TryRecvError::Disconnected) => {
                    canvas.session.close();
                    return false;
                }
                Err(TryRecvError::Empty) => break,
            }
        }

        if self.stop_at_level(canvas) {
            return false;
        }
        let now = Instant::now();
        if self.apply_farm {
            canvas.boss_schedule.configure(&self.launch.farm, now);
        }
        canvas.game.managed_boss_reading = false;
        canvas.game.managed_boss_loot = None;
        let had_boss_job = self.boss_hunt.has_job();
        self.boss_hunt.begin_tick(canvas, &self.launch.farm, now);
        if had_boss_job && !self.boss_hunt.has_job() {
            self.invalidate_farm_route(canvas, now);
        }
        if self.needs_attention.is_none() {
            let disconnected = canvas.current_dialog.as_ref().is_some_and(|dialog| {
                !dialog.is_waiting
                    && dialog
                        .str_info
                        .first()
                        .is_some_and(|line| line == canvas.text.disconnect)
            });
            if self.online && disconnected && !canvas.session.is_connected() {
                canvas.wait_to_login_again(12);
                self.online = false;
                self.apply_farm = true;
                self.manual_trip = None;
                self.farm_automation.disconnected();
                self.guild_quest.disconnected();
                self.main_quest.disconnected();
                self.market.disconnect();
            }
            self.update_character_entry(canvas, Instant::now());
            if canvas.current_screen == LoaiManHinh::Sailing && canvas.current_dialog.is_none() {
                canvas.request_ship_speed(crate::clib::m_system::current_time_millis());
            }
            if canvas.current_screen == LoaiManHinh::Game && canvas.session.is_connected() {
                self.online = true;
                self.activity = None;
                let world = (canvas.load_map.id_map, canvas.load_map.area);
                let died = canvas.game.player.main.action == AC_DIE;
                self.sync_farm_actor(canvas, now);
                self.farm_disciple.sync(
                    canvas, self.launch.farm.farms_as_disciple(), died, now,
                    crate::clib::m_system::current_time_millis(),
                );
                if !died {
                    canvas.local_death_by_pk = false;
                }
                let revival = if died { None } else { self.death.take() };
                let just_revived = revival.is_some();
                if let Some(death) = revival {
                    self.boss_hunt.resume_after_death(death.elapsed(now));
                }
                if self.last_world != Some(world) || just_revived {
                    self.farm_automation.world_changed();
                    self.farm_walk = None;
                    self.farm_area_feedback = None;
                    let movement = self.farm_area_move.take();
                    if self.last_world != Some(world) {
                        self.farm_area_settled = movement.is_some_and(|change| {
                            change.least_populated && change.sent && (change.map, change.area) == world
                        });
                    }
                    self.next_area = now;
                    canvas.farm_area_reply = None;
                }
                if self.apply_farm || self.last_world != Some(world) || just_revived {
                    canvas.farm_boat = None;
                    canvas.farm_stone = DaDichChuyen::default();
                    apply_profile(canvas, &self.launch.farm);
                    let positions = farm_positions(&self.launch.farm);
                    if self.manual_trip.is_none() && self.launch.farm.number("farm_mode", 0) != 0
                        && positions.is_empty() && !self.farm_positions.is_empty()
                    {
                        canvas.game.cancel_managed_walk();
                        self.farm_walk = None;
                        self.reset_farm_area(canvas, now);
                    }
                    self.farm_positions = positions;
                    self.next_walk = now;
                    self.apply_farm = false;
                }
                // Exit metadata may arrive after the first frame of a map.
                self.observe_map(canvas);
                self.last_world = Some(world);
                self.sync_captcha_state(canvas, now);
                if self.forge.active() || self.lottery.active() || !self.update_manual_trip(canvas, died, now) {
                    self.update_farm_actions(canvas, died, now);
                }
            } else {
                if !canvas.session.is_connected() || !matches!(canvas.current_screen, LoaiManHinh::LoadMap | LoaiManHinh::Sailing) {
                    self.activity = None;
                }
                self.battlefield.cancel(canvas, Instant::now());
                if !canvas.session.is_connected() || matches!(canvas.current_screen, LoaiManHinh::Login | LoaiManHinh::SelectChar) {
                    self.farm_actor = None;
                    self.farm_role_stone_grace = None;
                    self.farm_disciple.stop(canvas);
                }
                if !canvas.session.is_connected() {
                    self.market.disconnect();
                    self.farm_area_move = None;
                    self.farm_area_settled = false;
                }
                self.last_world = None;
                self.death = None;
                self.farm_notice.clear();
                if !canvas.session.is_connected() || canvas.current_screen == LoaiManHinh::SelectChar {
                    self.forge.interrupted(canvas);
                    self.lottery.interrupted(canvas);
                }
                self.captcha_paused_at = None;
                self.ghost_cross = None;
                self.captcha_window_shown = false;
                self.reveal_window = false;
            }
        }
        self.boss_hunt.end_tick(canvas);
        if !canvas.session.is_connected() && !self.boss_hunt.preserve_schedule() {
            canvas.boss_schedule.disconnected(now);
        } else if !canvas.game.managed_boss_reading {
            canvas.boss_schedule.interrupt(now);
        }

        let ghost_active = canvas.captcha_active();
        let captcha_pending = ghost_active
            && self.ghost_cross.as_ref().is_some_and(|ghost| ghost.manual_pending);
        let battlefield_verification_pending = canvas.battlefield_verification_open();
        let (phase, detail, connection_problem) = if let Some(detail) = self.needs_attention.as_deref() {
            (TrangThaiPhien::NeedsAttention, detail.to_owned(), None)
        } else if canvas.managed_relogin_pending() {
            (TrangThaiPhien::Reconnecting, "Đang chờ nối lại".into(), None)
        } else if let Some((problem, detail)) = &canvas.startup_problem {
            (TrangThaiPhien::NeedsAttention, detail.clone(), Some(*problem))
        } else if let Some(pending) = &self.pending_creation {
            (TrangThaiPhien::Entering, format!("Đang chờ xác nhận tạo {}", pending.name), None)
        } else if let Some(dialog) = canvas.current_dialog.as_ref().filter(|dialog| {
            !dialog.is_waiting
                && (!canvas.session.is_connected() || canvas.current_screen == LoaiManHinh::Login)
        })
        {
            let message = dialog.message().trim();
            let (problem, detail) = if message == canvas.text.disconnect {
                (LoiKetNoi::ServerConnection, "Mất kết nối với máy chủ game.".into())
            } else {
                let problem = LoiKetNoi::login_rejection(message);
                let detail = if message.is_empty() {
                    "Mở cửa sổ game để xem thông báo đăng nhập.".into()
                } else {
                    canvas.login_notice_detail(message)
                };
                (problem, detail)
            };
            (TrangThaiPhien::NeedsAttention, detail, Some(problem))
        } else {
            let phase = match canvas.current_screen {
                LoaiManHinh::SelectChar => TrangThaiPhien::Selecting,
                LoaiManHinh::LoadMap if self.online => TrangThaiPhien::Online,
                LoaiManHinh::LoadMap | LoaiManHinh::Sailing => TrangThaiPhien::Entering,
                LoaiManHinh::Game if canvas.session.is_connected() => TrangThaiPhien::Online,
                LoaiManHinh::Game => TrangThaiPhien::Reconnecting,
                _ => TrangThaiPhien::LoggingIn,
            };
            let detail = if battlefield_verification_pending {
                "CT · Nhập mã đăng ký trong cửa sổ game".into()
            } else if captcha_pending {
                "Diệt Ma · Nhập mã trong cửa sổ game".into()
            } else if ghost_active {
                self.ghost_cross.as_ref().map_or("Diệt Ma", ThanhGiaDietMa::status).into()
            } else if let Some(trip) = &self.manual_trip {
                format!("Đang di chuyển tới {}.", trip.name)
            } else {
                self.move_notice.as_ref()
                    .filter(|(_, deadline)| phase == TrangThaiPhien::Online && Instant::now() < *deadline)
                    .map(|(notice, _)| notice.clone())
                    .unwrap_or_else(|| self.farm_notice.clone())
            };
            (phase, detail, None)
        };

        let proxy_connected = self.launch.proxy.is_some() && canvas.session.is_connected();
        let activity = self.activity.filter(|&activity| {
            phase == TrangThaiPhien::Online
                && (activity != TacVuDangChay::BossHunt || self.launch.farm.enabled(knight_client::boss::HUNT_ENABLED))
        });
        let boss_schedule = (phase == TrangThaiPhien::Online).then(|| canvas.boss_schedule.report()).flatten();
        let enhance_status = (phase == TrangThaiPhien::Online && (self.launch.farm.enabled("enhance") || self.forge.active()))
            .then(|| self.forge.status()).flatten();
        let lottery_status = (phase == TrangThaiPhien::Online && (self.launch.farm.enabled("lottery") || self.lottery.active()))
            .then(|| self.lottery.status()).flatten();
        let now = Instant::now();
        if self
            .last_report
            .as_ref()
            .is_none_or(|r| {
                r.phase != phase || r.detail != detail || r.captcha_pending != captcha_pending
                    || r.activity != activity
                    || r.connection_problem != connection_problem || r.proxy_connected != proxy_connected
                    || r.battlefield_verification_pending != battlefield_verification_pending
                    || r.boss_schedule.as_ref() != boss_schedule
                    || r.enhance_status.as_deref() != enhance_status
                    || r.lottery_status.as_deref() != lottery_status
            })
            || now >= self.next_report
        {
            let character = (phase == TrangThaiPhien::Online).then(|| {
                let player = &canvas.game.player;
                let actor = &player.main;
                NhanVat {
                    name: actor.name.clone(),
                    level: i32::from(actor.lv),
                    exp_tenths: canvas.level_progress.and_then(|(_, exp)| exp),
                    hp: actor.hp,
                    max_hp: actor.max_hp,
                    mp: actor.mp,
                    max_mp: actor.max_mp,
                    gold: player.coin,
                    gems: player.gold,
                    wallet_ready: canvas.wallet_ready,
                    map: canvas.load_map.name_map.clone(),
                    map_id: Some(canvas.load_map.id_map),
                    map_exits: canvas
                        .load_map
                        .vec_point_change
                        .iter()
                        .map(|exit| exit.name.trim())
                        .filter(|name| is_world_destination(name))
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                    area: u8::try_from(canvas.load_map.area).ok().map(|area| area + 1),
                    zone2_entered: self.zone_access.entered,
                    dungeon_entered: self.dungeon.entered,
                    x: actor.x,
                    y: actor.y,
                }
            });
            let report = BaoCao {
                version: managed::VERSION,
                phase,
                detail,
                character,
                activity,
                connection_problem,
                proxy_connected,
                captcha_pending,
                battlefield_verification_pending,
                market_sales: (self.market.history.lots > 0).then(|| self.market.history.clone()),
                boss_schedule: boss_schedule.cloned(),
                enhance_status: enhance_status.map(str::to_owned),
                lottery_status: lottery_status.map(str::to_owned),
            };
            if self.last_report.as_ref() != Some(&report) {
                if self.launch.farm.number("farm_mode", 0) == 0
                    && self.last_report.as_ref().is_none_or(|old| old.detail != report.detail)
                {
                    if let Some(actor) = report.character.as_ref() {
                        crate::clib::diagnostics::record(format_args!(
                            "level farm map={:?} level={} at=({}, {}) attack={} detail={}",
                            actor.map_id, actor.level, actor.x, actor.y, self.launch.farm.attack, report.detail,
                        ));
                    }
                }
                let _ = managed::write_line(io::stdout().lock(), &report);
                self.last_report = Some(report);
            }
            self.next_report = now + Duration::from_millis(500);
        }
        true
    }

    fn start_manual_trip(&mut self, canvas: &mut KhungGame, name: &str, now: Instant) {
        let name = name.trim();
        let normalized = name.to_lowercase();
        let game = &canvas.game;
        let error = if !is_world_destination(name) {
            Some("Hãy chọn map ngoài để di chuyển.".into())
        } else if canvas.current_screen != LoaiManHinh::Game || !canvas.session.is_connected() {
            Some("Nhân vật đang tải map hoặc chưa vào game.".into())
        } else if canvas.captcha_active() {
            Some("Đang có thử thách Diệt ma, chưa thể di chuyển.".into())
        } else if !world_controls_available(canvas) {
            Some("Đóng bảng đang mở trong game để di chuyển.".into())
        } else if game.is_selling() || game.player.main.action == AC_DIE {
            Some("Nhân vật cần dừng bán hàng hoặc hồi sinh trước khi di chuyển.".into())
        } else if zone_access::folded(&canvas.load_map.name_map) == zone_access::folded(name) {
            Some(format!("Đang ở {name}."))
        } else if self.manual_trip_hop(canvas, &normalized).is_none() {
            Some(format!("Từ map hiện tại không có cổng hay tuyến đã biết tới {name}."))
        } else {
            None
        };
        if let Some(error) = error {
            self.move_notice = Some((error, now + Duration::from_secs(8)));
            return;
        }
        self.move_notice = None;
        canvas.farm_stone = DaDichChuyen::default();
        canvas.farm_boat = None;
        canvas.game.managed_quest_target = None;
        canvas.game.managed_quest_items.clear();
        self.manual_trip = Some(ChuyenDiTay {
            name: name.to_owned(), normalized, current_map: canvas.load_map.id_map,
            deadline: now + Duration::from_secs(180), next_walk: now,
        });
        canvas.game.prepare_managed_travel();
    }

    fn manual_trip_hop(&self, canvas: &KhungGame, destination: &str) -> Option<ChangFarm> {
        let map = &canvas.load_map;
        if let Some(exit) = map.vec_point_change.iter().find(|exit| exit.name.trim().to_lowercase() == destination) {
            return Some(ChangFarm::Portal(exit.name.trim().to_lowercase()));
        }
        self.farm_exit_to(canvas, &map.name_map.trim().to_lowercase(), None, destination)
    }

    fn update_manual_trip(&mut self, canvas: &mut KhungGame, died: bool, now: Instant) -> bool {
        let Some(trip) = self.manual_trip.as_mut() else { return false };
        let map = &canvas.load_map;
        let arrived = zone_access::folded(&map.name_map) == zone_access::folded(&trip.normalized);
        if arrived || died || canvas.game.is_selling() || now >= trip.deadline {
            let trip = self.manual_trip.take().unwrap();
            canvas.game.managed_route_pending = false;
            canvas.farm_boat = None;
            let notice = if arrived {
                format!("Đã tới {}.", trip.name)
            } else {
                format!("Chuyến đi tới {} đã dừng.", trip.name)
            };
            self.move_notice = Some((notice, now + Duration::from_secs(8)));
            return false;
        }
        canvas.game.managed_route_pending = true;
        if trip.current_map != map.id_map {
            trip.current_map = map.id_map;
            trip.next_walk = now;
        }
        if !canvas.captcha_active() && world_controls_available(canvas) && now >= trip.next_walk {
            trip.next_walk = now + Duration::from_millis(650);
            let destination = trip.normalized.clone();
            if let Some(hop) = self.manual_trip_hop(canvas, &destination) {
                walk_farm_hop(canvas, &hop, now);
            }
        }
        true
    }

    fn update_farm_actions(&mut self, canvas: &mut KhungGame, died: bool, now: Instant) {
        canvas.game.managed_quest_target = None;
        canvas.game.managed_quest_items.clear();
        if let Some(notice) = self.battlefield.update_match(canvas, &self.launch.farm, now) {
            self.activity = Some(TacVuDangChay::Battlefield);
            self.move_notice = None;
            self.farm_notice = notice.into();
            return;
        }
        if self.farm_area_move.is_some() && (canvas.manual_area_open(now) || died) {
            self.reset_farm_area(canvas, now);
        }
        if canvas.captcha_active() { return; }
        if died {
            self.farm_automation.cancel_item_actions();
            if self.forge.active() { self.forge.interrupted(canvas); }
            if self.lottery.active() { self.lottery.interrupted(canvas); }
        } else if self.farm_automation.advance_item_actions(canvas, &self.launch.farm, now) {
            return;
        } else if self.forge.active() {
            if self.update_forge(canvas, now) { return; }
        } else if self.lottery.active() && self.update_lottery(canvas, now) {
            return;
        }
        if self.boss_hunt.has_job() {
            if died {
                self.activity = Some(TacVuDangChay::BossHunt);
                self.update_revival(canvas, world_controls_available(canvas), now);
                return;
            }
            if self.update_boss_hunt(canvas, now) { return; }
        }
        if !died && self.farm_disciple.awaiting_oda() && self.update_farm_disciple(canvas, now) {
            return;
        }
        if !died {
            self.farm_automation.update_pet_feed(canvas, &self.launch.farm, now);
            if self.attendance.waiting(canvas, now) {
                canvas.game.managed_route_pending = true;
                self.farm_notice = "Điểm danh · đã gửi, chờ phản hồi".into();
                return;
            }
        }
        if died {
            canvas.farm_stone = DaDichChuyen::default();
        } else if let Some(notice) = (!self.boss_hunt.owns_stone()).then(|| canvas.farm_stone.waiting(now)).flatten() {
            canvas.game.managed_route_pending = true;
            self.farm_notice = if self.launch.farm.enabled(market_settings::ENABLED) {
                self.market.travel_status(notice.trim_start_matches("Farm · "))
            } else { notice.into() };
            return;
        }
        if self.update_main_quest(canvas, now) { return; }
        if !died && (self.market.has_stall() || !self.forge.active() && !self.dungeon.active()
            && !self.lottery.active() && !self.zone_access.active() && !self.ticket_farm.active())
            && self.update_market(canvas, now)
        {
            return;
        }
        // Keep the QLTK farm engaged after movement, selling or a map change.
        if self.launch.farm.attack && !died && !canvas.game.is_selling() {
            canvas.game.managed_auto_fire = true;
            canvas.game.auto_combat_engaged = true;
        }
        let may_register = !self.forge.active() && !self.dungeon.active()
            && !self.lottery.active() && !self.ticket_farm.active() && !self.zone_access.active();
        if let Some(work) = self.battlefield.update(canvas, &self.launch.farm, may_register, now) {
            match work {
                battlefield::KetQuaTacVu::Pending(notice) => {
                    self.move_notice = None;
                    self.farm_notice = notice.into();
                    return;
                }
                battlefield::KetQuaTacVu::Notice(notice) => {
                    self.move_notice = Some((notice.into(), now + Duration::from_secs(12)));
                }
            }
        }
        if !self.forge.active() {
            if let Some(work) = self.dungeon.update(canvas, &self.launch.farm, died, now) {
                self.farm_notice = match work {
                    dungeon::KetQuaTacVu::Travel => {
                        self.walk_to_town(canvas, now);
                        "Phó bản · đang về làng"
                    }
                    dungeon::KetQuaTacVu::Active(notice) => notice,
                }.into();
                return;
            }
        }
        if !died && !self.forge.active() && self.update_attendance(canvas, now) { return; }
        let clear_screen = world_controls_available(canvas);
        if died {
            self.update_revival(canvas, clear_screen, now);
            return;
        }
        if !self.ticket_farm.active() && !self.zone_access.active() && !canvas.game.is_selling()
            && (self.update_forge(canvas, now) || self.update_lottery(canvas, now))
        {
            return;
        }
        if !self.ticket_farm.active() && !self.zone_access.active() && self.update_guild_quest(canvas, clear_screen, now) {
            return;
        }
        if self.launch.farm.attack {
            self.activity = Some(if self.launch.farm.farms_as_disciple() && canvas.local_role == Some(VaiTro::Disciple) {
                TacVuDangChay::DiscipleFarm
            } else {
                TacVuDangChay::Farm
            });
        }
        if canvas.update_farm_materials(&self.launch.farm, now) {
            canvas.game.prepare_managed_travel();
            self.farm_notice = "Farm · đồng bộ trạng thái nguyên liệu".into();
            return;
        }
        if let Some(work) = self.farm_automation.update_gear(canvas, &self.launch.farm, now) {
            canvas.game.managed_route_pending = true;
            self.farm_notice = match work {
                farm::ViecTrangBi::Travel => {
                    self.walk_to_town(canvas, now);
                    "Farm · đang về làng lấy cánh hoặc sói"
                }
                farm::ViecTrangBi::Active(notice) => notice,
            }.into();
            return;
        }
        let map = &canvas.load_map;
        let map_name = map.name_map.trim().to_lowercase();
        let spot = farm_position(&self.farm_positions, canvas.game.player.main.lv);
        let at_farm_map = spot.is_none_or(|spot| spot.matches_map(map.id_map, &map_name));
        if let Some(ticket_work) = self.ticket_farm.update(canvas, &self.launch.farm, spot, now) {
            canvas.game.managed_route_pending = true;
            self.farm_notice = match ticket_work {
                ticket_farm::KetQuaTacVu::TravelToTown => {
                    self.walk_to_town(canvas, now);
                    "Farm · đang về làng mua vé"
                }
                ticket_farm::KetQuaTacVu::Waiting(notice) => notice,
            }.into();
            return;
        }
        let free = self.farm_area_move.is_none() && canvas.area_request.is_none() && canvas.farm_boat.is_none();
        if self.launch.farm.enabled(knight_client::boss::HUNT_ENABLED)
            && !self.zone_access.active() && (free || self.boss_hunt.busy()) && self.update_boss_hunt(canvas, now)
        {
            return;
        }
        if self.launch.farm.farms_as_disciple() && !canvas.game.is_selling()
            && !self.zone_access.active() && !canvas.boss_schedule.wants_reply()
            && self.update_farm_disciple(canvas, now)
        {
            return;
        }
        if self.zone_access.update(canvas, &self.launch.farm, at_farm_map, now) {
            canvas.game.managed_route_pending = true;
            self.farm_notice = "Farm · đang vào khu 2".into();
            return;
        }
        if self.farm_area_move.is_none() && canvas.area_request.is_none() && canvas.farm_boat.is_none() {
            let mut reader = std::mem::take(&mut canvas.boss_schedule);
            canvas.game.managed_boss_reading = reader.update(canvas, now);
            canvas.boss_schedule = reader;
            if canvas.game.managed_boss_reading { return; }
        }
        self.farm_automation.update(canvas, &self.launch.farm, clear_screen, now);
        if self.farm_automation.item_action_active() { return; }
        if clear_screen && self.farm_automation.restock(canvas, &self.launch.farm, now) {
            canvas.game.managed_route_pending = true;
            self.farm_notice = "Farm · mua thuốc tại Lisa".into();
            return;
        }
        let game = &mut canvas.game;
        let farming = self.launch.farm.attack && game.auto_combat_engaged;
        if !clear_screen || !farming {
            if !farming {
                game.managed_farm_anchor = None;
                game.managed_route_pending = false;
                self.farm_notice = if self.launch.farm.number("farm_mode", 0) == 0 && !self.launch.farm.attack {
                    "Farm theo cấp · Tự đánh đang tắt".into()
                } else {
                    String::new()
                };
            } else if self.launch.farm.number("farm_mode", 0) == 0 {
                self.farm_notice = "Farm · chờ đóng hộp thoại hoặc menu".into();
            }
            return;
        }
        if self.farm_automation.restock_needed(canvas, &self.launch.farm, now) && canvas.load_map.id_map != PHARMACY_MAP {
            let map = canvas.load_map.name_map.trim().to_lowercase();
            if let Some(hop) = self.farm_exit_to(canvas, &map, Some(PHARMACY_MAP), "làng sói trắng") {
                if walk_farm_hop(canvas, &hop, now) || !canvas.game.player.pos_trans_road.is_empty() {
                    canvas.game.managed_route_pending = true;
                    self.farm_notice = "Farm · đi mua thuốc tại Lisa".into();
                    return;
                }
            }
        }
        self.update_farm_route(canvas, now);
        canvas.game.managed_farm_paused = self.farm_automation.waiting_after_stall(&canvas.game,
            self.launch.farm.enabled("anti_stall") && !canvas.game.managed_route_pending, now);
        if canvas.game.managed_farm_paused {
            self.farm_notice = "Farm · chống kẹt, nghỉ 12 giây".into();
        }
    }

    fn update_forge(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let Some(status) = self.forge.update(canvas, &self.launch.farm, now) else {
            return false;
        };
        canvas.game.managed_route_pending = true;
        self.farm_notice = format!("Cường hóa · {status}");
        true
    }

    fn update_lottery(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        if let Some(work) = self.lottery.update(canvas, &self.launch.farm, now) {
            if let event_lottery::KetQuaTacVu::Travel = work {
                self.walk_to_town(canvas, now);
            }
            canvas.game.managed_route_pending = true;
            self.farm_notice = format!("Mở ly · {}", self.lottery.status().unwrap_or_default());
            return true;
        }
        false
    }

    fn update_market(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let clear = world_controls_available(canvas) && !canvas.manual_area_open(now);
        let Some(work) = self.market.update(canvas, &self.launch.farm, clear, now) else { return false };
        self.farm_notice = match work {
            market::KetQuaTacVu::Status(notice) => notice,
            market::KetQuaTacVu::Area(area) => {
                self.farm_notice = self.market.travel_status(&format!("Đang chuyển sang khu {}", area + 1));
                self.check_area(canvas, Some(area), false, &BTreeSet::new(), now);
                let detail = self.farm_notice.trim_start_matches("Khu mua bán · ").to_owned();
                self.market.travel_status(&detail)
            }
            market::KetQuaTacVu::Travel(venue) => {
                let notice = self.travel_to_market(canvas, venue, now);
                self.market.travel_status(&notice)
            }
        };
        true
    }

    fn invite_market_buyer(&self, canvas: &KhungGame) -> String {
        use crate::game_objects::main_object::CAT_PLAYER;

        let name = market_settings::saved_name(&self.launch.farm, market_settings::BUYER_NAME);
        if name.is_empty() || !market_settings::valid_name(name) {
            return "Lưu tên người mua trước khi mời giao dịch.".into();
        }
        if canvas.current_screen != LoaiManHinh::Game || !canvas.session.is_connected()
            || !world_controls_available(canvas) || canvas.captcha_active()
            || canvas.game.is_selling() || self.market.has_stall() || canvas.game.player.main.action == AC_DIE {
            return "Chờ nhân vật sẵn sàng và gian hàng đóng rồi mời giao dịch.".into();
        }
        let mut matches = canvas.game.vec_players.iter().filter(|actor| {
            actor.type_object == CAT_PLAYER && actor.id != canvas.game.player.main.id
                && !actor.is_npc_actor() && !actor.is_remove && !actor.is_die
                && actor.name.eq_ignore_ascii_case(name)
        });
        let Some(buyer) = matches.next().filter(|_| matches.next().is_none()) else {
            return format!("Chưa thấy đúng người mua {name} ở gần nhân vật.");
        };
        if canvas.session.try_send_message(GoiLenhPhu::build_buy_sell(0, &buyer.name, 0, 0, 0)) {
            format!("Đã mời {} giao dịch. Kiểm tra món và vàng trong game.", buyer.name)
        } else {
            "Chưa gửi được lời mời giao dịch.".into()
        }
    }

    fn travel_to_market(&self, canvas: &mut KhungGame, venue: NoiBan, now: Instant) -> String {
        let map = &canvas.load_map;
        let target = static_farm_map_name(venue.map()).unwrap_or("Khu mua bán");
        let from = map.name_map.trim().to_lowercase();
        if let Some(exit) = map.vec_point_change.iter().find(|exit| {
            farm_stone::destination_label(&exit.name) == farm_stone::destination_label(target)
        }) {
            let name = exit.name.trim().to_lowercase();
            if walk_to_exit(canvas, &name) || !canvas.game.player.pos_trans_road.is_empty() {
                return format!("Đang đi tới {target}");
            }
        }
        if canvas.farm_stone.can_attempt(&canvas.game) {
            let destinations = self.farm_stone_destinations(canvas, Some(venue.map()), target);
            if let Some(notice) = canvas.farm_stone.approach(
                &mut canvas.game, &canvas.load_map, &canvas.session, destinations, now,
            ) {
                return notice.trim_start_matches("Farm · ").into();
            }
        }
        if let Some(hop) = self.farm_exit_to(canvas, &from, Some(venue.map()), target) {
            if walk_farm_hop(canvas, &hop, now) || !canvas.game.player.pos_trans_road.is_empty() {
                return format!("Đang đi tới {target}");
            }
        }
        const TREASURE_CITY: i16 = 33;
        if canvas.load_map.id_map != TREASURE_CITY {
            if let Some(hop) = self.farm_exit_to(canvas, &from, Some(TREASURE_CITY), "thành phố kho báu") {
                if walk_farm_hop(canvas, &hop, now) || !canvas.game.player.pos_trans_road.is_empty() {
                    return "Đang tới Thành Phố Kho Báu để dùng Đá dịch chuyển".into();
                }
            }
        }
        format!("Chưa tìm được cổng hoặc Đá dịch chuyển tới {target}")
    }

    fn update_guild_quest(&mut self, canvas: &mut KhungGame, clear: bool, now: Instant) -> bool {
        use guild_quest::KetQuaTacVu;

        if canvas.game.is_selling() { return false; }
        let Some(work) = self.guild_quest.update(canvas, &self.launch.farm, now) else { return false };
        let (map, position) = match work {
            KetQuaTacVu::Status(notice) => {
                self.move_notice = Some((notice.into(), now + Duration::from_secs(2)));
                return false;
            }
            KetQuaTacVu::Waiting => {
                canvas.game.managed_route_pending = true;
                self.farm_notice = "Nhiệm vụ bang · đang chờ xác nhận từ máy chủ".into();
                return true;
            }
            KetQuaTacVu::Talk(_, _) => (guild_quest::QUEST_MAP, guild_quest::QUEST_NPC),
            KetQuaTacVu::Hunt { map, position, .. } => (map, position),
        };
        let game = &mut canvas.game;
        let player = &game.player.main;
        let here = (player.x, player.y);
        let arrived = canvas.load_map.id_map == map && within_farm_radius(here, position, 60);
        if clear && arrived {
            match work {
                KetQuaTacVu::Talk(reward, action) => {
                    if !game.managed_route_pending { game.prepare_managed_travel(); }
                    self.guild_quest.send(canvas, reward, action, now);
                    self.farm_notice = "Nhiệm vụ bang · gửi yêu cầu tại NPC".into();
                }
                KetQuaTacVu::Hunt { name, quest_items, .. } => {
                    game.managed_quest_target = Some(MucTieuNhiemVu::Guild(name));
                    game.managed_quest_items = quest_items;
                    game.managed_farm_anchor = Some(position);
                    game.managed_route_pending = false;
                    game.managed_farm_paused = false;
                    self.farm_automation.update(canvas, &self.launch.farm, true, now);
                    self.farm_notice = "Nhiệm vụ bang · đang đánh quái theo nhiệm vụ".into();
                }
                _ => unreachable!(),
            }
            return true;
        }
        if !game.managed_route_pending { game.prepare_managed_travel(); }
        if clear && self.guild_quest.can_walk(now) {
            if canvas.load_map.id_map == map {
                game.walk_to_managed_farm_position(&canvas.load_map, position, 60).ok();
            } else if let Some(name) = self.farm_map_name(canvas, map) {
                let from = canvas.load_map.name_map.trim().to_lowercase();
                if let Some(hop) = self.farm_exit_to(canvas, &from, Some(map), &name) {
                    walk_farm_hop(canvas, &hop, now);
                }
            }
        }
        self.farm_notice = "Nhiệm vụ bang · đang tới điểm nhiệm vụ".into();
        true
    }

    fn observe_map(&mut self, canvas: &KhungGame) {
        let map = &canvas.load_map;
        let name = map.name_map.trim().to_lowercase();
        if !name.is_empty() {
            self.observed_maps.insert(map.id_map, name.clone());
            self.observed_exits.insert(name, map.vec_point_change.iter()
                .map(|exit| exit.name.trim().to_lowercase())
                .filter(|name| !name.is_empty())
                .collect());
        }
    }

    fn update_revival(&mut self, canvas: &mut KhungGame, clear_screen: bool, now: Instant) {
        canvas.farm_stone = DaDichChuyen::default();
        let hunting = self.boss_hunt.has_job();
        let profile = &self.launch.farm;
        let trading = !hunting && profile.enabled(managed::TRADE_ENABLED);
        let trade = trading.then(|| profile.trade_revival()).flatten();
        let death = self.death.get_or_insert_with(|| LanChet::new(now));
        if trading && trade.is_none() {
            self.farm_notice = "Buôn · hồi sinh đang tắt".into();
            return;
        }
        let notice = death.update(canvas, profile, trade, clear_screen, now);
        self.farm_notice = if hunting {
            if notice.is_empty() { "Săn Boss · chờ hồi sinh".into() } else { format!("Săn Boss · {notice}") }
        } else if trade.is_some() {
            format!("Buôn · {notice}")
        } else {
            notice.into()
        };
    }

    fn update_attendance(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        if !world_controls_available(canvas) || canvas.game.is_selling() { return false; }
        let Some(day) = self.attendance.due(canvas, &self.launch.farm) else { return false; };
        let id = canvas.load_map.id_map;
        if matches!(id, 1 | 33 | 67 | 70 | 93) || canvas.game.is_map_lang {
            if !self.attendance.send(canvas, day, now) { return false; }
            canvas.game.prepare_managed_travel();
            self.farm_notice = "Điểm danh · đã gửi, chờ phản hồi".into();
            return true;
        }
        if self.attendance.use_return_scroll(canvas, day, now) {
            canvas.game.prepare_managed_travel();
            self.farm_notice = "Điểm danh · đang dùng Bùa về làng".into();
            return true;
        }
        if !canvas.game.managed_route_pending { canvas.game.prepare_managed_travel(); }
        if self.walk_to_town(canvas, now) {
            canvas.game.managed_route_pending = true;
            self.farm_notice = "Điểm danh · đang về làng".into();
            return true;
        }
        false
    }

    fn walk_to_town(&self, canvas: &mut KhungGame, now: Instant) -> bool {
        let map = canvas.load_map.name_map.trim().to_lowercase();
        self.farm_exit_to(canvas, &map, Some(PHARMACY_MAP), "làng sói trắng").is_some_and(|hop| {
            walk_farm_hop(canvas, &hop, now) || !canvas.game.player.pos_trans_road.is_empty()
        })
    }

    fn farm_map_name(&self, canvas: &KhungGame, id: i16) -> Option<String> {
        let index = usize::try_from(id).ok()?;
        self.observed_maps.get(&id).cloned().or_else(|| {
            let server_names = &canvas.game.world_map.name_pos;
            // Short lists describe world-map regions rather than individual maps.
            let server = (server_names.len() >= knight_client::map_catalog::MAP_CHART_NAMES.len())
                .then(|| server_names.get(index).map(String::as_str)).flatten();
            server.filter(|name| !name.trim().is_empty())
                .or_else(|| static_farm_map_name(id))
                .filter(|name| !name.trim().is_empty())
                .map(|name| name.trim().to_lowercase())
        })
    }

    fn farm_exit_to(&self, canvas: &KhungGame, from: &str, id: Option<i16>, name: &str) -> Option<ChangFarm> {
        let live_portals: Vec<_> = canvas.load_map.vec_point_change.iter()
            .map(|exit| exit.name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect();
        if let Some(exit) = first_farm_exit(&self.observed_exits, from, name) {
            if live_portals.iter().any(|live| live == exit) {
                return Some(ChangFarm::Portal(exit.to_owned()));
            }
        }
        let current = canvas.load_map.id_map;
        let goal = id.or_else(|| {
            let wanted = zone_access::folded(name);
            let mut ids = (0..200).filter(|&id| self.farm_map_name(canvas, id)
                .is_some_and(|name| zone_access::folded(&name) == wanted));
            let first = ids.next()?;
            ids.next().is_none().then_some(first)
        })?;
        let mut visited = BTreeSet::from([current]);
        let mut queue = VecDeque::new();
        for exit in &live_portals {
            let label = zone_access::folded(exit);
            let mut candidates: Vec<_> = farm_portal_destinations(current).filter_map(|next| {
                let name = zone_access::folded(&self.farm_map_name(canvas, next)?);
                let exact = label == name || label.parse::<i16>().ok() == Some(next)
                    || label.strip_prefix("map ").and_then(|id| id.parse::<i16>().ok()) == Some(next);
                let wrapped = format!(" {label} ").contains(&format!(" {name} "));
                (exact || wrapped).then_some((exact, name.len(), next))
            }).collect();
            candidates.sort_unstable_by(|a, b| b.cmp(a));
            if let Some(&(exact, length, next)) = candidates.first() {
                if candidates.get(1).is_none_or(|other| (other.0, other.1) != (exact, length))
                    && visited.insert(next)
                {
                    queue.push_back((next, ChangFarm::Portal(exit.clone())));
                }
            }
        }
        if let Some(next) = boat_destination(current) {
            if visited.insert(next) {
                queue.push_back((next, ChangFarm::Boat));
            }
        }
        while let Some((map, hop)) = queue.pop_front() {
            if map == goal {
                return Some(hop);
            }
            for next in farm_portal_destinations(map).chain(boat_destination(map)) {
                if visited.insert(next) {
                    queue.push_back((next, hop.clone()));
                }
            }
        }
        None
    }

    fn farm_stone_destinations(&self, canvas: &KhungGame, id: Option<i16>, name: &str) -> Vec<String> {
        let mut destinations = vec![farm_stone::destination_label(name)];
        let Some(target) = id.or_else(|| static_farm_map_id(name)) else { return destinations };

        let mut incoming = BTreeMap::<i16, Vec<i16>>::new();
        for origin in 0..200 {
            for next in farm_portal_destinations(origin).chain(boat_destination(origin)) {
                incoming.entry(next).or_default().push(origin);
            }
        }
        let mut visited = BTreeSet::from([target]);
        let mut queue = VecDeque::from([(target, 0)]);
        let mut alternatives = Vec::new();
        let current = canvas.load_map.id_map;
        let mut current_distance = usize::MAX;
        while let Some((map, distance)) = queue.pop_front() {
            if map == current {
                current_distance = distance;
                break;
            }
            if let Some(name) = self.farm_map_name(canvas, map) {
                alternatives.push((distance, farm_stone::destination_label(&name)));
            }
            if let Some(origins) = incoming.get(&map) {
                queue.extend(origins.iter().copied().filter(|&origin| visited.insert(origin))
                    .map(|origin| (origin, distance + 1)));
            }
        }
        for (distance, label) in alternatives {
            if distance < current_distance && !destinations.contains(&label) {
                destinations.push(label);
            }
        }
        destinations
    }

    fn update_farm_route(&mut self, canvas: &mut KhungGame, now: Instant) {
        let mode = self.launch.farm.number("farm_mode", 0);
        let target = farm_position(&self.farm_positions, canvas.game.player.main.lv).cloned();
        let profile = &self.launch.farm;
        let mut avoided = profile.avoided_farm_areas();
        let paid_zone_two = VaoKhuHai::paid_entry_enabled(profile, &avoided);
        let zone_two_finished = paid_zone_two && self.zone_access.exhausted(profile);
        if zone_two_finished {
            avoided.insert(AREA_TWO);
        }
        let area_mode = if paid_zone_two && (canvas.load_map.area == AREA_TWO || !zone_two_finished) {
            // The entry counter includes the current visit. Let it finish before switching away.
            CheDoKhuFarm::Disabled
        } else {
            CheDoKhuFarm::for_profile(profile)
        };
        let prefer_lowest = area_mode == CheDoKhuFarm::LeastPopulated;
        let selection = TuyenFarm { mode, spot: target.clone(), area_mode, avoided: avoided.clone() };
        if self.farm_route_target.as_ref() != Some(&selection) {
            self.farm_route_target = Some(selection);
            self.farm_walk = None;
            self.reset_farm_area(canvas, now);
            canvas.farm_stone = DaDichChuyen::default();
            // An in-flight path belongs to the previous row/mode, even when the
            // new destination is in the same map. Do not reuse its last segment.
            let game = &mut canvas.game;
            game.cancel_managed_walk();
            game.managed_farm_anchor = None;
            game.managed_farm_paused = false;
            self.next_walk = now;
        }
        let map = &canvas.load_map;
        let game = &mut canvas.game;
        let actor = &game.player.main;
        let here = (actor.x, actor.y);
        let map_name = map.name_map.trim().to_lowercase();
        let Some(spot) = target else {
            if mode == 0 {
                game.managed_farm_anchor = None;
                game.managed_route_pending = true;
                self.farm_notice = format!("Farm theo cấp · chưa có bãi hợp lệ cho cấp {}", actor.lv);
                return;
            }
            let center = game.managed_farm_anchor.unwrap_or(here);
            self.hold_farm_position(game, map, center, now);
            self.farm_notice = if area_mode == CheDoKhuFarm::Route {
                "Farm · chưa có khu trong cấu hình bãi".into()
            } else {
                String::new()
            };
            self.check_area(canvas, area_mode.target(None), prefer_lowest, &avoided, now);
            return;
        };
        if !spot.matches_map(map.id_map, &map_name) {
            game.managed_farm_anchor = None;
            game.managed_route_pending = true;
            if now < self.next_walk { return; }
            self.next_walk = now + Duration::from_secs(2);
            let target_name = if let Some(id) = spot.map_id {
                self.farm_map_name(canvas, id).unwrap_or_else(|| spot.map_label())
            } else {
                spot.map.clone()
            };
            let exit = self.farm_exit_to(canvas, &map_name, spot.map_id, &target_name);
            // Continue through the port's onward gate before detouring to a stone after landing.
            let leaving_port = canvas.ship_landing && matches!(exit.as_ref(), Some(ChangFarm::Portal(exit))
                if !canvas.game.player.pos_trans_road.is_empty() || walk_to_exit(canvas, exit));
            if !leaving_port && canvas.farm_stone.can_attempt(&canvas.game) {
                let destinations = self.farm_stone_destinations(canvas, spot.map_id, &target_name);
                if let Some(notice) = canvas.farm_stone.approach(
                    &mut canvas.game, &canvas.load_map, &canvas.session, destinations, now,
                ) {
                    self.farm_notice = notice.into();
                    return;
                }
            }
            if !leaving_port && self.farm_role_stone_grace.is_some_and(|until| now < until)
                && farm_stone::stone_hub(canvas.load_map.id_map)
                && !canvas.farm_stone.attempted_any()
                && !farm_portal_destinations(canvas.load_map.id_map)
                    .chain(boat_destination(canvas.load_map.id_map)).any(|map| Some(map) == spot.map_id)
            {
                self.next_walk = now + Duration::from_millis(350);
                self.farm_notice = "Farm · chờ Đá dịch chuyển xuất hiện".into();
                return;
            }
            self.farm_notice = match exit.as_ref() {
                Some(ChangFarm::Portal(exit)) if leaving_port || walk_to_exit(canvas, exit)
                    || !canvas.game.player.pos_trans_road.is_empty() => {
                    format!("Farm cấp {}–{} · đang tới cổng {exit}", spot.min_level, spot.max_level)
                }
                Some(ChangFarm::Portal(exit)) => format!("Farm · chưa đi được tới cổng {exit}"),
                Some(ChangFarm::Boat) if walk_farm_hop(canvas, &ChangFarm::Boat, now) => "Farm · đang qua đò".into(),
                Some(ChangFarm::Boat) => "Farm · đang chờ gặp Haku để qua đò".into(),
                None => format!("Farm · chờ tuyến đến {target_name}"),
            };
            return;
        }
        if self.farm_area_move.as_ref().is_some_and(|change| change.area == map.area) {
            self.farm_area_move = None;
            self.farm_area_feedback = None;
            self.next_walk = now;
        }
        let target_area = area_mode.target(spot.area);
        if let Some(area) = target_area.filter(|&area| {
            area != map.area && farm_area_allowed(map.id_map, area, &avoided)
        }) {
            game.managed_farm_anchor = None;
            game.managed_route_pending = true;
            let prefix = if zone_two_finished { "Farm · hết lượt Khu 2, chuyển sang khu" } else { "Farm · chuyển sang khu" };
            self.farm_notice = format!("{prefix} {}", i16::from(area) + 1);
            self.check_area(canvas, Some(area), false, &avoided, now);
            return;
        }
        let center = (spot.x, spot.y);
        self.hold_farm_position(game, map, center, now);
        self.farm_notice = if !game.player.pos_trans_road.is_empty() {
            format!("Farm · về bãi cấp {}–{}", spot.min_level, spot.max_level)
        } else if game.managed_route_pending {
            "Farm · chờ đường vào bãi".into()
        } else {
            format!("Farm cấp {}–{} · khu {}", spot.min_level, spot.max_level, i16::from(map.area) + 1)
        };
        if prefer_lowest {
            self.check_area(canvas, None, true, &avoided, now);
        } else if let Some(area) = target_area.filter(|&area| !farm_area_allowed(map.id_map, area, &avoided)) {
            self.farm_notice.push_str(&format!(" · bỏ qua khu {}", i16::from(area) + 1));
        } else if area_mode == CheDoKhuFarm::Fixed(None) {
            self.farm_notice.push_str(" · chưa nhập Khu Tự chọn");
        } else if area_mode == CheDoKhuFarm::Route && target_area.is_none() {
            self.farm_notice.push_str(" · chưa có khu trong cấu hình bãi");
        }
    }

    fn hold_farm_position(&mut self, game: &mut ManChoi, map: &BanDo, center: (i32, i32), now: Instant) {
        game.managed_farm_anchor = Some(center);
        if self.farm_area_move.is_some() {
            game.managed_route_pending = true;
            return;
        }
        let player = &game.player;
        let actor = &player.main;
        let here = (actor.x, actor.y);
        let idle = player.pos_trans_road.is_empty() && actor.vx == 0 && actor.vy == 0
            && (actor.to_x, actor.to_y) == here;
        let radius = i32::from(self.launch.farm.attack_range.clamp(30, 500));
        let walkable = |(x, y)| matches!(map.get_tile(x, y), T_MAP_NORMAL | T_MAP_SLOW);
        let can_hold_here = walkable(here) && within_farm_radius(here, center, radius);

        if idle {
            if let Some(DuongFarm::Walking(destination)) = self.farm_walk {
                self.farm_walk = (here == destination && destination != center).then_some(DuongFarm::Settled(here));
            }
            if self.farm_walk.is_none() && !walkable(center) && can_hold_here {
                self.farm_walk = Some(DuongFarm::Settled(here));
            }
        }
        let destination = match self.farm_walk {
            Some(DuongFarm::Settled(position)) => position,
            _ => center,
        };
        game.managed_route_pending = here != destination || !idle;
        if here == destination || !idle || now < self.next_walk {
            return;
        }

        self.next_walk = now + Duration::from_secs(2);
        match game.walk_to_managed_farm_position(map, destination, radius) {
            Ok(()) => {
                let player = &game.player;
                let destination = (player.x_stop_move, player.y_stop_move);
                self.farm_walk = Some(DuongFarm::Walking(destination));
                crate::clib::diagnostics::record(format_args!(
                    "farm walk planned map={} area={} from={here:?} anchor={center:?} destination={destination:?} waypoints={}",
                    map.id_map, i16::from(map.area) + 1, player.pos_trans_road.len(),
                ));
            }
            Err("no_walkable_route") if can_hold_here => {
                self.farm_walk = Some(DuongFarm::Settled(here));
                game.managed_route_pending = false;
            }
            Err(reason) if self.farm_walk != Some(DuongFarm::Blocked(reason)) => {
                self.farm_walk = Some(DuongFarm::Blocked(reason));
                crate::clib::diagnostics::record(format_args!(
                    "farm walk blocked map={} area={} at={here:?} anchor={center:?} reason={reason}",
                    map.id_map, i16::from(map.area) + 1,
                ));
            }
            Err(_) => {}
        }
    }

    fn update_boss_hunt(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let mut hunt = std::mem::take(&mut self.boss_hunt);
        let hunting = hunt.update(self, canvas, now, crate::clib::m_system::current_time_millis());
        self.boss_hunt = hunt;
        if hunting {
            self.activity = Some(TacVuDangChay::BossHunt);
        }
        hunting
    }

    fn sync_farm_actor(&mut self, canvas: &mut KhungGame, now: Instant) {
        let Some(role) = canvas.local_role else { return };
        let actor = (canvas.game.player.main.id, role);
        if self.farm_actor == Some(actor) {
            return;
        }
        self.farm_role_stone_grace = (role == VaiTro::Disciple).then_some(now + Duration::from_secs(3));
        if self.farm_actor.replace(actor).is_some() {
            self.farm_automation.world_changed();
            self.invalidate_farm_route(canvas, now);
        }
    }

    fn invalidate_farm_route(&mut self, canvas: &mut KhungGame, now: Instant) {
        self.farm_route_target = None;
        self.farm_walk = None;
        self.next_walk = now;
        self.reset_farm_area(canvas, now);
    }

    fn update_farm_disciple(&mut self, canvas: &mut KhungGame, now: Instant) -> bool {
        let mut disciple = std::mem::take(&mut self.farm_disciple);
        let status = disciple.update(self, canvas, now);
        self.farm_disciple = disciple;
        if let Some(status) = status {
            self.activity = Some(TacVuDangChay::DiscipleFarm);
            canvas.game.managed_route_pending = true;
            self.farm_notice = format!("Up Đệ tử · {status}");
        }
        status.is_some()
    }

    fn reset_farm_area(&mut self, canvas: &mut KhungGame, now: Instant) {
        self.next_area = now;
        self.farm_area_feedback = None;
        self.farm_area_settled = false;
        canvas.discard_farm_area_request();
        let player = &canvas.game.player;
        if self.farm_area_move.take().and_then(|change| change.walk_destination)
            == Some((player.x_stop_move, player.y_stop_move))
        {
            canvas.game.cancel_managed_walk();
            self.next_walk = now;
        }
    }

    fn check_area(&mut self, canvas: &mut KhungGame, target: Option<i8>, lowest: bool,
        avoided: &BTreeSet<i8>, now: Instant)
    {
        let map = canvas.load_map.id_map;
        let current = canvas.load_map.area;
        if lowest && self.farm_area_settled {
            return;
        }
        if (!lowest && target.is_none_or(|area| area == current || !farm_area_allowed(map, area, avoided)))
            || canvas.manual_area_open(now)
        {
            self.reset_farm_area(canvas, now);
            return;
        }
        let mut movement = self.farm_area_move.take().filter(|change| change.map == map && change.area != current
            && farm_area_allowed(map, change.area, avoided) && (lowest || target == Some(change.area))
            && (!change.sent || now < self.next_area));
        if movement.is_none() {
            if let Some(statuses) = canvas.farm_area_reply.take() {
                if let Some(area) = choose_area(map, &statuses, current, target, avoided) {
                    canvas.game.cancel_managed_walk();
                    self.farm_walk = None;
                    self.next_walk = now;
                    movement = Some(DoiKhuFarm {
                        map,
                        area, areas_checked: statuses.len(), sent: false, walk_destination: None,
                        least_populated: lowest,
                    });
                } else if lowest {
                    let decision = if farm_area_allowed(map, current, avoided) && farm_area_status(&statuses, current).is_some() {
                        self.farm_area_settled = true;
                        format!("giữ khu {} vì chưa thấy khu vắng hơn", i16::from(current) + 1)
                    } else {
                        "chưa xác nhận được khu phù hợp".into()
                    };
                    self.farm_area_feedback = Some(format!("đã kiểm tra {} khu, {decision}", statuses.len()));
                } else {
                    self.farm_area_feedback = Some("khu đã chọn chưa khả dụng".into());
                }
            } else if now >= self.next_area && canvas.request_area_list(false, now)
            {
                self.next_area = now + FARM_AREA_POLL_INTERVAL;
            }
        }
        if let Some(mut change) = movement {
            canvas.game.managed_route_pending = true;
            let area = i16::from(change.area) + 1;
            if !change.sent {
                const AREA_SIGN_REACH: i32 = 48;
                let game = &mut canvas.game;
                let here = (game.player.main.x, game.player.main.y);
                let distant_sign = game.nearest_area_sign().filter(|&(x, y)| {
                    distance(here.0, here.1, x, y) > AREA_SIGN_REACH
                });
                if let Some(position) = distant_sign {
                    if game.player.pos_trans_road.is_empty() && now >= self.next_walk {
                        self.next_walk = now + Duration::from_secs(2);
                        self.farm_area_feedback = Some(match game.walk_to_managed_farm_position(
                            &canvas.load_map, position, AREA_SIGN_REACH,
                        ) {
                            Err("no_walkable_route") => format!("chưa có đường tới bảng Khu để chuyển khu {area}"),
                            Ok(()) => {
                                change.walk_destination = Some((game.player.x_stop_move, game.player.y_stop_move));
                                format!("đang tới bảng Khu để chuyển khu {area}")
                            }
                            _ => format!("đang tới bảng Khu để chuyển khu {area}"),
                        });
                    }
                } else if canvas.session.try_send_message(GoiLenhPhu::build_change_area(change.area)) {
                    game.prepare_managed_travel();
                    change.sent = true;
                    change.walk_destination = None;
                    self.next_area = now + Duration::from_secs(5);
                    self.farm_area_feedback = Some(if lowest {
                        format!("đã kiểm tra {} khu, đang chuyển khu {area}", change.areas_checked)
                    } else {
                        format!("chờ máy chủ xác nhận khu {area}")
                    });
                    crate::clib::diagnostics::record(format_args!(
                        "area automatic selection cmd=51 map={map} from={} to={area} at={here:?}",
                        i16::from(current) + 1,
                    ));
                } else {
                    self.farm_area_feedback = Some("chưa gửi được lệnh chuyển khu".into());
                }
            }
            self.farm_area_move = Some(change);
        }
        let text = if lowest && canvas.area_request.is_some_and(|(until, request)| request == YeuCauKhu::Automatic && now < until) {
            Some("đang kiểm tra khu ít người")
        } else {
            self.farm_area_feedback.as_deref()
        };
        if let Some(text) = text {
            if !self.farm_notice.is_empty() { self.farm_notice.push_str(" · "); }
            self.farm_notice.push_str(text);
        }
    }

    fn send(&mut self, phase: TrangThaiPhien, detail: &str) {
        let report = BaoCao {
            version: managed::VERSION,
            phase,
            detail: detail.into(),
            character: None,
            activity: None,
            connection_problem: None,
            proxy_connected: false,
            captcha_pending: false,
            battlefield_verification_pending: false,
            market_sales: None,
            boss_schedule: None,
            enhance_status: None,
            lottery_status: None,
        };
        let _ = managed::write_line(io::stdout().lock(), &report);
        self.last_report = Some(report);
    }
}

pub(super) fn shift_instant(deadline: &mut Instant, paused: Duration) {
    *deadline = deadline.checked_add(paused).unwrap_or(*deadline);
}

pub(super) fn extend_deadline(slot: &mut Option<Instant>, paused: Duration) {
    if let Some(deadline) = slot {
        shift_instant(deadline, paused);
    }
}

fn world_controls_available(canvas: &KhungGame) -> bool {
    let game = &canvas.game;
    canvas.current_dialog.is_none() && !canvas.menu2.is_show_menu && !game.tab_screen.is_show
        && !game.msg_chat.is_show && !game.any_phase4_overlay_open()
}

fn walk_to_exit(canvas: &mut KhungGame, normalized: &str) -> bool {
    let map = &canvas.load_map;
    map.vec_point_change.iter()
        .filter(|exit| exit.name.trim().to_lowercase() == normalized)
        .any(|exit| {
            let y = if exit.dis == 2 { exit.y2 } else { exit.y };
            canvas.game.walk_to_managed_position(map, exit.x, y)
        })
}

fn first_farm_exit<'a>(graph: &'a BTreeMap<String, Vec<String>>, from: &str, to: &str) -> Option<&'a str> {
    let mut visited = BTreeSet::from([from]);
    let mut queue = VecDeque::new();
    for exit in graph.get(from)? {
        if visited.insert(exit) { queue.push_back((exit.as_str(), exit.as_str())); }
    }
    while let Some((map, first)) = queue.pop_front() {
        if map == to { return Some(first); }
        for exit in graph.get(map).into_iter().flatten() {
            if visited.insert(exit) { queue.push_back((exit, first)); }
        }
    }
    None
}

// Walking links from DuLieuFarm.Edges in the Java packet client.
fn farm_portal_destinations(map: i16) -> impl Iterator<Item = i16> {
    include_str!("farm_portals.txt").lines().find_map(|row| {
        let (from, destinations) = row.split_once(',')?;
        (from.parse::<i16>().ok()? == map).then_some(destinations)
    }).into_iter().flat_map(|destinations| destinations.split(',').filter_map(|id| id.parse().ok()))
}

fn static_farm_map_id(name: &str) -> Option<i16> {
    let name = zone_access::folded(name);
    let mut ids = (0..200).filter(|&id| static_farm_map_name(id)
        .is_some_and(|candidate| zone_access::folded(candidate) == name));
    let id = ids.next()?;
    ids.next().is_none().then_some(id)
}

pub(crate) fn boat_destination(map: i16) -> Option<i16> {
    match map {
        19 => Some(67),
        67 => Some(19),
        _ => None,
    }
}

fn walk_farm_hop(canvas: &mut KhungGame, hop: &ChangFarm, now: Instant) -> bool {
    match hop {
        ChangFarm::Portal(exit) => walk_to_exit(canvas, exit),
        ChangFarm::Boat => farm::walk_to_boat(canvas, now),
    }
}

fn farm_area_allowed(map: i16, area: i8, avoided: &BTreeSet<i8>) -> bool {
    // Khu 6 in Rừng Chết is reserved for tuyến buôn.
    (map != 25 || area != 5) && !avoided.contains(&area)
}

fn farm_area_status(statuses: &[i8], area: i8) -> Option<i8> {
    statuses.get(usize::try_from(area).ok()?).copied().filter(|&status| status >= 0)
}

fn choose_area(map: i16, statuses: &[i8], current: i8, target: Option<i8>, avoided: &BTreeSet<i8>) -> Option<i8> {
    if let Some(target) = target {
        return (target != current && farm_area_allowed(map, target, avoided)
            && farm_area_status(statuses, target).is_some()).then_some(target);
    }
    let limit = if farm_area_allowed(map, current, avoided) {
        i16::from(farm_area_status(statuses, current)?)
    } else {
        i16::MAX
    };
    statuses.iter().enumerate().filter_map(|(area, &value)| {
        let area = i8::try_from(area).ok()?;
        // Khu 2 has a separate entry flow.
        (area != current && area != 1 && farm_area_allowed(map, area, avoided)
            && (0..limit).contains(&i16::from(value))).then_some((value, area))
    }).min().map(|(_, area)| area)
}

pub(crate) fn farm_inner_radius(attack_range: i32) -> i32 {
    (attack_range - 8).clamp(1, 48)
}

pub(crate) fn within_farm_radius(point: (i32, i32), center: (i32, i32), radius: i32) -> bool {
    let (dx, dy) = (i64::from(point.0) - i64::from(center.0), i64::from(point.1) - i64::from(center.1));
    let radius = i64::from(radius);
    dx.abs() <= radius && dy.abs() <= radius && dx * dx + dy * dy <= radius * radius
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BaiFarm {
    min_level: i16,
    max_level: i16,
    map: String,
    map_id: Option<i16>,
    area: Option<i8>,
    x: i32,
    y: i32,
}

fn farm_position(positions: &[BaiFarm], level: i16) -> Option<&BaiFarm> {
    positions.iter().filter(|spot| (spot.min_level..=spot.max_level).contains(&level))
        .max_by_key(|spot| spot.min_level)
}

fn farm_positions(profile: &CauHinhFarm) -> Vec<BaiFarm> {
    let mode = profile
        .options
        .get("farm_mode")
        .and_then(|value| value.as_u64())
        .unwrap_or_default();
    if mode == 0 {
        return profile.level_route()
            .split(['\n', '\\'])
            .filter_map(|line| {
                if !line.contains('|') {
                    let mut fields = line.split(',').map(str::trim);
                    let min = fields.next()?.parse::<i16>().ok()?;
                    let max = fields.next()?.parse::<i16>().ok()?;
                    let map_id = fields.next()?.parse::<i16>().ok()?;
                    let area = parse_farm_area(fields.next()?)?;
                    let coordinates = fields.next()?;
                    if min < 0 || min > max || !(0..=999).contains(&map_id) || fields.next().is_some() { return None; }
                    let (x, y) = coordinates.split_once(':')?;
                    let position = format!("{}:{}", tile_pixel(x)?, tile_pixel(y)?);
                    let mut spot = BaiFarm::new(&format!("map {map_id}"), &position, min, max, Some(area))?;
                    spot.map_id = Some(map_id);
                    return Some(spot);
                }
                let mut fields = line.split('|').map(str::trim);
                let (min, max) = fields.next()?.split_once('-')?;
                let min = min.trim().parse::<i16>().ok()?;
                let max = max.trim().parse::<i16>().ok()?;
                let map = fields.next()?;
                let area = parse_farm_area(fields.next()?)?;
                let position = fields.next()?;
                if min > max || min < 0 || fields.next().is_some() {
                    return None;
                }
                // Native Java table: min-max|map ID|legacy area|tile X:tile Y.
                // Older Rust named-map rows store pixels; preserve those units.
                if let Ok(map_id) = map.parse::<i16>() {
                    if !(0..=999).contains(&map_id) { return None; }
                    let (x, y) = position.split_once(':')?;
                    let position = format!("{}:{}", tile_pixel(x)?, tile_pixel(y)?);
                    let mut spot = BaiFarm::new(&format!("map {map_id}"), &position, min, max, Some(area))?;
                    spot.map_id = Some(map_id);
                    return Some(spot);
                }
                BaiFarm::new(map, position, min, max, Some(area))
            })
            .collect();
    }
    let saved_position = |mode_key| {
        let (name, position) = profile.text(&format!("{mode_key}_position"))?.rsplit_once('|')?;
        let (map, area) = if let Some((map, area)) = name.rsplit_once('|') {
            (map, Some(parse_farm_area(area)?))
        } else {
            (name, None)
        };
        let mut spot = BaiFarm::new(map, position, 0, i16::MAX, area)?;
        spot.map_id = profile.options.get(&format!("{mode_key}_map_id")).and_then(|value| value.as_i64())
            .and_then(|value| i16::try_from(value).ok()).filter(|&id| id >= 0).or(spot.map_id);
        Some(spot)
    };
    let spot = match mode {
        1 => saved_position("saved"),
        2 => saved_position("fog"),
        3 => {
            let choice = profile.mine_choice();
            let id = managed::FARM_MINES[choice].0;
            saved_position("mine").filter(|_| profile.saved_mine_choice() == Some(choice))
                .map(|mut spot| {
                    spot.map_id = Some(id);
                    spot
                })
                .or_else(|| saved_position("saved").filter(|spot| spot.map_id == Some(id)))
        }
        _ => None,
    };
    spot.into_iter().collect()
}

fn parse_farm_area(area: &str) -> Option<i8> {
    i8::try_from(area.trim().parse::<u8>().ok()?.checked_sub(1)?).ok()
}

fn tile_pixel(text: &str) -> Option<i32> {
    let tile = text.trim().parse::<u16>().ok()?;
    let pixel = i32::from(tile) * W_TILE;
    (pixel <= i32::from(i16::MAX)).then_some(pixel)
}

impl BaiFarm {
    fn new(
        map: &str,
        coordinates: &str,
        min_level: i16,
        max_level: i16,
        area: Option<i8>,
    ) -> Option<Self> {
        let map = map.trim().to_lowercase();
        let (x, y) = coordinates.split_once(':')?;
        let x = x.trim().parse::<u16>().ok()?.into();
        let y = y.trim().parse::<u16>().ok()?.into();
        if map.is_empty() {
            return None;
        }
        Some(Self {
            min_level,
            max_level,
            map_id: static_farm_map_id(&map),
            map,
            area,
            x,
            y,
        })
    }

    fn matches_map(&self, id: i16, name: &str) -> bool {
        self.map_id.map_or_else(|| zone_access::folded(&self.map) == zone_access::folded(name), |map| map == id)
    }

    fn map_label(&self) -> String {
        self.map_id.map_or_else(|| self.map.clone(), |id| format!("map #{id}"))
    }

}

fn apply_profile(canvas: &mut KhungGame, profile: &CauHinhFarm) {
    let game = &mut canvas.game;
    if game.hud.is_auto_fire {
        game.toggle_auto_fire();
    }
    if game.managed_auto_fire && !profile.attack {
        game.pause_auto_combat();
        if game.pending_attack.as_ref().is_some_and(|attack| attack.managed_auto) {
            game.pending_attack = None;
        }
    }
    game.managed_auto_fire = profile.attack;
    game.auto_combat_engaged = profile.attack;
    game.managed_hide_name = profile.enabled("hide_name");
    game.managed_farm_anchor = None;
    game.managed_ranged_attack = profile.enabled("ranged_attack");
    game.set_managed_target_rotation(profile.enabled("rotate_targets"));
    game.managed_route_pending = false;
    game.managed_farm_paused = false;
    game.managed_attack_range = Some(profile.effective_attack_range());
    game.managed_preferred_monsters = name_list(profile, "prefer");
    game.managed_ignored_monsters = name_list(profile, "ignore");
    game.managed_preferred_drops = if profile
        .options
        .get("loot_priority")
        .and_then(|value| value.as_bool())
        == Some(true)
    {
        name_list(profile, "loot_names")
    } else {
        Vec::new()
    };
    game.auto_hpmp_enabled = profile.heal;
    game.hud.auto_hpmp_active = profile.heal;
    game.auto_hp_pct = i32::from(profile.hp.clamp(10, 90));
    game.auto_mp_pct = i32::from(profile.mp.clamp(10, 90));
    game.auto_get_item_enabled = profile.loot;
    game.managed_pull_drops = profile.loot;
    game.hud.auto_item_active = profile.loot;
    game.auto_item_color_filter = profile.loot_color.clamp(-1, 4);
    game.auto_buff_enabled = profile.buffs;
    game.hud.auto_buff_active = profile.buffs.iter().any(|enabled| *enabled);
    game.refresh_auto_buff_ids();
    game.managed_skill_hotkeys = profile.enabled("hotkeys");
    game.assign_auto_potion_hotkeys();
    canvas.preserve_managed_auto_settings();
}

fn name_list(profile: &CauHinhFarm, key: &str) -> Vec<String> {
    profile
        .options
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .split([',', '\n'])
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
#[path = "managed_client/farm_start_tests.rs"]
mod farm_start_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_to_a_connected_map_uses_the_native_walking_route() {
        use crate::clib::session_me::PhienMang;
        use crate::map::load_map::{CongDoiMap, T_MAP_NORMAL};

        let mut canvas = KhungGame::new(300, 300);
        let (session, _) = PhienMang::recording();
        canvas.session = session;
        canvas.current_screen = LoaiManHinh::Game;
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        canvas.load_map.map_w = 20;
        canvas.load_map.map_h = 20;
        canvas.load_map.max_w_map = 20 * W_TILE;
        canvas.load_map.max_h_map = 20 * W_TILE;
        canvas.load_map.map_type = vec![T_MAP_NORMAL; 400];
        canvas.game.player.main.x = 4 * W_TILE;
        canvas.game.player.main.y = 5 * W_TILE;
        let (x, y) = (9 * W_TILE, 5 * W_TILE);
        canvas.load_map.vec_point_change.push(CongDoiMap {
            x,
            y,
            x2: x + 8,
            y2: y - 18,
            dis: 1,
            f: 1,
            vx: 1,
            vy: 0,
            name: "Cánh Đồng Sói".into(),
        });
        let (_commands, receiver) = mpsc::channel();
        let launch: CauHinhMoGame = serde_json::from_value(serde_json::json!({
            "version": 1, "username": "test", "password": "test", "server": "test",
            "slot": 1, "hidden": true, "compact": false, "width": 300, "height": 300,
            "farm": {"attack": true, "options": {"route": "1-20 | Làng Sói Trắng | 1 | 96:120"}}
        })).unwrap();
        let mut client = ClientTuDong::new(launch, receiver);
        client.farm_positions = farm_positions(&client.launch.farm);
        let now = Instant::now();
        client.start_manual_trip(&mut canvas, "Sa Mạc", now);
        assert!(client.move_notice.as_ref().unwrap().0.contains("không có cổng"));
        assert!(canvas.game.player.pos_trans_road.is_empty());
        canvas.game.auto_combat_engaged = true;
        client.start_manual_trip(&mut canvas, "Cánh Đồng Sói", now);
        assert!(client.update_manual_trip(&mut canvas, false, now));
        assert!(!canvas.game.player.pos_trans_road.is_empty());
        assert_eq!(
            (
                canvas.game.player.x_stop_move,
                canvas.game.player.y_stop_move
            ),
            (x, y)
        );
        assert!(canvas.game.auto_combat_engaged);
        assert!(canvas.game.managed_route_pending);

        canvas.game.remove_change_map();
        canvas.game.player.pos_trans_road.clear();
        canvas.load_map.name_map = "Cánh Đồng Sói".into();
        canvas.load_map.id_map = 2;
        canvas.load_map.vec_point_change[0].name = "Làng Sói Trắng".into();
        canvas.game.player.main.lv = 10;
        apply_profile(&mut canvas, &client.launch.farm);
        client.observe_map(&canvas);
        assert!(!client.update_manual_trip(&mut canvas, false, now));
        client.next_walk = now;
        client.update_farm_route(&mut canvas, now);
        assert!(canvas.game.auto_combat_engaged);
        assert!(canvas.game.managed_route_pending);
        assert!(!canvas.game.player.pos_trans_road.is_empty());

        client.launch.farm.attack = false;
        apply_profile(&mut canvas, &client.launch.farm);
        canvas.game.player.pos_trans_road.clear();
        client.update_farm_actions(&mut canvas, false, now);
        assert!(!canvas.game.auto_combat_engaged);
        assert!(!canvas.game.managed_route_pending);
        assert!(canvas.game.player.pos_trans_road.is_empty());
    }

    #[test]
    fn matching_route_rows_preserve_the_one_based_channel_and_legacy_saved_positions() {
        let mut profile = CauHinhFarm::default();
        profile.options.insert(
            "route".into(),
            "1-20 | Làng Sói | 2 | 240:288\n21-10 | Rừng | 1 | 24:48\n1-20 | Rừng | 0 | 24:48"
                .into(),
        );
        assert_eq!(
            farm_positions(&profile),
            vec![BaiFarm {
                min_level: 1,
                max_level: 20,
                map: "làng sói".into(),
                map_id: None,
                area: Some(1),
                x: 240,
                y: 288,
            }]
        );
        profile.options.insert("farm_mode".into(), 1.into());
        profile
            .options
            .insert("saved_position".into(), "Làng Sói | 240:288".into());
        assert_eq!(farm_positions(&profile)[0].area, None);
        profile
            .options
            .insert("saved_position".into(), "Làng Sói | 2 | 240:288".into());
        assert_eq!(farm_positions(&profile)[0].area, Some(1));
    }

    #[test]
    fn default_level_route_covers_each_level_and_uses_java_pixel_coordinates() {
        let spots = farm_positions(&CauHinhFarm::default());
        assert_eq!(spots.len(), managed::DEFAULT_LEVEL_FARM_ROUTE.lines().count());
        for level in 2..=999 {
            assert_eq!(spots.iter().filter(|spot| (spot.min_level..=spot.max_level).contains(&level)).count(), 1, "level {level}");
        }
        assert_eq!((spots[0].map_id, spots[0].area, spots[0].x, spots[0].y), (Some(3), Some(3), 600, 864));
        assert_eq!(spots.last().unwrap().map_id, Some(98));
        let mut profile = CauHinhFarm::default();
        profile.options.insert("route".into(), "2,4,3,4,25:36\\5,6,4,4,31:30\n".into());
        assert_eq!(farm_positions(&profile).len(), 2);
        profile.options.insert("route".into(), "".into());
        assert!(farm_positions(&profile).is_empty());
    }

    #[test]
    fn mine_route_preserves_old_saves_and_only_uses_coordinates_in_the_selected_mine() {
        let mut profile = CauHinhFarm::default();
        profile.options.insert("farm_mode".into(), 3.into());
        profile.options.insert("mine_position".into(), "Khu Đồi Cát | 2 | 144:168".into());
        let spot = &farm_positions(&profile)[0];
        assert_eq!((spot.map_id, spot.area, spot.x, spot.y), (Some(89), Some(1), 144, 168));
        profile.options.insert("mine_map_id".into(), 21.into());
        assert!(farm_positions(&profile).is_empty());
        profile.options.insert("mine_map_id".into(), 89.into());
        profile.options.insert(managed::MINE_DESTINATION.into(), 90.into());
        assert!(farm_positions(&profile).is_empty());
        profile.options.insert("saved_position".into(), "Khu Thảo Nguyên | 3 | 96:120".into());
        profile.options.insert("saved_map_id".into(), 90.into());
        let spot = &farm_positions(&profile)[0];
        assert_eq!((spot.map_id, spot.area, spot.x, spot.y), (Some(90), Some(2), 96, 120));
    }

    #[test]
    fn native_java_level_rows_match_legacy_csv_but_not_named_map_pixel_rows() {
        let mut profile = CauHinhFarm::default();
        profile.options.insert("route".into(), "2-4|3|4|25:36\\\n13-14|7|4|11:7\\\n133-999|98|4|18:12".into());
        let native = farm_positions(&profile);
        profile.options.insert("route".into(), "2,4,3,4,25:36\n13,14,7,4,11:7\n133,999,98,4,18:12".into());
        assert_eq!(native, farm_positions(&profile));
        assert_eq!((native[1].map_id, native[1].x, native[1].y), (Some(7), 264, 168));
        profile.options.insert("route".into(), "13-14|Cánh Đồng Sói|4|264:168".into());
        let named = farm_positions(&profile);
        assert_eq!((named[0].map_id, named[0].x, named[0].y), (Some(7), 264, 168));
        for invalid in ["14-13|7|4|11:7", "13-14|1000|4|11:7", "13-14|7|4|1366:7", "13-14|7|4|11:7|extra"] {
            profile.options.insert("route".into(), invalid.into());
            assert!(farm_positions(&profile).is_empty(), "invalid row: {invalid}");
        }
    }

    #[test]
    fn farm_uses_an_observed_portal_and_never_switches_to_an_unlisted_area() {
        let graph = BTreeMap::from([
            ("a".into(), vec!["b".into(), "c".into()]),
            ("b".into(), vec!["a".into()]),
            ("c".into(), vec!["d".into()]),
        ]);
        assert_eq!(first_farm_exit(&graph, "a", "d"), Some("c"));
        assert_eq!(first_farm_exit(&graph, "a", "e"), None);
        let avoided = BTreeSet::new();
        assert_eq!(choose_area(1, &[9, 0, 3, 1], 0, None, &avoided), Some(3));
        assert_eq!(choose_area(1, &[9, 0, 3, 1], 0, Some(2), &avoided), Some(2));
        assert_eq!(choose_area(1, &[9, 0, 3, 1], 0, Some(4), &avoided), None);
        assert!(within_farm_radius((60, 80), (0, 0), 100));
        assert!(!within_farm_radius((60, 81), (0, 0), 100));
    }

    #[test]
    fn captcha_shows_window_per_account_setting_and_resumes_auto_after_verification() {
        use crate::clib::session_me::{GoiTin, PhienMang};
        use crate::game_objects::main_object::DoiTuongGame;
        use crate::map::load_map::T_MAP_NORMAL;

        let mut canvas = KhungGame::with_server_discovery(300, 300, false);
        canvas.load_demo_map();
        let (session, _sent) = PhienMang::recording();
        canvas.session = session;
        canvas.wallet_ready = true;
        canvas.load_map.id_map = 1;
        canvas.load_map.name_map = "Làng Sói Trắng".into();
        canvas.load_map.map_w = 20;
        canvas.load_map.map_h = 20;
        canvas.load_map.max_w_map = 20 * W_TILE;
        canvas.load_map.max_h_map = 20 * W_TILE;
        canvas.load_map.map_type = vec![T_MAP_NORMAL; 400];
        canvas.game.player.main.x = 96;
        canvas.game.player.main.y = 120;
        canvas.game.player.main.to_x = 96;
        canvas.game.player.main.to_y = 120;

        let (tx, rx) = mpsc::channel();
        let launch: CauHinhMoGame = serde_json::from_value(serde_json::json!({
            "version": 1,
            "username": "test",
            "password": "secret",
            "server": "Chiến Thần",
            "slot": 1,
            "hidden": true,
            "compact": false,
            "black": true,
            "width": 300,
            "height": 300,
            "farm": {
                "attack": true,
                "options": {
                    "farm_mode": 1,
                    "saved_position": "Làng Sói Trắng | 96:120",
                    "anti_stall": true,
                    "show_window_on_captcha": false
                }
            }
        }))
        .unwrap();
        let mut client = ClientTuDong::new(launch, rx);
        assert!(client.update(&mut canvas));
        assert!(!canvas.game.hud.is_auto_fire);
        assert!(canvas.game.auto_fire_engaged());

        // Spawn a ghost (Diệt Ma) while checkbox is disabled for this account.
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(
            309,
            1,
            3,
            "Ma".into(),
            120,
            120,
            10,
            1,
        ));
        let mut info = GoiTin::new_out(7);
        info.write_short(309);
        info.write_byte(1);
        info.write_short(120);
        info.write_short(120);
        info.write_int(10);
        info.write_int(10);
        info.write_byte(0);
        info.write_int(-3);
        info.write_utf("");
        info.write_short(-1);
        canvas.handle_server_message(info);
        assert!(canvas.captcha_active());
        assert!(client.update(&mut canvas));
        assert!(!client.take_reveal_window());

        // Enabling the checkbox via Command::Apply for this account reveals the window immediately.
        let mut updated_farm = client.launch.farm.clone();
        updated_farm
            .options
            .insert(managed::SHOW_WINDOW_ON_CAPTCHA.into(), true.into());
        tx.send(LenhClient::Apply(Box::new(updated_farm))).unwrap();
        assert!(client.update(&mut canvas));
        assert!(client.take_reveal_window());
        // Does not repeat on subsequent frames for the same ghost.
        assert!(client.update(&mut canvas));
        assert!(!client.take_reveal_window());

        // Simulate stall timer elapsed before verification completes, then remove ghost.
        client.captcha_paused_at = Some(Instant::now() - Duration::from_secs(20));
        let mut removed = GoiTin::new_out(90);
        removed.write_byte(crate::game_objects::main_object::CAT_MONSTER);
        removed.write_short(309);
        canvas.handle_server_message(removed);
        assert!(!canvas.captcha_active());

        assert!(client.update(&mut canvas));
        assert!(!canvas.game.hud.is_auto_fire);
        assert!(canvas.game.auto_fire_engaged());
        assert!(!canvas.game.managed_farm_paused);
        assert_ne!(canvas.game.obj_focus, Some((309, crate::game_objects::main_object::CAT_MONSTER)));
    }

    #[test]
    fn checkbox_ipc_roundtrip_live_toggling_and_manual_ghost_prompt_isolation() {
        use crate::clib::session_me::{GoiTin, PhienMang};
        use crate::game_objects::main_object::DoiTuongGame;

        // Verify per-account Launch & Command::Apply JSON IPC preserves show_window_on_captcha independently.
        let mut farm_on = CauHinhFarm::default();
        farm_on
            .options
            .insert(managed::SHOW_WINDOW_ON_CAPTCHA.into(), true.into());
        let mut farm_off = CauHinhFarm::default();
        farm_off
            .options
            .insert(managed::SHOW_WINDOW_ON_CAPTCHA.into(), false.into());

        let encode_launch = |user: &str, farm: CauHinhFarm| -> CauHinhMoGame {
            let launch = CauHinhMoGame {
                version: managed::VERSION,
                username: user.into(),
                password: "secret".into(),
                server: "Chiến Thần".into(),
                slot: 1,
                proxy: None,
                hidden: true,
                compact: false,
                black: false,
                width: 300,
                height: 300,
                farm,
            };
            let mut wire = Vec::new();
            managed::write_line(&mut wire, &launch).unwrap();
            serde_json::from_slice(wire.trim_ascii_end()).unwrap()
        };

        let launch_on = encode_launch("acc_on", farm_on.clone());
        let launch_off = encode_launch("acc_off", farm_off.clone());
        assert!(launch_on.farm.show_window_on_captcha());
        assert!(!launch_off.farm.show_window_on_captcha());

        let (tx_on, rx_on) = mpsc::channel();
        let (_tx_off, rx_off) = mpsc::channel();
        let mut client_on = ClientTuDong::new(launch_on, rx_on);
        let mut client_off = ClientTuDong::new(launch_off, rx_off);

        let mut canvas = KhungGame::with_server_discovery(300, 300, false);
        canvas.load_demo_map();
        let (session, sent) = PhienMang::recording();
        canvas.session = session;
        canvas.game.add_or_update_object(DoiTuongGame::new_monster(
            309,
            1,
            3,
            "Ma".into(),
            100,
            100,
            10,
            1,
        ));
        let mut info = GoiTin::new_out(7);
        info.write_short(309);
        info.write_byte(1);
        info.write_short(100);
        info.write_short(100);
        info.write_int(10);
        info.write_int(10);
        info.write_byte(0);
        info.write_int(-3);
        info.write_utf("");
        info.write_short(-1);
        canvas.handle_server_message(info);
        assert!(canvas.captcha_active());

        // Account with checkbox checked reveals its window; account with checkbox unchecked does not.
        assert!(client_on.update(&mut canvas));
        assert!(client_on.take_reveal_window());
        assert!(client_off.update(&mut canvas));
        assert!(!client_off.take_reveal_window());

        // Live toggle OFF -> ON via Command::Apply IPC wire format while client is running.
        let mut wire_off = Vec::new();
        managed::write_line(&mut wire_off, &LenhClient::Apply(Box::new(farm_off))).unwrap();
        let cmd_off: LenhClient = serde_json::from_slice(wire_off.trim_ascii_end()).unwrap();
        tx_on.send(cmd_off).unwrap();
        assert!(client_on.update(&mut canvas));
        assert!(!client_on.launch.farm.show_window_on_captcha());
        assert!(!client_on.take_reveal_window());

        let mut wire_on = Vec::new();
        managed::write_line(&mut wire_on, &LenhClient::Apply(Box::new(farm_on))).unwrap();
        let cmd_on: LenhClient = serde_json::from_slice(wire_on.trim_ascii_end()).unwrap();
        tx_on.send(cmd_on).unwrap();
        assert!(client_on.update(&mut canvas));
        assert!(client_on.launch.farm.show_window_on_captcha());
        assert!(client_on.take_reveal_window());
        // Manual GhostPrompt never sends automatic -28 verification packets on its own.
        canvas.update();
        while let Ok(msg) = sent.try_recv() {
            assert_ne!(msg.command, -28);
        }
    }
}
