use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use knight_client::{managed::CauHinhFarm, proxy::MayChuProxy, vault};
use knight_client::server_catalog::{is_bach_ho, BACH_HO_NAME};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

pub(super) use knight_client::managed::SHOW_WINDOW_ON_CAPTCHA;

pub(super) fn show_window_on_captcha(farm: &CauHinhFarm) -> bool {
    farm.show_window_on_captcha()
}

pub const SERVERS: [&str; 9] = [
    "Chiến Thần",
    "Rồng Lửa",
    "Global Server",
    "Phượng Hoàng",
    "Nhân Mã",
    "Kì Lân",
    "Thiên Hà",
    "Thách Đấu",
    BACH_HO_NAME,
];

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum NhomAcc {
    #[default]
    FarmVip,
    Pro,
}

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum LuaChonProxy {
    #[default]
    Direct,
    Pool,
    Fixed(String),
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TaiKhoan {
    pub id: u64,
    pub username: String,
    pub password: String,
    pub server: String,
    pub slot: u8,
    pub group: NhomAcc,
    pub proxy: LuaChonProxy,
    pub farm: Option<CauHinhFarm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_start: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_s: Option<u32>,
}

impl TaiKhoan {
    pub fn new(group: NhomAcc) -> Self {
        Self {
            server: SERVERS[0].into(),
            slot: 1,
            group,
            ..Self::default()
        }
    }

    pub fn validate(&mut self) -> Result<(), String> {
        self.username = self.username.trim().to_owned();
        self.server = self.server.trim().to_owned();
        self.normalize_server();
        if self.username.is_empty() || self.password.trim().is_empty() {
            return Err("Tài khoản và mật khẩu không được để trống.".into());
        }
        if self.username.len() > 120
            || self.password.len() > 200
            || self.username.contains(char::is_control)
            || self.password.contains(char::is_control)
        {
            return Err("Tài khoản hoặc mật khẩu có ký tự hoặc độ dài không hợp lệ.".into());
        }
        if !SERVERS
            .iter()
            .any(|server| server.eq_ignore_ascii_case(&self.server))
        {
            return Err("Máy chủ chưa có trong danh sách Knight.".into());
        }
        if !(1..=3).contains(&self.slot) {
            return Err("Chọn ô nhân vật 1, 2 hoặc 3.".into());
        }
        Ok(())
    }

    fn normalize_server(&mut self) {
        if self.server != BACH_HO_NAME && is_bach_ho(&self.server) {
            self.server = BACH_HO_NAME.into();
        }
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct CaiDatQLTK {
    pub delay_ms: u32,
    pub safe_start: bool,
    pub timeout_s: u32,
    pub hidden: bool,
    pub compact: bool,
    pub black: bool,
    pub multi_tab: Option<usize>,
    pub restore: bool,
    pub width: u32,
    pub height: u32,
    pub farm: CauHinhFarm,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GioMoTab {
    pub delay_ms: u32,
    pub safe_start: bool,
    pub timeout_s: u32,
}

impl CaiDatQLTK {
    pub fn launch_timing(&self, account: Option<&TaiKhoan>) -> GioMoTab {
        GioMoTab {
            delay_ms: account.and_then(|a| a.delay_ms).unwrap_or(self.delay_ms),
            safe_start: account
                .and_then(|a| a.safe_start)
                .unwrap_or(self.safe_start),
            timeout_s: account.and_then(|a| a.timeout_s).unwrap_or(self.timeout_s),
        }
    }
}

impl Default for CaiDatQLTK {
    fn default() -> Self {
        Self {
            delay_ms: 3000,
            safe_start: false,
            timeout_s: 90,
            hidden: false,
            compact: false,
            black: false,
            multi_tab: None,
            restore: false,
            width: 300,
            height: 300,
            farm: CauHinhFarm::default(),
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DuLieuQLTK {
    pub accounts: Vec<TaiKhoan>,
    pub proxies: Vec<MayChuProxy>,
    pub settings: CaiDatQLTK,
    pub restore_ids: BTreeSet<u64>,
    next_id: u64,
}

impl DuLieuQLTK {
    pub fn account(&self, id: u64) -> Option<&TaiKhoan> {
        self.accounts.iter().find(|account| account.id == id)
    }

    pub fn save_account(&mut self, mut edited: TaiKhoan) -> Result<u64, String> {
        edited.validate()?;
        if self.accounts.iter().any(|a| {
            a.id != edited.id
                && a.group == edited.group
                && a.slot == edited.slot
                && a.username.to_lowercase() == edited.username.to_lowercase()
                && a.server.to_lowercase() == edited.server.to_lowercase()
        }) {
            return Err("Trùng tài khoản, máy chủ và ô nhân vật.".into());
        }
        if edited.id == 0 {
            self.next_id = self
                .next_id
                .max(self.accounts.iter().map(|a| a.id).max().unwrap_or(0));
            self.next_id = self
                .next_id
                .checked_add(1)
                .ok_or("Kho tài khoản đã hết mã.")?;
            edited.id = self.next_id;
            self.accounts.push(edited);
            return Ok(self.next_id);
        }
        let target = self
            .accounts
            .iter_mut()
            .find(|a| a.id == edited.id)
            .ok_or("Tài khoản đã bị xóa.")?;
        let id = edited.id;
        *target = edited;
        Ok(id)
    }

    pub fn import(&mut self, text: &str, group: NhomAcc) -> Result<Vec<u64>, String> {
        let mut added = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let columns: Vec<_> = line.split('|').take(4).collect();
            let [username, password, server, slots] = columns.as_slice() else {
                return Err(format!("Dòng {} cần đủ TK|MK|Server|Slot.", index + 1));
            };
            let slots = if group == NhomAcc::Pro && slots.trim() == "1-3" {
                "1,2,3"
            } else {
                slots
            };
            for slot in slots.split(',') {
                let slot = slot
                    .trim()
                    .parse()
                    .map_err(|_| format!("Dòng {} có ô không hợp lệ.", index + 1))?;
                let account = TaiKhoan {
                    username: (*username).into(),
                    password: (*password).into(),
                    server: (*server).into(),
                    slot,
                    group,
                    ..TaiKhoan::default()
                };
                let id = self
                    .save_account(account)
                    .map_err(|e| format!("Dòng {}. {e}", index + 1))?;
                added.push(id);
            }
        }
        if added.is_empty() {
            return Err("Chưa có dòng tài khoản để nhập.".into());
        }
        Ok(added)
    }
}

pub struct KhoTaiKhoan {
    root: PathBuf,
    lock: HANDLE,
}

impl KhoTaiKhoan {
    pub fn open() -> io::Result<(Self, DuLieuQLTK)> {
        let root = std::env::var_os("TDVPS_QLTK_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|p| PathBuf::from(p).join("TienDatVPS").join("QLTK"))
            })
            .ok_or_else(|| io::Error::other("Không tìm được thư mục dữ liệu Windows"))?;
        Self::open_at(root)
    }

    pub(super) fn open_at(root: PathBuf) -> io::Result<(Self, DuLieuQLTK)> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        std::fs::create_dir_all(&root)?;
        let root = std::fs::canonicalize(root)?;
        let mut hash = DefaultHasher::new();
        root.to_string_lossy().to_lowercase().hash(&mut hash);
        let name: Vec<u16> = format!("Local\\TienDatVPS_QLTK_{:016x}", hash.finish())
            .encode_utf16()
            .chain([0])
            .collect();
        // The named mutex reserves this Windows user's vault until the manager closes.
        let lock = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if lock.is_null() {
            return Err(io::Error::last_os_error());
        }
        let store = Self { root, lock };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Err(io::Error::other("Tiến Đạt VPS đang mở kho tài khoản này"));
        }
        let mut data: DuLieuQLTK = vault::load(&store.root.join("accounts.dat"))?.unwrap_or_default();
        for account in &mut data.accounts {
            account.normalize_server();
        }
        Ok((store, data))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn save(&self, data: &DuLieuQLTK) -> io::Result<()> {
        vault::save(&self.root.join("accounts.dat"), data)
    }
}

impl Drop for KhoTaiKhoan {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.lock);
        }
    }
}

pub fn parse_proxies(text: &str) -> Result<Vec<MayChuProxy>, String> {
    let mut list = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let proxy = MayChuProxy::parse(line).map_err(|e| format!("Dòng {}. {e}", i + 1))?;
        if !seen.insert(proxy.endpoint()) {
            return Err(format!("Dòng {} trùng địa chỉ SOCKS5 trong kho.", i + 1));
        }
        list.push(proxy);
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_pro_slots_and_rejects_duplicates() {
        let mut data = DuLieuQLTK::default();
        assert_eq!(
            data.import("nick|secret|Rồng Lửa|1-3", NhomAcc::Pro)
                .unwrap()
                .len(),
            3
        );
        assert!(data.import("nick|secret|Rồng Lửa|2", NhomAcc::Pro).is_err());
        assert!(data
            .import("nick|secret|Rồng Lửa|2", NhomAcc::FarmVip)
            .is_ok());
    }

    #[test]
    fn vault_round_trip_and_exclusive_writer() {
        let root = std::env::temp_dir().join(format!("tdvps-test-vault-{}", std::process::id()));
        let (store, mut data) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert!(KhoTaiKhoan::open_at(root.clone()).is_err());
        data.import("nick|example-password|BH|1", NhomAcc::FarmVip)
            .unwrap();
        assert_eq!(data.accounts[0].server, BACH_HO_NAME);
        assert!(data.import("nick|example-password|Bạch Hổ|1", NhomAcc::FarmVip).is_err());
        data.accounts[0].server = "Bạch Hổ New".into();
        store.save(&data).unwrap();
        let bytes = std::fs::read(root.join("accounts.dat")).unwrap();
        assert!(!bytes
            .windows(b"example-password".len())
            .any(|w| w == b"example-password"));
        drop(store);
        let (store, loaded) = KhoTaiKhoan::open_at(root.clone()).unwrap();
        assert_eq!(loaded.accounts[0].password, "example-password");
        assert_eq!(loaded.accounts[0].server, BACH_HO_NAME);
        drop(store);
        std::fs::remove_file(root.join("accounts.dat")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
