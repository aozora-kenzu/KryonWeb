use crate::crypto::sha256_hex;
use std::ffi::c_void;
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowExW, FindWindowW, GetWindowThreadProcessId, IsIconic,
    SendMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_COPYDATA,
};

pub const COPYDATA_KRYON_MAGIC: usize = 0x4B52_594E;
pub const WEBAPP_WINDOW_CLASS: &str = "KryonWebAppWindow";

pub fn storage_root_id(storage_root: &Path) -> String {
    let normalized = storage_root
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    let hash = sha256_hex(normalized.as_bytes());
    hash[..16].to_string()
}

pub fn mutex_name_for(storage_root: &Path) -> String {
    format!("Local\\KryonWeb_SingleInstance_{}", storage_root_id(storage_root))
}

pub fn main_window_class_for(storage_root: &Path) -> String {
    format!("KryonWebMainWindow_{}", storage_root_id(storage_root))
}

#[allow(dead_code)]
pub struct SingleInstance {
    handle: HANDLE,
}

impl SingleInstance {
    /// Kunci named mutex unik per folder `data/` agar portable dari folder berbeda tetap bisa berjalan independen.
    #[allow(dead_code)]
    pub fn acquire(storage_root: &Path, forward_url: Option<&str>) -> Result<Self, ()> {
        let mutex_name = mutex_name_for(storage_root);

        unsafe {
            let handle = CreateMutexW(None, false, &HSTRING::from(mutex_name)).map_err(|_| ())?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                notify_existing_instance(storage_root, forward_url);
                return Err(());
            }
            Ok(Self { handle })
        }
    }

    /// Lepas mutex secara eksplisit sebelum proses updater me-restart binary baru.
    pub fn release(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
            self.handle = HANDLE::default();
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        self.release();
    }
}

pub fn has_other_instance_window(storage_root: &Path, self_hwnd: HWND) -> bool {
    let class_name = HSTRING::from(main_window_class_for(storage_root));
    unsafe {
        let mut prev: Option<HWND> = None;
        loop {
            let Ok(h) = FindWindowExW(None, prev, &class_name, None) else {
                return false;
            };
            if h.is_invalid() {
                return false;
            }
            if h != self_hwnd {
                return true;
            }
            prev = Some(h);
        }
    }
}

pub fn is_instance_running(storage_root: &Path) -> bool {
    let class_name = HSTRING::from(main_window_class_for(storage_root));
    unsafe {
        FindWindowW(&class_name, None)
            .map(|h| !h.is_invalid())
            .unwrap_or(false)
    }
}

/// Forward a URL opened from outside the app (e.g. Default Browser link click)
/// to an already-running browser window for the same `storage_root`.
/// Returns `true` if the URL was handed off to an existing window.
pub fn try_forward_url_to_existing(storage_root: &Path, url: &str) -> bool {
    let class_name = HSTRING::from(main_window_class_for(storage_root));
    unsafe {
        let Ok(existing) = FindWindowW(&class_name, None) else {
            return false;
        };
        if existing.is_invalid() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(existing, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        if IsIconic(existing).as_bool() {
            let _ = ShowWindow(existing, SW_RESTORE);
        }
        let _ = SetForegroundWindow(existing);

        let payload = url.as_bytes();
        let cds = COPYDATASTRUCT {
            dwData: COPYDATA_KRYON_MAGIC,
            cbData: payload.len() as u32,
            lpData: if payload.is_empty() {
                std::ptr::null_mut()
            } else {
                payload.as_ptr() as *mut c_void
            },
        };
        SendMessageW(
            existing,
            WM_COPYDATA,
            Some(WPARAM(0)),
            Some(LPARAM(&cds as *const _ as isize)),
        );
        true
    }
}

#[allow(dead_code)]
fn notify_existing_instance(storage_root: &Path, forward_url: Option<&str>) {
    let _ = try_forward_url_to_existing(storage_root, forward_url.unwrap_or(""));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_identity_per_storage_root() {
        let root_a = Path::new(r"D:\PortableA\data");
        let root_b = Path::new(r"D:\PortableB\data");
        assert_ne!(mutex_name_for(root_a), mutex_name_for(root_b));
        assert_ne!(main_window_class_for(root_a), main_window_class_for(root_b));
    }

    #[test]
    fn normalizes_case_and_slashes_for_storage_root() {
        let p1 = Path::new(r"D:\Apps\KryonWeb\data");
        let p2 = Path::new("d:/apps/kryonweb/data/");
        assert_eq!(storage_root_id(p1), storage_root_id(p2));
        assert_eq!(main_window_class_for(p1), main_window_class_for(p2));
        assert_ne!(main_window_class_for(p1), WEBAPP_WINDOW_CLASS);
    }
}
