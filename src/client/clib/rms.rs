use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::path::PathBuf;

/// Bitwise-NOT encoding identical to `TemMidlet.encoding(byte[])`.
pub fn encoding(data: &mut [u8]) {
    for b in data.iter_mut() {
        *b = !*b;
    }
}

pub(crate) fn local_rms_dir() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if let Some(dir) = std::env::var_os("KNIGHT_CLIENT_RMS_DIR") {
            return PathBuf::from(dir);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for root in dir.ancestors() {
                    if root.join("Cargo.toml").is_file() && root.join("src/client/main.rs").is_file() {
                        return root.join("rms");
                    }
                }
                return dir.join("rms");
            }
        }
        std::env::temp_dir().join("knight_client").join("rms")
    }).clone()
}

fn microemu_suite_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let p = PathBuf::from(home)
        .join(".microemulator")
        .join("suite-KnightOnline Midlet Suite");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// Parses MicroEmulator's `FileRecordStoreManager` `.rs` format to extract record #1.
fn parse_microemu_rs(raw: &[u8]) -> Option<Vec<u8>> {
    // Format from MicroEmulator FileRecordStoreManager:
    // DataOutputStream: writeUTF(storeName), writeInt(version), writeLong(lastModified),
    // writeInt(nextRecordId), writeInt(numRecords), then per record: writeInt(len), bytes[len]
    if raw.len() < 2 {
        return None;
    }
    let mut pos = 0usize;
    let name_len = u16::from_be_bytes([raw[pos], raw[pos + 1]]) as usize;
    pos += 2 + name_len;
    if pos + 20 > raw.len() {
        return None;
    }
    // version(4) + lastModified(8) + nextId(4)
    pos += 16;
    let num_records = i32::from_be_bytes(raw[pos..pos + 4].try_into().ok()?);
    pos += 4;
    if num_records <= 0 || pos + 4 > raw.len() {
        return None;
    }
    let rec_len = i32::from_be_bytes(raw[pos..pos + 4].try_into().ok()?) as usize;
    pos += 4;
    if pos + rec_len > raw.len() {
        return None;
    }
    Some(raw[pos..pos + rec_len].to_vec())
}

pub fn save_rms(name: &str, data: &[u8]) {
    let _ = try_save_rms(name, data);
}

pub(crate) fn try_save_rms(name: &str, data: &[u8]) -> std::io::Result<()> {
    let mut encoded = data.to_vec();
    encoding(&mut encoded);
    let path = local_rms_dir().join(format!("{name}.bin"));
    write_record(path, &encoded)
}

pub fn load_rms(name: &str) -> Option<Vec<u8>> {
    let local_path = local_rms_dir().join(format!("{name}.bin"));
    if let Ok(mut raw) = fs::read(&local_path) {
        encoding(&mut raw);
        return Some(raw);
    }
    // Fallback read-only import from MicroEmulator RMS for server config/cache (skip auto-login user_pass).
    if name != "user_pass" {
        if let Some(dir) = microemu_suite_dir() {
            let rs_path = dir.join(format!("{name}.rs"));
            if let Ok(raw) = fs::read(rs_path) {
                if let Some(mut rec) = parse_microemu_rs(&raw) {
                    encoding(&mut rec);
                    return Some(rec);
                }
            }
        }
    }
    None
}

pub(crate) fn write_item_catalog(data: &[u8]) -> std::io::Result<()> {
    write_record(local_rms_dir().join("item-ids.csv"), data)
}

fn write_record(path: PathBuf, data: &[u8]) -> std::io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let pending = path.with_extension(format!("tmp-{}-{serial}", std::process::id()));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let result = (|| {
        let mut file = fs::OpenOptions::new().create_new(true).write(true).open(&pending)?;
        file.write_all(data)?;
        drop(file);
        fs::rename(&pending, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}

const PROTECTED_CREDENTIALS: &[u8] = b"KC_DPAPI1";

pub fn load_credentials() -> Option<Vec<u8>> {
    let mut data = fs::read(local_rms_dir().join("user_pass.bin")).ok()?;
    if let Some(protected) = data.strip_prefix(PROTECTED_CREDENTIALS) {
        return protect_credentials(protected, false);
    }
    encoding(&mut data);
    save_credentials(&data);
    Some(data)
}

pub fn save_credentials(raw: &[u8]) {
    if let Some(protected) = protect_credentials(raw, true) {
        let mut record = PROTECTED_CREDENTIALS.to_vec();
        record.extend_from_slice(&protected);
        let _ = write_record(local_rms_dir().join("user_pass.bin"), &record);
    }
}

#[cfg(windows)]
fn protect_credentials(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(data.len()).ok()?, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // DPAPI allocates the output buffer with LocalAlloc on success.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(bytes)
    }
}

#[cfg(not(windows))]
fn protect_credentials(_data: &[u8], _encrypt: bool) -> Option<Vec<u8>> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_protects_saved_credentials_for_the_current_user() {
        let fixture = b"test login and password";
        let protected = super::protect_credentials(fixture, true).unwrap();
        assert!(!protected.windows(fixture.len()).any(|part| part == fixture));
        assert_eq!(super::protect_credentials(&protected, false).as_deref(), Some(fixture.as_slice()));
    }
}
