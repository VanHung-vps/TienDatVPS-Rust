use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use knight_client::managed::{self, LenhClient as GameCommand, CauHinhFarm, CauHinhMoGame, TrangThaiPhien, BaoCao};
use knight_client::market::{PhanHoiHanhTrang, AnhTuiDo};
use knight_client::proxy::MayChuProxy;
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM, RECT};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetWindow, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowPos,
    ShowWindow, ShowWindowAsync, SystemParametersInfoW, GW_OWNER, SPI_GETWORKAREA,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
};

use super::model::{show_window_on_captcha, TaiKhoan, DuLieuQLTK, LuaChonProxy, CaiDatQLTK};

pub struct PhienGame {
    child: Child,
    input: Option<ChildStdin>,
    reports: Receiver<TinTuGame>,
    pub latest: Option<BaoCao>,
    pub proxy_endpoint: Option<String>,
    pub market_scan: QuetHanhTrang,
    market_scan_id: u64,
    pub online_once: bool,
    gold_baseline: Option<MocVang>,
    stopping: Option<Instant>,
    opening_since: Instant,
    window_shown_at_launch: bool,
    observed_window_shown: Option<bool>,
    window_request: Option<YeuCauCuaSo>,
    captcha_window_requested: bool,
    battlefield_window_requested: bool,
}

enum TinTuGame {
    Status(BaoCao),
    Inventory(PhanHoiHanhTrang),
}

#[derive(Default)]
pub enum QuetHanhTrang {
    #[default]
    Idle,
    Waiting { id: u64, until: Instant },
    Ready { snapshot: AnhTuiDo, received: Instant },
    Error(String),
}

#[derive(Clone, Copy)]
struct YeuCauCuaSo {
    shown: bool,
    activate: bool,
}

struct MocVang {
    character: String,
    balance: i64,
    at: Instant,
}

impl MocVang {
    fn per_hour(&self, balance: i64, now: Instant) -> Option<i128> {
        let elapsed = now.duration_since(self.at).as_secs();
        if elapsed < 60 {
            return None;
        }
        let change = i128::from(balance) - i128::from(self.balance);
        Some(change * 3600 / i128::from(elapsed))
    }
}

impl PhienGame {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn stopping(&self) -> bool {
        self.stopping.is_some()
    }

    pub fn startup_timed_out(&self, seconds: u32) -> bool {
        !self.online_once && self.opening_since.elapsed() >= Duration::from_secs(u64::from(seconds))
    }

    pub fn window_shown(&self) -> Option<bool> {
        (!self.stopping()).then(|| {
            self.window_request
                .map(|request| request.shown)
                .or(self.observed_window_shown)
                .unwrap_or(self.window_shown_at_launch)
        })
    }

    pub fn gold_per_hour(&self, now: Instant) -> Option<i128> {
        let character = self.latest.as_ref()?.character.as_ref().filter(|c| c.wallet_ready)?;
        self.gold_baseline.as_ref()?.per_hour(character.gold, now)
    }

    fn send(&mut self, command: &GameCommand) -> io::Result<()> {
        let input = self
            .input
            .as_mut()
            .ok_or_else(|| io::Error::other("Tab game đã đóng"))?;
        managed::write_line(input, command)
    }

    fn stop(&mut self) {
        let _ = self.send(&GameCommand::Stop);
        self.input = None;
        self.stopping = Some(Instant::now());
    }
}

pub struct DieuPhoiGame {
    pub sessions: BTreeMap<u64, PhienGame>,
    pub errors: BTreeMap<u64, String>,
    pub level_holds: BTreeMap<u64, String>,
    pub captcha_alerts: Vec<(u64, bool)>,
    queue: VecDeque<u64>,
    next: Instant,
    gate: Option<(u64, Instant)>,
    rotation: usize,
    retries: BTreeMap<u64, u8>,
}

impl Default for DieuPhoiGame {
    fn default() -> Self {
        Self {
            sessions: BTreeMap::new(),
            errors: BTreeMap::new(),
            level_holds: BTreeMap::new(),
            captcha_alerts: Vec::new(),
            queue: VecDeque::new(),
            next: Instant::now(),
            gate: None,
            rotation: 0,
            retries: BTreeMap::new(),
        }
    }
}

impl DieuPhoiGame {
    pub fn queued(&self, id: u64) -> bool {
        self.queue.contains(&id)
    }

    pub fn set_windows_shown(&mut self, account: Option<u64>, shown: bool) {
        for (&id, session) in &mut self.sessions {
            if !session.stopping() && account.is_none_or(|target| target == id) {
                session.window_request = Some(YeuCauCuaSo { shown, activate: account.is_some() });
            }
        }
        self.refresh_windows();
    }

    fn refresh_windows(&mut self) {
        let active = self.sessions.values().filter(|session| !session.stopping());
        let windows = find_windows(active.map(PhienGame::pid));
        for session in self.sessions.values_mut().filter(|session| !session.stopping()) {
            let hwnd = windows.get(&session.pid()).copied();
            session.observed_window_shown = hwnd.map(window_is_shown);
            if let (Some(hwnd), Some(request)) = (hwnd, session.window_request) {
                if set_window_shown(hwnd, request) {
                    session.observed_window_shown = Some(request.shown);
                    session.window_request = None;
                }
            }
        }
    }

    pub fn enqueue(&mut self, ids: impl IntoIterator<Item = u64>) {
        for id in ids {
            if !self.sessions.contains_key(&id) && !self.queued(id) {
                self.errors.remove(&id);
                self.level_holds.remove(&id);
                self.retries.remove(&id);
                self.queue.push_back(id);
            }
        }
    }

    pub fn apply(&mut self, id: u64, farm: &CauHinhFarm) {
        if let Some(session) = self.sessions.get_mut(&id).filter(|session| !session.stopping()) {
            if let Err(err) = session.send(&GameCommand::Apply(Box::new(farm.clone()))) {
                self.errors.insert(id, err.to_string());
            }
        }
    }

    pub fn move_to_map(&mut self, id: u64, name: &str) -> io::Result<()> {
        self.online_session(id)?.send(&GameCommand::MoveToMap(name.to_owned()))
    }

    pub fn scan_market_inventory(&mut self, id: u64) -> io::Result<()> {
        let session = self.online_session(id)?;
        session.market_scan_id = session.market_scan_id.wrapping_add(1);
        let id = session.market_scan_id;
        session.send(&GameCommand::ScanMarketInventory(id))?;
        session.market_scan = QuetHanhTrang::Waiting { id, until: Instant::now() + Duration::from_secs(4) };
        Ok(())
    }

    pub fn invite_market_buyer(&mut self, id: u64) -> io::Result<()> {
        self.online_session(id)?.send(&GameCommand::InviteMarketBuyer)
    }

    fn online_session(&mut self, id: u64) -> io::Result<&mut PhienGame> {
        self.sessions.get_mut(&id).filter(|session| !session.stopping()
            && session.latest.as_ref().is_some_and(|report| report.phase == TrangThaiPhien::Online))
            .ok_or_else(|| io::Error::other("Tài khoản đã chọn chưa vào game."))
    }

    pub fn stop(&mut self, ids: &std::collections::BTreeSet<u64>) {
        self.queue.retain(|id| !ids.contains(id));
        for id in ids {
            if let Some(session) = self.sessions.get_mut(id) {
                session.stop();
            }
            self.errors.remove(id);
            self.retries.remove(id);
        }
    }

    pub fn tick(&mut self, root: &Path, data: &DuLieuQLTK) -> Vec<u64> {
        let now = Instant::now();
        let mut finished = Vec::new();
        let mut done = Vec::new();
        let mut alerts = Vec::new();
        for (&id, session) in &mut self.sessions {
            let output_closed = loop {
                let output = match session.reports.try_recv() {
                    Ok(output) => output,
                    Err(error) => break error == TryRecvError::Disconnected,
                };
                let report = match output {
                    TinTuGame::Status(report) => report,
                    TinTuGame::Inventory(reply) => {
                        if matches!(session.market_scan, QuetHanhTrang::Waiting { id, .. } if id == reply.inventory_request) {
                            session.market_scan = match reply.inventory {
                                Ok(snapshot) => QuetHanhTrang::Ready { snapshot, received: now },
                                Err(message) => QuetHanhTrang::Error(message),
                            };
                        }
                        continue;
                    }
                };
                if report.phase != TrangThaiPhien::Online && matches!(session.market_scan, QuetHanhTrang::Ready { .. }) {
                    session.market_scan = QuetHanhTrang::Idle;
                }
                session.online_once |= report.phase == TrangThaiPhien::Online;
                if report.phase == TrangThaiPhien::LevelHeld {
                    self.level_holds.insert(id, report.detail.clone());
                    session.input = None;
                    session.stopping.get_or_insert(now);
                }
                if session.captcha_window_requested && !report.captcha_pending {
                    alerts.push((id, false));
                }
                session.captcha_window_requested &= report.captcha_pending;
                session.battlefield_window_requested &= report.battlefield_verification_pending;
                if let Some(character) = report.character.as_ref().filter(|c| c.wallet_ready && !c.name.is_empty()) {
                    if session.gold_baseline.as_ref().is_none_or(|start| start.character != character.name) {
                        session.gold_baseline = Some(MocVang {
                            character: character.name.clone(),
                            balance: character.gold,
                            at: now,
                        });
                    }
                }
                session.latest = Some(report);
            };
            if matches!(session.market_scan, QuetHanhTrang::Waiting { until, .. } if now >= until) {
                session.market_scan = QuetHanhTrang::Error("Tab game chưa trả hành trang. Bấm quét lại.".into());
            }
            let show_captcha = data.account(id).is_some_and(|account| {
                show_window_on_captcha(account.farm.as_ref().unwrap_or(&data.settings.farm))
            });
            let reveal_battlefield = !session.stopping() && !session.battlefield_window_requested
                && session.latest.as_ref().is_some_and(|report| report.battlefield_verification_pending);
            let mut reveal_window = reveal_battlefield;
            session.battlefield_window_requested |= reveal_battlefield;
            if !show_captcha {
                session.captcha_window_requested = false;
            } else if !session.stopping()
                && !session.captcha_window_requested
                && session.latest.as_ref().is_some_and(|report| report.captcha_pending)
            {
                reveal_window = true;
                session.captcha_window_requested = true;
                alerts.push((id, true));
            }
            if reveal_window {
                unsafe {
                    AllowSetForegroundWindow(session.pid());
                }
                session.window_request = Some(YeuCauCuaSo { shown: true, activate: true });
            }
            if !session.stopping()
                && session.latest.is_none()
                && session.opening_since.elapsed() > Duration::from_secs(15)
            {
                self.errors.insert(
                    id,
                    "Client Knight không trả trạng thái QLTK. Kiểm tra đúng bản client đi kèm."
                        .into(),
                );
                session.stop();
            }
            if session
                .stopping
                .is_some_and(|sent| now.duration_since(sent) > Duration::from_secs(3))
            {
                let _ = session.child.kill();
            }
            match session.child.try_wait() {
                // Let the reader deliver the final status before discarding the session.
                Ok(Some(exit)) if output_closed => {
                    finished.push((id, session.stopping(), !exit.success(), session.online_once))
                }
                Err(_) => finished.push((id, session.stopping(), true, false)),
                Ok(_) => {}
            }
        }
        for (id, stopping, failed, online) in finished {
            self.sessions.remove(&id);
            let retry = self.retries.entry(id).or_default();
            if failed && !stopping && online && data.settings.restore && *retry < 2 {
                *retry += 1;
                self.next = self.next.max(now + Duration::from_secs(5));
                self.queue.push_back(id);
            } else {
                if failed && !stopping {
                    self.errors.insert(
                        id,
                        "Tiến trình Knight đã thoát hoặc không hỗ trợ kết nối QLTK.".into(),
                    );
                }
                done.push(id);
            }
        }
        self.captcha_alerts.extend(alerts);
        self.refresh_windows();
        if now < self.next {
            return done;
        }
        if data
            .settings
            .multi_tab
            .is_some_and(|limit| limit > 0 && self.sessions.len() >= limit)
        {
            return done;
        }
        if let Some((id, until)) = self.gate {
            let phase = self
                .sessions
                .get(&id)
                .and_then(|s| s.latest.as_ref())
                .map(|s| s.phase);
            if self.sessions.contains_key(&id)
                && now < until
                && !matches!(phase, Some(TrangThaiPhien::Online | TrangThaiPhien::NeedsAttention))
            {
                return done;
            }
            self.gate = None;
        }
        let Some(id) = self.queue.pop_front() else {
            return done;
        };
        let Some(account) = data.account(id) else {
            done.push(id);
            return done;
        };
        let busy = self
            .sessions
            .keys()
            .filter_map(|id| data.account(*id))
            .any(|other| {
                other.username.to_lowercase() == account.username.to_lowercase()
                    && other.server.eq_ignore_ascii_case(&account.server)
            });
        if busy {
            self.errors.insert(
                id,
                "Tài khoản này đang mở ở một ô khác trên cùng máy chủ.".into(),
            );
            done.push(id);
            return done;
        }
        match self.open(root, data, account) {
            Ok(session) => {
                self.sessions.insert(id, session);
                let timing = data.settings.launch_timing(Some(account));
                self.next =
                    now + Duration::from_millis(u64::from(timing.delay_ms.clamp(500, 60_000)));
                if timing.safe_start {
                    self.gate = Some((
                        id,
                        now + Duration::from_secs(u64::from(timing.timeout_s.clamp(15, 120))),
                    ));
                }
            }
            Err(error) => {
                self.errors.insert(id, error.to_string());
                done.push(id);
            }
        }
        done
    }

    fn open(&mut self, root: &Path, data: &DuLieuQLTK, account: &TaiKhoan) -> io::Result<PhienGame> {
        let proxy = self.proxy_for(data, &account.proxy)?;
        let proxy_endpoint = proxy.as_ref().map(MayChuProxy::endpoint);
        let settings = &data.settings;
        let exe = client_path()?;
        let rms = root.join("rms").join(account.id.to_string());
        std::fs::create_dir_all(&rms)?;
        let mut child = Command::new(exe)
            .arg("--qltk-session")
            .env("KNIGHT_CLIENT_RMS_DIR", rms)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let Some(mut input) = child.stdin.take() else {
            let _ = child.kill();
            return Err(io::Error::other("Không mở được kênh điều khiển Knight"));
        };
        let launch = CauHinhMoGame {
            version: managed::VERSION,
            username: account.username.clone(),
            password: account.password.clone(),
            server: account.server.clone(),
            slot: account.slot,
            proxy,
            hidden: settings.hidden,
            compact: settings.compact,
            black: settings.black,
            width: settings.width,
            height: settings.height,
            farm: account
                .farm
                .clone()
                .unwrap_or_else(|| settings.farm.clone()),
        };
        if let Err(error) = managed::write_line(&mut input, &launch) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let Some(output) = child.stdout.take() else {
            let _ = child.kill();
            return Err(io::Error::other("Không đọc được trạng thái Knight"));
        };
        let (tx, reports) = mpsc::channel();
        std::thread::spawn(move || {
            for line in io::BufReader::new(output).lines().map_while(Result::ok) {
                let message = if let Ok(report) = serde_json::from_str::<BaoCao>(&line) {
                    (report.version == managed::VERSION).then_some(TinTuGame::Status(report))
                } else if let Ok(reply) = serde_json::from_str::<PhanHoiHanhTrang>(&line) {
                    (reply.version == managed::VERSION).then_some(TinTuGame::Inventory(reply))
                } else { None };
                if message.is_some_and(|message| tx.send(message).is_err()) { break; }
            }
        });
        Ok(PhienGame {
            child,
            input: Some(input),
            reports,
            latest: None,
            proxy_endpoint,
            market_scan: QuetHanhTrang::Idle,
            market_scan_id: 0,
            online_once: false,
            gold_baseline: None,
            stopping: None,
            opening_since: Instant::now(),
            window_shown_at_launch: !settings.hidden,
            observed_window_shown: None,
            window_request: None,
            captcha_window_requested: false,
            battlefield_window_requested: false,
        })
    }

    fn proxy_for(&mut self, data: &DuLieuQLTK, policy: &LuaChonProxy) -> io::Result<Option<MayChuProxy>> {
        match policy {
            LuaChonProxy::Direct => Ok(None),
            LuaChonProxy::Fixed(endpoint) => data
                .proxies
                .iter()
                .find(|p| p.endpoint() == *endpoint)
                .cloned()
                .map(Some)
                .ok_or_else(|| io::Error::other("Proxy của tài khoản đã bị xóa khỏi kho")),
            LuaChonProxy::Pool => {
                let count = data.proxies.len();
                if count == 0 {
                    return Err(io::Error::other("Kho proxy trống"));
                }
                let proxy = data.proxies[self.rotation % count].clone();
                self.rotation = self.rotation.wrapping_add(1);
                Ok(Some(proxy))
            }
        }
    }
}

impl Drop for DieuPhoiGame {
    fn drop(&mut self) {
        for session in self.sessions.values_mut() {
            session.stop();
        }
    }
}

pub fn client_path() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?.with_file_name("knight_client.exe");
    if !exe.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Thiếu knight_client.exe trong thư mục Tiến Đạt VPS.",
        ));
    }
    Ok(exe)
}

fn find_windows(pids: impl IntoIterator<Item = u32>) -> BTreeMap<u32, HWND> {
    struct TimCuaSo {
        remaining: BTreeSet<u32>,
        found: BTreeMap<u32, HWND>,
    }
    unsafe extern "system" fn find(hwnd: HWND, info: LPARAM) -> i32 {
        let search = unsafe { &mut *(info as *mut TimCuaSo) };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if search.remaining.contains(&pid)
            && unsafe { GetWindow(hwnd, GW_OWNER).is_null() && GetWindowTextLengthW(hwnd) > 0 }
        {
            search.remaining.remove(&pid);
            search.found.insert(pid, hwnd);
            if search.remaining.is_empty() { return 0; }
        }
        1
    }
    let mut search = TimCuaSo { remaining: pids.into_iter().collect(), found: BTreeMap::new() };
    if !search.remaining.is_empty() {
        // The synchronous callback receives a pointer valid throughout EnumWindows.
        unsafe { EnumWindows(Some(find), (&mut search as *mut TimCuaSo) as LPARAM); }
    }
    search.found
}

fn window_is_shown(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 }
}

fn set_window_shown(hwnd: HWND, request: YeuCauCuaSo) -> bool {
    unsafe {
        if !request.shown && IsWindowVisible(hwnd) == 0 {
            return true;
        }
        if request.shown && !request.activate && window_is_shown(hwnd) {
            return true;
        }
        let posted = if !request.shown {
            ShowWindowAsync(hwnd, SW_HIDE) != 0
        } else if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE) != 0
        } else if !window_is_shown(hwnd) {
            ShowWindowAsync(
                hwnd,
                if request.activate {
                    SW_SHOW
                } else {
                    SW_SHOWNOACTIVATE
                },
            ) != 0
        } else {
            true
        };
        if posted && request.shown && request.activate {
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
        }
        posted
    }
}

pub fn arrange(pids: impl IntoIterator<Item = u32>, settings: &CaiDatQLTK) -> bool {
    let pids: Vec<_> = pids.into_iter().collect();
    let found = find_windows(pids.iter().copied());
    let windows: Vec<_> = pids.iter().filter_map(|pid| found.get(pid).copied()).collect();
    if windows.is_empty() {
        return false;
    }
    let mut area = RECT {
        left: 0,
        right: 1080,
        top: 0,
        bottom: 750,
    };
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
    }
    let width =
        (settings.width.clamp(300, 1920) as i32 + 16).min((area.right - area.left).max(316));
    let height =
        (settings.height.clamp(300, 1400) as i32 + 38).min((area.bottom - area.top).max(338));
    let columns = ((area.right - area.left) / width).max(1);
    let rows = ((area.bottom - area.top) / height).max(1);
    for (index, hwnd) in windows.into_iter().enumerate() {
        let index = index as i32;
        let x = area.left + (index % columns) * width;
        let y = area.top + (index / columns % rows) * height;
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    true
}

#[derive(Default)]
pub struct TaiNguyenMay {
    previous: Option<(u64, u64)>,
    pub cpu: u32,
    pub ram: u32,
}

impl TaiNguyenMay {
    pub fn update(&mut self) {
        let empty = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut idle, mut kernel, mut user) = (empty, empty, empty);
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            let sample = (ticks(idle), ticks(kernel) + ticks(user));
            if let Some((old_idle, old_total)) = self.previous.replace(sample) {
                let total = sample.1.saturating_sub(old_total);
                if total > 0 {
                    let used = total.saturating_sub(sample.0.saturating_sub(old_idle));
                    self.cpu = (used * 100 / total).min(100) as u32;
                }
            }
        }
        let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        memory.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
            self.ram = memory.dwMemoryLoad;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_game_window_can_be_found_shown_and_hidden_again() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, MSG, PM_REMOVE,
            SW_MINIMIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        };

        struct CuaSoThu(HWND);
        impl Drop for CuaSoThu {
            fn drop(&mut self) { unsafe { DestroyWindow(self.0); } }
        }

        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let title: Vec<u16> = "QLTK visibility test\0".encode_utf16().collect();
        let null = std::ptr::null_mut();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), title.as_ptr(),
                WS_POPUP, -32000, -32000, 32, 32, null, null, null, std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "create a test window");
        let _fixture = CuaSoThu(hwnd);
        assert_eq!(find_windows([std::process::id()]).get(&std::process::id()), Some(&hwnd));
        assert!(!window_is_shown(hwnd));
        let wait_for = |matches_state: &dyn Fn() -> bool| {
            let until = Instant::now() + Duration::from_secs(1);
            while !matches_state() && Instant::now() < until {
                let mut message: MSG = unsafe { std::mem::zeroed() };
                while unsafe { PeekMessageW(&mut message, hwnd, 0, 0, PM_REMOVE) } != 0 {
                    unsafe { DispatchMessageW(&message); }
                }
                std::thread::yield_now();
            }
            assert!(matches_state(), "window did not reach the requested state");
        };
        assert!(set_window_shown(hwnd, YeuCauCuaSo { shown: true, activate: false }));
        wait_for(&|| window_is_shown(hwnd));
        unsafe { ShowWindow(hwnd, SW_MINIMIZE); }
        assert!(!window_is_shown(hwnd));
        assert!(set_window_shown(hwnd, YeuCauCuaSo { shown: false, activate: false }));
        wait_for(&|| unsafe { IsWindowVisible(hwnd) == 0 });
        assert!(set_window_shown(hwnd, YeuCauCuaSo { shown: true, activate: true }));
        wait_for(&|| window_is_shown(hwnd));
        // Already-shown windows still accept an activation request to raise to the front.
        assert!(set_window_shown(hwnd, YeuCauCuaSo { shown: true, activate: true }));
        wait_for(&|| window_is_shown(hwnd));
    }

    #[test]
    fn gold_rate_uses_net_change_from_the_confirmed_opening_balance() {
        let at = Instant::now();
        let baseline = MocVang { character: "fixture".into(), balance: 112_410, at };
        assert_eq!(baseline.per_hour(112_910, at + Duration::from_secs(59)), None);
        assert_eq!(baseline.per_hour(112_410, at + Duration::from_secs(60)), Some(0));
        assert_eq!(baseline.per_hour(112_910, at + Duration::from_secs(120)), Some(15_000));
        assert_eq!(baseline.per_hour(112_110, at + Duration::from_secs(120)), Some(-9_000));
    }
}
