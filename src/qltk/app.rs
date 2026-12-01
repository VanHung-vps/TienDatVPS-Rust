use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use knight_client::managed::{valid_character_name, DongDiemDanh, LoiKetNoi, CauHinhFarm, TrangThaiPhien, BaoCao, AUTO_CREATE_CHARACTER, NEW_CHARACTER_NAME};

use super::model::{parse_proxies, TaiKhoan, DuLieuQLTK, NhomAcc, GioMoTab, CaiDatQLTK, KhoTaiKhoan};
use super::process::{self, TaiNguyenMay, DieuPhoiGame};

#[path = "view.rs"]
pub(super) mod view;

pub(super) const fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

fn apply_farm_edits(farm: &mut CauHinhFarm, previous: &CauHinhFarm, edited: &CauHinhFarm) {
    macro_rules! apply_fields {
        ($($field:ident),+ $(,)?) => {
            $(if previous.$field != edited.$field { farm.$field = edited.$field; })+
        };
    }
    apply_fields!(attack, attack_range, heal, hp, mp, loot, loot_color);
    for (index, buff) in farm.buffs.iter_mut().enumerate() {
        if previous.buffs[index] != edited.buffs[index] {
            *buff = edited.buffs[index];
        }
    }
    for (key, value) in &edited.options {
        if previous.options.get(key) == Some(value) {
            continue;
        }
        if key == "battle_days" {
            let days = (1..=7).filter(|&day| {
                let next = edited.battle_day_allowed(day);
                if previous.battle_day_allowed(day) != next { next } else { farm.battle_day_allowed(day) }
            }).map(serde_json::Value::from).collect();
            farm.options.insert(key.clone(), serde_json::Value::Array(days));
        } else {
            farm.options.insert(key.clone(), value.clone());
        }
    }
    for key in previous.options.keys().filter(|key| !edited.options.contains_key(*key)) {
        farm.options.remove(key);
    }
}

enum HopThoaiQLTK {
    Account {
        account: Box<TaiKhoan>,
        bulk: String,
        error: String,
    },
    Proxy {
        text: String,
        error: String,
        saved: bool,
    },
    Settings {
        draft: Box<CaiDatQLTK>,
        error: String,
        advanced: bool,
    },
    ThongKeCT { id: u64 },
    Delete,
}

enum KiemTraProxy {
    Unchecked,
    Pending,
    Live(u128),
    Unavailable(String),
    Rejected(String),
}

#[derive(Clone, Copy)]
enum TrangThaiProxy<'a> {
    Live,
    Failed(LoiKetNoi, &'a str),
}

fn connection_label(problem: LoiKetNoi) -> &'static str {
    match problem {
        LoiKetNoi::InvalidCredentials => "Sai TK/MK",
        LoiKetNoi::LoginRejected => "Lỗi đăng nhập",
        LoiKetNoi::ServerConnection => "Lỗi kết nối",
        LoiKetNoi::ProxyUnavailable => "Proxy Die",
        LoiKetNoi::ProxyAuthentication => "Lỗi proxy",
        LoiKetNoi::ProxyDestination => "Lỗi tới game",
    }
}

pub struct QuanLyAcc {
    store: Option<KhoTaiKhoan>,
    data: DuLieuQLTK,
    runtime: DieuPhoiGame,
    stats: TaiNguyenMay,
    selected: BTreeSet<u64>,
    selection_anchor: Option<u64>,
    account_drag: Option<view::KeoChonAcc>,
    page: usize,
    inner: usize,
    mode: usize,
    compact_tools: bool,
    character_name_draft: (BTreeSet<u64>, String),
    attendance_log: Option<(u64, Instant, Vec<DongDiemDanh>)>,
    battle_log: Option<(u64, Instant, Vec<super::panels::DongNhatKyCT>)>,
    dialog: Option<HopThoaiQLTK>,
    notice: String,
    proxy_results: BTreeMap<String, KiemTraProxy>,
    proxy_rx: Option<Receiver<(String, KiemTraProxy)>>,
    refresh_at: Instant,
}

impl QuanLyAcc {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        view::style(&cc.egui_ctx);
        let mut notice = "Chọn tài khoản để mở tab game.".into();
        let (store, data) = match KhoTaiKhoan::open() {
            Ok((store, data)) => (Some(store), data),
            Err(error) => {
                notice = format!("Không mở được kho tài khoản: {error}");
                (None, DuLieuQLTK::default())
            }
        };
        Self::with_data(store, data, notice)
    }

    fn with_data(store: Option<KhoTaiKhoan>, mut data: DuLieuQLTK, notice: String) -> Self {
        let mut runtime = DieuPhoiGame::default();
        if data.settings.restore {
            runtime.enqueue(data.restore_ids.iter().copied());
        } else {
            data.restore_ids.clear();
        }
        Self {
            store,
            runtime,
            data,
            stats: TaiNguyenMay::default(),
            selected: BTreeSet::new(),
            selection_anchor: None,
            account_drag: None,
            page: 0,
            inner: 0,
            mode: 0,
            compact_tools: false,
            character_name_draft: Default::default(),
            attendance_log: None,
            battle_log: None,
            dialog: None,
            notice,
            proxy_results: BTreeMap::new(),
            proxy_rx: None,
            refresh_at: Instant::now(),
        }
    }

    fn group(&self) -> NhomAcc {
        if self.mode == 2 {
            NhomAcc::Pro
        } else {
            NhomAcc::FarmVip
        }
    }

    fn commit(&mut self, data: DuLieuQLTK) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Kho tài khoản chưa mở được.")?;
        store
            .save(&data)
            .map_err(|error| format!("Không lưu được kho: {error}"))?;
        self.data = data;
        Ok(())
    }

    fn tick(&mut self) {
        if Instant::now() >= self.refresh_at {
            self.refresh_at = Instant::now() + Duration::from_millis(300);
            self.stats.update();
            if let Some(store) = &self.store {
                let finished = self.runtime.tick(store.root(), &self.data);
                if finished.iter().any(|id| self.data.restore_ids.contains(id)) {
                    let mut data = self.data.clone();
                    for id in finished {
                        data.restore_ids.remove(&id);
                    }
                    if let Err(error) = self.commit(data) {
                        self.notice = error;
                    }
                }
            } else {
                self.runtime.captcha_alerts.clear();
            }
            for (id, needs_verification) in self.runtime.captcha_alerts.drain(..) {
                let Some(account) = self.data.account(id) else { continue };
                if needs_verification {
                    self.notice = format!(
                        "Tài khoản {} gặp Diệt Ma — hãy nhập mã xác minh trong cửa sổ game.",
                        account.username
                    );
                } else if self.notice.contains("Diệt Ma") {
                    let remaining = self
                        .runtime
                        .sessions
                        .iter()
                        .find_map(|(&other_id, session)| {
                            (other_id != id
                                && !session.stopping()
                                && session.latest.as_ref().is_some_and(|r| r.captcha_pending))
                            .then(|| self.data.account(other_id))
                            .flatten()
                            .filter(|account| {
                                super::model::show_window_on_captcha(
                                    account.farm.as_ref().unwrap_or(&self.data.settings.farm),
                                )
                            })
                        });
                    self.notice = if let Some(other) = remaining {
                        format!(
                            "Tài khoản {} gặp Diệt Ma — hãy nhập mã xác minh trong cửa sổ game.",
                            other.username
                        )
                    } else {
                        format!(
                            "Tài khoản {} đã xác minh Diệt Ma, tiếp tục Auto.",
                            account.username
                        )
                    };
                }
            }
        }
        if let Some(rx) = &self.proxy_rx {
            loop {
                match rx.try_recv() {
                    Ok((address, result)) => {
                        self.proxy_results.insert(address, result);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.proxy_rx = None;
                        break;
                    }
                }
            }
        }
    }

    fn apply_selection(&mut self, id: u64, multiple: bool) {
        self.selection_anchor = Some(id);
        if multiple {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else {
            self.selected.clear();
            self.selected.insert(id);
        }
    }

    fn change_mode(&mut self, mode: usize) {
        if self.mode != mode {
            let previous_group = self.group();
            self.mode = mode;
            self.page = 0;
            self.inner = 0;
            if self.group() != previous_group {
                self.selected.clear();
                self.selection_anchor = None;
            }
            self.account_drag = None;
        }
    }

    fn add_dialog(&mut self) {
        self.dialog = Some(HopThoaiQLTK::Account {
            account: Box::new(TaiKhoan::new(self.group())),
            bulk: String::new(),
            error: String::new(),
        });
    }

    fn edit_dialog(&mut self) {
        let account = if self.selected.len() == 1 {
            self.selected.first().and_then(|id| self.data.account(*id))
        } else {
            None
        };
        if let Some(account) = account {
            if self.runtime.sessions.contains_key(&account.id) || self.runtime.queued(account.id) {
                self.notice = "Dừng tab đã chọn trước khi sửa thông tin đăng nhập.".into();
                return;
            }
            self.dialog = Some(HopThoaiQLTK::Account {
                account: Box::new(account.clone()),
                bulk: String::new(),
                error: String::new(),
            });
        } else {
            self.notice = "Chọn một tài khoản để sửa.".into();
        }
    }

    fn proxy_dialog(&mut self) {
        self.reset_proxy_checks();
        self.proxy_results.extend(
            self.data.proxies.iter().map(|proxy| (proxy.endpoint(), KiemTraProxy::Unchecked)),
        );
        let text = self
            .data
            .proxies
            .iter()
            .map(|proxy| proxy.input_line())
            .collect::<Vec<_>>()
            .join("\n");
        self.dialog = Some(HopThoaiQLTK::Proxy {
            text,
            error: String::new(),
            saved: false,
        });
    }

    fn reset_proxy_checks(&mut self) {
        self.proxy_results.clear();
        self.proxy_rx = None;
    }

    fn check_proxies(&mut self, text: &str) -> Result<(), String> {
        let proxies = parse_proxies(text)?;
        if proxies.is_empty() {
            return Err("Thêm ít nhất một dòng SOCKS5.".into());
        }
        let (tx, rx) = mpsc::channel();
        self.proxy_results = proxies
            .iter()
            .map(|proxy| (proxy.endpoint(), KiemTraProxy::Pending))
            .collect();
        self.proxy_rx = Some(rx);
        std::thread::spawn(move || {
            for proxy in proxies {
                let start = Instant::now();
                let result = match proxy.check(Duration::from_secs(4)) {
                    Ok(()) => KiemTraProxy::Live(start.elapsed().as_millis()),
                    Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                        KiemTraProxy::Rejected(error.to_string())
                    }
                    Err(error) => KiemTraProxy::Unavailable(error.to_string()),
                };
                if tx.send((proxy.endpoint(), result)).is_err() {
                    break;
                }
            }
        });
        Ok(())
    }

    fn open_selected(&mut self) {
        if self.selected.is_empty() {
            self.notice = "Chọn tài khoản trong bảng rồi bấm Chạy.".into();
            return;
        }
        if let Err(error) = process::client_path() {
            self.notice = error.to_string();
            return;
        }
        let mut data = self.data.clone();
        data.restore_ids.extend(&self.selected);
        match self.commit(data) {
            Ok(()) => {
                self.runtime.enqueue(self.selected.iter().copied());
                self.notice = "Đã đưa tài khoản được chọn vào hàng chờ mở game.".into();
            }
            Err(error) => self.notice = error,
        }
    }

    fn stop_selected(&mut self) {
        if self.selected.is_empty() {
            self.notice = "Chọn các tài khoản cần dừng.".into();
            return;
        }
        let mut data = self.data.clone();
        data.restore_ids.retain(|id| !self.selected.contains(id));
        let saved = self.commit(data);
        self.runtime.stop(&self.selected);
        self.notice = match saved {
            Ok(()) => "Đang dừng các tab được chọn.".into(),
            Err(error) => error,
        };
    }

    fn arrange_selected(&mut self) {
        let pids = self
            .runtime
            .sessions
            .iter()
            .filter(|(id, _)| self.selected.is_empty() || self.selected.contains(id))
            .map(|(_, session)| session.pid());
        self.notice = if process::arrange(pids, &self.data.settings) {
            "Đã xếp các cửa sổ game.".into()
        } else {
            "Chưa có cửa sổ game để xếp.".into()
        };
    }

    fn delete_selected(&mut self) -> Result<(), String> {
        if self
            .selected
            .iter()
            .any(|id| self.runtime.sessions.contains_key(id) || self.runtime.queued(*id))
        {
            return Err("Dừng các tab được chọn trước khi xóa tài khoản.".into());
        }
        let mut data = self.data.clone();
        let count = self.selected.len();
        data.accounts
            .retain(|account| !self.selected.contains(&account.id));
        data.restore_ids.retain(|id| !self.selected.contains(id));
        self.commit(data)?;
        self.selected.clear();
        self.selection_anchor = None;
        self.notice = format!("Đã xóa {count} tài khoản.");
        Ok(())
    }

    fn save_account_tools(
        &mut self,
        profile: &CauHinhFarm,
        timing: GioMoTab,
        character_names: Option<&[String]>,
    ) -> Result<(), String> {
        let source = self.selected.first().and_then(|id| self.data.account(*id))
            .ok_or("Không tìm thấy tài khoản cần lưu.")?;
        let defaults = &self.data.settings.farm;
        let previous = source.farm.as_ref().unwrap_or(defaults);
        let previous_timing = self.data.settings.launch_timing(Some(source));
        let mut data = self.data.clone();
        let mut changed_profiles = Vec::new();
        let selected_accounts = data.accounts.iter_mut().enumerate()
            .filter(|(_, account)| self.selected.contains(&account.id))
            .collect::<Vec<_>>();
        if let Some(names) = character_names {
            if names.len() != selected_accounts.len() || !names.iter().all(|name| valid_character_name(name)) {
                return Err("Nhập đủ tên hợp lệ cho các tài khoản đã chọn.".into());
            }
        }
        for (order, (index, account)) in selected_accounts.into_iter().enumerate() {
            let name = character_names.and_then(|names| names.get(order));
            if profile != previous || name.is_some() {
                let current = account.farm.as_ref().unwrap_or(defaults);
                let mut updated = current.clone();
                apply_farm_edits(&mut updated, previous, profile);
                if let Some(name) = name {
                    updated.options.insert(AUTO_CREATE_CHARACTER.into(), true.into());
                    updated.options.insert(NEW_CHARACTER_NAME.into(), name.clone().into());
                }
                if updated != *current {
                    account.farm = Some(updated);
                    changed_profiles.push(index);
                }
            }
            if timing.delay_ms != previous_timing.delay_ms {
                account.delay_ms = Some(timing.delay_ms);
            }
            if timing.safe_start != previous_timing.safe_start {
                account.safe_start = Some(timing.safe_start);
            }
            if timing.timeout_s != previous_timing.timeout_s {
                account.timeout_s = Some(timing.timeout_s);
            }
        }
        self.commit(data)?;
        for index in changed_profiles {
            let account = &self.data.accounts[index];
            if let Some(farm) = &account.farm {
                self.runtime.apply(account.id, farm);
            }
        }
        self.notice = if let Some(names) = character_names {
            format!("Đã gán {} tên theo thứ tự dòng trong bảng.", names.len())
        } else {
            format!("Đã tự lưu cấu hình cho {} tài khoản đã chọn.", self.selected.len())
        };
        Ok(())
    }

    fn proxy_status<'a>(&'a self, endpoint: Option<&str>, report: Option<&'a BaoCao>) -> Option<TrangThaiProxy<'a>> {
        let endpoint = endpoint?;
        if let Some(report) = report {
            match report.connection_problem {
                Some(problem @ (LoiKetNoi::ProxyUnavailable | LoiKetNoi::ProxyAuthentication
                    | LoiKetNoi::ProxyDestination)) => {
                    return Some(TrangThaiProxy::Failed(problem, &report.detail));
                }
                Some(LoiKetNoi::InvalidCredentials | LoiKetNoi::LoginRejected)
                    if report.phase == TrangThaiPhien::NeedsAttention => return Some(TrangThaiProxy::Live),
                _ if report.proxy_connected || report.phase == TrangThaiPhien::Online => return Some(TrangThaiProxy::Live),
                _ => {}
            }
        }
        match self.proxy_results.get(endpoint)? {
            KiemTraProxy::Live(_) => Some(TrangThaiProxy::Live),
            KiemTraProxy::Unavailable(detail) => Some(TrangThaiProxy::Failed(LoiKetNoi::ProxyUnavailable, detail)),
            KiemTraProxy::Rejected(detail) => Some(TrangThaiProxy::Failed(LoiKetNoi::ProxyAuthentication, detail)),
            KiemTraProxy::Pending | KiemTraProxy::Unchecked => None,
        }
    }

    fn row_status(&self, account: &TaiKhoan) -> (&'static str, bool, Option<&str>) {
        let id = account.id;
        if let Some(session) = self.runtime.sessions.get(&id) {
            if session.stopping() {
                return ("Đang dừng", false, None);
            }
            if let Some(status) = &session.latest {
                if matches!(status.phase, TrangThaiPhien::LoggingIn | TrangThaiPhien::Selecting | TrangThaiPhien::Entering)
                    && session.startup_timed_out(self.data.settings.launch_timing(Some(account)).timeout_s.clamp(15, 120))
                {
                    return ("Quá giờ vào", false, Some("Chưa vào game trong thời gian chờ đã cài."));
                }
                let attention = (status.phase == TrangThaiPhien::NeedsAttention).then_some(status.detail.as_str());
                return (
                    match status.phase {
                        TrangThaiPhien::Opening => "Đang mở",
                        TrangThaiPhien::LoggingIn => "Đang đăng nhập",
                        TrangThaiPhien::Selecting => "Đang chọn NV",
                        TrangThaiPhien::Entering => "Đang vào game",
                        TrangThaiPhien::Online if status.battlefield_verification_pending => "Mã CT",
                        TrangThaiPhien::Online if status.captcha_pending => "Diệt Ma",
                        TrangThaiPhien::Online => "Đang chạy",
                        TrangThaiPhien::Reconnecting => "Kết nối lại",
                        TrangThaiPhien::NeedsAttention => match status.connection_problem {
                            Some(problem) => connection_label(problem),
                            None if LoiKetNoi::login_rejection(&status.detail) == LoiKetNoi::InvalidCredentials => "Sai TK/MK",
                            None => "Lỗi vào game",
                        },
                        TrangThaiPhien::LevelHeld => "Đạt mốc",
                    },
                    status.phase == TrangThaiPhien::Online,
                    attention,
                );
            }
            return ("Đang mở", false, None);
        }
        if self.runtime.queued(id) {
            return ("Đang chờ", false, None);
        }
        if let Some(detail) = self.runtime.errors.get(&id) {
            return ("Lỗi mở tab", false, Some(detail));
        }
        ("OFF", false, None)
    }
}

impl eframe::App for QuanLyAcc {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.tick();
        self.draw(ctx);
        ctx.request_repaint_after(Duration::from_millis(300));
    }
}
