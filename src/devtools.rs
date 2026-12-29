use std::ffi::c_void;
use std::mem;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, LoadImageW, SendMessageW,
    HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
};

struct DevToolsThemeCtx {
    pid: u32,
    dark: bool,
    icon: HICON,
}

unsafe extern "system" fn enum_devtools_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &*(lparam.0 as *const DevToolsThemeCtx);
    let mut win_pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
    if win_pid != ctx.pid {
        return BOOL(1);
    }

    let mut cls_buf = [0u16; 64];
    let cls_len = GetClassNameW(hwnd, &mut cls_buf);
    if cls_len <= 0 {
        return BOOL(1);
    }
    let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
    if cls != "Chrome_WidgetWin_1" {
        return BOOL(1);
    }

    let mut title_buf = [0u16; 128];
    let title_len = GetWindowTextW(hwnd, &mut title_buf);
    if title_len <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
    if !title.starts_with("DevTools") {
        return BOOL(1);
    }

    let dark_val: i32 = if ctx.dark { 1 } else { 0 };
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark_val as *const _ as *const c_void,
        mem::size_of::<i32>() as u32,
    );
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const c_void,
        mem::size_of_val(&corner) as u32,
    );

    if !ctx.icon.is_invalid() && !ctx.icon.0.is_null() {
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(ctx.icon.0 as isize)));
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(ctx.icon.0 as isize)));
    }

    BOOL(1)
}

/// Applies KryonWeb's dark/light DWM title bar, rounded corners, and app icon
/// to any open WebView2 DevTools popup window owned by this process.
pub fn apply_devtools_window_theme(dark: bool) {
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

    let ctx = DevToolsThemeCtx {
        pid: std::process::id(),
        dark,
        icon,
    };

    unsafe {
        let _ = EnumWindows(Some(enum_devtools_cb), LPARAM(&ctx as *const _ as isize));
    }
}
