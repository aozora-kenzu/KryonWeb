use std::mem;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_INFO, NIIF_RESPECT_QUIET_TIME, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED};

static NEXT_NOTIFY_ID: AtomicU32 = AtomicU32::new(0x4B52);

/// Encodes `text` as UTF-16 into a fixed-size null-terminated buffer without splitting surrogate pairs.
pub fn encode_wide_fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0u16; N];
    if N == 0 {
        return out;
    }
    let max_units = N - 1;
    let mut idx = 0usize;
    let mut tmp = [0u16; 2];
    for ch in text.chars() {
        let encoded = ch.encode_utf16(&mut tmp);
        if idx + encoded.len() > max_units {
            break;
        }
        for &u in encoded.iter() {
            out[idx] = u;
            idx += 1;
        }
    }
    out[idx] = 0;
    out
}

/// Shows a native Windows balloon/toast notification via `Shell_NotifyIconW`
/// and automatically removes the temporary notification icon after a short delay.
pub fn show_windows_notification(hwnd: HWND, title: &str, body: &str) {
    if title.trim().is_empty() && body.trim().is_empty() {
        return;
    }

    let uid = NEXT_NOTIFY_ID.fetch_add(1, Ordering::Relaxed);
    let icon = unsafe {
        GetModuleHandleW(None)
            .ok()
            .and_then(|hmod| {
                LoadImageW(
                    Some(hmod.into()),
                    PCWSTR(1 as *const u16),
                    IMAGE_ICON,
                    0,
                    0,
                    LR_DEFAULTSIZE | LR_SHARED,
                )
                .ok()
                .map(|h| HICON(h.0))
            })
            .unwrap_or_default()
    };

    let mut nid = NOTIFYICONDATAW {
        cbSize: mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: uid,
        uFlags: NIF_ICON | NIF_TIP | NIF_INFO,
        hIcon: icon,
        szTip: encode_wide_fixed::<128>("KryonWeb"),
        szInfo: encode_wide_fixed::<256>(body),
        szInfoTitle: encode_wide_fixed::<64>(title),
        dwInfoFlags: NIIF_INFO | NIIF_RESPECT_QUIET_TIME,
        ..Default::default()
    };

    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid).as_bool() };
    if !added {
        return;
    }

    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(7));
        let mut cleanup = NOTIFYICONDATAW {
            cbSize: mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(hwnd_raw as *mut _),
            uID: uid,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &mut cleanup);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_fixed_wide_strings_with_null_and_surrogate_safety() {
        let empty = encode_wide_fixed::<8>("");
        assert_eq!(empty[0], 0);

        let ascii = encode_wide_fixed::<8>("Kryon");
        assert_eq!(&ascii[..6], &[b'K' as u16, b'r' as u16, b'y' as u16, b'o' as u16, b'n' as u16, 0]);

        let truncated = encode_wide_fixed::<6>("KryonWeb");
        assert_eq!(&truncated, &[b'K' as u16, b'r' as u16, b'y' as u16, b'o' as u16, b'n' as u16, 0]);

        // Emoji takes 2 UTF-16 code units; with N=4 (max 3 units), "a😀" fits cleanly,
        // while "ab😀" must stop before the surrogate pair instead of splitting it.
        let fit = encode_wide_fixed::<4>("a😀");
        assert_eq!(fit[0], b'a' as u16);
        assert!((0xD800..=0xDBFF).contains(&fit[1]));
        assert!((0xDC00..=0xDFFF).contains(&fit[2]));
        assert_eq!(fit[3], 0);

        let no_split = encode_wide_fixed::<4>("ab😀");
        assert_eq!(no_split, [b'a' as u16, b'b' as u16, 0, 0]);
    }
}
