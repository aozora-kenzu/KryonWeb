use crate::config::AppConfig;
use crate::data::DetectedBrowser;
use crate::extensions::ExtensionStore;
use crate::gfx::{draw_text_centered, draw_text_ellipsis, Canvas, DoubleBuffer, GdiImage, GfxAssets};
use crate::i18n::{tr, Lang};
use crate::theme::{Rgb, Theme};
use crate::ui::{scale, ToastKind};
use crate::wallpaper::WALLPAPERS;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem;
use std::path::Path;
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, GetDC, GetMonitorInfoW, InvalidateRect,
    MonitorFromPoint, ReleaseDC, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindow, GetWindowLongPtrW, IsChild,
    IsWindow, LoadCursorW, PostMessageW, RegisterClassExW, SetCursor, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, GW_OWNER, HTTRANSPARENT, IDC_ARROW, IDC_HAND, MA_NOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, WA_INACTIVE, WM_ACTIVATE, WM_APP,
    WM_CAPTURECHANGED, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_RBUTTONUP,
    WM_SETCURSOR, WNDCLASSEXW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

pub const WM_APP_POPUP_ACTION: u32 = WM_APP + 20;
pub const WM_APP_CLOSE_EXT_POPUP: u32 = WM_APP + 21;
pub const WM_APP_OMNI_PICK: u32 = WM_APP + 22;
const WM_APP_POPUP_UPDATE_ZOOM: u32 = WM_APP + 51;

pub fn update_popup_zoom(popup_hwnd: Option<HWND>, zoom_pct: u32) {
    if let Some(h) = popup_hwnd {
        unsafe {
            if IsWindow(Some(h)).as_bool() {
                let _ = PostMessageW(
                    Some(h),
                    WM_APP_POPUP_UPDATE_ZOOM,
                    WPARAM(zoom_pct as usize),
                    LPARAM(0),
                );
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarkContextTarget {
    Folder(String),
    Item(usize),
    BarEmpty,
}

#[derive(Debug, Clone)]
pub enum PopupKind {
    Wallpaper,
    StartContext,
    MainMenu,
    Extensions,
    VpnMenu(crate::vpn::VpnSnapshot),
    Memory,
    ImportBookmarks(Vec<DetectedBrowser>),
    BookmarkFolder {
        folder_path: String,
        subfolders: Vec<String>,
        bookmarks: Vec<(String, String)>,
        all_bookmarks: Vec<(String, String, String)>,
    },
    BookmarkOverflow {
        /// `(is_folder, display_title, folder_path_or_url)`
        entries: Vec<(bool, String, String)>,
        /// Full `(folder, title, url)` snapshot so hovering folders cascades instantaneously
        all_bookmarks: Vec<(String, String, String)>,
    },
    BookmarkContext {
        target: BookmarkContextTarget,
        has_clipboard: bool,
    },
    BookmarksToolbarSub,
    TabContext {
        index: usize,
        is_pinned: bool,
        is_muted: bool,
        existing_groups: Vec<(u32, String, usize)>,
    },
    TabGroupSub {
        index: usize,
        existing_groups: Vec<(u32, String, usize)>,
    },
    GroupContext {
        group_id: u32,
        name: String,
        color_idx: usize,
    },
    ProfileMenu {
        name: String,
        email: String,
        signed_in: bool,
        sync_enabled: bool,
        sync_busy: bool,
        avatar_path: String,
        active_profile_id: String,
        profiles: Vec<(String, String, usize)>,
    },
    EditContext {
        is_start_search: bool,
        can_undo: bool,
        has_selection: bool,
        has_text: bool,
        has_clipboard: bool,
    },
    WebContext {
        tab_id: u64,
        link_url: Option<String>,
        img_url: Option<String>,
        selection: Option<String>,
        is_editable: bool,
        can_go_back: bool,
        can_go_forward: bool,
        page_url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupAction {
    SetWallpaper(String),
    ChooseWallpaperImage,
    OpenAppearanceSettings,
    ToggleShowClock,
    ToggleClock12h,
    ToggleShowGreeting,
    ToggleShowStartBookmarks,
    ToggleShowBottomButtons,
    ResetStartDefaults,
    NewTab,
    NewPrivateWindow,
    NewEmberTab,
    ReopenClosedTab,
    ZoomOut,
    ZoomReset,
    ZoomIn,
    ToggleFullscreen,
    OpenTranslate,
    ToggleReaderMode,
    OpenMediaPanel,
    OpenNotesPanel,
    SavePage,
    PrintPage,
    OpenHistoryPanel,
    OpenBookmarksPanel,
    OpenDownloadsPanel,
    OpenExtensionsPage,
    VpnToggle,
    VpnSelectProfile(String),
    VpnImportConf,
    VpnDeleteProfile(String),
    VpnToggleKillSwitch,
    OpenPasswordsPanel,
    OpenSettingsPage,
    InstallExtensionCrx,
    InstallExtensionStore,
    InstallExtensionFolder,
    OpenExtensionAction(usize),
    ImportFromBrowser(DetectedBrowser),
    ImportFromHtml,
    OpenBookmarkUrl(String),
    OpenBookmarkSubfolder(String),
    BmOpenAll(String),
    BmOpenNewTab(usize),
    BmOpenPrivate(usize),
    BmEditFolder(String),
    BmEditItem(usize),
    BmDeleteFolder(String),
    BmDeleteItem(usize),
    BmSort(Option<String>),
    BmCutFolder(String),
    BmCutItem(usize),
    BmCopyFolder(String),
    BmCopyItem(usize),
    BmPaste(Option<String>),
    BmAddBookmark(Option<String>),
    BmAddFolder(Option<String>),
    BmOpenToolbarSub,
    BmToolbarAlways,
    BmToolbarNewTab,
    BmToolbarNever,
    BmToggleShowOther,
    BmContextMenu {
        target: BookmarkContextTarget,
        screen_x: i32,
        screen_y: i32,
        parent_hwnd: isize,
    },
    BmOverflowDrop {
        src_idx: usize,
        insert_before_idx: Option<usize>,
        into_folder_idx: Option<usize>,
    },
    BmFolderDrop {
        folder_path: String,
        src_is_folder: bool,
        src_target: String,
        insert_before_target: Option<String>,
        into_folder_path: Option<String>,
    },
    BmNoop,
    TabNew,
    TabDuplicate(usize),
    TabTogglePin(usize),
    TabToggleMute(usize),
    TabOpenGroupSub(usize),
    TabAssignExistingGroup(usize, u32),
    TabGroupWork(usize),
    TabGroupDev(usize),
    TabGroupMedia(usize),
    TabGroupResearch(usize),
    TabGroupNew(usize),
    TabGroupNone(usize),
    GroupNewTab(u32),
    GroupRename(u32),
    GroupSetColor(u32, usize),
    GroupUngroup(u32),
    GroupClose(u32),
    TabClose(usize),
    TabCloseOthers(usize),
    TabReopenClosed,
    ProfileSignIn,
    ProfileSignOut,
    ProfileSyncNow,
    ProfileToggleSync,
    SwitchProfile(String),
    CreateProfile,
    OpenAccountSettings,
    DouseOtherTabs,
    OpenPerformanceSettings,
    ExitApp,
    EditUndo(bool),
    EditCut(bool),
    EditCopy(bool),
    EditPaste(bool),
    EditPasteAndGo(bool),
    EditDelete(bool),
    EditSelectAll(bool),
    WebOpenLinkNewTab(String),
    WebOpenLinkEmber(String),
    WebCopyText(String),
    WebOpenImgNewTab(String),
    WebSearchSelection(String),
    WebTranslateSelection,
    WebExecCmd(u64, String),
    WebBack(u64),
    WebForward(u64),
    WebReload(u64),
    WebViewSource(String),
    WebInspect(u64),
    PopupScroll(i32),
}

struct HitItem {
    rect: RECT,
    action: PopupAction,
}

pub struct PopupSnapshot {
    pub kind: PopupKind,
    pub dpi: u32,
    pub theme: Theme,
    pub lang: Lang,
    pub config: AppConfig,
    pub extensions: Vec<(usize, String, String, bool, String)>,
    pub zoom_pct: u32,
    pub ram_mb: u32,
    pub limit_mb: u32,
}

struct PopupState {
    owner: HWND,
    hwnd: HWND,
    snap: PopupSnapshot,
    assets: GfxAssets,
    ext_icons: HashMap<usize, GdiImage>,
    profile_avatar: Option<GdiImage>,
    width: i32,
    height: i32,
    hits: Vec<HitItem>,
    hover_idx: Option<usize>,
    scroll_idx: usize,
    tracking: bool,
    child_sub: Option<HWND>,
    child_sub_key: Option<String>,
    parent_popup: Option<HWND>,
    is_submenu: bool,
    all_bookmarks: Vec<(String, String, String)>,
    existing_groups: Vec<(u32, String, usize)>,
    overflow_rows: Vec<(usize, RECT, bool)>,
    bm_drag_idx: Option<usize>,
    bm_drag_start_x: i32,
    bm_drag_start_y: i32,
    bm_drag_cur_x: i32,
    bm_drag_cur_y: i32,
    bm_drag_active: bool,
    result_slot: std::rc::Rc<RefCell<Option<PopupAction>>>,
}

const POPUP_CLASS: PCWSTR = w!("KryonWebFloatingPopup");

thread_local! {
    /// Tracks the currently open root popup as `(popup_hwnd, owner_hwnd, anchor_x, anchor_y)`.
    static ACTIVE_ROOT_POPUP: RefCell<Option<(isize, isize, i32, i32)>> = const { RefCell::new(None) };
    /// Records a root popup dismissed via `WA_INACTIVE` so re-clicking its anchor button closes instead of reopening.
    static LAST_DISMISSED_POPUP: RefCell<Option<(isize, i32, i32, std::time::Instant)>> = const { RefCell::new(None) };
}

fn should_suppress_reopen(owner: HWND, anchor_x: i32, anchor_y: i32) -> bool {
    let dismissed = LAST_DISMISSED_POPUP.with(|slot| slot.borrow_mut().take());
    if let Some((last_owner, last_x, last_y, when)) = dismissed {
        return last_owner == owner.0 as isize
            && last_x == anchor_x
            && last_y == anchor_y
            && when.elapsed().as_millis() < 250;
    }
    false
}

fn clear_active_root_if_match(hwnd: HWND) {
    ACTIVE_ROOT_POPUP.with(|slot| {
        if slot.borrow().is_some_and(|(h, _, _, _)| h == hwnd.0 as isize) {
            *slot.borrow_mut() = None;
        }
    });
}

pub fn show_popup(
    owner: HWND,
    anchor_x: i32,
    anchor_y: i32,
    align_right: bool,
    open_upward: bool,
    kind: PopupKind,
    dpi: u32,
    theme: Theme,
    lang: Lang,
    config: &AppConfig,
    ext_store: &ExtensionStore,
    zoom_pct: u32,
    ram_mb: u32,
    result_slot: std::rc::Rc<RefCell<Option<PopupAction>>>,
) -> Option<HWND> {
    if should_suppress_reopen(owner, anchor_x, anchor_y) {
        return None;
    }
    let s = |v: i32| scale(v, dpi);
    let extensions: Vec<(usize, String, String, bool, String)> = ext_store
        .items
        .iter()
        .enumerate()
        .map(|(i, e)| (i, e.name.clone(), e.version.clone(), e.enabled, e.icon_path.clone()))
        .collect();

    let (w, h) = match kind {
        PopupKind::Wallpaper => {
            let rows = ((WALLPAPERS.len() as i32) + 1) / 2;
            (s(356), s(rows * 28 + 2 * 30 + 24))
        }
        PopupKind::StartContext => (s(228), s(28 + 6 * 32 + 20)),
        PopupKind::MainMenu => (s(308), s(382)),
        PopupKind::Extensions => {
            let ext_rows = extensions.len().min(6) as i32;
            (s(258), s(ext_rows * 34 + (if ext_rows > 0 { 12 } else { 0 }) + 4 * 34 + 18))
        }
        PopupKind::VpnMenu(ref snap) => {
            let prof_rows = snap.profiles.len().min(6) as i32;
            let extra_stats = if snap.status.is_connected() { 22 } else { 0 };
            let extra_err = if matches!(snap.status, crate::vpn::VpnStatus::Error(_)) { 22 } else { 0 };
            let list_h = if prof_rows > 0 { prof_rows * 36 + 10 } else { 28 };
            (s(284), s(16 + 40 + extra_stats + extra_err + 40 + 34 + 10 + list_h + 40 + 10))
        }
        PopupKind::Memory => (s(244), s(168)),
        PopupKind::ImportBookmarks(ref list) => {
            let rows = list.len().max(1) as i32;
            (s(276), s(rows * 34 + 12 + 34 + 14))
        }
        PopupKind::BookmarkFolder { ref subfolders, ref bookmarks, .. } => {
            let count = subfolders.len() + bookmarks.len();
            let visible = count.min(16).max(1) as i32;
            let scroll_bar = if count > 16 { 22 } else { 0 };
            let footer = if count > 0 { 38 } else { 0 };
            (s(310), s(34 + visible * 31 + scroll_bar + footer + 12))
        }
        PopupKind::BookmarkOverflow { ref entries, .. } => {
            let count = entries.len();
            let visible = count.min(16).max(1) as i32;
            let scroll_bar = if count > 16 { 22 } else { 0 };
            (s(310), s(visible * 31 + scroll_bar + 12))
        }
        PopupKind::BookmarkContext { ref target, .. } => {
            let h = match target {
                BookmarkContextTarget::Folder(_) => 414,
                BookmarkContextTarget::Item(_) => 444,
                BookmarkContextTarget::BarEmpty => 248,
            };
            (s(238), s(h))
        }
        PopupKind::BookmarksToolbarSub => (s(226), s(112)),
        PopupKind::TabContext { .. } => (s(268), s(266)),
        PopupKind::TabGroupSub { ref existing_groups, .. } => {
            let extra = if existing_groups.is_empty() {
                0
            } else {
                existing_groups.len() as i32 * 30 + 9
            };
            (s(220), s(204 + extra))
        }
        PopupKind::GroupContext { .. } => (s(236), s(200)),
        PopupKind::ProfileMenu { signed_in, ref profiles, .. } => {
            let prof_rows = profiles.len().min(6) as i32;
            (s(272), s((if signed_in { 324 } else { 256 }) + 34 + prof_rows * 30 + 34))
        }
        PopupKind::EditContext { .. } => (s(244), s(242)),
        PopupKind::WebContext {
            ref link_url,
            ref img_url,
            ref selection,
            is_editable,
            ..
        } => {
            let mut rows = 0i32;
            let mut seps = 0i32;
            if link_url.is_some() { rows += 3; seps += 1; }
            if img_url.is_some() { rows += 2; seps += 1; }
            if selection.is_some() { rows += 3; seps += 1; }
            if is_editable { rows += 4; seps += 1; }
            rows += 3;
            seps += 1;
            rows += 4;
            (s(264), s(rows * 30 + seps * 9 + 16))
        }
    };

    let mut x = if align_right { anchor_x - w } else { anchor_x };
    let mut y = if open_upward { anchor_y - h } else { anchor_y };

    // Clamp cleanly to monitor work area
    unsafe {
        let mon = MonitorFromPoint(windows::Win32::Foundation::POINT { x: anchor_x, y: anchor_y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - w - 6).max(mi.rcWork.left + 6));
            y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - h - 6).max(mi.rcWork.top + 6));
        }

        let Ok(hinst) = GetModuleHandleW(None) else { return None };
        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(popup_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: POPUP_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            POPUP_CLASS,
            w!(""),
            WS_POPUP | WS_CLIPSIBLINGS,
            x,
            y,
            w,
            h,
            Some(owner),
            None,
            Some(hinst.into()),
            None,
        )
        .ok()?;

        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        let mut ext_icons = HashMap::new();
        if matches!(kind, PopupKind::Extensions) {
            for (idx, _name, _ver, _en, icon_path) in &extensions {
                if !icon_path.is_empty() {
                    if let Some(img) = GdiImage::from_file(Path::new(icon_path)) {
                        ext_icons.insert(*idx, img);
                    }
                }
            }
        }
        let profile_avatar = if let PopupKind::ProfileMenu { ref avatar_path, .. } = kind {
            if !avatar_path.is_empty() {
                GdiImage::from_file(Path::new(avatar_path))
            } else {
                None
            }
        } else {
            None
        };

        let all_bookmarks = match kind {
            PopupKind::BookmarkFolder { ref all_bookmarks, .. } => all_bookmarks.clone(),
            PopupKind::BookmarkOverflow { ref all_bookmarks, .. } => all_bookmarks.clone(),
            _ => Vec::new(),
        };
        let existing_groups = match kind {
            PopupKind::TabContext { ref existing_groups, .. } => existing_groups.clone(),
            PopupKind::TabGroupSub { ref existing_groups, .. } => existing_groups.clone(),
            _ => Vec::new(),
        };
        let snap = PopupSnapshot {
            kind,
            dpi,
            theme,
            lang,
            config: config.clone(),
            extensions,
            zoom_pct,
            ram_mb,
            limit_mb: config.memory_limit_mb,
        };
        let state = Box::new(PopupState {
            owner,
            hwnd,
            snap,
            assets: GfxAssets::new(dpi),
            ext_icons,
            profile_avatar,
            width: w,
            height: h,
            hits: Vec::new(),
            hover_idx: None,
            scroll_idx: 0,
            tracking: false,
            child_sub: None,
            child_sub_key: None,
            parent_popup: None,
            is_submenu: false,
            all_bookmarks,
            existing_groups,
            overflow_rows: Vec::new(),
            bm_drag_idx: None,
            bm_drag_start_x: 0,
            bm_drag_start_y: 0,
            bm_drag_cur_x: 0,
            bm_drag_cur_y: 0,
            bm_drag_active: false,
            result_slot,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
        ACTIVE_ROOT_POPUP.with(|slot| {
            *slot.borrow_mut() = Some((hwnd.0 as isize, owner.0 as isize, anchor_x, anchor_y));
        });
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        Some(hwnd)
    }
}

fn paint_popup(state: &mut PopupState) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(state.hwnd, &mut ps);
        if !hdc.is_invalid() {
            if let Some(buf) = DoubleBuffer::new(hdc, state.width, state.height) {
                if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                    let dpi = state.snap.dpi;
                    let s = |v: i32| scale(v, dpi);
                    let sf = |v: i32| s(v) as f32;
                    let stroke = (1.35 * dpi as f32 / 96.0).max(1.1);
                    let th = state.snap.theme;
                    let lang = state.snap.lang;
                    let w = state.width;
                    let h = state.height;

                    canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, sf(10), th.toolbar_bg, 255);
                    canvas.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, sf(10), 1.0, th.border, 255);

                    state.hits.clear();
                    let pad = s(6);
                    let mut y = pad;

                    let add_row = |state: &mut PopupState,
                                   yy: i32,
                                   rh: i32,
                                   label: &str,
                                   right_txt: Option<&str>,
                                   checked: bool,
                                   icon: u8,
                                   action: PopupAction| {
                        let rc = RECT { left: pad, top: yy, right: w - pad, bottom: yy + rh };
                        let idx = state.hits.len();
                        let hov = state.hover_idx == Some(idx);
                        if hov {
                            canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, rh as f32, sf(7), th.tab_hover_bg, 255);
                        }
                        let icx = (rc.left + s(18)) as f32;
                        let icy = (rc.top + rc.bottom) as f32 * 0.5;
                        let fg = if hov { th.text_primary } else { th.text_muted };
                        let accent_fg = if checked { th.accent } else { fg };
                        match icon {
                            1 => canvas.icon_palette(icx, icy, sf(12), stroke, accent_fg, 240),
                            2 => canvas.icon_settings(icx, icy, sf(12), stroke, fg, 230),
                            3 => canvas.icon_history(icx, icy, sf(12), stroke, accent_fg, 240),
                            4 => canvas.icon_star(icx, icy, sf(12), stroke, accent_fg, 240, checked),
                            5 => canvas.icon_plus(icx, icy, sf(11), stroke, fg, 240),
                            6 => canvas.icon_private(icx, icy, sf(12), stroke, th.accent_secondary, 240),
                            7 => canvas.icon_flame(icx, icy, sf(12), stroke, th.accent_warm, 240),
                            8 => canvas.icon_translate(icx, icy, sf(12), stroke, fg, 230),
                            9 => canvas.icon_note(icx, icy, sf(12), stroke, fg, 230),
                            10 => canvas.icon_download(icx, icy, sf(12), stroke, fg, 230),
                            11 => canvas.icon_puzzle(icx, icy, sf(12), stroke, fg, 230),
                            12 => canvas.icon_folder(icx, icy, sf(12), stroke, fg, 230),
                            13 => canvas.icon_ram(icx, icy, sf(12), stroke, Rgb::new(0x10, 0xB9, 0x81), 240),
                            14 => canvas.icon_user(icx, icy, sf(12), stroke, accent_fg, 230),
                            15 => canvas.icon_reload(icx, icy, sf(11), stroke, fg, 230),
                            16 => canvas.icon_upload(icx, icy, sf(12), stroke, fg, 235),
                            17 => canvas.icon_power(icx, icy, sf(12), stroke, fg, 235),
                            18 => canvas.icon_pin(icx, icy, sf(12), stroke, accent_fg, 240),
                            19 => canvas.icon_speaker(icx, icy, sf(12), stroke, fg, 235, false),
                            20 => canvas.icon_speaker(icx, icy, sf(12), stroke, th.accent_warm, 240, true),
                            21 => canvas.icon_close(icx, icy, sf(10), stroke, if hov { th.danger } else { fg }, 240),
                            22 => canvas.icon_copy(icx, icy, sf(12), stroke, fg, 235),
                            _ => {}
                        }
                        let is_chevron = right_txt == Some("›");
                        let right_pad = if is_chevron {
                            s(28)
                        } else if right_txt.is_some() {
                            s(108)
                        } else if checked {
                            s(28)
                        } else {
                            s(10)
                        };
                        draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, label, RECT { left: rc.left + s(34), top: rc.top, right: rc.right - right_pad, bottom: rc.bottom }, th.text_primary);
                        if is_chevron {
                            let ccx = (rc.right - s(14)) as f32;
                            let chev = sf(4);
                            let ccol = if hov { th.text_primary } else { th.text_muted };
                            canvas.draw_line(ccx - chev * 0.5, icy - chev, ccx + chev * 0.5, icy, stroke, ccol, 240);
                            canvas.draw_line(ccx + chev * 0.5, icy, ccx - chev * 0.5, icy + chev, stroke, ccol, 240);
                        } else if let Some(rt) = right_txt {
                            draw_text_ellipsis(buf.hdc(), state.assets.font_badge, rt, RECT { left: rc.right - s(102), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, th.text_muted);
                        } else if checked {
                            canvas.icon_check((rc.right - s(16)) as f32, icy, sf(11), stroke * 1.1, th.accent, 255);
                        }
                        state.hits.push(HitItem { rect: rc, action });
                    };

                    let sep = |yy: i32| {
                        canvas.draw_line(s(12) as f32, yy as f32 + 0.5, (w - s(12)) as f32, yy as f32 + 0.5, 1.0, th.border, 220);
                    };

                    let kind = state.snap.kind.clone();
                    match &kind {
                        PopupKind::Wallpaper => {
                            let cur_wp = state.snap.config.wallpaper_id.clone();
                            let cols = 2;
                            let col_w = (w - pad * 2 - s(4)) / cols;
                            let row_h = s(28);
                            let rows = ((WALLPAPERS.len() as i32) + 1) / 2;
                            for (i, wp) in WALLPAPERS.iter().enumerate() {
                                let r = (i as i32) / cols;
                                let c = (i as i32) % cols;
                                let x0 = pad + c * (col_w + s(4));
                                let y0 = y + r * row_h;
                                let rc = RECT { left: x0, top: y0, right: x0 + col_w, bottom: y0 + row_h - s(2) };
                                let idx = state.hits.len();
                                let hov = state.hover_idx == Some(idx);
                                let checked = cur_wp == wp.id;
                                if hov {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sf(6), th.tab_hover_bg, 255);
                                }
                                let ic_col = if checked { th.accent } else if hov { th.text_primary } else { th.text_muted };
                                canvas.icon_palette((rc.left + s(14)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(11), stroke, ic_col, 240);
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_badge,
                                    wp.label,
                                    RECT { left: rc.left + s(28), top: rc.top, right: rc.right - (if checked { s(22) } else { s(6) }), bottom: rc.bottom },
                                    if checked || hov { th.text_primary } else { th.text_muted },
                                );
                                if checked {
                                    canvas.icon_check((rc.right - s(12)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(10), stroke * 1.1, th.accent, 255);
                                }
                                state.hits.push(HitItem { rect: rc, action: PopupAction::SetWallpaper(wp.id.to_string()) });
                            }
                            y += rows * row_h + s(4);
                            sep(y);
                            y += s(6);
                            add_row(state, y, s(28), tr(lang, "choose_own_image"), None, cur_wp == "custom", 12, PopupAction::ChooseWallpaperImage);
                            y += s(30);
                            add_row(state, y, s(28), tr(lang, "appearance_settings"), None, false, 2, PopupAction::OpenAppearanceSettings);
                        }
                        PopupKind::StartContext => {
                            draw_text_ellipsis(buf.hdc(), state.assets.font_badge, tr(lang, "shown_start_page"), RECT { left: s(14), top: y + s(4), right: w - s(12), bottom: y + s(24) }, th.text_muted);
                            y += s(26);
                            let c = state.snap.config.clone();
                            add_row(state, y, s(30), tr(lang, "clock_lbl"), None, c.show_clock, 3, PopupAction::ToggleShowClock); y += s(32);
                            add_row(state, y, s(30), tr(lang, "clock_12h_lbl"), None, c.clock_12h, 3, PopupAction::ToggleClock12h); y += s(32);
                            add_row(state, y, s(30), tr(lang, "greeting_date_lbl"), None, c.show_greeting, 14, PopupAction::ToggleShowGreeting); y += s(32);
                            add_row(state, y, s(30), tr(lang, "bookmarks"), None, c.show_start_bookmarks, 4, PopupAction::ToggleShowStartBookmarks); y += s(32);
                            add_row(state, y, s(30), tr(lang, "bottom_buttons_lbl"), None, c.show_bottom_buttons, 1, PopupAction::ToggleShowBottomButtons); y += s(34);
                            sep(y);
                            y += s(6);
                            add_row(state, y, s(30), tr(lang, "restore_defaults"), None, false, 15, PopupAction::ResetStartDefaults);
                        }
                        PopupKind::MainMenu => {
                            // Top 4 tab actions
                            add_row(state, y, s(29), tr(lang, "sc_new_tab"), Some("Ctrl+T"), false, 5, PopupAction::NewTab); y += s(30);
                            add_row(state, y, s(29), tr(lang, "private_window"), Some("Ctrl+Shift+N"), false, 6, PopupAction::NewPrivateWindow); y += s(30);
                            add_row(state, y, s(29), tr(lang, "ember_tab"), Some("Ctrl+Shift+E"), false, 7, PopupAction::NewEmberTab); y += s(30);
                            add_row(state, y, s(29), tr(lang, "sc_reopen_tab"), Some("Ctrl+Shift+T"), false, 15, PopupAction::ReopenClosedTab); y += s(34);
                            sep(y); y += s(8);

                            // Zoom row: [Zoom label]  [- 100% +] [FS]
                            draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, tr(lang, "zoom_lbl"), RECT { left: s(34), top: y, right: s(110), bottom: y + s(28) }, th.text_primary);
                            let zx = s(128);
                            let pill_rc = RECT { left: zx, top: y + s(1), right: zx + s(110), bottom: y + s(27) };
                            canvas.fill_round_rect(pill_rc.left as f32, pill_rc.top as f32, (pill_rc.right - pill_rc.left) as f32, (pill_rc.bottom - pill_rc.top) as f32, sf(13), th.card_bg, 255);
                            let zm_rc = RECT { left: zx, top: y + s(1), right: zx + s(30), bottom: y + s(27) };
                            if state.hover_idx == Some(state.hits.len()) {
                                canvas.fill_round_rect(zm_rc.left as f32, zm_rc.top as f32, (zm_rc.right - zm_rc.left) as f32, (zm_rc.bottom - zm_rc.top) as f32, sf(13), th.tab_hover_bg, 255);
                            }
                            draw_text_centered(buf.hdc(), state.assets.font_ui_bold, "−", zm_rc, th.text_primary);
                            state.hits.push(HitItem { rect: zm_rc, action: PopupAction::ZoomOut });
                            let zr_rc = RECT { left: zx + s(30), top: y + s(1), right: zx + s(80), bottom: y + s(27) };
                            if state.hover_idx == Some(state.hits.len()) {
                                canvas.fill_round_rect(zr_rc.left as f32, zr_rc.top as f32, (zr_rc.right - zr_rc.left) as f32, (zr_rc.bottom - zr_rc.top) as f32, sf(6), th.tab_hover_bg, 255);
                            }
                            draw_text_centered(buf.hdc(), state.assets.font_badge, &format!("{}%", state.snap.zoom_pct), zr_rc, th.text_primary);
                            state.hits.push(HitItem { rect: zr_rc, action: PopupAction::ZoomReset });
                            let zp_rc = RECT { left: zx + s(80), top: y + s(1), right: zx + s(110), bottom: y + s(27) };
                            if state.hover_idx == Some(state.hits.len()) {
                                canvas.fill_round_rect(zp_rc.left as f32, zp_rc.top as f32, (zp_rc.right - zp_rc.left) as f32, (zp_rc.bottom - zp_rc.top) as f32, sf(13), th.tab_hover_bg, 255);
                            }
                            draw_text_centered(buf.hdc(), state.assets.font_ui_bold, "+", zp_rc, th.text_primary);
                            state.hits.push(HitItem { rect: zp_rc, action: PopupAction::ZoomIn });
                            let fs_rc = RECT { left: w - s(38), top: y + s(1), right: w - s(10), bottom: y + s(27) };
                            let fs_bg = if state.hover_idx == Some(state.hits.len()) { th.tab_hover_bg } else { th.card_bg };
                            canvas.fill_round_rect(fs_rc.left as f32, fs_rc.top as f32, (fs_rc.right - fs_rc.left) as f32, (fs_rc.bottom - fs_rc.top) as f32, sf(7), fs_bg, 255);
                            draw_text_centered(buf.hdc(), state.assets.font_badge, "⛶", fs_rc, th.text_primary);
                            state.hits.push(HitItem { rect: fs_rc, action: PopupAction::ToggleFullscreen });
                            y += s(34);

                            // 2-column tools grid
                            let hw = (w - pad * 2 - s(4)) / 2;
                            let mut add_half = |col: i32, yy: i32, lbl: &str, ic: u8, act: PopupAction| {
                                let lx = pad + col * (hw + s(4));
                                let rc = RECT { left: lx, top: yy, right: lx + hw, bottom: yy + s(28) };
                                if state.hover_idx == Some(state.hits.len()) {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, hw as f32, sf(28), sf(6), th.tab_hover_bg, 255);
                                }
                                let icx = (rc.left + s(16)) as f32;
                                let icy = (rc.top + rc.bottom) as f32 * 0.5;
                                match ic {
                                    8 => canvas.icon_translate(icx, icy, sf(11), stroke, th.text_muted, 235),
                                    9 => canvas.icon_note(icx, icy, sf(11), stroke, th.text_muted, 235),
                                    10 => canvas.icon_download(icx, icy, sf(11), stroke, th.text_muted, 235),
                                    3 => canvas.icon_history(icx, icy, sf(11), stroke, th.text_muted, 235),
                                    4 => canvas.icon_star(icx, icy, sf(11), stroke, th.text_muted, 235, false),
                                    11 => canvas.icon_puzzle(icx, icy, sf(11), stroke, th.text_muted, 235),
                                    _ => canvas.icon_settings(icx, icy, sf(11), stroke, th.text_muted, 235),
                                }
                                draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, lbl, RECT { left: rc.left + s(30), top: rc.top, right: rc.right - s(4), bottom: rc.bottom }, th.text_primary);
                                state.hits.push(HitItem { rect: rc, action: act });
                            };
                            add_half(0, y, tr(lang, "translate"), 8, PopupAction::OpenTranslate);
                            add_half(1, y, tr(lang, "reader_mode"), 9, PopupAction::ToggleReaderMode);
                            y += s(30);
                            add_half(0, y, tr(lang, "tt_mini_player"), 10, PopupAction::OpenMediaPanel);
                            add_half(1, y, tr(lang, "notes"), 9, PopupAction::OpenNotesPanel);
                            y += s(30);
                            add_half(0, y, tr(lang, "save_lbl"), 10, PopupAction::SavePage);
                            add_half(1, y, tr(lang, "print_lbl"), 9, PopupAction::PrintPage);
                            y += s(34);
                            sep(y); y += s(8);

                            // 2-column library grid
                            add_half(0, y, tr(lang, "history"), 3, PopupAction::OpenHistoryPanel);
                            add_half(1, y, tr(lang, "bookmarks"), 4, PopupAction::OpenBookmarksPanel);
                            y += s(30);
                            add_half(0, y, tr(lang, "downloads"), 10, PopupAction::OpenDownloadsPanel);
                            add_half(1, y, tr(lang, "extensions"), 11, PopupAction::OpenExtensionsPage);
                            y += s(34);
                            sep(y); y += s(8);

                            // Bottom footer: RAM indicator + 4 quick action icons
                            let ram_str = format!("{} MB", state.snap.ram_mb);
                            canvas.icon_flame((s(20)) as f32, (y + s(15)) as f32, sf(12), stroke, Rgb::new(0x10, 0xB9, 0x81), 255);
                            let ram_rc = RECT { left: s(32), top: y, right: s(118), bottom: y + s(30) };
                            draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, &ram_str, ram_rc, th.text_muted);
                            state.hits.push(HitItem { rect: ram_rc, action: PopupAction::OpenPerformanceSettings });

                            let icons: [(u8, PopupAction); 4] = [
                                (1, PopupAction::OpenAppearanceSettings),
                                (14, PopupAction::OpenPasswordsPanel),
                                (2, PopupAction::OpenSettingsPage),
                                (99, PopupAction::ExitApp),
                            ];
                            let mut ix = w - s(10) - 4 * s(32);
                            for (ic, act) in icons {
                                let rc = RECT { left: ix, top: y + s(1), right: ix + s(28), bottom: y + s(29) };
                                if state.hover_idx == Some(state.hits.len()) {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, sf(28), sf(28), sf(7), th.tab_hover_bg, 255);
                                }
                                let icx = (rc.left + rc.right) as f32 * 0.5;
                                let icy = (rc.top + rc.bottom) as f32 * 0.5;
                                match ic {
                                    1 => canvas.icon_palette(icx, icy, sf(12), stroke, th.text_muted, 235),
                                    14 => canvas.icon_key(icx, icy, sf(12), stroke, th.text_muted, 235),
                                    2 => canvas.icon_settings(icx, icy, sf(12), stroke, th.text_muted, 235),
                                    _ => canvas.icon_power(icx, icy, sf(12), stroke, th.text_muted, 235),
                                }
                                state.hits.push(HitItem { rect: rc, action: act });
                                ix += s(32);
                            }
                        }
                        PopupKind::Extensions => {
                            let list = state.snap.extensions.clone();
                            for (ext_idx, name, _ver, en, _icon_path) in list.iter().take(6) {
                                let rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(32) };
                                let hit_i = state.hits.len();
                                let hov = state.hover_idx == Some(hit_i);
                                if hov {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, sf(32), sf(7), th.tab_hover_bg, 255);
                                }
                                let ix = rc.left + s(9);
                                let iy = rc.top + s(7);
                                if let Some(img) = state.ext_icons.get(ext_idx) {
                                    canvas.draw_image(img, ix as f32, iy as f32, sf(18), sf(18));
                                } else {
                                    let ch_lbl = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('E').to_ascii_uppercase().to_string();
                                    canvas.fill_round_rect(ix as f32, iy as f32, sf(18), sf(18), sf(4), th.accent, 55);
                                    draw_text_centered(buf.hdc(), state.assets.font_badge, &ch_lbl, RECT { left: ix, top: iy, right: ix + s(18), bottom: iy + s(18) }, th.accent);
                                }
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_ui_sm,
                                    name,
                                    RECT { left: rc.left + s(34), top: rc.top, right: rc.right - s(26), bottom: rc.bottom },
                                    if *en { th.text_primary } else { th.text_muted },
                                );
                                if *en {
                                    canvas.icon_check((rc.right - s(16)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(10), stroke * 1.1, th.accent, 255);
                                }
                                state.hits.push(HitItem { rect: rc, action: PopupAction::OpenExtensionAction(*ext_idx) });
                                y += s(34);
                            }
                            if !list.is_empty() {
                                y += s(4);
                                sep(y);
                                y += s(8);
                            }
                            add_row(state, y, s(32), tr(lang, "load_from_crx"), None, false, 11, PopupAction::InstallExtensionCrx); y += s(34);
                            add_row(state, y, s(32), "Chrome Web Store", None, false, 8, PopupAction::InstallExtensionStore); y += s(34);
                            add_row(state, y, s(32), tr(lang, "load_from_folder"), None, false, 12, PopupAction::InstallExtensionFolder); y += s(34);
                            add_row(state, y, s(32), tr(lang, "manage_extensions"), None, false, 2, PopupAction::OpenExtensionsPage);
                        }
                        PopupKind::VpnMenu(snap) => {
                            let is_conn = snap.status.is_connected();
                            let is_active = snap.status.is_active();
                            let status_col = if is_conn {
                                Rgb::new(0x22, 0xC5, 0x5E)
                            } else if matches!(snap.status, crate::vpn::VpnStatus::Connecting) {
                                Rgb::new(0xF5, 0x9E, 0x0B)
                            } else if matches!(snap.status, crate::vpn::VpnStatus::Error(_)) {
                                th.danger
                            } else {
                                th.text_muted
                            };

                            // Header row: Shield + "WireGuard VPN" + status pill
                            canvas.icon_shield((pad + s(12)) as f32, (y + s(18)) as f32, sf(14), stroke, status_col, 240, is_conn);
                            draw_text_ellipsis(
                                buf.hdc(),
                                state.assets.font_ui_sm,
                                "WireGuard VPN",
                                RECT { left: pad + s(28), top: y, right: w - pad - s(92), bottom: y + s(34) },
                                th.text_primary,
                            );
                            let badge_txt = snap.status.short_label();
                            let badge_rc = RECT { left: w - pad - s(88), top: y + s(7), right: w - pad - s(2), bottom: y + s(27) };
                            canvas.fill_round_rect(badge_rc.left as f32, badge_rc.top as f32, (badge_rc.right - badge_rc.left) as f32, (badge_rc.bottom - badge_rc.top) as f32, sf(10), status_col, 40);
                            draw_text_centered(buf.hdc(), state.assets.font_badge, badge_txt, badge_rc, status_col);
                            y += s(38);

                            if is_conn {
                                let stats_txt = format!(
                                    "↓ {}   ↑ {}",
                                    crate::vpn::format_bytes(snap.rx_bytes),
                                    crate::vpn::format_bytes(snap.tx_bytes)
                                );
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_badge,
                                    &stats_txt,
                                    RECT { left: pad + s(8), top: y, right: w - pad - s(8), bottom: y + s(18) },
                                    th.text_muted,
                                );
                                y += s(22);
                            }
                            if let crate::vpn::VpnStatus::Error(ref err) = snap.status {
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_badge,
                                    err,
                                    RECT { left: pad + s(8), top: y, right: w - pad - s(8), bottom: y + s(18) },
                                    th.danger,
                                );
                                y += s(22);
                            }

                            // Primary Connect / Disconnect button
                            let btn_rc = RECT { left: pad + s(4), top: y, right: w - pad - s(4), bottom: y + s(34) };
                            let btn_hit = state.hits.len();
                            let btn_hov = state.hover_idx == Some(btn_hit);
                            let btn_bg = if is_active {
                                if btn_hov { Rgb::new(0xDC, 0x26, 0x26) } else { Rgb::new(0xEF, 0x44, 0x44) }
                            } else {
                                if btn_hov { th.accent_warm } else { th.accent }
                            };
                            canvas.fill_round_rect(btn_rc.left as f32, btn_rc.top as f32, (btn_rc.right - btn_rc.left) as f32, (btn_rc.bottom - btn_rc.top) as f32, sf(8), btn_bg, 235);
                            let btn_lbl = if is_conn {
                                "Disconnect"
                            } else if is_active {
                                "Cancel"
                            } else {
                                "Connect"
                            };
                            draw_text_centered(buf.hdc(), state.assets.font_ui_sm, btn_lbl, btn_rc, Rgb::new(0xFF, 0xFF, 0xFF));
                            state.hits.push(HitItem { rect: btn_rc, action: PopupAction::VpnToggle });
                            y += s(40);

                            // Kill-switch toggle row
                            let ks_rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(32) };
                            let ks_hit = state.hits.len();
                            if state.hover_idx == Some(ks_hit) {
                                canvas.fill_round_rect(ks_rc.left as f32, ks_rc.top as f32, (ks_rc.right - ks_rc.left) as f32, sf(32), sf(7), th.tab_hover_bg, 255);
                            }
                            draw_text_ellipsis(
                                buf.hdc(),
                                state.assets.font_ui_sm,
                                "Kill-Switch (block leaks)",
                                RECT { left: ks_rc.left + s(10), top: ks_rc.top, right: ks_rc.right - s(48), bottom: ks_rc.bottom },
                                th.text_primary,
                            );
                            let sw_w = sf(30);
                            let sw_h = sf(16);
                            let sw_x = (ks_rc.right - s(10)) as f32 - sw_w;
                            let sw_y = (ks_rc.top + ks_rc.bottom) as f32 * 0.5 - sw_h * 0.5;
                            canvas.fill_round_rect(sw_x, sw_y, sw_w, sw_h, sw_h * 0.5, if snap.kill_switch { th.accent } else { th.border }, 255);
                            let knob_x = if snap.kill_switch { sw_x + sw_w - sw_h * 0.5 } else { sw_x + sw_h * 0.5 };
                            canvas.fill_circle(knob_x, sw_y + sw_h * 0.5, sw_h * 0.36, Rgb::new(0xFF, 0xFF, 0xFF), 255);
                            state.hits.push(HitItem { rect: ks_rc, action: PopupAction::VpnToggleKillSwitch });
                            y += s(34);

                            y += s(4);
                            sep(y);
                            y += s(8);

                            // Profile list
                            if snap.profiles.is_empty() {
                                draw_text_centered(
                                    buf.hdc(),
                                    state.assets.font_badge,
                                    "No WireGuard .conf imported yet",
                                    RECT { left: pad, top: y, right: w - pad, bottom: y + s(24) },
                                    th.text_muted,
                                );
                                y += s(28);
                            } else {
                                for (pid, pname, pendpoint) in snap.profiles.iter().take(6) {
                                    let is_sel = snap.active_profile_id.as_deref() == Some(pid.as_str());
                                    let row_rc = RECT { left: pad, top: y, right: w - pad - s(30), bottom: y + s(34) };
                                    let del_rc = RECT { left: w - pad - s(28), top: y + s(3), right: w - pad, bottom: y + s(31) };
                                    let hit_i = state.hits.len();
                                    if state.hover_idx == Some(hit_i) {
                                        canvas.fill_round_rect(row_rc.left as f32, row_rc.top as f32, (row_rc.right - row_rc.left) as f32, sf(34), sf(7), th.tab_hover_bg, 255);
                                    }
                                    if is_sel {
                                        canvas.icon_check((row_rc.left + s(12)) as f32, (row_rc.top + row_rc.bottom) as f32 * 0.5, sf(10), stroke * 1.1, th.accent, 255);
                                    }
                                    draw_text_ellipsis(
                                        buf.hdc(),
                                        state.assets.font_ui_sm,
                                        pname,
                                        RECT { left: row_rc.left + s(26), top: row_rc.top + s(1), right: row_rc.right - s(6), bottom: row_rc.top + s(19) },
                                        if is_sel { th.accent } else { th.text_primary },
                                    );
                                    draw_text_ellipsis(
                                        buf.hdc(),
                                        state.assets.font_badge,
                                        pendpoint,
                                        RECT { left: row_rc.left + s(26), top: row_rc.top + s(18), right: row_rc.right - s(6), bottom: row_rc.bottom - s(1) },
                                        th.text_muted,
                                    );
                                    state.hits.push(HitItem { rect: row_rc, action: PopupAction::VpnSelectProfile(pid.clone()) });

                                    let del_hit = state.hits.len();
                                    if state.hover_idx == Some(del_hit) {
                                        canvas.fill_round_rect(del_rc.left as f32, del_rc.top as f32, (del_rc.right - del_rc.left) as f32, (del_rc.bottom - del_rc.top) as f32, sf(6), th.danger, 45);
                                    }
                                    canvas.icon_close((del_rc.left + del_rc.right) as f32 * 0.5, (del_rc.top + del_rc.bottom) as f32 * 0.5, sf(8), stroke, th.text_muted, 220);
                                    state.hits.push(HitItem { rect: del_rc, action: PopupAction::VpnDeleteProfile(pid.clone()) });
                                    y += s(36);
                                }
                                y += s(6);
                            }

                            sep(y);
                            y += s(6);
                            add_row(state, y, s(32), "Import WireGuard .conf…", None, false, 12, PopupAction::VpnImportConf);
                        }
                        PopupKind::ImportBookmarks(list) => {
                            if list.is_empty() {
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_ui_sm,
                                    tr(lang, "no_browsers_detected"),
                                    RECT { left: s(14), top: y, right: w - s(14), bottom: y + s(32) },
                                    th.text_muted,
                                );
                                y += s(34);
                            } else {
                                for browser in list {
                                    add_row(
                                        state,
                                        y,
                                        s(32),
                                        &browser.label,
                                        None,
                                        false,
                                        4,
                                        PopupAction::ImportFromBrowser(browser.clone()),
                                    );
                                    y += s(34);
                                }
                            }
                            y += s(4);
                            sep(y);
                            y += s(8);
                            add_row(
                                state,
                                y,
                                s(32),
                                tr(lang, "from_html_file"),
                                None,
                                false,
                                16,
                                PopupAction::ImportFromHtml,
                            );
                        }
                        PopupKind::BookmarkFolder { folder_path, subfolders, bookmarks, .. } => {
                            state.overflow_rows.clear();
                            if !state.is_submenu {
                                let hdr_label = folder_path.replace('/', " / ");
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_badge,
                                    &hdr_label,
                                    RECT { left: s(14), top: y + s(4), right: w - s(12), bottom: y + s(26) },
                                    th.accent_warm,
                                );
                                y += s(28);
                                sep(y);
                                y += s(6);
                            }
                            let mut combined: Vec<(bool, String, String)> = Vec::with_capacity(subfolders.len() + bookmarks.len());
                            for sub in subfolders {
                                let full_sub = if folder_path.is_empty() { sub.clone() } else { format!("{folder_path}/{sub}") };
                                combined.push((true, sub.clone(), full_sub));
                            }
                            for (title, url) in bookmarks {
                                combined.push((false, title.clone(), url.clone()));
                            }
                            let max_vis = 16usize;
                            let max_scroll = combined.len().saturating_sub(max_vis);
                            if state.scroll_idx > max_scroll {
                                state.scroll_idx = max_scroll;
                            }
                            let drag_src = if state.bm_drag_active { state.bm_drag_idx } else { None };
                            if combined.is_empty() {
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_ui_sm,
                                    tr(lang, "empty_folder"),
                                    RECT { left: s(14), top: y, right: w - s(14), bottom: y + s(28) },
                                    th.text_muted,
                                );
                            } else {
                                for (rel_idx, (is_folder, label, target)) in combined.iter().skip(state.scroll_idx).take(max_vis).enumerate() {
                                    let abs_idx = state.scroll_idx + rel_idx;
                                    let row_rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(30) };
                                    state.overflow_rows.push((abs_idx, row_rc, *is_folder));
                                    if drag_src == Some(abs_idx) {
                                        canvas.fill_round_rect(row_rc.left as f32, row_rc.top as f32, (row_rc.right - row_rc.left) as f32, sf(30), sf(7), th.tab_hover_bg, 110);
                                        canvas.stroke_round_rect(row_rc.left as f32 + 0.5, row_rc.top as f32 + 0.5, (row_rc.right - row_rc.left) as f32 - 1.0, sf(30) - 1.0, sf(7), 1.0, th.accent, 140);
                                    }
                                    if *is_folder {
                                        add_row(
                                            state,
                                            y,
                                            s(30),
                                            label,
                                            Some("›"),
                                            false,
                                            12,
                                            PopupAction::OpenBookmarkSubfolder(target.clone()),
                                        );
                                    } else {
                                        add_row(
                                            state,
                                            y,
                                            s(30),
                                            label,
                                            None,
                                            false,
                                            4,
                                            PopupAction::OpenBookmarkUrl(target.clone()),
                                        );
                                    }
                                    y += s(31);
                                }
                                if let Some(src_idx) = drag_src {
                                    let (_ins_before, into_folder, bar_y) = compute_folder_drop_visual(
                                        &state.overflow_rows,
                                        subfolders.len(),
                                        combined.len(),
                                        src_idx,
                                        state.bm_drag_cur_y,
                                    );
                                    if let Some(fj) = into_folder {
                                        if let Some((_, frc, _)) = state.overflow_rows.iter().find(|(idx, _, _)| *idx == fj) {
                                            canvas.fill_round_rect(frc.left as f32, frc.top as f32, (frc.right - frc.left) as f32, (frc.bottom - frc.top) as f32, sf(7), th.accent, 52);
                                            canvas.stroke_round_rect(frc.left as f32 + 0.5, frc.top as f32 + 0.5, (frc.right - frc.left) as f32 - 1.0, (frc.bottom - frc.top) as f32 - 1.0, sf(7), 1.4, th.accent, 235);
                                        }
                                    } else if let Some(by) = bar_y {
                                        let bar_h = sf(3).max(2.0);
                                        canvas.fill_round_rect(pad as f32 + sf(2), by as f32 - bar_h * 0.5, (w - pad * 2) as f32 - sf(4), bar_h, bar_h * 0.5, th.accent, 255);
                                    }
                                }
                                if max_scroll > 0 {
                                    let bar_y = y + s(2);
                                    let bar_h = s(20);
                                    let half_w = (w - pad * 2 - s(4)) / 2;
                                    let up_rc = RECT { left: pad, top: bar_y, right: pad + half_w, bottom: bar_y + bar_h };
                                    let dn_rc = RECT { left: up_rc.right + s(4), top: bar_y, right: w - pad, bottom: bar_y + bar_h };
                                    let up_idx = state.hits.len();
                                    let up_hov = state.scroll_idx > 0 && state.hover_idx == Some(up_idx);
                                    if up_hov {
                                        canvas.fill_round_rect(up_rc.left as f32, up_rc.top as f32, (up_rc.right - up_rc.left) as f32, bar_h as f32, sf(6), th.tab_hover_bg, 255);
                                    }
                                    let up_col = if state.scroll_idx == 0 { th.border } else if up_hov { th.text_primary } else { th.text_muted };
                                    let ucx = (up_rc.left + up_rc.right) as f32 * 0.5;
                                    let ucy = (up_rc.top + up_rc.bottom) as f32 * 0.5;
                                    canvas.draw_line(ucx - sf(4), ucy + sf(2), ucx, ucy - sf(2), stroke, up_col, 240);
                                    canvas.draw_line(ucx, ucy - sf(2), ucx + sf(4), ucy + sf(2), stroke, up_col, 240);
                                    state.hits.push(HitItem { rect: up_rc, action: PopupAction::PopupScroll(-3) });

                                    let dn_idx = state.hits.len();
                                    let dn_hov = state.scroll_idx < max_scroll && state.hover_idx == Some(dn_idx);
                                    if dn_hov {
                                        canvas.fill_round_rect(dn_rc.left as f32, dn_rc.top as f32, (dn_rc.right - dn_rc.left) as f32, bar_h as f32, sf(6), th.tab_hover_bg, 255);
                                    }
                                    let dn_col = if state.scroll_idx >= max_scroll { th.border } else if dn_hov { th.text_primary } else { th.text_muted };
                                    let dcx = (dn_rc.left + dn_rc.right) as f32 * 0.5;
                                    let dcy = (dn_rc.top + dn_rc.bottom) as f32 * 0.5;
                                    canvas.draw_line(dcx - sf(4), dcy - sf(2), dcx, dcy + sf(2), stroke, dn_col, 240);
                                    canvas.draw_line(dcx, dcy + sf(2), dcx + sf(4), dcy - sf(2), stroke, dn_col, 240);
                                    state.hits.push(HitItem { rect: dn_rc, action: PopupAction::PopupScroll(3) });
                                    y += bar_h + s(2);
                                }
                                y += s(4);
                                sep(y);
                                y += s(4);
                                add_row(state, y, s(30), "Open All in Tabs", None, false, 0, PopupAction::BmOpenAll(folder_path.clone()));
                            }
                        }
                        PopupKind::BookmarkOverflow { entries, .. } => {
                            state.overflow_rows.clear();
                            let max_vis = 16usize;
                            let max_scroll = entries.len().saturating_sub(max_vis);
                            if state.scroll_idx > max_scroll {
                                state.scroll_idx = max_scroll;
                            }
                            let drag_src = if state.bm_drag_active { state.bm_drag_idx } else { None };
                            if entries.is_empty() {
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    state.assets.font_ui_sm,
                                    tr(lang, "empty_folder"),
                                    RECT { left: s(14), top: y, right: w - s(14), bottom: y + s(28) },
                                    th.text_muted,
                                );
                            } else {
                                for (rel_idx, (is_folder, label, target)) in entries.iter().skip(state.scroll_idx).take(max_vis).enumerate() {
                                    let abs_idx = state.scroll_idx + rel_idx;
                                    let row_rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(30) };
                                    state.overflow_rows.push((abs_idx, row_rc, *is_folder));
                                    if drag_src == Some(abs_idx) {
                                        canvas.fill_round_rect(row_rc.left as f32, row_rc.top as f32, (row_rc.right - row_rc.left) as f32, sf(30), sf(7), th.tab_hover_bg, 110);
                                        canvas.stroke_round_rect(row_rc.left as f32 + 0.5, row_rc.top as f32 + 0.5, (row_rc.right - row_rc.left) as f32 - 1.0, sf(30) - 1.0, sf(7), 1.0, th.accent, 140);
                                    }
                                    if *is_folder {
                                        add_row(
                                            state,
                                            y,
                                            s(30),
                                            label,
                                            Some("›"),
                                            false,
                                            12,
                                            PopupAction::OpenBookmarkSubfolder(target.clone()),
                                        );
                                    } else {
                                        add_row(
                                            state,
                                            y,
                                            s(30),
                                            label,
                                            None,
                                            false,
                                            4,
                                            PopupAction::OpenBookmarkUrl(target.clone()),
                                        );
                                    }
                                    y += s(31);
                                }
                                if let Some(src_idx) = drag_src {
                                    let (ins_before, into_folder, bar_y) = compute_overflow_drop_visual(
                                        &state.overflow_rows,
                                        entries,
                                        src_idx,
                                        state.bm_drag_cur_y,
                                    );
                                    if let Some(fj) = into_folder {
                                        if let Some((_, frc, _)) = state.overflow_rows.iter().find(|(idx, _, _)| *idx == fj) {
                                            canvas.fill_round_rect(frc.left as f32, frc.top as f32, (frc.right - frc.left) as f32, (frc.bottom - frc.top) as f32, sf(7), th.accent, 52);
                                            canvas.stroke_round_rect(frc.left as f32 + 0.5, frc.top as f32 + 0.5, (frc.right - frc.left) as f32 - 1.0, (frc.bottom - frc.top) as f32 - 1.0, sf(7), 1.4, th.accent, 235);
                                        }
                                    } else if let Some(by) = bar_y {
                                        let _ = ins_before;
                                        let bar_h = sf(3).max(2.0);
                                        canvas.fill_round_rect(pad as f32 + sf(2), by as f32 - bar_h * 0.5, (w - pad * 2) as f32 - sf(4), bar_h, bar_h * 0.5, th.accent, 255);
                                    }
                                }
                                if max_scroll > 0 {
                                    let bar_y = y + s(2);
                                    let bar_h = s(20);
                                    let half_w = (w - pad * 2 - s(4)) / 2;
                                    let up_rc = RECT { left: pad, top: bar_y, right: pad + half_w, bottom: bar_y + bar_h };
                                    let dn_rc = RECT { left: up_rc.right + s(4), top: bar_y, right: w - pad, bottom: bar_y + bar_h };
                                    let up_idx = state.hits.len();
                                    let up_hov = state.scroll_idx > 0 && state.hover_idx == Some(up_idx);
                                    if up_hov {
                                        canvas.fill_round_rect(up_rc.left as f32, up_rc.top as f32, (up_rc.right - up_rc.left) as f32, bar_h as f32, sf(6), th.tab_hover_bg, 255);
                                    }
                                    let up_col = if state.scroll_idx == 0 { th.border } else if up_hov { th.text_primary } else { th.text_muted };
                                    let ucx = (up_rc.left + up_rc.right) as f32 * 0.5;
                                    let ucy = (up_rc.top + up_rc.bottom) as f32 * 0.5;
                                    canvas.draw_line(ucx - sf(4), ucy + sf(2), ucx, ucy - sf(2), stroke, up_col, 240);
                                    canvas.draw_line(ucx, ucy - sf(2), ucx + sf(4), ucy + sf(2), stroke, up_col, 240);
                                    state.hits.push(HitItem { rect: up_rc, action: PopupAction::PopupScroll(-3) });

                                    let dn_idx = state.hits.len();
                                    let dn_hov = state.scroll_idx < max_scroll && state.hover_idx == Some(dn_idx);
                                    if dn_hov {
                                        canvas.fill_round_rect(dn_rc.left as f32, dn_rc.top as f32, (dn_rc.right - dn_rc.left) as f32, bar_h as f32, sf(6), th.tab_hover_bg, 255);
                                    }
                                    let dn_col = if state.scroll_idx >= max_scroll { th.border } else if dn_hov { th.text_primary } else { th.text_muted };
                                    let dcx = (dn_rc.left + dn_rc.right) as f32 * 0.5;
                                    let dcy = (dn_rc.top + dn_rc.bottom) as f32 * 0.5;
                                    canvas.draw_line(dcx - sf(4), dcy - sf(2), dcx, dcy + sf(2), stroke, dn_col, 240);
                                    canvas.draw_line(dcx, dcy + sf(2), dcx + sf(4), dcy - sf(2), stroke, dn_col, 240);
                                    state.hits.push(HitItem { rect: dn_rc, action: PopupAction::PopupScroll(3) });
                                }
                            }
                        }
                        PopupKind::BookmarkContext { target, has_clipboard } => {
                            let add_dim_row = |state: &mut PopupState, yy: i32, lbl: &str, right_txt: Option<&str>, checked: bool, icon: u8, disabled: bool, act: PopupAction| {
                                let rc = RECT { left: pad, top: yy, right: w - pad, bottom: yy + s(29) };
                                let idx = state.hits.len();
                                let hov = !disabled && state.hover_idx == Some(idx);
                                if hov {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, sf(29), sf(7), th.tab_hover_bg, 255);
                                }
                                let icx = (rc.left + s(16)) as f32;
                                let icy = (rc.top + rc.bottom) as f32 * 0.5;
                                let fg = if disabled { th.text_muted } else if hov { th.text_primary } else { th.text_muted };
                                let al = if disabled { 90 } else { 235 };
                                match icon {
                                    1 => canvas.icon_folder(icx, icy, sf(11), stroke, if disabled { fg } else { th.accent_warm }, al),
                                    2 => canvas.icon_star(icx, icy, sf(11), stroke, fg, al, checked),
                                    3 => canvas.icon_plus(icx, icy, sf(10), stroke, fg, al),
                                    4 => canvas.icon_trash(icx, icy, sf(11), stroke, if hov { th.danger } else { fg }, al),
                                    5 => canvas.icon_settings(icx, icy, sf(11), stroke, fg, al),
                                    6 => canvas.icon_check(icx, icy, sf(10), stroke * 1.1, th.accent, 255),
                                    _ => {}
                                }
                                let tx_col = if disabled { th.text_muted } else { th.text_primary };
                                let rpad = if right_txt.is_some() { s(44) } else { s(8) };
                                draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, lbl, RECT { left: rc.left + s(32), top: rc.top, right: rc.right - rpad, bottom: rc.bottom }, tx_col);
                                if let Some(rt) = right_txt {
                                    draw_text_ellipsis(buf.hdc(), state.assets.font_badge, rt, RECT { left: rc.right - s(38), top: rc.top, right: rc.right - s(8), bottom: rc.bottom }, th.text_muted);
                                }
                                state.hits.push(HitItem { rect: rc, action: if disabled { PopupAction::BmNoop } else { act } });
                            };

                            let folder_ctx = match target {
                                BookmarkContextTarget::Folder(f) => Some(f.clone()),
                                _ => None,
                            };
                            match target {
                                BookmarkContextTarget::Folder(name) => {
                                    add_dim_row(state, y, tr(lang, "bm_open_all"), None, false, 1, false, PopupAction::BmOpenAll(name.clone())); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_edit_folder"), None, false, 5, false, PopupAction::BmEditFolder(name.clone())); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_delete_folder"), None, false, 4, false, PopupAction::BmDeleteFolder(name.clone())); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_sort_name"), None, false, 0, false, PopupAction::BmSort(Some(name.clone()))); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_cut"), None, false, 0, false, PopupAction::BmCutFolder(name.clone())); y += s(30);
                                    add_dim_row(state, y, tr(lang, "copy"), None, false, 0, false, PopupAction::BmCopyFolder(name.clone())); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_paste"), None, false, 0, !*has_clipboard, PopupAction::BmPaste(folder_ctx.clone())); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_add_bookmark"), None, false, 3, false, PopupAction::BmAddBookmark(folder_ctx.clone())); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_add_folder"), None, false, 1, false, PopupAction::BmAddFolder(folder_ctx.clone())); y += s(30);
                                }
                                BookmarkContextTarget::Item(idx) => {
                                    add_dim_row(state, y, tr(lang, "bm_open_new_tab"), None, false, 2, false, PopupAction::BmOpenNewTab(*idx)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_open_private"), None, false, 0, false, PopupAction::BmOpenPrivate(*idx)); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_edit_bookmark"), None, false, 5, false, PopupAction::BmEditItem(*idx)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_delete_bookmark"), None, false, 4, false, PopupAction::BmDeleteItem(*idx)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_sort_name"), None, false, 0, false, PopupAction::BmSort(None)); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_cut"), None, false, 0, false, PopupAction::BmCutItem(*idx)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "copy"), None, false, 0, false, PopupAction::BmCopyItem(*idx)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_paste"), None, false, 0, !*has_clipboard, PopupAction::BmPaste(None)); y += s(30);
                                    y += s(3); sep(y); y += s(6);
                                    add_dim_row(state, y, tr(lang, "bm_add_bookmark"), None, false, 3, false, PopupAction::BmAddBookmark(None)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_add_folder"), None, false, 1, false, PopupAction::BmAddFolder(None)); y += s(30);
                                }
                                BookmarkContextTarget::BarEmpty => {
                                    add_dim_row(state, y, tr(lang, "bm_add_bookmark"), None, false, 3, false, PopupAction::BmAddBookmark(None)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_add_folder"), None, false, 1, false, PopupAction::BmAddFolder(None)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_paste"), None, false, 0, !*has_clipboard, PopupAction::BmPaste(None)); y += s(30);
                                    add_dim_row(state, y, tr(lang, "bm_sort_name"), None, false, 0, false, PopupAction::BmSort(None)); y += s(30);
                                }
                            }
                            y += s(3); sep(y); y += s(6);
                            add_dim_row(state, y, tr(lang, "bm_toolbar"), Some("›"), false, 0, false, PopupAction::BmOpenToolbarSub); y += s(30);
                            let show_other = state.snap.config.show_other_bookmarks;
                            add_dim_row(state, y, tr(lang, "bm_show_other"), None, false, if show_other { 6 } else { 0 }, false, PopupAction::BmToggleShowOther); y += s(30);
                            add_dim_row(state, y, tr(lang, "bm_manage"), None, false, 2, false, PopupAction::OpenBookmarksPanel);
                        }
                        PopupKind::BookmarksToolbarSub => {
                            let c = &state.snap.config;
                            let always = c.show_bookmarks_bar && !c.bookmarks_bar_newtab_only;
                            let newtab = c.show_bookmarks_bar && c.bookmarks_bar_newtab_only;
                            let never = !c.show_bookmarks_bar;
                            let sub_rows: [(&str, Option<&str>, bool, PopupAction); 3] = [
                                (tr(lang, "bm_always_show"), None, always, PopupAction::BmToolbarAlways),
                                (tr(lang, "bm_only_newtab"), None, newtab, PopupAction::BmToolbarNewTab),
                                (tr(lang, "bm_never_show"), Some("Ctrl+Shift+B"), never, PopupAction::BmToolbarNever),
                            ];
                            for (lbl, rt, is_chk, act) in sub_rows {
                                let rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(32) };
                                let idx = state.hits.len();
                                let hov = state.hover_idx == Some(idx);
                                if hov {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, sf(32), sf(7), th.tab_hover_bg, 255);
                                }
                                let icy = (rc.top + rc.bottom) as f32 * 0.5;
                                if is_chk {
                                    canvas.icon_check((rc.left + s(16)) as f32, icy, sf(10), stroke * 1.1, th.accent, 255);
                                }
                                let rpad = if rt.is_some() { s(88) } else { s(10) };
                                draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, lbl, RECT { left: rc.left + s(32), top: rc.top, right: rc.right - rpad, bottom: rc.bottom }, th.text_primary);
                                if let Some(shortcut) = rt {
                                    draw_text_ellipsis(buf.hdc(), state.assets.font_badge, shortcut, RECT { left: rc.right - s(82), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, th.text_muted);
                                }
                                state.hits.push(HitItem { rect: rc, action: act });
                                y += s(33);
                            }
                        }
                        PopupKind::ProfileMenu { name, email, signed_in, sync_enabled, sync_busy, active_profile_id, profiles, .. } => {
                            // Top profile header with circular avatar
                            let hdr_h = s(62);
                            let asz = sf(40);
                            let ar = asz * 0.5;
                            let ax = (pad + s(8)) as f32;
                            let ay = (y + s(11)) as f32;
                            if let Some(ref img) = state.profile_avatar {
                                canvas.set_clip_round_rect(ax, ay, asz, asz, ar);
                                canvas.draw_image_cover(img, ax, ay, asz, asz);
                                canvas.reset_clip();
                                canvas.stroke_circle(ax + ar, ay + ar, ar - 0.5, 1.2, th.border, 240);
                            } else if *signed_in {
                                canvas.fill_linear_gradient_round_rect(ax, ay, asz, asz, ar, th.accent, 255, th.accent_warm, 255, true);
                                let init = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('U').to_ascii_uppercase().to_string();
                                draw_text_centered(
                                    buf.hdc(),
                                    state.assets.font_ui_bold,
                                    &init,
                                    RECT { left: ax as i32, top: ay as i32, right: (ax + asz) as i32, bottom: (ay + asz) as i32 },
                                    Rgb::new(0xFF, 0xFF, 0xFF),
                                );
                            } else {
                                canvas.fill_circle(ax + ar, ay + ar, ar, th.card_bg, 255);
                                canvas.stroke_circle(ax + ar, ay + ar, ar - 0.5, 1.0, th.border, 230);
                                canvas.icon_user(ax + ar, ay + ar, sf(18), stroke, th.text_muted, 240);
                            }
                            let tx_l = pad + s(58);
                            let disp_name = if *signed_in && !name.is_empty() { name.as_str() } else { tr(lang, "not_signed_in") };
                            let disp_sub = if *signed_in { email.as_str() } else { tr(lang, "sign_in_sync_hint") };
                            draw_text_ellipsis(buf.hdc(), state.assets.font_ui_bold, disp_name, RECT { left: tx_l, top: y + s(12), right: w - s(12), bottom: y + s(32) }, th.text_primary);
                            draw_text_ellipsis(buf.hdc(), state.assets.font_badge, disp_sub, RECT { left: tx_l, top: y + s(32), right: w - s(12), bottom: y + s(50) }, th.text_muted);
                            y += hdr_h;
                            sep(y);
                            y += s(6);

                            let draw_profiles_section = |state: &mut PopupState, yy: &mut i32| {
                                sep(*yy); *yy += s(8);
                                draw_text_ellipsis(buf.hdc(), state.assets.font_badge, &tr(lang, "profiles_heading").to_ascii_uppercase(), RECT { left: pad + s(10), top: *yy, right: w - pad - s(10), bottom: *yy + s(18) }, th.text_muted);
                                *yy += s(22);
                                for (pid, pname, cidx) in profiles.iter().take(6) {
                                    let rc = RECT { left: pad, top: *yy, right: w - pad, bottom: *yy + s(28) };
                                    let idx = state.hits.len();
                                    let hov = state.hover_idx == Some(idx);
                                    let is_act = pid == active_profile_id;
                                    if hov || is_act {
                                        canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sf(7), if hov { th.tab_hover_bg } else { th.card_bg }, 235);
                                    }
                                    let dot_col = crate::tab::GROUP_COLORS[cidx % crate::tab::GROUP_COLORS.len()];
                                    canvas.fill_circle((rc.left + s(16)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(5), dot_col, 255);
                                    draw_text_ellipsis(buf.hdc(), if is_act { state.assets.font_ui_bold } else { state.assets.font_ui_sm }, pname, RECT { left: rc.left + s(30), top: rc.top, right: rc.right - s(26), bottom: rc.bottom }, th.text_primary);
                                    if is_act {
                                        canvas.icon_check((rc.right - s(14)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(11), stroke, th.accent, 255);
                                    }
                                    state.hits.push(HitItem { rect: rc, action: PopupAction::SwitchProfile(pid.clone()) });
                                    *yy += s(30);
                                }
                                add_row(state, *yy, s(30), tr(lang, "new_profile_btn"), None, false, 5, PopupAction::CreateProfile);
                                *yy += s(32);
                            };

                            if *signed_in {
                                let sync_lbl = if *sync_busy { tr(lang, "syncing_btn") } else { tr(lang, "sync_now") };
                                add_row(state, y, s(30), sync_lbl, None, false, 15, PopupAction::ProfileSyncNow); y += s(32);
                                add_row(state, y, s(30), tr(lang, "sync_across_devices"), None, *sync_enabled, 14, PopupAction::ProfileToggleSync); y += s(34);
                                sep(y); y += s(6);
                                add_row(state, y, s(30), tr(lang, "sec_account_data"), None, false, 2, PopupAction::OpenAccountSettings); y += s(31);
                                add_row(state, y, s(30), tr(lang, "passwords"), None, false, 14, PopupAction::OpenPasswordsPanel); y += s(31);
                                add_row(state, y, s(30), tr(lang, "bookmarks"), None, false, 4, PopupAction::OpenBookmarksPanel); y += s(31);
                                add_row(state, y, s(30), tr(lang, "sc_new_ember"), None, false, 7, PopupAction::NewEmberTab); y += s(34);
                                draw_profiles_section(state, &mut y);
                                sep(y); y += s(6);
                                add_row(state, y, s(30), tr(lang, "sign_out"), None, false, 17, PopupAction::ProfileSignOut);
                            } else {
                                let btn_rc = RECT { left: pad + s(4), top: y + s(2), right: w - pad - s(4), bottom: y + s(34) };
                                let btn_idx = state.hits.len();
                                let btn_hov = state.hover_idx == Some(btn_idx);
                                canvas.fill_round_rect(
                                    btn_rc.left as f32,
                                    btn_rc.top as f32,
                                    (btn_rc.right - btn_rc.left) as f32,
                                    (btn_rc.bottom - btn_rc.top) as f32,
                                    sf(8),
                                    th.accent,
                                    if btn_hov { 90 } else { 52 },
                                );
                                canvas.stroke_round_rect(
                                    btn_rc.left as f32 + 0.5,
                                    btn_rc.top as f32 + 0.5,
                                    (btn_rc.right - btn_rc.left) as f32 - 1.0,
                                    (btn_rc.bottom - btn_rc.top) as f32 - 1.0,
                                    sf(8),
                                    1.0,
                                    th.accent,
                                    195,
                                );
                                draw_text_centered(buf.hdc(), state.assets.font_ui_bold, tr(lang, "sign_in_google"), btn_rc, th.text_primary);
                                state.hits.push(HitItem { rect: btn_rc, action: PopupAction::ProfileSignIn });
                                y += s(40);
                                sep(y); y += s(6);
                                add_row(state, y, s(30), tr(lang, "sec_account_data"), None, false, 2, PopupAction::OpenAccountSettings); y += s(31);
                                add_row(state, y, s(30), tr(lang, "passwords"), None, false, 14, PopupAction::OpenPasswordsPanel); y += s(31);
                                add_row(state, y, s(30), tr(lang, "bookmarks"), None, false, 4, PopupAction::OpenBookmarksPanel); y += s(31);
                                add_row(state, y, s(30), tr(lang, "sc_new_ember"), None, false, 7, PopupAction::NewEmberTab); y += s(32);
                                draw_profiles_section(state, &mut y);
                            }
                        }
                        PopupKind::TabContext { index, is_pinned, is_muted, .. } => {
                            let idx = *index;
                            let pin_lbl = if *is_pinned { tr(lang, "tab_unpin") } else { tr(lang, "tab_pin") };
                            let mute_lbl = if *is_muted { tr(lang, "tab_unmute") } else { tr(lang, "tab_mute") };
                            add_row(state, y, s(30), tr(lang, "new_tab"), Some("Ctrl+T"), false, 5, PopupAction::TabNew); y += s(30);
                            add_row(state, y, s(30), tr(lang, "tab_duplicate"), None, false, 22, PopupAction::TabDuplicate(idx)); y += s(30);
                            add_row(state, y, s(30), pin_lbl, None, *is_pinned, 18, PopupAction::TabTogglePin(idx)); y += s(30);
                            add_row(state, y, s(30), mute_lbl, None, false, if *is_muted { 20 } else { 19 }, PopupAction::TabToggleMute(idx)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "tab_add_group"), Some("›"), false, 12, PopupAction::TabOpenGroupSub(idx)); y += s(30);
                            y += s(3); sep(y); y += s(6);
                            add_row(state, y, s(30), tr(lang, "sc_close_tab"), Some("Ctrl+W"), false, 21, PopupAction::TabClose(idx)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "tab_close_others"), None, false, 21, PopupAction::TabCloseOthers(idx)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "reopen_tab"), Some("Ctrl+Shift+T"), false, 3, PopupAction::TabReopenClosed);
                        }
                        PopupKind::TabGroupSub { index, existing_groups } => {
                            let idx = *index;
                            if !existing_groups.is_empty() {
                                for (gid, gname, cidx) in existing_groups {
                                    let rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(30) };
                                    let hit_i = state.hits.len();
                                    if state.hover_idx == Some(hit_i) {
                                        canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, sf(30), sf(7), th.tab_hover_bg, 255);
                                    }
                                    let dot_col = crate::tab::GROUP_COLORS[*cidx % crate::tab::GROUP_COLORS.len()];
                                    canvas.fill_circle((rc.left + s(18)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(5), dot_col, 255);
                                    draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, gname, RECT { left: rc.left + s(34), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, th.text_primary);
                                    state.hits.push(HitItem { rect: rc, action: PopupAction::TabAssignExistingGroup(idx, *gid) });
                                    y += s(30);
                                }
                                y += s(3); sep(y); y += s(6);
                            }
                            let presets: [(&str, Rgb, PopupAction); 4] = [
                                (tr(lang, "grp_work"), Rgb::new(0x38, 0xBD, 0xF8), PopupAction::TabGroupWork(idx)),
                                (tr(lang, "grp_dev"), Rgb::new(0xA8, 0x55, 0xF7), PopupAction::TabGroupDev(idx)),
                                (tr(lang, "media"), Rgb::new(0xEC, 0x48, 0x99), PopupAction::TabGroupMedia(idx)),
                                (tr(lang, "grp_research"), Rgb::new(0x10, 0xB9, 0x81), PopupAction::TabGroupResearch(idx)),
                            ];
                            for (lbl, dot_col, act) in presets {
                                let rc = RECT { left: pad, top: y, right: w - pad, bottom: y + s(30) };
                                let hit_i = state.hits.len();
                                let hov = state.hover_idx == Some(hit_i);
                                if hov {
                                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, sf(30), sf(7), th.tab_hover_bg, 255);
                                }
                                let icx = (rc.left + s(18)) as f32;
                                let icy = (rc.top + rc.bottom) as f32 * 0.5;
                                canvas.fill_circle(icx, icy, sf(5), dot_col, 255);
                                draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, lbl, RECT { left: rc.left + s(34), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, th.text_primary);
                                state.hits.push(HitItem { rect: rc, action: act });
                                y += s(30);
                            }
                            y += s(3); sep(y); y += s(6);
                            add_row(state, y, s(30), tr(lang, "tab_new_group"), None, false, 5, PopupAction::TabGroupNew(idx)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "tab_remove_group"), None, false, 21, PopupAction::TabGroupNone(idx));
                        }
                        PopupKind::GroupContext { group_id, name, color_idx } => {
                            let gid = *group_id;
                            draw_text_ellipsis(buf.hdc(), state.assets.font_ui_bold, name, RECT { left: pad + s(10), top: y + s(2), right: w - pad - s(10), bottom: y + s(24) }, th.text_primary);
                            y += s(26);
                            let count = crate::tab::GROUP_COLORS.len() as i32;
                            let sw_gap = (w - pad * 2 - s(20)) / count;
                            let cy = (y + s(14)) as f32;
                            for (ci, &col) in crate::tab::GROUP_COLORS.iter().enumerate() {
                                let cx = (pad + s(10) + sw_gap * ci as i32 + sw_gap / 2) as f32;
                                let r = sf(8);
                                let hit_i = state.hits.len();
                                let rc = RECT { left: (cx - sf(12)) as i32, top: y + s(2), right: (cx + sf(12)) as i32, bottom: y + s(26) };
                                if *color_idx == ci || state.hover_idx == Some(hit_i) {
                                    canvas.stroke_circle(cx, cy, r + 2.5 * dpi as f32 / 96.0, 1.6, if *color_idx == ci { th.text_primary } else { col }, 235);
                                }
                                canvas.fill_circle(cx, cy, r, col, 255);
                                state.hits.push(HitItem { rect: rc, action: PopupAction::GroupSetColor(gid, ci) });
                            }
                            y += s(32);
                            sep(y); y += s(6);
                            add_row(state, y, s(30), tr(lang, "grp_new_tab"), None, false, 5, PopupAction::GroupNewTab(gid)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "grp_rename"), None, false, 12, PopupAction::GroupRename(gid)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "grp_ungroup"), None, false, 15, PopupAction::GroupUngroup(gid)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "grp_close"), None, false, 21, PopupAction::GroupClose(gid));
                        }
                        PopupKind::Memory => {
                            let lim = if state.snap.limit_mb == 0 { tr(lang, "disable").to_string() } else { format!("{} MB", state.snap.limit_mb) };
                            let txt = format!("{} MB {}, {} {lim}", state.snap.ram_mb, tr(lang, "mem_used_word"), tr(lang, "mem_limit_word"));
                            draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, &txt, RECT { left: s(14), top: y + s(4), right: w - s(14), bottom: y + s(24) }, th.text_primary);
                            y += s(28);
                            let bw = (w - s(28)) as f32;
                            let frac = if state.snap.limit_mb > 0 { (state.snap.ram_mb as f32 / state.snap.limit_mb as f32).clamp(0.02, 1.0) } else { 0.12 };
                            canvas.fill_round_rect(s(14) as f32, y as f32, bw, sf(5), 2.5, th.border, 255);
                            canvas.fill_linear_gradient_round_rect(s(14) as f32, y as f32, bw * frac, sf(5), 2.5, th.accent_warm, 255, th.accent, 255, false);
                            y += s(16);
                            sep(y);
                            y += s(8);
                            add_row(state, y, s(32), tr(lang, "douse_other_tabs"), None, false, 15, PopupAction::DouseOtherTabs); y += s(34);
                            add_row(state, y, s(32), tr(lang, "memory_details"), None, false, 13, PopupAction::OpenPerformanceSettings); y += s(34);
                            add_row(state, y, s(32), tr(lang, "set_memory_limit"), None, false, 2, PopupAction::OpenPerformanceSettings);
                        }
                        PopupKind::EditContext {
                            is_start_search,
                            can_undo,
                            has_selection,
                            has_text,
                            has_clipboard,
                        } => {
                            let is_start = *is_start_search;
                            let add_opt = |state: &mut PopupState,
                                           yy: i32,
                                           label: &str,
                                           shortcut: Option<&str>,
                                           icon: u8,
                                           enabled: bool,
                                           action: PopupAction| {
                                if enabled {
                                    add_row(state, yy, s(30), label, shortcut, false, icon, action);
                                } else {
                                    let rc = RECT { left: pad, top: yy, right: w - pad, bottom: yy + s(30) };
                                    let dim = if th.is_dark { Rgb::new(0x5B, 0x55, 0x6A) } else { Rgb::new(0xA0, 0xA8, 0xB8) };
                                    let right_pad = if shortcut.is_some() { s(108) } else { s(10) };
                                    draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, label, RECT { left: rc.left + s(34), top: rc.top, right: rc.right - right_pad, bottom: rc.bottom }, dim);
                                    if let Some(rt) = shortcut {
                                        draw_text_ellipsis(buf.hdc(), state.assets.font_badge, rt, RECT { left: rc.right - s(102), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, dim);
                                    }
                                }
                            };
                            add_opt(state, y, tr(lang, "ctx_undo"), Some("Ctrl+Z"), 3, *can_undo, PopupAction::EditUndo(is_start)); y += s(30);
                            y += s(3); sep(y); y += s(6);
                            add_opt(state, y, tr(lang, "ctx_cut"), Some("Ctrl+X"), 21, *has_selection, PopupAction::EditCut(is_start)); y += s(30);
                            add_opt(state, y, tr(lang, "ctx_copy"), Some("Ctrl+C"), 22, *has_selection, PopupAction::EditCopy(is_start)); y += s(30);
                            add_opt(state, y, tr(lang, "ctx_paste"), Some("Ctrl+V"), 9, *has_clipboard, PopupAction::EditPaste(is_start)); y += s(30);
                            let paste_go_lbl = if is_start { tr(lang, "ctx_paste_search") } else { tr(lang, "ctx_paste_go") };
                            add_opt(state, y, paste_go_lbl, None, 8, *has_clipboard, PopupAction::EditPasteAndGo(is_start)); y += s(30);
                            add_opt(state, y, tr(lang, "ctx_delete"), Some("Del"), 21, *has_selection, PopupAction::EditDelete(is_start)); y += s(30);
                            y += s(3); sep(y); y += s(6);
                            add_opt(state, y, tr(lang, "ctx_select_all"), Some("Ctrl+A"), 12, *has_text, PopupAction::EditSelectAll(is_start));
                        }
                        PopupKind::WebContext {
                            tab_id,
                            link_url,
                            img_url,
                            selection,
                            is_editable,
                            can_go_back,
                            can_go_forward,
                            page_url,
                        } => {
                            let tid = *tab_id;
                            let add_opt = |state: &mut PopupState,
                                           yy: i32,
                                           label: &str,
                                           shortcut: Option<&str>,
                                           icon: u8,
                                           enabled: bool,
                                           action: PopupAction| {
                                if enabled {
                                    add_row(state, yy, s(30), label, shortcut, false, icon, action);
                                } else {
                                    let rc = RECT { left: pad, top: yy, right: w - pad, bottom: yy + s(30) };
                                    let dim = if th.is_dark { Rgb::new(0x5B, 0x55, 0x6A) } else { Rgb::new(0xA0, 0xA8, 0xB8) };
                                    let right_pad = if shortcut.is_some() { s(108) } else { s(10) };
                                    draw_text_ellipsis(buf.hdc(), state.assets.font_ui_sm, label, RECT { left: rc.left + s(34), top: rc.top, right: rc.right - right_pad, bottom: rc.bottom }, dim);
                                    if let Some(rt) = shortcut {
                                        draw_text_ellipsis(buf.hdc(), state.assets.font_badge, rt, RECT { left: rc.right - s(102), top: rc.top, right: rc.right - s(10), bottom: rc.bottom }, dim);
                                    }
                                }
                            };
                            if let Some(lu) = link_url {
                                add_row(state, y, s(30), tr(lang, "ctx_open_link_tab"), None, false, 5, PopupAction::WebOpenLinkNewTab(lu.clone())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_open_link_ember"), None, false, 7, PopupAction::WebOpenLinkEmber(lu.clone())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_copy_link"), None, false, 22, PopupAction::WebCopyText(lu.clone())); y += s(30);
                                y += s(3); sep(y); y += s(6);
                            }
                            if let Some(iu) = img_url {
                                add_row(state, y, s(30), tr(lang, "ctx_open_img_tab"), None, false, 1, PopupAction::WebOpenImgNewTab(iu.clone())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_copy_img_link"), None, false, 22, PopupAction::WebCopyText(iu.clone())); y += s(30);
                                y += s(3); sep(y); y += s(6);
                            }
                            if let Some(sel) = selection {
                                add_row(state, y, s(30), tr(lang, "ctx_copy"), Some("Ctrl+C"), false, 22, PopupAction::WebCopyText(sel.clone())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_search_sel"), None, false, 8, PopupAction::WebSearchSelection(sel.clone())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_translate_sel"), None, false, 8, PopupAction::WebTranslateSelection); y += s(30);
                                y += s(3); sep(y); y += s(6);
                            }
                            if *is_editable {
                                add_row(state, y, s(30), tr(lang, "ctx_cut"), Some("Ctrl+X"), false, 21, PopupAction::WebExecCmd(tid, "cut".into())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_copy"), Some("Ctrl+C"), false, 22, PopupAction::WebExecCmd(tid, "copy".into())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_paste"), Some("Ctrl+V"), false, 9, PopupAction::WebExecCmd(tid, "paste".into())); y += s(30);
                                add_row(state, y, s(30), tr(lang, "ctx_select_all"), Some("Ctrl+A"), false, 12, PopupAction::WebExecCmd(tid, "selectAll".into())); y += s(30);
                                y += s(3); sep(y); y += s(6);
                            }
                            add_opt(state, y, tr(lang, "tt_back"), Some("Alt+←"), 3, *can_go_back, PopupAction::WebBack(tid)); y += s(30);
                            add_opt(state, y, tr(lang, "tt_forward"), Some("Alt+→"), 12, *can_go_forward, PopupAction::WebForward(tid)); y += s(30);
                            add_row(state, y, s(30), tr(lang, "tb_reload"), Some("Ctrl+R"), false, 15, PopupAction::WebReload(tid)); y += s(30);
                            y += s(3); sep(y); y += s(6);
                            add_row(state, y, s(30), tr(lang, "save_page"), Some("Ctrl+S"), false, 10, PopupAction::SavePage); y += s(30);
                            add_row(state, y, s(30), tr(lang, "print_page"), Some("Ctrl+P"), false, 9, PopupAction::PrintPage); y += s(30);
                            add_row(state, y, s(30), tr(lang, "ctx_view_source"), None, false, 11, PopupAction::WebViewSource(page_url.clone())); y += s(30);
                            add_row(state, y, s(30), tr(lang, "ctx_inspect"), Some("F12"), false, 2, PopupAction::WebInspect(tid));
                        }
                    }
                }
            }
        }
        let _ = EndPaint(state.hwnd, &ps);
    }
}

unsafe fn close_child_submenu(state: &mut PopupState) {
    state.child_sub_key = None;
    if let Some(sub) = state.child_sub.take() {
        if IsWindow(Some(sub)).as_bool() {
            let _ = DestroyWindow(sub);
        }
    }
}

unsafe fn destroy_popup_root(hwnd: HWND, state: &mut PopupState) {
    let mut root = hwnd;
    let mut cur = state.parent_popup;
    for _ in 0..8 {
        let Some(p) = cur else { break };
        if !IsWindow(Some(p)).as_bool() {
            break;
        }
        root = p;
        let ptr = GetWindowLongPtrW(p, GWLP_USERDATA) as *const PopupState;
        if ptr.is_null() {
            break;
        }
        cur = (*ptr).parent_popup;
    }
    clear_active_root_if_match(root);
    if root == hwnd {
        close_child_submenu(state);
        let _ = DestroyWindow(hwnd);
    } else if IsWindow(Some(root)).as_bool() {
        let _ = DestroyWindow(root);
    }
}

unsafe fn is_descendant_popup(state: &PopupState, target: HWND) -> bool {
    let mut cur = state.child_sub;
    for _ in 0..8 {
        let Some(sub) = cur else { return false };
        if sub == target {
            return true;
        }
        if !IsWindow(Some(sub)).as_bool() {
            return false;
        }
        let ptr = GetWindowLongPtrW(sub, GWLP_USERDATA) as *const PopupState;
        if ptr.is_null() {
            return false;
        }
        cur = (*ptr).child_sub;
    }
    false
}

unsafe fn open_bookmark_folder_submenu(state: &mut PopupState, row_rect: RECT, folder_path: &str) {
    if state.child_sub_key.as_deref() == Some(folder_path) {
        if let Some(sub) = state.child_sub {
            if IsWindow(Some(sub)).as_bool() {
                return;
            }
        }
    }
    close_child_submenu(state);

    let mut subfolders: Vec<String> = Vec::new();
    let mut bookmarks: Vec<(String, String)> = Vec::new();
    let prefix = if folder_path.is_empty() {
        String::new()
    } else {
        format!("{folder_path}/")
    };
    for (f_raw, title, url) in &state.all_bookmarks {
        let f = f_raw.trim();
        if f == folder_path {
            bookmarks.push((title.clone(), url.clone()));
        } else if !prefix.is_empty() && f.starts_with(&prefix) {
            let rem = &f[prefix.len()..];
            let next_seg = rem.split('/').next().unwrap_or(rem).trim();
            if !next_seg.is_empty() && !subfolders.iter().any(|s| s.eq_ignore_ascii_case(next_seg)) {
                subfolders.push(next_seg.to_string());
            }
        }
    }

    let dpi = state.snap.dpi;
    let s = |v: i32| scale(v, dpi);
    let count = subfolders.len() + bookmarks.len();
    let visible = count.min(16).max(1) as i32;
    let scroll_bar = if count > 16 { 22 } else { 0 };
    let footer = if count > 0 { 38 } else { 0 };
    let sub_w = s(310);
    let sub_h = s(visible * 31 + scroll_bar + footer + 12);

    let mut pt_r = POINT { x: row_rect.right, y: row_rect.top };
    let mut pt_l = POINT { x: row_rect.left, y: row_rect.top };
    let _ = ClientToScreen(state.hwnd, &mut pt_r);
    let _ = ClientToScreen(state.hwnd, &mut pt_l);

    let mut x = pt_r.x - s(2);
    let mut y = pt_r.y - s(6);
    let mon = MonitorFromPoint(pt_l, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(mon, &mut mi).as_bool() {
        if x + sub_w > mi.rcWork.right - 6 {
            x = pt_l.x - sub_w + s(2);
        }
        x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - sub_w - 6).max(mi.rcWork.left + 6));
        y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - sub_h - 6).max(mi.rcWork.top + 6));
    }

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let Ok(sub_hwnd) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
        POPUP_CLASS,
        w!(""),
        WS_POPUP | WS_CLIPSIBLINGS,
        x,
        y,
        sub_w,
        sub_h,
        Some(state.owner),
        None,
        Some(hinst.into()),
        None,
    ) else {
        return;
    };

    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        sub_hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        mem::size_of_val(&corner) as u32,
    );

    let snap = PopupSnapshot {
        kind: PopupKind::BookmarkFolder {
            folder_path: folder_path.to_string(),
            subfolders,
            bookmarks,
            all_bookmarks: Vec::new(),
        },
        dpi,
        theme: state.snap.theme,
        lang: state.snap.lang,
        config: state.snap.config.clone(),
        extensions: Vec::new(),
        zoom_pct: state.snap.zoom_pct,
        ram_mb: state.snap.ram_mb,
        limit_mb: state.snap.limit_mb,
    };
    let sub_state = Box::new(PopupState {
        owner: state.owner,
        hwnd: sub_hwnd,
        snap,
        assets: GfxAssets::new(dpi),
        ext_icons: HashMap::new(),
        profile_avatar: None,
        width: sub_w,
        height: sub_h,
        hits: Vec::new(),
        hover_idx: None,
        scroll_idx: 0,
        tracking: false,
        child_sub: None,
        child_sub_key: None,
        parent_popup: Some(state.hwnd),
        is_submenu: true,
        all_bookmarks: state.all_bookmarks.clone(),
        existing_groups: Vec::new(),
        overflow_rows: Vec::new(),
        bm_drag_idx: None,
        bm_drag_start_x: 0,
        bm_drag_start_y: 0,
        bm_drag_cur_x: 0,
        bm_drag_cur_y: 0,
        bm_drag_active: false,
        result_slot: Rc::clone(&state.result_slot),
    });
    SetWindowLongPtrW(sub_hwnd, GWLP_USERDATA, Box::into_raw(sub_state) as isize);
    let _ = ShowWindow(sub_hwnd, SW_SHOWNOACTIVATE);
    state.child_sub = Some(sub_hwnd);
    state.child_sub_key = Some(folder_path.to_string());
}

unsafe fn open_tab_group_submenu(state: &mut PopupState, row_rect: RECT, tab_index: usize) {
    if let Some(sub) = state.child_sub {
        if IsWindow(Some(sub)).as_bool() {
            return;
        }
        state.child_sub = None;
    }
    let dpi = state.snap.dpi;
    let s = |v: i32| scale(v, dpi);
    let extra_h = if state.existing_groups.is_empty() {
        0
    } else {
        state.existing_groups.len() as i32 * 30 + 9
    };
    let sub_w = s(220);
    let sub_h = s(204 + extra_h);

    let mut pt_r = POINT { x: row_rect.right, y: row_rect.top };
    let mut pt_l = POINT { x: row_rect.left, y: row_rect.top };
    let _ = ClientToScreen(state.hwnd, &mut pt_r);
    let _ = ClientToScreen(state.hwnd, &mut pt_l);

    let mut x = pt_r.x - s(2);
    let mut y = pt_r.y - s(6);
    let mon = MonitorFromPoint(pt_r, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(mon, &mut mi).as_bool() {
        if x + sub_w > mi.rcWork.right - 6 {
            x = pt_l.x - sub_w + s(2);
        }
        x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - sub_w - 6).max(mi.rcWork.left + 6));
        y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - sub_h - 6).max(mi.rcWork.top + 6));
    }

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let Ok(sub_hwnd) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
        POPUP_CLASS,
        w!(""),
        WS_POPUP | WS_CLIPSIBLINGS,
        x,
        y,
        sub_w,
        sub_h,
        Some(state.owner),
        None,
        Some(hinst.into()),
        None,
    ) else {
        return;
    };

    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        sub_hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        mem::size_of_val(&corner) as u32,
    );

    let snap = PopupSnapshot {
        kind: PopupKind::TabGroupSub {
            index: tab_index,
            existing_groups: state.existing_groups.clone(),
        },
        dpi,
        theme: state.snap.theme,
        lang: state.snap.lang,
        config: state.snap.config.clone(),
        extensions: Vec::new(),
        zoom_pct: state.snap.zoom_pct,
        ram_mb: state.snap.ram_mb,
        limit_mb: state.snap.limit_mb,
    };
    let sub_state = Box::new(PopupState {
        owner: state.owner,
        hwnd: sub_hwnd,
        snap,
        assets: GfxAssets::new(dpi),
        ext_icons: HashMap::new(),
        profile_avatar: None,
        width: sub_w,
        height: sub_h,
        hits: Vec::new(),
        hover_idx: None,
        scroll_idx: 0,
        tracking: false,
        child_sub: None,
        child_sub_key: None,
        parent_popup: Some(state.hwnd),
        is_submenu: true,
        all_bookmarks: Vec::new(),
        existing_groups: state.existing_groups.clone(),
        overflow_rows: Vec::new(),
        bm_drag_idx: None,
        bm_drag_start_x: 0,
        bm_drag_start_y: 0,
        bm_drag_cur_x: 0,
        bm_drag_cur_y: 0,
        bm_drag_active: false,
        result_slot: Rc::clone(&state.result_slot),
    });
    SetWindowLongPtrW(sub_hwnd, GWLP_USERDATA, Box::into_raw(sub_state) as isize);
    let _ = ShowWindow(sub_hwnd, SW_SHOWNOACTIVATE);
    state.child_sub = Some(sub_hwnd);
}

unsafe fn open_toolbar_submenu(state: &mut PopupState, row_rect: RECT) {
    if let Some(sub) = state.child_sub {
        if IsWindow(Some(sub)).as_bool() {
            return;
        }
        state.child_sub = None;
    }
    let dpi = state.snap.dpi;
    let s = |v: i32| scale(v, dpi);
    let sub_w = s(226);
    let sub_h = s(112);

    let mut pt_r = POINT { x: row_rect.right, y: row_rect.top };
    let mut pt_l = POINT { x: row_rect.left, y: row_rect.top };
    let _ = ClientToScreen(state.hwnd, &mut pt_r);
    let _ = ClientToScreen(state.hwnd, &mut pt_l);

    let mut x = pt_r.x - s(2);
    let mut y = pt_r.y - s(6);
    let mon = MonitorFromPoint(pt_r, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(mon, &mut mi).as_bool() {
        if x + sub_w > mi.rcWork.right - 6 {
            x = pt_l.x - sub_w + s(2);
        }
        x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - sub_w - 6).max(mi.rcWork.left + 6));
        y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - sub_h - 6).max(mi.rcWork.top + 6));
    }

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let Ok(sub_hwnd) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
        POPUP_CLASS,
        w!(""),
        WS_POPUP | WS_CLIPSIBLINGS,
        x,
        y,
        sub_w,
        sub_h,
        Some(state.owner),
        None,
        Some(hinst.into()),
        None,
    ) else {
        return;
    };

    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        sub_hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        mem::size_of_val(&corner) as u32,
    );

    let snap = PopupSnapshot {
        kind: PopupKind::BookmarksToolbarSub,
        dpi,
        theme: state.snap.theme,
        lang: state.snap.lang,
        config: state.snap.config.clone(),
        extensions: Vec::new(),
        zoom_pct: state.snap.zoom_pct,
        ram_mb: state.snap.ram_mb,
        limit_mb: state.snap.limit_mb,
    };
    let sub_state = Box::new(PopupState {
        owner: state.owner,
        hwnd: sub_hwnd,
        snap,
        assets: GfxAssets::new(dpi),
        ext_icons: HashMap::new(),
        profile_avatar: None,
        width: sub_w,
        height: sub_h,
        hits: Vec::new(),
        hover_idx: None,
        scroll_idx: 0,
        tracking: false,
        child_sub: None,
        child_sub_key: None,
        parent_popup: Some(state.hwnd),
        is_submenu: true,
        all_bookmarks: Vec::new(),
        existing_groups: state.existing_groups.clone(),
        overflow_rows: Vec::new(),
        bm_drag_idx: None,
        bm_drag_start_x: 0,
        bm_drag_start_y: 0,
        bm_drag_cur_x: 0,
        bm_drag_cur_y: 0,
        bm_drag_active: false,
        result_slot: Rc::clone(&state.result_slot),
    });
    SetWindowLongPtrW(sub_hwnd, GWLP_USERDATA, Box::into_raw(sub_state) as isize);
    let _ = ShowWindow(sub_hwnd, SW_SHOWNOACTIVATE);
    state.child_sub = Some(sub_hwnd);
}

pub fn open_bookmark_context_submenu(
    parent_hwnd: HWND,
    target: BookmarkContextTarget,
    screen_x: i32,
    screen_y: i32,
    has_clipboard: bool,
) -> bool {
    unsafe {
        if parent_hwnd.is_invalid() || !IsWindow(Some(parent_hwnd)).as_bool() {
            return false;
        }
        let ptr = GetWindowLongPtrW(parent_hwnd, GWLP_USERDATA) as *mut PopupState;
        if ptr.is_null() {
            return false;
        }
        let state = &mut *ptr;
        close_child_submenu(state);

        let dpi = state.snap.dpi;
        let s = |v: i32| scale(v, dpi);
        let sub_h = s(match target {
            BookmarkContextTarget::Folder(_) => 414,
            BookmarkContextTarget::Item(_) => 444,
            BookmarkContextTarget::BarEmpty => 248,
        });
        let sub_w = s(238);

        let mut x = screen_x;
        let mut y = screen_y;
        let pt = POINT { x: screen_x, y: screen_y };
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - sub_w - 6).max(mi.rcWork.left + 6));
            y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - sub_h - 6).max(mi.rcWork.top + 6));
        }

        let Ok(hinst) = GetModuleHandleW(None) else { return false };
        let Ok(sub_hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            POPUP_CLASS,
            w!(""),
            WS_POPUP | WS_CLIPSIBLINGS,
            x,
            y,
            sub_w,
            sub_h,
            Some(state.owner),
            None,
            Some(hinst.into()),
            None,
        ) else {
            return false;
        };

        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            sub_hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        let snap = PopupSnapshot {
            kind: PopupKind::BookmarkContext {
                target,
                has_clipboard,
            },
            dpi,
            theme: state.snap.theme,
            lang: state.snap.lang,
            config: state.snap.config.clone(),
            extensions: Vec::new(),
            zoom_pct: state.snap.zoom_pct,
            ram_mb: state.snap.ram_mb,
            limit_mb: state.snap.limit_mb,
        };
        let sub_state = Box::new(PopupState {
            owner: state.owner,
            hwnd: sub_hwnd,
            snap,
            assets: GfxAssets::new(dpi),
            ext_icons: HashMap::new(),
            profile_avatar: None,
            width: sub_w,
            height: sub_h,
            hits: Vec::new(),
            hover_idx: None,
            scroll_idx: 0,
            tracking: false,
            child_sub: None,
            child_sub_key: None,
            parent_popup: Some(state.hwnd),
            is_submenu: true,
            all_bookmarks: Vec::new(),
            existing_groups: state.existing_groups.clone(),
            overflow_rows: Vec::new(),
            bm_drag_idx: None,
            bm_drag_start_x: 0,
            bm_drag_start_y: 0,
            bm_drag_cur_x: 0,
            bm_drag_cur_y: 0,
            bm_drag_active: false,
            result_slot: Rc::clone(&state.result_slot),
        });
        SetWindowLongPtrW(sub_hwnd, GWLP_USERDATA, Box::into_raw(sub_state) as isize);
        let _ = ShowWindow(sub_hwnd, SW_SHOWNOACTIVATE);
        state.child_sub = Some(sub_hwnd);
        state.child_sub_key = None;
        true
    }
}

fn popup_max_scroll(kind: &PopupKind) -> usize {
    match kind {
        PopupKind::BookmarkFolder { subfolders, bookmarks, .. } => {
            (subfolders.len() + bookmarks.len()).saturating_sub(16)
        }
        PopupKind::BookmarkOverflow { entries, .. } => entries.len().saturating_sub(16),
        _ => 0,
    }
}

fn resolve_bookmark_context_target(state: &PopupState, x: i32, y: i32) -> Option<(BookmarkContextTarget, POINT)> {
    let pt = POINT { x, y };
    let hit_action = state
        .hits
        .iter()
        .find(|h| x >= h.rect.left && x < h.rect.right && y >= h.rect.top && y < h.rect.bottom)
        .map(|h| &h.action);

    match &state.snap.kind {
        PopupKind::BookmarkFolder { folder_path, .. } => {
            let target = match hit_action {
                Some(PopupAction::OpenBookmarkSubfolder(subpath)) => {
                    BookmarkContextTarget::Folder(subpath.clone())
                }
                Some(PopupAction::OpenBookmarkUrl(url)) => {
                    if let Some(idx) = state
                        .all_bookmarks
                        .iter()
                        .position(|(f, _, u)| f.trim() == folder_path && u == url)
                    {
                        BookmarkContextTarget::Item(idx)
                    } else {
                        BookmarkContextTarget::Folder(folder_path.clone())
                    }
                }
                Some(PopupAction::PopupScroll(_)) => return None,
                _ => BookmarkContextTarget::Folder(folder_path.clone()),
            };
            Some((target, pt))
        }
        PopupKind::BookmarkOverflow { .. } => {
            let target = match hit_action {
                Some(PopupAction::OpenBookmarkSubfolder(subpath)) => {
                    BookmarkContextTarget::Folder(subpath.clone())
                }
                Some(PopupAction::OpenBookmarkUrl(url)) => {
                    if let Some(idx) = state
                        .all_bookmarks
                        .iter()
                        .position(|(f, _, u)| f.trim().is_empty() && u == url)
                    {
                        BookmarkContextTarget::Item(idx)
                    } else {
                        BookmarkContextTarget::BarEmpty
                    }
                }
                Some(PopupAction::PopupScroll(_)) => return None,
                _ => BookmarkContextTarget::BarEmpty,
            };
            Some((target, pt))
        }
        _ => None,
    }
}

unsafe fn scroll_popup(hwnd: HWND, state: &mut PopupState, delta: i32) {
    let max_s = popup_max_scroll(&state.snap.kind);
    if max_s == 0 {
        return;
    }
    let next = (state.scroll_idx as i32 + delta).clamp(0, max_s as i32) as usize;
    if next != state.scroll_idx {
        close_child_submenu(state);
        state.scroll_idx = next;
        state.hover_idx = None;
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn compute_overflow_drop_visual(
    rows: &[(usize, RECT, bool)],
    entries: &[(bool, String, String)],
    src_idx: usize,
    cur_y: i32,
) -> (Option<usize>, Option<usize>, Option<i32>) {
    if rows.is_empty() {
        return (None, None, None);
    }
    let src_is_folder = entries.get(src_idx).is_some_and(|e| e.0);
    if !src_is_folder {
        for &(row_idx, rc, is_folder) in rows {
            if is_folder && row_idx != src_idx && cur_y >= rc.top && cur_y < rc.bottom {
                let h = (rc.bottom - rc.top).max(1);
                let top_band = rc.top + h / 4;
                let bot_band = rc.bottom - h / 4;
                if cur_y >= top_band && cur_y < bot_band {
                    return (None, Some(row_idx), None);
                }
            }
        }
    }
    for &(row_idx, rc, _) in rows {
        let mid = (rc.top + rc.bottom) / 2;
        if cur_y < mid {
            return (Some(row_idx), None, Some(rc.top - 1));
        }
    }
    let &(last_idx, last_rc, _) = rows.last().unwrap();
    let insert_before = if last_idx + 1 < entries.len() {
        Some(last_idx + 1)
    } else {
        None
    };
    (insert_before, None, Some(last_rc.bottom))
}

fn compute_folder_drop_visual(
    rows: &[(usize, RECT, bool)],
    folder_count: usize,
    total_count: usize,
    src_idx: usize,
    cur_y: i32,
) -> (Option<usize>, Option<usize>, Option<i32>) {
    if rows.is_empty() {
        return (None, None, None);
    }
    let src_is_folder = src_idx < folder_count;
    if src_is_folder {
        let folder_rows: Vec<&(usize, RECT, bool)> = rows.iter().filter(|(_, _, is_f)| *is_f).collect();
        if folder_rows.is_empty() {
            return (None, None, None);
        }
        for &&(row_idx, rc, _) in &folder_rows {
            let mid = (rc.top + rc.bottom) / 2;
            if cur_y < mid {
                return (Some(row_idx), None, Some(rc.top - 1));
            }
        }
        let &&(last_idx, last_rc, _) = folder_rows.last().unwrap();
        let insert_before = if last_idx + 1 < folder_count {
            Some(last_idx + 1)
        } else {
            None
        };
        return (insert_before, None, Some(last_rc.bottom));
    }

    // Dragging a direct bookmark: hovering middle 50% of a subfolder moves it inside.
    for &(row_idx, rc, is_folder) in rows {
        if is_folder && cur_y >= rc.top && cur_y < rc.bottom {
            let h = (rc.bottom - rc.top).max(1);
            let top_band = rc.top + h / 4;
            let bot_band = rc.bottom - h / 4;
            if cur_y >= top_band && cur_y < bot_band {
                return (None, Some(row_idx), None);
            }
        }
    }

    let bm_rows: Vec<&(usize, RECT, bool)> = rows.iter().filter(|(_, _, is_f)| !*is_f).collect();
    if bm_rows.is_empty() {
        return (None, None, None);
    }
    for &&(row_idx, rc, _) in &bm_rows {
        let mid = (rc.top + rc.bottom) / 2;
        if cur_y < mid {
            return (Some(row_idx), None, Some(rc.top - 1));
        }
    }
    let &&(last_idx, last_rc, _) = bm_rows.last().unwrap();
    let insert_before = if last_idx + 1 < total_count {
        Some(last_idx + 1)
    } else {
        None
    };
    (insert_before, None, Some(last_rc.bottom))
}

unsafe fn handle_popup_keydown(hwnd: HWND, state: &mut PopupState, vk: u16) -> bool {
    if state.hits.is_empty() {
        return false;
    }
    let len = state.hits.len();
    match vk {
        0x28 => {
            // Arrow Down
            let next = match state.hover_idx {
                Some(i) => (i + 1) % len,
                None => 0,
            };
            state.hover_idx = Some(next);
            let _ = InvalidateRect(Some(hwnd), None, false);
            true
        }
        0x26 => {
            // Arrow Up
            let prev = match state.hover_idx {
                Some(0) | None => len - 1,
                Some(i) => i - 1,
            };
            state.hover_idx = Some(prev);
            let _ = InvalidateRect(Some(hwnd), None, false);
            true
        }
        0x24 => {
            // Home
            state.hover_idx = Some(0);
            let _ = InvalidateRect(Some(hwnd), None, false);
            true
        }
        0x23 => {
            // End
            state.hover_idx = Some(len - 1);
            let _ = InvalidateRect(Some(hwnd), None, false);
            true
        }
        0x0D => {
            // Enter
            let Some(idx) = state.hover_idx else {
                return false;
            };
            let Some(hit) = state.hits.get(idx) else {
                return false;
            };
            let (rc, act) = (hit.rect, hit.action.clone());
            if let PopupAction::OpenBookmarkSubfolder(ref fp) = act {
                open_bookmark_folder_submenu(state, rc, fp);
                return true;
            }
            if let PopupAction::TabOpenGroupSub(ti) = act {
                open_tab_group_submenu(state, rc, ti);
                return true;
            }
            if act == PopupAction::BmOpenToolbarSub {
                open_toolbar_submenu(state, rc);
                return true;
            }
            if let PopupAction::PopupScroll(delta) = act {
                scroll_popup(hwnd, state, delta);
                return true;
            }
            if act == PopupAction::BmNoop {
                return true;
            }
            if matches!(act, PopupAction::ZoomOut | PopupAction::ZoomReset | PopupAction::ZoomIn) {
                state.snap.zoom_pct = match act {
                    PopupAction::ZoomOut => crate::tab::step_zoom_pct(state.snap.zoom_pct, false),
                    PopupAction::ZoomReset => 100,
                    PopupAction::ZoomIn => crate::tab::step_zoom_pct(state.snap.zoom_pct, true),
                    _ => state.snap.zoom_pct,
                };
                let _ = InvalidateRect(Some(hwnd), None, false);
                *state.result_slot.borrow_mut() = Some(act);
                let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
                return true;
            }
            *state.result_slot.borrow_mut() = Some(act);
            let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
            destroy_popup_root(hwnd, state);
            true
        }
        _ => false,
    }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_MOUSEACTIVATE if state.is_submenu => {
            return windows::Win32::Foundation::LRESULT(MA_NOACTIVATE as isize);
        }
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_APP_POPUP_UPDATE_ZOOM => {
            state.snap.zoom_pct = (wparam.0 as u32).clamp(25, 500);
            let _ = InvalidateRect(Some(hwnd), None, false);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_PAINT => {
            paint_popup(state);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            if matches!(
                state.snap.kind,
                PopupKind::BookmarkOverflow { .. } | PopupKind::BookmarkFolder { .. }
            ) {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if let Some(&(abs_idx, _, _)) = state
                    .overflow_rows
                    .iter()
                    .find(|(_, rc, _)| x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom)
                {
                    state.bm_drag_idx = Some(abs_idx);
                    state.bm_drag_start_x = x;
                    state.bm_drag_start_y = y;
                    state.bm_drag_cur_x = x;
                    state.bm_drag_cur_y = y;
                    state.bm_drag_active = false;
                    let _ = SetCapture(hwnd);
                }
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_MOUSEMOVE => {
            if !state.tracking {
                let mut tme = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
                state.tracking = true;
            }
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if state.bm_drag_idx.is_some() {
                state.bm_drag_cur_x = x;
                state.bm_drag_cur_y = y;
                let thresh = scale(5, state.snap.dpi);
                if !state.bm_drag_active
                    && ((x - state.bm_drag_start_x).abs() > thresh
                        || (y - state.bm_drag_start_y).abs() > thresh)
                {
                    state.bm_drag_active = true;
                    close_child_submenu(state);
                }
                if state.bm_drag_active {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    return windows::Win32::Foundation::LRESULT(0);
                }
            }
            let idx = state.hits.iter().position(|h| x >= h.rect.left && x < h.rect.right && y >= h.rect.top && y < h.rect.bottom);
            if idx != state.hover_idx {
                state.hover_idx = idx;
                let _ = InvalidateRect(Some(hwnd), None, false);
                let sub_action = idx.and_then(|i| {
                    state.hits.get(i).and_then(|h| match &h.action {
                        PopupAction::OpenBookmarkSubfolder(fp) => Some((h.rect, 1u8, Some(fp.clone()), 0usize)),
                        PopupAction::BmOpenToolbarSub => Some((h.rect, 2u8, None, 0usize)),
                        PopupAction::TabOpenGroupSub(ti) if !state.is_submenu => Some((h.rect, 3u8, None, *ti)),
                        _ => None,
                    })
                });
                match sub_action {
                    Some((r, 1, Some(fp), _)) => open_bookmark_folder_submenu(state, r, &fp),
                    Some((r, 2, _, _)) => open_toolbar_submenu(state, r),
                    Some((r, 3, _, ti)) => open_tab_group_submenu(state, r, ti),
                    _ => close_child_submenu(state),
                }
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_SETCURSOR => {
            if state.hover_idx.is_some() {
                if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                    let _ = SetCursor(Some(cur));
                    return windows::Win32::Foundation::LRESULT(1);
                }
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_MOUSELEAVE => {
            state.tracking = false;
            if state.child_sub.is_none() && state.hover_idx.is_some() {
                state.hover_idx = None;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            let step = if wheel_delta < 0 { 2 } else { -2 };
            scroll_popup(hwnd, state, step);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(src_idx) = state.bm_drag_idx.take() {
                // Capture active state BEFORE ReleaseCapture(), which synchronously fires WM_CAPTURECHANGED.
                let was_active = state.bm_drag_active;
                state.bm_drag_active = false;
                let _ = ReleaseCapture();
                if was_active {
                    state.bm_drag_cur_x = x;
                    state.bm_drag_cur_y = y;
                    let drop = match &state.snap.kind {
                        PopupKind::BookmarkOverflow { entries, .. } => {
                            let (ins_before, into_folder, _) = compute_overflow_drop_visual(
                                &state.overflow_rows,
                                entries,
                                src_idx,
                                y,
                            );
                            let is_noop = into_folder.is_none()
                                && (ins_before == Some(src_idx)
                                    || ins_before == Some(src_idx + 1)
                                    || (ins_before.is_none() && src_idx + 1 == entries.len()));
                            if is_noop {
                                None
                            } else {
                                Some(PopupAction::BmOverflowDrop {
                                    src_idx,
                                    insert_before_idx: ins_before,
                                    into_folder_idx: into_folder,
                                })
                            }
                        }
                        PopupKind::BookmarkFolder {
                            folder_path,
                            subfolders,
                            bookmarks,
                            ..
                        } => {
                            let folder_count = subfolders.len();
                            let total_count = folder_count + bookmarks.len();
                            let (ins_before, into_folder, _) = compute_folder_drop_visual(
                                &state.overflow_rows,
                                folder_count,
                                total_count,
                                src_idx,
                                y,
                            );
                            let target_for_idx = |i: usize| -> Option<(bool, String)> {
                                if i < folder_count {
                                    subfolders.get(i).map(|sub| {
                                        let full = if folder_path.is_empty() {
                                            sub.clone()
                                        } else {
                                            format!("{folder_path}/{sub}")
                                        };
                                        (true, full)
                                    })
                                } else {
                                    bookmarks
                                        .get(i - folder_count)
                                        .map(|(_, url)| (false, url.clone()))
                                }
                            };
                            let src_is_folder = src_idx < folder_count;
                            let is_noop = if src_is_folder {
                                ins_before == Some(src_idx)
                                    || ins_before == Some(src_idx + 1)
                                    || (ins_before.is_none() && src_idx + 1 == folder_count)
                            } else {
                                into_folder.is_none()
                                    && (ins_before == Some(src_idx)
                                        || ins_before == Some(src_idx + 1)
                                        || (ins_before.is_none() && src_idx + 1 == total_count))
                            };
                            if is_noop {
                                None
                            } else if let Some((_, src_target)) = target_for_idx(src_idx) {
                                let into_folder_path = into_folder
                                    .and_then(|fi| target_for_idx(fi))
                                    .and_then(|(is_f, p)| if is_f { Some(p) } else { None });
                                let insert_before_target = ins_before
                                    .and_then(|bi| target_for_idx(bi))
                                    .map(|(_, p)| p);
                                Some(PopupAction::BmFolderDrop {
                                    folder_path: folder_path.clone(),
                                    src_is_folder,
                                    src_target,
                                    insert_before_target,
                                    into_folder_path,
                                })
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if let Some(act) = drop {
                        *state.result_slot.borrow_mut() = Some(act);
                        let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
                        destroy_popup_root(hwnd, state);
                    } else {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    return windows::Win32::Foundation::LRESULT(0);
                }
            }
            let chosen = state
                .hits
                .iter()
                .find(|h| x >= h.rect.left && x < h.rect.right && y >= h.rect.top && y < h.rect.bottom)
                .map(|h| (h.rect, h.action.clone()));
            if let Some((rc, ref act)) = chosen {
                if let PopupAction::OpenBookmarkSubfolder(ref fp) = *act {
                    open_bookmark_folder_submenu(state, rc, fp);
                    return windows::Win32::Foundation::LRESULT(0);
                }
                if let PopupAction::TabOpenGroupSub(ti) = *act {
                    open_tab_group_submenu(state, rc, ti);
                    return windows::Win32::Foundation::LRESULT(0);
                }
                if *act == PopupAction::BmOpenToolbarSub {
                    open_toolbar_submenu(state, rc);
                    return windows::Win32::Foundation::LRESULT(0);
                }
                if let PopupAction::PopupScroll(delta) = *act {
                    scroll_popup(hwnd, state, delta);
                    return windows::Win32::Foundation::LRESULT(0);
                }
                if *act == PopupAction::BmNoop {
                    return windows::Win32::Foundation::LRESULT(0);
                }
                if matches!(*act, PopupAction::ZoomOut | PopupAction::ZoomReset | PopupAction::ZoomIn) {
                    state.snap.zoom_pct = match *act {
                        PopupAction::ZoomOut => crate::tab::step_zoom_pct(state.snap.zoom_pct, false),
                        PopupAction::ZoomReset => 100,
                        PopupAction::ZoomIn => crate::tab::step_zoom_pct(state.snap.zoom_pct, true),
                        _ => state.snap.zoom_pct,
                    };
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    *state.result_slot.borrow_mut() = Some(act.clone());
                    let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
                    return windows::Win32::Foundation::LRESULT(0);
                }
            }
            if let Some((_, act)) = chosen {
                *state.result_slot.borrow_mut() = Some(act);
                let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
            }
            destroy_popup_root(hwnd, state);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            let changed = state.bm_drag_idx.take().is_some() || state.bm_drag_active;
            state.bm_drag_active = false;
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some((target, mut pt)) = resolve_bookmark_context_target(state, x, y) {
                let _ = ClientToScreen(hwnd, &mut pt);
                *state.result_slot.borrow_mut() = Some(PopupAction::BmContextMenu {
                    target,
                    screen_x: pt.x,
                    screen_y: pt.y,
                    parent_hwnd: hwnd.0 as isize,
                });
                let _ = PostMessageW(Some(state.owner), WM_APP_POPUP_ACTION, WPARAM(0), LPARAM(0));
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_KEYDOWN => {
            if handle_popup_keydown(hwnd, state, wparam.0 as u16) {
                return windows::Win32::Foundation::LRESULT(0);
            }
            if wparam.0 as u16 == VK_ESCAPE.0 {
                destroy_popup_root(hwnd, state);
                return windows::Win32::Foundation::LRESULT(0);
            }
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE && !state.is_submenu {
                let other = HWND(lparam.0 as *mut _);
                if !is_descendant_popup(state, other) {
                    let active = ACTIVE_ROOT_POPUP.with(|slot| {
                        if slot.borrow().is_some_and(|(h, _, _, _)| h == hwnd.0 as isize) {
                            slot.borrow_mut().take()
                        } else {
                            None
                        }
                    });
                    if let Some((_, owner_id, ax, ay)) = active {
                        LAST_DISMISSED_POPUP.with(|slot| {
                            *slot.borrow_mut() = Some((owner_id, ax, ay, std::time::Instant::now()));
                        });
                    }
                    close_child_submenu(state);
                    let _ = DestroyWindow(hwnd);
                    return windows::Win32::Foundation::LRESULT(0);
                }
            }
        }
        WM_DESTROY => {
            if !state.is_submenu {
                clear_active_root_if_match(hwnd);
            }
            close_child_submenu(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// --- Floating WebView2 Extension Popup Host Window ---

const EXT_POPUP_CLASS: PCWSTR = w!("KryonWebExtPopupHost");

struct ExtPopupHostState {
    owner: HWND,
    bg: Rgb,
    border: Rgb,
}

fn clamp_popup_rect(anchor_screen_x: i32, anchor_screen_y: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
    let mut x = anchor_screen_x - width;
    let mut y = anchor_screen_y;
    let mut w = width;
    let mut h = height;
    unsafe {
        let mon = MonitorFromPoint(
            windows::Win32::Foundation::POINT { x: anchor_screen_x, y: anchor_screen_y },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut mi = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let max_w = (mi.rcWork.right - mi.rcWork.left - 16).max(260);
            let max_h = (mi.rcWork.bottom - mi.rcWork.top - 16).max(200);
            w = w.min(max_w);
            h = h.min(max_h);
            x = (anchor_screen_x - w).clamp(mi.rcWork.left + 8, (mi.rcWork.right - w - 8).max(mi.rcWork.left + 8));
            y = y.clamp(mi.rcWork.top + 8, (mi.rcWork.bottom - h - 8).max(mi.rcWork.top + 8));
        }
    }
    (x, y, w, h)
}

pub fn create_extension_popup_window(
    owner: HWND,
    anchor_screen_x: i32,
    anchor_screen_y: i32,
    width: i32,
    height: i32,
    bg: Rgb,
    border: Rgb,
) -> Option<HWND> {
    let (x, y, w, h) = clamp_popup_rect(anchor_screen_x, anchor_screen_y, width, height);
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return None };
        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(ext_popup_host_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: EXT_POPUP_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            EXT_POPUP_CLASS,
            w!(""),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            y,
            w,
            h,
            Some(owner),
            None,
            Some(hinst.into()),
            None,
        )
        .ok()?;

        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        let state = Box::new(ExtPopupHostState { owner, bg, border });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        Some(hwnd)
    }
}

pub fn position_extension_popup_window(
    hwnd: HWND,
    anchor_screen_x: i32,
    anchor_screen_y: i32,
    width: i32,
    height: i32,
) -> RECT {
    let (x, y, w, h) = clamp_popup_rect(anchor_screen_x, anchor_screen_y, width, height);
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    RECT {
        left: 1,
        top: 1,
        right: (w - 1).max(2),
        bottom: (h - 1).max(2),
    }
}

unsafe extern "system" fn ext_popup_host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ExtPopupHostState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let mut rc = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                if w > 0 && h > 0 {
                    if let Some(buf) = DoubleBuffer::new(hdc, w, h) {
                        if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                            canvas.fill_rect(0.0, 0.0, w as f32, h as f32, state.bg, 255);
                            canvas.stroke_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, 1.0, state.border, 255);
                        }
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = PostMessageW(Some(state.owner), WM_APP_CLOSE_EXT_POPUP, WPARAM(0), LPARAM(0));
                return windows::Win32::Foundation::LRESULT(0);
            }
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let other = HWND(lparam.0 as *mut _);
                let stay_open = !other.is_invalid()
                    && (IsChild(hwnd, other).as_bool()
                        || GetWindow(other, GW_OWNER).ok() == Some(hwnd));
                if !stay_open {
                    let _ = PostMessageW(Some(state.owner), WM_APP_CLOSE_EXT_POPUP, WPARAM(0), LPARAM(0));
                }
            }
        }
        WM_DESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// =========================================================================
// Floating non-activating Tooltip Window (never clipped by edit/WebView2!)
// =========================================================================

const TOOLTIP_CLASS: PCWSTR = w!("KryonWebTooltipWnd");

struct TooltipPaintState {
    text: String,
    dpi: u32,
    theme: Theme,
    assets: GfxAssets,
}

pub struct TooltipWindow {
    hwnd: HWND,
    last_text: String,
    last_pos: (i32, i32),
    visible: bool,
}

impl TooltipWindow {
    pub fn new(owner: HWND) -> Option<Self> {
        unsafe {
            let Ok(hinst) = GetModuleHandleW(None) else { return None };
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(tooltip_wnd_proc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: TOOLTIP_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                TOOLTIP_CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                10,
                10,
                Some(owner),
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                mem::size_of_val(&corner) as u32,
            );
            let state = Box::new(TooltipPaintState {
                text: String::new(),
                dpi: 96,
                theme: crate::theme::THEMES[0],
                assets: GfxAssets::new(96),
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            Some(Self { hwnd, last_text: String::new(), last_pos: (0, 0), visible: false })
        }
    }

    pub fn show(&mut self, text: &str, screen_x: i32, screen_y: i32, dpi: u32, theme: Theme) {
        if text.is_empty() {
            self.hide();
            return;
        }
        let s = |v: i32| scale(v, dpi);
        let th = s(26);
        let mut tw = ((text.chars().count() as i32) * s(6) + s(24)).clamp(s(56), s(360));
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut TooltipPaintState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.dpi != dpi {
                    st.dpi = dpi;
                    st.assets.rebuild_fonts(dpi);
                }
                let hdc = GetDC(Some(self.hwnd));
                if !hdc.is_invalid() {
                    let measured = crate::brand_ui::measure_text_width(hdc, st.assets.font_badge, text);
                    let _ = ReleaseDC(Some(self.hwnd), hdc);
                    tw = (measured + s(20)).clamp(s(56), s(360));
                }
            }
        }
        let mut x = screen_x;
        let mut y = screen_y;
        unsafe {
            let mon = MonitorFromPoint(windows::Win32::Foundation::POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - tw - 6).max(mi.rcWork.left + 6));
                y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - th - 6).max(mi.rcWork.top + 6));
            }
            if self.visible && self.last_text == text && self.last_pos == (x, y) {
                return;
            }
            self.last_text = text.to_string();
            self.last_pos = (x, y);
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut TooltipPaintState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                st.text = text.to_string();
                st.theme = theme;
            }
            let _ = SetWindowPos(self.hwnd, None, x, y, tw, th, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            self.last_text.clear();
            unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
        }
    }
}

impl Drop for TooltipWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn tooltip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TooltipPaintState;
    match msg {
        WM_NCHITTEST => return windows::Win32::Foundation::LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_PAINT if !ptr.is_null() => {
            let st = &mut *ptr;
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let mut rc = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                if w > 0 && h > 0 {
                    if let Some(buf) = DoubleBuffer::new(hdc, w, h) {
                        if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                            let r = scale(7, st.dpi) as f32;
                            canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, r, st.theme.toolbar_bg, 252);
                            canvas.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, r, 1.0, st.theme.border, 245);
                            draw_text_centered(buf.hdc(), st.assets.font_badge, &st.text, rc, st.theme.text_primary);
                        }
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_DESTROY if !ptr.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// =========================================================================
// Floating non-activating Toast Window (renders above WebView2 child HWND!)
// =========================================================================

const TOAST_CLASS: PCWSTR = w!("KryonWebToastWnd");

struct ToastPaintState {
    message: String,
    kind: ToastKind,
    dpi: u32,
    theme: Theme,
    assets: GfxAssets,
}

pub struct ToastWindow {
    hwnd: HWND,
    visible: bool,
}

impl ToastWindow {
    pub fn new(owner: HWND) -> Option<Self> {
        unsafe {
            let Ok(hinst) = GetModuleHandleW(None) else { return None };
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(toast_wnd_proc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: TOAST_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                TOAST_CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                10,
                10,
                Some(owner),
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                mem::size_of_val(&corner) as u32,
            );
            let state = Box::new(ToastPaintState {
                message: String::new(),
                kind: ToastKind::Info,
                dpi: 96,
                theme: crate::theme::THEMES[0],
                assets: GfxAssets::new(96),
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            Some(Self { hwnd, visible: false })
        }
    }

    pub fn show(
        &mut self,
        owner: HWND,
        win_w: i32,
        win_h: i32,
        message: &str,
        kind: ToastKind,
        dpi: u32,
        theme: Theme,
    ) {
        if message.is_empty() || win_w <= 0 || win_h <= 0 {
            self.hide();
            return;
        }
        let s = |v: i32| scale(v, dpi);
        let char_count = message.chars().count().min(180) as i32;
        let max_w = (win_w - s(48)).clamp(s(220), s(720));
        let tw = (char_count * s(7) + s(48)).clamp(s(220), max_w);
        let th = s(38);
        let local_x = (win_w - tw) / 2;
        let local_y = (win_h - th - s(24)).max(s(64));
        let mut pt = POINT { x: local_x, y: local_y };
        unsafe {
            let _ = ClientToScreen(owner, &mut pt);
            let mut x = pt.x;
            let mut y = pt.y;
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                x = x.clamp(mi.rcWork.left + 8, (mi.rcWork.right - tw - 8).max(mi.rcWork.left + 8));
                y = y.clamp(mi.rcWork.top + 8, (mi.rcWork.bottom - th - 8).max(mi.rcWork.top + 8));
            }
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut ToastPaintState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.dpi != dpi {
                    st.dpi = dpi;
                    st.assets.rebuild_fonts(dpi);
                }
                st.message = message.to_string();
                st.kind = kind;
                st.theme = theme;
            }
            let _ = SetWindowPos(self.hwnd, None, x, y, tw, th, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
        }
    }
}

impl Drop for ToastWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn toast_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ToastPaintState;
    match msg {
        WM_NCHITTEST => return windows::Win32::Foundation::LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_PAINT if !ptr.is_null() => {
            let st = &mut *ptr;
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let mut rc = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                if w > 0 && h > 0 {
                    if let Some(buf) = DoubleBuffer::new(hdc, w, h) {
                        if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                            let s = |v: i32| scale(v, st.dpi);
                            let r = s(10) as f32;
                            let accent = match st.kind {
                                ToastKind::Success => Rgb::new(0x3F, 0xB9, 0x50),
                                ToastKind::Info => Rgb::new(0x58, 0xA6, 0xFF),
                                ToastKind::Warning => Rgb::new(0xE3, 0xB3, 0x41),
                                ToastKind::Error => Rgb::new(0xF8, 0x51, 0x49),
                            };
                            canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, r, Rgb::new(0x16, 0x1B, 0x22), 252);
                            canvas.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, r, 1.2, accent, 235);
                            canvas.fill_round_rect(s(12) as f32, s(11) as f32, s(4) as f32, (h - s(22)).max(4) as f32, 2.0, accent, 255);
                            draw_text_ellipsis(
                                buf.hdc(),
                                st.assets.font_ui_sm,
                                &st.message,
                                RECT { left: s(24), top: 0, right: w - s(14), bottom: h },
                                Rgb::new(0xE6, 0xED, 0xF3),
                            );
                        }
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_DESTROY if !ptr.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// =========================================================================
// Firefox-style Omnibox History / Bookmarks / Switch-to-Tab Dropdown
// =========================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniItemKind {
    SwitchTab(usize),
    Bookmark,
    History,
    Search,
}

#[derive(Debug, Clone)]
pub struct OmniSuggestion {
    pub kind: OmniItemKind,
    pub title: String,
    pub url: String,
    pub host: String,
}

const OMNI_DROP_CLASS: PCWSTR = w!("KryonWebOmniDropdown");

struct OmniDropState {
    owner: HWND,
    pick_slot: std::rc::Rc<RefCell<Option<OmniSuggestion>>>,
    items: Vec<OmniSuggestion>,
    selected: Option<usize>,
    dpi: u32,
    theme: Theme,
    lang: Lang,
    assets: GfxAssets,
    tracking: bool,
}

pub struct OmniDropdownWindow {
    hwnd: HWND,
    visible: bool,
}

impl OmniDropdownWindow {
    pub fn new(owner: HWND, pick_slot: std::rc::Rc<RefCell<Option<OmniSuggestion>>>) -> Option<Self> {
        unsafe {
            let Ok(hinst) = GetModuleHandleW(None) else { return None };
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(omni_drop_proc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: OMNI_DROP_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                OMNI_DROP_CLASS,
                w!(""),
                WS_POPUP | WS_CLIPSIBLINGS,
                0,
                0,
                400,
                100,
                Some(owner),
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                mem::size_of_val(&corner) as u32,
            );
            let state = Box::new(OmniDropState {
                owner,
                pick_slot,
                items: Vec::new(),
                selected: None,
                dpi: 96,
                theme: crate::theme::THEMES[0],
                lang: Lang::En,
                assets: GfxAssets::new(96),
                tracking: false,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            Some(Self { hwnd, visible: false })
        }
    }

    pub fn update(
        &mut self,
        anchor_screen_rc: RECT,
        items: Vec<OmniSuggestion>,
        initial_selected: Option<usize>,
        dpi: u32,
        theme: Theme,
        lang: Lang,
    ) {
        if items.is_empty() {
            self.hide();
            return;
        }
        let s = |v: i32| scale(v, dpi);
        let row_h = s(36);
        let w = (anchor_screen_rc.right - anchor_screen_rc.left).max(s(360));
        let h = items.len().min(9) as i32 * row_h + s(12);
        let x = anchor_screen_rc.left;
        let y = anchor_screen_rc.bottom + s(4);
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut OmniDropState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.dpi != dpi {
                    st.dpi = dpi;
                    st.assets.rebuild_fonts(dpi);
                }
                let clamped_sel = initial_selected.filter(|&i| i < items.len().min(9));
                st.items = items;
                st.selected = clamped_sel;
                st.theme = theme;
                st.lang = lang;
            }
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub fn move_selection(&mut self, delta: i32) {
        if !self.visible {
            return;
        }
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut OmniDropState;
            if ptr.is_null() { return; }
            let st = &mut *ptr;
            if st.items.is_empty() { return; }
            let len = st.items.len() as i32;
            let next = match st.selected {
                None => if delta >= 0 { 0 } else { len - 1 },
                Some(i) => (i as i32 + delta).rem_euclid(len),
            };
            st.selected = Some(next as usize);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn selected_item(&self) -> Option<OmniSuggestion> {
        if !self.visible {
            return None;
        }
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *const OmniDropState;
            if ptr.is_null() { return None; }
            let st = &*ptr;
            st.selected.and_then(|i| st.items.get(i).cloned())
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for OmniDropdownWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn omni_drop_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OmniDropState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_MOUSEACTIVATE => return windows::Win32::Foundation::LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let mut rc = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                if w > 0 && h > 0 {
                    if let Some(buf) = DoubleBuffer::new(hdc, w, h) {
                        if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                            let s = |v: i32| scale(v, st.dpi);
                            let sf = |v: i32| s(v) as f32;
                            let stroke = (1.3 * st.dpi as f32 / 96.0).max(1.1);
                            let th = st.theme;
                            canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, sf(10), th.toolbar_bg, 255);
                            canvas.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, sf(10), 1.0, th.border, 255);

                            let row_h = s(36);
                            let pad = s(6);
                            for (i, item) in st.items.iter().take(9).enumerate() {
                                let y = pad + i as i32 * row_h;
                                let rrc = RECT { left: pad, top: y, right: w - pad, bottom: y + row_h - s(2) };
                                let sel = st.selected == Some(i);
                                if sel {
                                    canvas.fill_round_rect(rrc.left as f32, rrc.top as f32, (rrc.right - rrc.left) as f32, (rrc.bottom - rrc.top) as f32, sf(7), th.tab_hover_bg, 255);
                                }
                                let icx = (rrc.left + s(18)) as f32;
                                let icy = (rrc.top + rrc.bottom) as f32 * 0.5;
                                match item.kind {
                                    OmniItemKind::SwitchTab(_) => canvas.icon_sidebar(icx, icy, sf(12), stroke, th.accent, 240),
                                    OmniItemKind::Bookmark => canvas.icon_star(icx, icy, sf(12), stroke, th.accent_warm, 240, true),
                                    OmniItemKind::History => canvas.icon_history(icx, icy, sf(12), stroke, th.text_muted, 235),
                                    OmniItemKind::Search => canvas.icon_search(icx, icy, sf(12), stroke, th.text_muted, 235),
                                }
                                let is_switch = matches!(item.kind, OmniItemKind::SwitchTab(_));
                                let text_right = if is_switch { rrc.right - s(106) } else { rrc.right - s(10) };
                                let label = if !item.host.is_empty() && item.kind != OmniItemKind::Search {
                                    format!("{}  ·  {}", item.title, item.host)
                                } else {
                                    item.title.clone()
                                };
                                draw_text_ellipsis(
                                    buf.hdc(),
                                    if sel { st.assets.font_ui_bold } else { st.assets.font_ui_sm },
                                    &label,
                                    RECT { left: rrc.left + s(34), top: rrc.top, right: text_right, bottom: rrc.bottom },
                                    if sel { th.text_primary } else { th.text_muted },
                                );
                                if is_switch {
                                    let brc = RECT { left: rrc.right - s(100), top: rrc.top + s(6), right: rrc.right - s(8), bottom: rrc.bottom - s(6) };
                                    canvas.stroke_round_rect(brc.left as f32 + 0.5, brc.top as f32 + 0.5, (brc.right - brc.left) as f32 - 1.0, (brc.bottom - brc.top) as f32 - 1.0, sf(6), 1.0, th.border, 235);
                                    draw_text_centered(buf.hdc(), st.assets.font_badge, tr(st.lang, "switch_to_tab"), brc, th.text_primary);
                                }
                            }
                        }
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_MOUSEMOVE => {
            if !st.tracking {
                let mut tme = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
                st.tracking = true;
            }
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let row_h = scale(36, st.dpi);
            let pad = scale(6, st.dpi);
            let idx = if y >= pad {
                let i = ((y - pad) / row_h) as usize;
                (i < st.items.len().min(9)).then_some(i)
            } else {
                None
            };
            if idx != st.selected {
                st.selected = idx;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_SETCURSOR => {
            if st.selected.is_some() {
                if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                    let _ = SetCursor(Some(cur));
                    return windows::Win32::Foundation::LRESULT(1);
                }
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_MOUSELEAVE => {
            st.tracking = false;
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_LBUTTONUP => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let row_h = scale(36, st.dpi);
            let pad = scale(6, st.dpi);
            let idx = if y >= pad { ((y - pad) / row_h) as usize } else { usize::MAX };
            if let Some(item) = st.items.get(idx).cloned() {
                *st.pick_slot.borrow_mut() = Some(item);
                let _ = PostMessageW(Some(st.owner), WM_APP_OMNI_PICK, WPARAM(0), LPARAM(0));
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_DESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// =========================================================================
// Firefox-style Floating Tab Hover Preview Card
// =========================================================================

const TAB_PREVIEW_CLASS: PCWSTR = w!("KryonWebTabPreview");

struct TabPreviewPaintState {
    title: String,
    subtitle: String,
    thumb: Option<Rc<GdiImage>>,
    dpi: u32,
    theme: Theme,
    assets: GfxAssets,
}

pub struct TabPreviewWindow {
    hwnd: HWND,
    visible: bool,
    last_tab_id: u64,
    last_title: String,
    last_subtitle: String,
    last_has_thumb: bool,
    last_pos: (i32, i32),
}

impl TabPreviewWindow {
    pub fn new(owner: HWND) -> Option<Self> {
        unsafe {
            let Ok(hinst) = GetModuleHandleW(None) else { return None };
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(tab_preview_wnd_proc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: TAB_PREVIEW_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                TAB_PREVIEW_CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                268,
                60,
                Some(owner),
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                mem::size_of_val(&corner) as u32,
            );
            let st = Box::new(TabPreviewPaintState {
                title: String::new(),
                subtitle: String::new(),
                thumb: None,
                dpi: 96,
                theme: crate::theme::THEMES[0],
                assets: GfxAssets::new(96),
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(st) as isize);
            Some(Self {
                hwnd,
                visible: false,
                last_tab_id: 0,
                last_title: String::new(),
                last_subtitle: String::new(),
                last_has_thumb: false,
                last_pos: (0, 0),
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        tab_id: u64,
        title: &str,
        subtitle: &str,
        is_sleeping: bool,
        thumb: Option<Rc<GdiImage>>,
        screen_x: i32,
        screen_y: i32,
        dpi: u32,
        theme: Theme,
        lang: Lang,
    ) {
        let s = |v: i32| scale(v, dpi);
        let has_thumb = thumb.is_some();
        let w = s(280);
        let h = if has_thumb { s(198) } else { s(54) };
        let sub_text = if is_sleeping {
            if subtitle.is_empty() {
                tr(lang, "sleeping_word").to_string()
            } else {
                format!("{subtitle}  ·  {}", tr(lang, "sleeping_word"))
            }
        } else {
            subtitle.to_string()
        };

        let mut x = screen_x;
        let mut y = screen_y;
        unsafe {
            let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                x = x.clamp(mi.rcWork.left + 6, (mi.rcWork.right - w - 6).max(mi.rcWork.left + 6));
                y = y.clamp(mi.rcWork.top + 6, (mi.rcWork.bottom - h - 6).max(mi.rcWork.top + 6));
            }
            if self.visible
                && self.last_tab_id == tab_id
                && self.last_title == title
                && self.last_subtitle == sub_text
                && self.last_has_thumb == has_thumb
                && self.last_pos == (x, y)
            {
                return;
            }
            self.last_tab_id = tab_id;
            self.last_title = title.to_string();
            self.last_subtitle = sub_text.clone();
            self.last_has_thumb = has_thumb;
            self.last_pos = (x, y);

            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut TabPreviewPaintState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.dpi != dpi {
                    st.dpi = dpi;
                    st.assets.rebuild_fonts(dpi);
                }
                st.title = title.to_string();
                st.subtitle = sub_text;
                st.thumb = thumb;
                st.theme = theme;
            }
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub fn current_tab_id(&self) -> Option<u64> {
        self.visible.then_some(self.last_tab_id)
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            self.last_tab_id = 0;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for TabPreviewWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn tab_preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TabPreviewPaintState;
    match msg {
        WM_NCHITTEST => return windows::Win32::Foundation::LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => return windows::Win32::Foundation::LRESULT(1),
        WM_PAINT if !ptr.is_null() => {
            let st = &mut *ptr;
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let mut rc = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                if w > 0 && h > 0 {
                    if let Some(buf) = DoubleBuffer::new(hdc, w, h) {
                        if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                            let s = |v: i32| scale(v, st.dpi);
                            let sf = |v: i32| s(v) as f32;
                            let th = st.theme;
                            canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, sf(10), th.toolbar_bg, 252);
                            canvas.stroke_round_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, sf(10), 1.0, th.border, 245);

                            let pad = s(10);
                            draw_text_ellipsis(
                                buf.hdc(),
                                st.assets.font_ui_bold,
                                &st.title,
                                RECT { left: pad, top: s(8), right: w - pad, bottom: s(26) },
                                th.text_primary,
                            );
                            draw_text_ellipsis(
                                buf.hdc(),
                                st.assets.font_badge,
                                &st.subtitle,
                                RECT { left: pad, top: s(26), right: w - pad, bottom: s(43) },
                                th.text_muted,
                            );

                            if let Some(ref img) = st.thumb {
                                let tx = pad as f32;
                                let ty = s(49) as f32;
                                let tw = (w - pad * 2) as f32;
                                let th_img = (h - s(49) - pad) as f32;
                                if tw > 10.0 && th_img > 10.0 {
                                    canvas.set_clip_round_rect(tx, ty, tw, th_img, sf(8));
                                    canvas.draw_image_cover(img, tx, ty, tw, th_img);
                                    canvas.reset_clip();
                                    canvas.stroke_round_rect(tx + 0.5, ty + 0.5, tw - 1.0, th_img - 1.0, sf(8), 1.0, th.border, 190);
                                }
                            }
                        }
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return windows::Win32::Foundation::LRESULT(0);
        }
        WM_DESTROY if !ptr.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return windows::Win32::Foundation::LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
