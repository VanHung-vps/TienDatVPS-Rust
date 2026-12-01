#[cfg(windows)]
mod platform {
    use std::mem::size_of;
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
            },
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Ole::CF_UNICODETEXT,
        },
        UI::Input::KeyboardAndMouse::GetActiveWindow,
    };

    struct BoNhoTam;

    impl BoNhoTam {
        fn open() -> Option<Self> {
            unsafe {
                let window = GetActiveWindow();
                (!window.is_null() && OpenClipboard(window) != 0).then_some(Self)
            }
        }
    }

    impl Drop for BoNhoTam {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    pub fn read() -> Option<String> {
        let _clipboard = BoNhoTam::open()?;
        unsafe {
            let memory = GetClipboardData(CF_UNICODETEXT.into());
            if memory.is_null() {
                return None;
            }
            let size = (GlobalSize(memory) / size_of::<u16>()).min(8192);
            let ptr = GlobalLock(memory).cast::<u16>();
            if ptr.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(ptr, size);
            let end = units.iter().position(|&unit| unit == 0).unwrap_or(size);
            let value = String::from_utf16_lossy(&units[..end]);
            GlobalUnlock(memory);
            Some(value)
        }
    }

    pub fn write(value: &str) -> bool {
        let Some(_clipboard) = BoNhoTam::open() else {
            return false;
        };
        let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>());
            if memory.is_null() {
                return false;
            }
            let ptr = GlobalLock(memory).cast::<u16>();
            if !ptr.is_null() {
                ptr.copy_from_nonoverlapping(units.as_ptr(), units.len());
                GlobalUnlock(memory);
                if EmptyClipboard() != 0
                    && !SetClipboardData(CF_UNICODETEXT.into(), memory).is_null()
                {
                    return true;
                }
            }
            GlobalFree(memory);
            false
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn read() -> Option<String> {
        None
    }
    pub fn write(_: &str) -> bool {
        false
    }
}

pub use platform::{read, write};
