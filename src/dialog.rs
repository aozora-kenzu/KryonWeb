use crate::gfx::{
    draw_text_centered, draw_text_ellipsis, draw_text_wrapped, Canvas, DoubleBuffer, GfxAssets,
};
use crate::i18n::{tr, Lang};
use crate::theme::{Rgb, Theme};
use crate::ui::scale;
use std::cell::RefCell;
use std::mem;
use std::path::PathBuf;
use std::ptr;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, GlobalFree, HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, GetMonitorInfoW, InvalidateRect,
    MonitorFromPoint, ScreenToClient, SetBkColor, SetTextColor, HBRUSH, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, PostMessageW,
    RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, EN_KILLFOCUS, EN_SETFOCUS,
    ES_AUTOHSCROLL, GWLP_WNDPROC, HTCAPTION, HTCLIENT, IDC_ARROW, IDC_HAND, MSG, SW_SHOW, WM_APP,
    WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WNDCLASSEXW, WNDPROC,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

const CF_UNICODETEXT_ID: u32 = 13;
const ID_EDIT: usize = 101;
const EM_SETSEL: u32 = 0x00B1;
const ES_PASSWORD_FLAG: u32 = 0x0020;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_PROMPT_SUBMIT: u32 = WM_APP + 61;
const WM_PROMPT_CANCEL: u32 = WM_APP + 62;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptHover {
    None,
    Close,
    Ok,
    Cancel,
}

struct PromptState {
    dlg_hwnd: HWND,
    edit_hwnd: HWND,
    title: String,
    label: String,
    theme: Theme,
    lang: Lang,
    dpi: u32,
    width: i32,
    height: i32,
    header_h: i32,
    input_box: RECT,
    close_rc: RECT,
    ok_rc: RECT,
    cancel_rc: RECT,
    assets: GfxAssets,
    edit_brush: HBRUSH,
    edit_focused: bool,
    hover: PromptHover,
    tracking: bool,
    result: Option<String>,
    done: bool,
}

struct ConfirmState {
    dlg_hwnd: HWND,
    title: String,
    message: String,
    confirm_label: String,
    cancel_label: String,
    is_warning: bool,
    theme: Theme,
    dpi: u32,
    width: i32,
    height: i32,
    header_h: i32,
    close_rc: RECT,
    ok_rc: RECT,
    cancel_rc: RECT,
    assets: GfxAssets,
    hover: PromptHover,
    tracking: bool,
    confirmed: bool,
    done: bool,
}

thread_local! {
    static PROMPT_STATE: RefCell<Option<PromptState>> = const { RefCell::new(None) };
    static ORIG_PROMPT_EDIT_PROC: RefCell<WNDPROC> = const { RefCell::new(None) };
    static PROMPT_DLG_HWND: RefCell<HWND> = RefCell::new(HWND::default());
    static CONFIRM_STATE: RefCell<Option<ConfirmState>> = const { RefCell::new(None) };
}

pub fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GHND, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return false;
        }
        ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT_ID, Some(windows::Win32::Foundation::HANDLE(hmem.0))).is_ok();
        if !ok {
            let _ = GlobalFree(Some(hmem));
        }
        let _ = CloseClipboard();
        ok
    }
}

pub fn has_clipboard_text() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_ok() }
}

pub fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_err() {
            return None;
        }
        if OpenClipboard(Some(hwnd)).is_err() {
            return None;
        }
        let result = (|| -> Option<String> {
            let handle = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
            let hmem = HGLOBAL(handle.0);
            let ptr = GlobalLock(hmem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < 65_536 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hmem);
            if text.is_empty() { None } else { Some(text) }
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn clear_clipboard_if_matches(hwnd: HWND, expected: &str) -> bool {
    let Some(current) = read_clipboard_text(hwnd) else {
        return false;
    };
    if current != expected {
        return false;
    }
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let ok = EmptyClipboard().is_ok();
        let _ = CloseClipboard();
        ok
    }
}

pub fn pick_file(parent: HWND, title: &str, filter: &str) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let title_w = HSTRING::from(title);
    // `filter` uses '|' separators replaced with '\0'
    let mut filter_w: Vec<u16> = filter
        .chars()
        .map(|c| if c == '|' { '\0' } else { c })
        .collect::<String>()
        .encode_utf16()
        .collect();
    filter_w.push(0);
    filter_w.push(0);

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: parent,
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    unsafe {
        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            if len > 0 {
                return Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])));
            }
        }
    }
    None
}

pub fn pick_save_file(parent: HWND, title: &str, filter: &str, default_name: &str) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    for (i, u) in default_name.encode_utf16().take(1020).enumerate() {
        file_buf[i] = u;
    }
    let default_ext = std::path::Path::new(default_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let def_ext_w = (!default_ext.is_empty()).then(|| HSTRING::from(default_ext));
    let title_w = HSTRING::from(title);
    let mut filter_w: Vec<u16> = filter
        .chars()
        .map(|c| if c == '|' { '\0' } else { c })
        .collect::<String>()
        .encode_utf16()
        .collect();
    filter_w.push(0);
    filter_w.push(0);

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: parent,
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        lpstrDefExt: def_ext_w
            .as_ref()
            .map(|h| PCWSTR(h.as_ptr()))
            .unwrap_or(PCWSTR::null()),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    unsafe {
        if GetSaveFileNameW(&mut ofn).as_bool() {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            if len > 0 {
                let mut path = PathBuf::from(String::from_utf16_lossy(&file_buf[..len]));
                if path.extension().is_none() && !default_ext.is_empty() {
                    path.set_extension(default_ext);
                }
                return Some(path);
            }
        }
    }
    None
}

pub fn pick_folder(parent: HWND, title: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };

    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().unwrap_or_default();
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let title_w = HSTRING::from(title);
        let _ = dialog.SetTitle(&title_w);
        if dialog.Show(Some(parent)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        path_str.filter(|s| !s.trim().is_empty()).map(PathBuf::from)
    }
}

pub fn prompt_input(
    parent: HWND,
    title: &str,
    label: &str,
    default_value: &str,
    theme: Theme,
    lang: Lang,
    dpi: u32,
) -> Option<String> {
    prompt_input_impl(parent, title, label, default_value, theme, lang, dpi, false)
}

pub fn prompt_password(
    parent: HWND,
    title: &str,
    label: &str,
    theme: Theme,
    lang: Lang,
    dpi: u32,
) -> Option<String> {
    prompt_input_impl(parent, title, label, "", theme, lang, dpi, true)
}

#[allow(clippy::too_many_arguments)]
fn prompt_input_impl(
    parent: HWND,
    title: &str,
    label: &str,
    default_value: &str,
    theme: Theme,
    lang: Lang,
    dpi: u32,
    is_password: bool,
) -> Option<String> {
    let s = |v: i32| scale(v, dpi);
    unsafe {
        let hinst = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        let class_name = w!("KryonWebPromptDialog");
        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(prompt_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let dlg_w = s(448);
        let dlg_h = s(188);
        let mut pr = RECT::default();
        let _ = GetWindowRect(parent, &mut pr);
        let mut x = pr.left + ((pr.right - pr.left) - dlg_w) / 2;
        let mut y = pr.top + ((pr.bottom - pr.top) - dlg_h) / 2;

        let center_pt = POINT {
            x: (pr.left + pr.right) / 2,
            y: (pr.top + pr.bottom) / 2,
        };
        let mon = MonitorFromPoint(center_pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            x = x.clamp(
                mi.rcWork.left + 12,
                (mi.rcWork.right - dlg_w - 12).max(mi.rcWork.left + 12),
            );
            y = y.clamp(
                mi.rcWork.top + 12,
                (mi.rcWork.bottom - dlg_h - 12).max(mi.rcWork.top + 12),
            );
        }

        let title_w = HSTRING::from(title);
        let def_w = HSTRING::from(default_value);

        let dlg = CreateWindowExW(
            Default::default(),
            class_name,
            &title_w,
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            y,
            dlg_w,
            dlg_h,
            Some(parent),
            None,
            Some(hinst),
            None,
        )
        .ok()?;

        let dark: i32 = if theme.is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            dlg,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            dlg,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        let pad = s(20);
        let header_h = s(44);
        let close_sz = s(28);
        let close_rc = RECT {
            left: dlg_w - s(12) - close_sz,
            top: (header_h - close_sz) / 2,
            right: dlg_w - s(12),
            bottom: (header_h + close_sz) / 2,
        };
        let input_box = RECT {
            left: pad,
            top: s(78),
            right: dlg_w - pad,
            bottom: s(114),
        };
        let btn_h = s(34);
        let btn_y = dlg_h - pad - btn_h;
        let ok_w = s(92);
        let cancel_w = s(92);
        let ok_rc = RECT {
            left: dlg_w - pad - ok_w,
            top: btn_y,
            right: dlg_w - pad,
            bottom: btn_y + btn_h,
        };
        let cancel_rc = RECT {
            left: ok_rc.left - s(10) - cancel_w,
            top: btn_y,
            right: ok_rc.left - s(10),
            bottom: btn_y + btn_h,
        };

        let assets = GfxAssets::new(dpi);
        let edit_h = assets.edit_height.clamp(s(18), s(24));
        let edit_top = input_box.top + ((input_box.bottom - input_box.top) - edit_h) / 2;
        let edit_flags = (ES_AUTOHSCROLL as u32) | if is_password { ES_PASSWORD_FLAG } else { 0 };
        let edit_hwnd = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            &def_w,
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(edit_flags),
            input_box.left + s(12),
            edit_top,
            (input_box.right - input_box.left - s(24)).max(40),
            edit_h,
            Some(dlg),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(ID_EDIT as *mut _)),
            Some(hinst),
            None,
        )
        .ok()?;

        SendMessageW(
            edit_hwnd,
            WM_SETFONT,
            Some(WPARAM(assets.font_ui.0 as usize)),
            Some(LPARAM(1)),
        );
        PROMPT_DLG_HWND.with(|c| *c.borrow_mut() = dlg);
        let prev_proc = SetWindowLongPtrW(edit_hwnd, GWLP_WNDPROC, prompt_edit_proc as *const () as isize);
        ORIG_PROMPT_EDIT_PROC.with(|c| *c.borrow_mut() = mem::transmute::<isize, WNDPROC>(prev_proc));

        let edit_brush = CreateSolidBrush(COLORREF(theme.omnibox_bg.colorref()));

        PROMPT_STATE.with(|cell| {
            *cell.borrow_mut() = Some(PromptState {
                dlg_hwnd: dlg,
                edit_hwnd,
                title: title.to_string(),
                label: label.to_string(),
                theme,
                lang,
                dpi,
                width: dlg_w,
                height: dlg_h,
                header_h,
                input_box,
                close_rc,
                ok_rc,
                cancel_rc,
                assets,
                edit_brush,
                edit_focused: true,
                hover: PromptHover::None,
                tracking: false,
                result: None,
                done: false,
            });
        });

        let _ = EnableWindow(parent, false);
        let _ = ShowWindow(dlg, SW_SHOW);
        let _ = SetForegroundWindow(dlg);
        let _ = SetFocus(Some(edit_hwnd));
        SendMessageW(edit_hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));

        let mut msg = MSG::default();
        loop {
            let done = PROMPT_STATE.with(|s| s.borrow().as_ref().map(|p| p.done).unwrap_or(true));
            if done {
                break;
            }
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = EnableWindow(parent, true);
        let _ = DestroyWindow(dlg);
        let _ = SetForegroundWindow(parent);

        let result = PROMPT_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().take() {
                if !st.edit_brush.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(st.edit_brush.0));
                }
                st.result
            } else {
                None
            }
        });
        PROMPT_DLG_HWND.with(|c| *c.borrow_mut() = HWND::default());
        result
    }
}

fn rect_contains(rc: &RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn paint_prompt_dialog(st: &PromptState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(st.dlg_hwnd, &mut ps);
        if !hdc.is_invalid() {
            if let Some(buf) = DoubleBuffer::new(hdc, st.width, st.height) {
                if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                    let s = |v: i32| scale(v, st.dpi);
                    let sf = |v: i32| s(v) as f32;
                    let stroke = (1.35 * st.dpi as f32 / 96.0).max(1.1);
                    let th = st.theme;
                    let w = st.width as f32;
                    let h = st.height as f32;

                    // Outer modal surface + border
                    canvas.fill_round_rect(0.0, 0.0, w, h, sf(12), th.toolbar_bg, 255);
                    canvas.stroke_round_rect(0.5, 0.5, w - 1.0, h - 1.0, sf(12), 1.0, th.border, 255);

                    // Subtle header divider
                    canvas.draw_line(
                        sf(16),
                        st.header_h as f32 + 0.5,
                        w - sf(16),
                        st.header_h as f32 + 0.5,
                        1.0,
                        th.border,
                        180,
                    );

                    // Title
                    draw_text_ellipsis(
                        buf.hdc(),
                        st.assets.font_ui_bold,
                        &st.title,
                        RECT {
                            left: s(20),
                            top: 0,
                            right: st.close_rc.left - s(8),
                            bottom: st.header_h,
                        },
                        th.text_primary,
                    );

                    // Close button
                    let close_hov = st.hover == PromptHover::Close;
                    if close_hov {
                        canvas.fill_round_rect(
                            st.close_rc.left as f32,
                            st.close_rc.top as f32,
                            (st.close_rc.right - st.close_rc.left) as f32,
                            (st.close_rc.bottom - st.close_rc.top) as f32,
                            sf(7),
                            th.danger,
                            215,
                        );
                    }
                    canvas.icon_close(
                        (st.close_rc.left + st.close_rc.right) as f32 * 0.5,
                        (st.close_rc.top + st.close_rc.bottom) as f32 * 0.5,
                        sf(10),
                        stroke,
                        if close_hov { Rgb::new(0xFF, 0xFF, 0xFF) } else { th.text_muted },
                        245,
                    );

                    // Field label
                    draw_text_ellipsis(
                        buf.hdc(),
                        st.assets.font_ui_sm,
                        &st.label,
                        RECT {
                            left: s(20),
                            top: st.header_h + s(10),
                            right: st.width - s(20),
                            bottom: st.input_box.top - s(4),
                        },
                        th.text_muted,
                    );

                    // Rounded input container around EDIT child
                    let ib = st.input_box;
                    canvas.fill_round_rect(
                        ib.left as f32,
                        ib.top as f32,
                        (ib.right - ib.left) as f32,
                        (ib.bottom - ib.top) as f32,
                        sf(8),
                        th.omnibox_bg,
                        255,
                    );
                    let border_col = if st.edit_focused { th.accent } else { th.omnibox_border };
                    canvas.stroke_round_rect(
                        ib.left as f32 + 0.5,
                        ib.top as f32 + 0.5,
                        (ib.right - ib.left) as f32 - 1.0,
                        (ib.bottom - ib.top) as f32 - 1.0,
                        sf(8),
                        if st.edit_focused { 1.4 } else { 1.0 },
                        border_col,
                        if st.edit_focused { 235 } else { 220 },
                    );

                    // Cancel button
                    let cancel_hov = st.hover == PromptHover::Cancel;
                    canvas.fill_round_rect(
                        st.cancel_rc.left as f32,
                        st.cancel_rc.top as f32,
                        (st.cancel_rc.right - st.cancel_rc.left) as f32,
                        (st.cancel_rc.bottom - st.cancel_rc.top) as f32,
                        sf(8),
                        if cancel_hov { th.card_hover_bg } else { th.card_bg },
                        255,
                    );
                    canvas.stroke_round_rect(
                        st.cancel_rc.left as f32 + 0.5,
                        st.cancel_rc.top as f32 + 0.5,
                        (st.cancel_rc.right - st.cancel_rc.left) as f32 - 1.0,
                        (st.cancel_rc.bottom - st.cancel_rc.top) as f32 - 1.0,
                        sf(8),
                        1.0,
                        th.border,
                        235,
                    );
                    draw_text_centered(
                        buf.hdc(),
                        st.assets.font_ui_sm,
                        tr(st.lang, "cancel"),
                        st.cancel_rc,
                        th.text_primary,
                    );

                    // OK button (accent)
                    let ok_hov = st.hover == PromptHover::Ok;
                    canvas.fill_linear_gradient_round_rect(
                        st.ok_rc.left as f32,
                        st.ok_rc.top as f32,
                        (st.ok_rc.right - st.ok_rc.left) as f32,
                        (st.ok_rc.bottom - st.ok_rc.top) as f32,
                        sf(8),
                        th.accent,
                        if ok_hov { 255 } else { 230 },
                        th.accent_secondary,
                        if ok_hov { 255 } else { 220 },
                        false,
                    );
                    draw_text_centered(
                        buf.hdc(),
                        st.assets.font_ui_bold,
                        tr(st.lang, "ok"),
                        st.ok_rc,
                        Rgb::new(0xFF, 0xFF, 0xFF),
                    );
                }
            }
        }
        let _ = EndPaint(st.dlg_hwnd, &ps);
    }
}

unsafe fn submit_prompt() {
    PROMPT_STATE.with(|s| {
        if let Some(p) = s.borrow_mut().as_mut() {
            let len = GetWindowTextLengthW(p.edit_hwnd);
            let mut buf = vec![0u16; (len.max(0) + 1) as usize];
            let copied = GetWindowTextW(p.edit_hwnd, &mut buf);
            p.result = Some(String::from_utf16_lossy(&buf[..copied as usize]));
            p.done = true;
        }
    });
}

fn cancel_prompt() {
    PROMPT_STATE.with(|s| {
        if let Some(p) = s.borrow_mut().as_mut() {
            p.result = None;
            p.done = true;
        }
    });
}

unsafe extern "system" fn prompt_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_RETURN.0 {
                PROMPT_DLG_HWND.with(|c| {
                    let _ = PostMessageW(Some(*c.borrow()), WM_PROMPT_SUBMIT, WPARAM(0), LPARAM(0));
                });
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                PROMPT_DLG_HWND.with(|c| {
                    let _ = PostMessageW(Some(*c.borrow()), WM_PROMPT_CANCEL, WPARAM(0), LPARAM(0));
                });
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            if wparam.0 == 13 || wparam.0 == 27 {
                return LRESULT(0);
            }
        }
        _ => {}
    }
    CallWindowProcW(ORIG_PROMPT_EDIT_PROC.with(|c| *c.borrow()), hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn prompt_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            PROMPT_STATE.with(|s| {
                if let Some(st) = s.borrow().as_ref() {
                    paint_prompt_dialog(st);
                }
            });
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            let res = PROMPT_STATE.with(|s| {
                s.borrow().as_ref().map(|st| {
                    let hdc = HDC(wparam.0 as *mut _);
                    let _ = SetTextColor(hdc, COLORREF(st.theme.text_primary.colorref()));
                    let _ = SetBkColor(hdc, COLORREF(st.theme.omnibox_bg.colorref()));
                    LRESULT(st.edit_brush.0 as isize)
                })
            });
            if let Some(r) = res {
                return r;
            }
        }
        WM_NCHITTEST => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut pt);
            let is_caption = PROMPT_STATE.with(|s| {
                s.borrow().as_ref().map_or(false, |st| {
                    pt.y >= 0 && pt.y < st.header_h && !rect_contains(&st.close_rc, pt.x, pt.y)
                })
            });
            return LRESULT(if is_caption { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut changed = false;
            PROMPT_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if !st.tracking {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        st.tracking = true;
                    }
                    let next = if rect_contains(&st.close_rc, x, y) {
                        PromptHover::Close
                    } else if rect_contains(&st.ok_rc, x, y) {
                        PromptHover::Ok
                    } else if rect_contains(&st.cancel_rc, x, y) {
                        PromptHover::Cancel
                    } else {
                        PromptHover::None
                    };
                    if next != st.hover {
                        st.hover = next;
                        changed = true;
                    }
                }
            });
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let clickable = PROMPT_STATE.with(|s| {
                    s.borrow()
                        .as_ref()
                        .map_or(false, |st| st.hover != PromptHover::None)
                });
                if clickable {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        let _ = SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
        }
        WM_MOUSELEAVE => {
            let mut changed = false;
            PROMPT_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.tracking = false;
                    if st.hover != PromptHover::None {
                        st.hover = PromptHover::None;
                        changed = true;
                    }
                }
            });
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let hit = PROMPT_STATE.with(|s| {
                s.borrow().as_ref().map(|st| {
                    if rect_contains(&st.ok_rc, x, y) {
                        PromptHover::Ok
                    } else if rect_contains(&st.cancel_rc, x, y) {
                        PromptHover::Cancel
                    } else if rect_contains(&st.close_rc, x, y) {
                        PromptHover::Close
                    } else if rect_contains(&st.input_box, x, y) {
                        let _ = SetFocus(Some(st.edit_hwnd));
                        PromptHover::None
                    } else {
                        PromptHover::None
                    }
                })
            });
            match hit {
                Some(PromptHover::Ok) => submit_prompt(),
                Some(PromptHover::Cancel | PromptHover::Close) => cancel_prompt(),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if id == ID_EDIT && (code == EN_SETFOCUS || code == EN_KILLFOCUS) {
                PROMPT_STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        st.edit_focused = code == EN_SETFOCUS;
                    }
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
                return LRESULT(0);
            }
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_RETURN.0 {
                submit_prompt();
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                cancel_prompt();
                return LRESULT(0);
            }
        }
        WM_PROMPT_SUBMIT => {
            submit_prompt();
            return LRESULT(0);
        }
        WM_PROMPT_CANCEL | WM_CLOSE => {
            cancel_prompt();
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Modal konfirmasi frameless in-app (menggantikan OS MessageBox di UI aktif).
#[allow(clippy::too_many_arguments)]
pub fn confirm_dialog(
    parent: HWND,
    title: &str,
    message: &str,
    confirm_label: &str,
    cancel_label: &str,
    is_warning: bool,
    theme: Theme,
    dpi: u32,
) -> bool {
    let s = |v: i32| scale(v, dpi);
    unsafe {
        let Ok(hmod) = GetModuleHandleW(None) else {
            return false;
        };
        let hinst = HINSTANCE(hmod.0);
        let class_name = w!("KryonWebConfirmDialog");
        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(confirm_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let dlg_w = s(468);
        let dlg_h = s(212);
        let mut pr = RECT::default();
        let _ = GetWindowRect(parent, &mut pr);
        let mut x = pr.left + ((pr.right - pr.left) - dlg_w) / 2;
        let mut y = pr.top + ((pr.bottom - pr.top) - dlg_h) / 2;

        let center_pt = POINT {
            x: (pr.left + pr.right) / 2,
            y: (pr.top + pr.bottom) / 2,
        };
        let mon = MonitorFromPoint(center_pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            x = x.clamp(
                mi.rcWork.left + 12,
                (mi.rcWork.right - dlg_w - 12).max(mi.rcWork.left + 12),
            );
            y = y.clamp(
                mi.rcWork.top + 12,
                (mi.rcWork.bottom - dlg_h - 12).max(mi.rcWork.top + 12),
            );
        }

        let title_w = HSTRING::from(title);
        let Ok(dlg) = CreateWindowExW(
            Default::default(),
            class_name,
            &title_w,
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            y,
            dlg_w,
            dlg_h,
            Some(parent),
            None,
            Some(hinst),
            None,
        ) else {
            return false;
        };

        let dark: i32 = if theme.is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            dlg,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            dlg,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        let pad = s(20);
        let header_h = s(44);
        let close_sz = s(28);
        let close_rc = RECT {
            left: dlg_w - s(12) - close_sz,
            top: (header_h - close_sz) / 2,
            right: dlg_w - s(12),
            bottom: (header_h + close_sz) / 2,
        };
        let btn_h = s(34);
        let btn_y = dlg_h - pad - btn_h;
        let ok_w = s(112);
        let cancel_w = s(96);
        let ok_rc = RECT {
            left: dlg_w - pad - ok_w,
            top: btn_y,
            right: dlg_w - pad,
            bottom: btn_y + btn_h,
        };
        let cancel_rc = RECT {
            left: ok_rc.left - s(10) - cancel_w,
            top: btn_y,
            right: ok_rc.left - s(10),
            bottom: btn_y + btn_h,
        };

        CONFIRM_STATE.with(|cell| {
            *cell.borrow_mut() = Some(ConfirmState {
                dlg_hwnd: dlg,
                title: title.to_string(),
                message: message.to_string(),
                confirm_label: confirm_label.to_string(),
                cancel_label: cancel_label.to_string(),
                is_warning,
                theme,
                dpi,
                width: dlg_w,
                height: dlg_h,
                header_h,
                close_rc,
                ok_rc,
                cancel_rc,
                assets: GfxAssets::new(dpi),
                hover: PromptHover::None,
                tracking: false,
                confirmed: false,
                done: false,
            });
        });

        let _ = EnableWindow(parent, false);
        let _ = ShowWindow(dlg, SW_SHOW);
        let _ = SetForegroundWindow(dlg);
        let _ = SetFocus(Some(dlg));

        let mut msg = MSG::default();
        loop {
            let done = CONFIRM_STATE.with(|s| s.borrow().as_ref().map(|c| c.done).unwrap_or(true));
            if done {
                break;
            }
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = EnableWindow(parent, true);
        let _ = DestroyWindow(dlg);
        let _ = SetForegroundWindow(parent);

        CONFIRM_STATE.with(|cell| cell.borrow_mut().take().map(|c| c.confirmed).unwrap_or(false))
    }
}

fn paint_confirm_dialog(st: &ConfirmState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(st.dlg_hwnd, &mut ps);
        if !hdc.is_invalid() {
            if let Some(buf) = DoubleBuffer::new(hdc, st.width, st.height) {
                if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                    let s = |v: i32| scale(v, st.dpi);
                    let sf = |v: i32| s(v) as f32;
                    let stroke = (1.35 * st.dpi as f32 / 96.0).max(1.1);
                    let th = st.theme;
                    let w = st.width as f32;
                    let h = st.height as f32;
                    let warn_col = Rgb::new(0xE3, 0xB3, 0x41);
                    let warn_deep = Rgb::new(0xD2, 0x99, 0x22);

                    canvas.fill_round_rect(0.0, 0.0, w, h, sf(12), th.toolbar_bg, 255);
                    canvas.stroke_round_rect(
                        0.5,
                        0.5,
                        w - 1.0,
                        h - 1.0,
                        sf(12),
                        1.0,
                        if st.is_warning { warn_deep } else { th.border },
                        255,
                    );

                    canvas.draw_line(
                        sf(16),
                        st.header_h as f32 + 0.5,
                        w - sf(16),
                        st.header_h as f32 + 0.5,
                        1.0,
                        th.border,
                        180,
                    );

                    draw_text_ellipsis(
                        buf.hdc(),
                        st.assets.font_ui_bold,
                        &st.title,
                        RECT {
                            left: s(20),
                            top: 0,
                            right: st.close_rc.left - s(8),
                            bottom: st.header_h,
                        },
                        th.text_primary,
                    );

                    let close_hov = st.hover == PromptHover::Close;
                    if close_hov {
                        canvas.fill_round_rect(
                            st.close_rc.left as f32,
                            st.close_rc.top as f32,
                            (st.close_rc.right - st.close_rc.left) as f32,
                            (st.close_rc.bottom - st.close_rc.top) as f32,
                            sf(7),
                            th.danger,
                            215,
                        );
                    }
                    canvas.icon_close(
                        (st.close_rc.left + st.close_rc.right) as f32 * 0.5,
                        (st.close_rc.top + st.close_rc.bottom) as f32 * 0.5,
                        sf(10),
                        stroke,
                        if close_hov { Rgb::new(0xFF, 0xFF, 0xFF) } else { th.text_muted },
                        245,
                    );

                    // Semantic badge icon
                    let ic_col = if st.is_warning { warn_col } else { th.accent };
                    let badge_sz = s(38);
                    let bx = s(20);
                    let by = st.header_h + s(18);
                    canvas.fill_round_rect(
                        bx as f32,
                        by as f32,
                        badge_sz as f32,
                        badge_sz as f32,
                        sf(10),
                        ic_col,
                        36,
                    );
                    canvas.icon_shield(
                        (bx + badge_sz / 2) as f32,
                        (by + badge_sz / 2) as f32,
                        sf(18),
                        stroke * 1.1,
                        ic_col,
                        250,
                        false,
                    );

                    draw_text_wrapped(
                        buf.hdc(),
                        st.assets.font_ui_sm,
                        &st.message,
                        RECT {
                            left: bx + badge_sz + s(14),
                            top: st.header_h + s(16),
                            right: st.width - s(20),
                            bottom: st.cancel_rc.top - s(12),
                        },
                        th.text_primary,
                    );

                    let cancel_hov = st.hover == PromptHover::Cancel;
                    canvas.fill_round_rect(
                        st.cancel_rc.left as f32,
                        st.cancel_rc.top as f32,
                        (st.cancel_rc.right - st.cancel_rc.left) as f32,
                        (st.cancel_rc.bottom - st.cancel_rc.top) as f32,
                        sf(8),
                        if cancel_hov { th.card_hover_bg } else { th.card_bg },
                        255,
                    );
                    canvas.stroke_round_rect(
                        st.cancel_rc.left as f32 + 0.5,
                        st.cancel_rc.top as f32 + 0.5,
                        (st.cancel_rc.right - st.cancel_rc.left) as f32 - 1.0,
                        (st.cancel_rc.bottom - st.cancel_rc.top) as f32 - 1.0,
                        sf(8),
                        1.0,
                        th.border,
                        235,
                    );
                    draw_text_centered(
                        buf.hdc(),
                        st.assets.font_ui_sm,
                        &st.cancel_label,
                        st.cancel_rc,
                        th.text_primary,
                    );

                    let ok_hov = st.hover == PromptHover::Ok;
                    if st.is_warning {
                        canvas.fill_linear_gradient_round_rect(
                            st.ok_rc.left as f32,
                            st.ok_rc.top as f32,
                            (st.ok_rc.right - st.ok_rc.left) as f32,
                            (st.ok_rc.bottom - st.ok_rc.top) as f32,
                            sf(8),
                            warn_deep,
                            if ok_hov { 255 } else { 235 },
                            warn_col,
                            if ok_hov { 255 } else { 235 },
                            false,
                        );
                        draw_text_centered(
                            buf.hdc(),
                            st.assets.font_ui_bold,
                            &st.confirm_label,
                            st.ok_rc,
                            Rgb::new(0x0D, 0x11, 0x17),
                        );
                    } else {
                        canvas.fill_linear_gradient_round_rect(
                            st.ok_rc.left as f32,
                            st.ok_rc.top as f32,
                            (st.ok_rc.right - st.ok_rc.left) as f32,
                            (st.ok_rc.bottom - st.ok_rc.top) as f32,
                            sf(8),
                            th.accent,
                            if ok_hov { 255 } else { 230 },
                            th.accent_secondary,
                            if ok_hov { 255 } else { 220 },
                            false,
                        );
                        draw_text_centered(
                            buf.hdc(),
                            st.assets.font_ui_bold,
                            &st.confirm_label,
                            st.ok_rc,
                            Rgb::new(0xFF, 0xFF, 0xFF),
                        );
                    }
                }
            }
        }
        let _ = EndPaint(st.dlg_hwnd, &ps);
    }
}

fn finish_confirm(confirmed: bool) {
    CONFIRM_STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.confirmed = confirmed;
            st.done = true;
        }
    });
}

unsafe extern "system" fn confirm_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            CONFIRM_STATE.with(|s| {
                if let Some(st) = s.borrow().as_ref() {
                    paint_confirm_dialog(st);
                }
            });
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut pt);
            let is_caption = CONFIRM_STATE.with(|s| {
                s.borrow().as_ref().map_or(false, |st| {
                    pt.y >= 0 && pt.y < st.header_h && !rect_contains(&st.close_rc, pt.x, pt.y)
                })
            });
            return LRESULT(if is_caption { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut changed = false;
            CONFIRM_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if !st.tracking {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        st.tracking = true;
                    }
                    let next = if rect_contains(&st.close_rc, x, y) {
                        PromptHover::Close
                    } else if rect_contains(&st.ok_rc, x, y) {
                        PromptHover::Ok
                    } else if rect_contains(&st.cancel_rc, x, y) {
                        PromptHover::Cancel
                    } else {
                        PromptHover::None
                    };
                    if next != st.hover {
                        st.hover = next;
                        changed = true;
                    }
                }
            });
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let clickable = CONFIRM_STATE.with(|s| {
                    s.borrow()
                        .as_ref()
                        .map_or(false, |st| st.hover != PromptHover::None)
                });
                if clickable {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        let _ = SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
        }
        WM_MOUSELEAVE => {
            let mut changed = false;
            CONFIRM_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.tracking = false;
                    if st.hover != PromptHover::None {
                        st.hover = PromptHover::None;
                        changed = true;
                    }
                }
            });
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let hit = CONFIRM_STATE.with(|s| {
                s.borrow().as_ref().map(|st| {
                    if rect_contains(&st.ok_rc, x, y) {
                        PromptHover::Ok
                    } else if rect_contains(&st.cancel_rc, x, y) {
                        PromptHover::Cancel
                    } else if rect_contains(&st.close_rc, x, y) {
                        PromptHover::Close
                    } else {
                        PromptHover::None
                    }
                })
            });
            match hit {
                Some(PromptHover::Ok) => finish_confirm(true),
                Some(PromptHover::Cancel | PromptHover::Close) => finish_confirm(false),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_RETURN.0 {
                finish_confirm(true);
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                finish_confirm(false);
                return LRESULT(0);
            }
        }
        WM_CLOSE => {
            finish_confirm(false);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
