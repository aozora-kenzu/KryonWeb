use crate::config::{
    is_extensions_url, is_internal_url, is_newtab_url, is_settings_url, resolve_address_input,
    AppConfig, Storage, WindowState, INTERNAL_EXTENSIONS, INTERNAL_NEWTAB, INTERNAL_SETTINGS,
};
use crate::data::{detect_installed_browsers, Bookmark, BookmarkBarEntry, BookmarkStore, HistoryStore, NoteStore};
use crate::default_browser;
use crate::dialog::{
    clear_clipboard_if_matches, confirm_dialog, copy_to_clipboard, has_clipboard_text, pick_file,
    pick_folder, pick_save_file, prompt_input, prompt_password, read_clipboard_text,
};
use crate::downloads::{is_executable_download, DownloadStore};
use crate::engine::{
    webview2_runtime_version, EngineConfig, ScriptTag,
    WebViewEvent, WebViewManager, WM_APP_WEBVIEW_EVENT,
};
use crate::shortcuts::{KeyBinding, ShortcutAction, ShortcutMap};
use crate::extensions::{download_and_install_crx_with_ver, extract_extension_id, install_local_crx, read_extension_manifest_full, ExtensionStore, InstalledExtension};
use crate::gfx::{Canvas, DoubleBuffer, GdiImage, GfxAssets};
use crate::i18n::{tr, Lang};
use crate::instance::{main_window_class_for, SingleInstance, COPYDATA_KRYON_MAGIC, WEBAPP_WINDOW_CLASS};
use crate::pages::{paint_extensions_page, paint_settings_page, PageAction, PageHit, SettingsRuntime, SettingsSection};
use crate::panel::{
    paint_side_panel, PanelAction, PanelBmDragItem, PanelBmDragVisual, PanelBmSlot, PanelHit,
    PanelTab,
};
use crate::passwords::{build_autofill_script, entry_matches_url, PasswordVault};
use crate::popup::{
    create_extension_popup_window, position_extension_popup_window, show_popup,
    BookmarkContextTarget, OmniDropdownWindow, OmniItemKind, OmniSuggestion, PopupAction,
    PopupKind, TabPreviewWindow, ToastWindow, TooltipWindow, WM_APP_CLOSE_EXT_POPUP,
    WM_APP_OMNI_PICK, WM_APP_POPUP_ACTION,
};
use crate::sync::{complete_google_oauth, download_avatar, effective_google_client_id, prepare_google_oauth, sync_with_google_drive, AccountProfile, SyncPayload};
use crate::tab::{load_session, now_epoch, save_session, TabManager};
use crate::theme::{self, Theme};
use crate::translate::{build_apply_translations_js, translate_segments_batched, translate_text, EXTRACT_PAGE_SEGMENTS_JS, GET_SELECTION_JS, RESTORE_ORIGINAL_JS};
use crate::ui::{contains, paint_chrome, paint_start_page, paint_toast, scale, tooltip_for_hover, HitTarget, LayoutRects, TabDragVisual, ToastKind};
use crate::updater::{check_latest_release, download_and_stage_update, launch_self_replace_and_restart, ReleaseInfo};
use crate::webapp::{
    apply_browser_window_properties, apply_webapp_window_properties, browser_app_id_for,
    clear_window_app_properties, create_webapp_shortcut, spawn_webapp_process, WebAppLaunch,
};
use crate::welcome::{TourAction, TourPaintCtx, WelcomeTour, TOUR_FPS_INTERVAL_MS};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::mem;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateSolidBrush, DeleteObject, EndPaint, GetMonitorInfoW,
    InvalidateRect, MonitorFromPoint, ScreenToClient, SetBkColor, SetTextColor, HBRUSH, HDC,
    HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IsIconic, IsZoomed, LoadCursorW, LoadImageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPlacement, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, KillTimer,
    CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL, GWL_EXSTYLE,
    GWLP_USERDATA, GWLP_WNDPROC, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, IDC_HAND, IMAGE_ICON, LR_DEFAULTSIZE,
    LR_LOADFROMFILE, LR_SHARED, MINMAXINFO, MSG, NCCALCSIZE_PARAMS, SM_CXFRAME, SM_CXPADDEDBORDER,
    SM_CYFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE, WA_INACTIVE,
    WINDOWPLACEMENT, WM_ACTIVATE,
    WM_CHAR, WM_CLOSE, WM_COMMAND, WM_COPYDATA, WM_CREATE, WM_CTLCOLOREDIT, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_NCCALCSIZE, WM_NCCREATE,
    WM_NCHITTEST, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE,
    WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WNDPROC, WS_CHILD, WS_CLIPCHILDREN, WS_EX_RIGHT,
    WS_EX_RTLREADING, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

const EDIT_ID: usize = 1001;
const START_EDIT_ID: usize = 1002;
const EM_GETSEL: u32 = 0x00B0;
const EM_SETSEL: u32 = 0x00B1;
const EM_CANUNDO: u32 = 0x00C6;
const EM_SETCUEBANNER: u32 = 0x1501;
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_CUT: u32 = 0x0300;
const WM_COPY: u32 = 0x0301;
const WM_PASTE: u32 = 0x0302;
const WM_CLEAR: u32 = 0x0303;
const WM_UNDO: u32 = 0x0304;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EN_CHANGE_CODE: u32 = 0x0300;
const WM_APP_OMNIBOX_ENTER: u32 = WM_APP_WEBVIEW_EVENT + 1;
const WM_APP_OMNIBOX_ESCAPE: u32 = WM_APP_WEBVIEW_EVENT + 2;
const WM_APP_ASYNC_RESULT: u32 = WM_APP_WEBVIEW_EVENT + 3;
const WM_APP_OMNI_KEY_DOWN: u32 = WM_APP_WEBVIEW_EVENT + 4;
const WM_APP_OMNI_KEY_UP: u32 = WM_APP_WEBVIEW_EVENT + 5;
const WM_APP_START_SEARCH_ENTER: u32 = WM_APP_WEBVIEW_EVENT + 6;
const WM_APP_START_SEARCH_ESCAPE: u32 = WM_APP_WEBVIEW_EVENT + 7;
const WM_APP_EDIT_CONTEXT: u32 = WM_APP_WEBVIEW_EVENT + 8;
const TIMER_EMBER: usize = 1;
const TIMER_TOAST: usize = 2;
const TIMER_LOAD_ANIM: usize = 3;
const TIMER_TAB_PREVIEW: usize = 4;
const TIMER_CAPTURE_PREVIEW: usize = 5;
const TIMER_TOUR_ANIM: usize = 6;
const TIMER_CLIPBOARD_CLEAR: usize = 7;
const TIMER_OMNI_SUGGEST: usize = 8;
const TIMER_POST_LOAD_TIDY: usize = 9;
const TIMER_VPN_STATUS: usize = 10;

#[derive(Clone)]
enum BookmarkClipboard {
    Single(Bookmark),
    Folder { name: String, items: Vec<Bookmark> },
}

enum AsyncResult {
    QuickTranslated(Result<String, String>),
    PageTranslated { tab_id: u64, result: Result<Vec<String>, String> },
    ExtensionInstalled { source_tab_id: Option<u64>, ext_id: Option<String>, result: Result<InstalledExtension, String> },
    GoogleOAuthDone(Result<AccountProfile, String>),
    AvatarDownloaded(Option<Vec<u8>>),
    GoogleSyncDone { profile: Result<AccountProfile, String>, payload: Option<SyncPayload> },
    UpdateCheckDone { manual: bool, result: Result<Option<ReleaseInfo>, String> },
    UpdateDownloadDone(Result<std::path::PathBuf, String>),
    OmniSuggestions { seq: u64, query: String, suggestions: Vec<String> },
    FilterListsUpdated { manual: bool, result: Result<crate::filter_compiler::ShieldMeta, String> },
    BookmarkFaviconLoaded { host: String, bytes: Vec<u8> },
    MediaDownloaded { id: u64, filename: String, url: String, result: Result<(std::path::PathBuf, usize), String> },
    RegionCropDone {
        purpose: crate::capture::CapturePurpose,
        cropped: Option<(u32, u32, Vec<u8>)>,
    },
    FastDlProbed {
        prompt_id: u64,
        url: String,
        target_path: std::path::PathBuf,
        filename: String,
        referer: Option<String>,
        cookies: Option<String>,
        proxy_port: Option<u16>,
        probe: Result<crate::fast_dl::ProbeInfo, String>,
    },
    FastDlFinished {
        id: u64,
        filename: String,
        url: String,
        target_path: std::path::PathBuf,
        outcome: crate::fast_dl::FastDlOutcome,
    },
}

thread_local! {
    static ORIG_EDIT_PROC: RefCell<WNDPROC> = const { RefCell::new(None) };
    static ORIG_START_EDIT_PROC: RefCell<WNDPROC> = const { RefCell::new(None) };
    static MAIN_HWND_FOR_EDIT: RefCell<HWND> = RefCell::new(HWND::default());
    static EDIT_SUPPRESS_AUTOFILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragKind {
    Tab(usize),
    Group(u32),
}

#[derive(Debug, Clone, Copy)]
struct TabDragState {
    kind: DragKind,
    start_x: i32,
    start_y: i32,
    cur_x: i32,
    cur_y: i32,
    active: bool,
}

#[derive(Debug, Clone, Copy)]
enum TabDropAction {
    None,
    MoveTab(usize, usize, Option<Option<u32>>),
    MoveTabToGroup(usize, u32),
    MoveGroup(u32, usize),
}

#[derive(Debug, Clone)]
struct BookmarkDragState {
    src: BookmarkBarEntry,
    src_folder_layout_idx: Option<usize>,
    start_x: i32,
    start_y: i32,
    cur_x: i32,
    cur_y: i32,
    active: bool,
}

#[derive(Debug, Clone)]
enum BookmarkDropAction {
    None,
    Reorder {
        src: BookmarkBarEntry,
        insert_before: Option<BookmarkBarEntry>,
    },
    MoveToFolder {
        bm_idx: usize,
        folder: String,
    },
}

#[derive(Debug, Clone)]
struct PanelBmDragState {
    src: PanelBmDragItem,
    src_parent_folder: String,
    start_x: i32,
    start_y: i32,
    cur_x: i32,
    cur_y: i32,
    active: bool,
}

#[derive(Debug, Clone)]
enum PanelBmDropAction {
    None,
    ReorderTop {
        src: BookmarkBarEntry,
        insert_before: Option<BookmarkBarEntry>,
    },
    ReorderInFolder {
        folder: String,
        src_url: String,
        insert_before_url: Option<String>,
    },
    MoveToFolder {
        bm_idx: usize,
        folder: String,
    },
    MoveToFolderAndReorder {
        bm_idx: usize,
        folder: String,
        insert_before_url: Option<String>,
    },
}

pub struct App {
    hwnd: HWND,
    edit_hwnd: HWND,
    start_edit_hwnd: HWND,
    win_dpi: u32,
    storage: Storage,
    config: AppConfig,
    lang: Lang,
    theme: Theme,
    tabs: TabManager,
    bookmarks: BookmarkStore,
    profiles: crate::profiles::ProfileStore,
    tab_media: HashMap<u64, Vec<crate::media::DetectedMedia>>,
    media_jobs: HashMap<u64, Arc<crate::media::MediaJob>>,
    next_media_dl_id: u64,
    fast_dl_jobs: HashMap<u64, Arc<crate::fast_dl::FastDlJob>>,
    next_fast_dl_id: u64,
    pending_dl_retries: Vec<(u64, String, u64)>,
    last_dl_pill_mode: u8,
    collapsed_bm_folders: HashSet<String>,
    bm_folder_anchor_rc: Option<RECT>,
    history: HistoryStore,
    downloads: DownloadStore,
    carbon: crate::carbon::CarbonStats,
    passwords: PasswordVault,
    notes: NoteStore,
    extensions: ExtensionStore,
    ext_icons: HashMap<String, GdiImage>,
    tab_favicons: HashMap<u64, GdiImage>,
    tab_favicon_pngs: HashMap<u64, Vec<u8>>,
    tab_previews: HashMap<u64, Rc<GdiImage>>,
    host_favicons: HashMap<String, GdiImage>,
    bm_clipboard: Option<BookmarkClipboard>,
    bm_ctx_anchor_screen: (i32, i32),
    tooltip_wnd: Option<TooltipWindow>,
    toast_wnd: Option<ToastWindow>,
    tab_preview_wnd: Option<TabPreviewWindow>,
    preview_pending_tab: Option<usize>,
    preview_capture_tab_id: Option<u64>,
    omni_dropdown: Option<OmniDropdownWindow>,
    omni_pick_slot: Rc<RefCell<Option<OmniSuggestion>>>,
    omni_updating_text: bool,
    omni_typed_query: String,
    omni_suggest_seq: u64,
    omni_remote_query: String,
    omni_remote_suggestions: Vec<String>,
    webapp: Option<WebAppLaunch>,
    vpn: crate::vpn::VpnManager,
    last_vpn_status: crate::vpn::VpnStatus,
    last_vpn_traffic: (u64, u64),
    engine: WebViewManager,
    assets: GfxAssets,
    custom_wp_img: Option<GdiImage>,
    omnibox_brush: HBRUSH,
    start_edit_brush: HBRUSH,
    start_edit_bg: theme::Rgb,
    hover: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
    edit_focused: bool,
    start_edit_focused: bool,
    fullscreen: bool,
    saved_placement: Option<WINDOWPLACEMENT>,
    zoom_pct: u32,
    total_blocked_session: u64,
    panel_open: bool,
    panel_tab: PanelTab,
    panel_scroll: i32,
    panel_max_scroll: i32,
    panel_hits: RefCell<Vec<PanelHit>>,
    panel_bm_slots: RefCell<Vec<PanelBmSlot>>,
    panel_bm_drag: Option<PanelBmDragState>,
    panel_hover_idx: Option<usize>,
    page_scroll: i32,
    page_max_scroll: i32,
    page_hits: RefCell<Vec<PageHit>>,
    page_hover_idx: Option<usize>,
    settings_section: SettingsSection,
    settings_search: String,
    show_all_wallpapers: bool,
    vtab_scroll: i32,
    vtab_max_scroll: i32,
    vtab_hovered: bool,
    tab_drag: Option<TabDragState>,
    bm_drag: Option<BookmarkDragState>,
    translate_output: String,
    translate_busy: bool,
    ext_busy: bool,
    media_status: String,
    async_queue: Arc<Mutex<VecDeque<AsyncResult>>>,
    popup_result: Rc<RefCell<Option<PopupAction>>>,
    active_popup_hwnd: Option<HWND>,
    single_instance: Option<SingleInstance>,
    account: Option<AccountProfile>,
    account_avatar_img: Option<GdiImage>,
    oauth_busy: bool,
    sync_busy: bool,
    update_info: Option<ReleaseInfo>,
    update_status: String,
    update_busy: bool,
    filter_lists_status: String,
    filter_lists_busy: bool,
    shortcuts: ShortcutMap,
    capturing_shortcut: Option<String>,
    webview_version: String,
    toast_msg: Option<(String, ToastKind)>,
    load_progress: f32,
    load_fade: f32,
    load_phase: f32,
    reload_kick: f32,
    load_timer_active: bool,
    ext_popup_hwnd: Option<HWND>,
    ext_popup_ext_idx: Option<usize>,
    ext_popup_anchor_screen: (i32, i32),
    ext_popup_pending_path: Option<(String, String)>,
    ext_popup_last_closed: Option<(usize, std::time::Instant)>,
    skip_session_save: bool,
    is_secondary_window: bool,
    is_private_window: bool,
    config_corrupt_lock: bool,
    is_default_browser: bool,
    is_browser_registered: bool,
    welcome_tour: Option<WelcomeTour>,
    tour_timer_active: bool,
    last_copied_password: Option<String>,
    tidy_tab_id: Option<u64>,
    layout: LayoutRects,
}

fn localized_internal_tab_title(lang: Lang, url: &str, is_private: bool) -> Option<String> {
    if is_newtab_url(url) {
        Some(tr(lang, if is_private { "ember_tab" } else { "new_tab" }).to_string())
    } else if is_settings_url(url) {
        Some(tr(lang, "settings").to_string())
    } else if is_extensions_url(url) {
        Some(tr(lang, "extensions").to_string())
    } else {
        None
    }
}

impl App {
    fn effective_dpi(&self) -> u32 {
        let pct = self.config.ui_scale_pct.clamp(80, 160);
        ((self.win_dpi * pct + 50) / 100).max(72)
    }

    pub fn run(
        initial_url: Option<String>,
        single_instance: Option<SingleInstance>,
        webapp: Option<WebAppLaunch>,
        force_new_window: bool,
        is_private_window: bool,
    ) -> windows::core::Result<()> {
        let storage = Storage::detect();
        storage.cleanup_stale_private_dirs();
        let (config, config_load_warning) = AppConfig::load_checked(&storage);
        let config_corrupt_lock = config_load_warning.is_some();
        let win_state = WindowState::load(&storage.window_state_path());
        let account = AccountProfile::load(&storage.account_path());
        let account_avatar_img = GdiImage::from_file(&storage.account_avatar_path());
        let webview_version = webview2_runtime_version();
        let lang = Lang::from_code(&config.language);
        let theme = theme::resolved_theme(&config.theme_id, &config.color_mode);
        let bookmarks = BookmarkStore::load(&storage.bookmarks_path());
        let profiles = crate::profiles::ProfileStore::load(&storage.base_root);
        let history = HistoryStore::load(&storage.history_path());
        let downloads = DownloadStore::load(&storage.downloads_path());
        if config.download_categorize {
            crate::downloads::ensure_download_category_dirs(&config.effective_download_dir());
        }
        let max_browser_dl_id = downloads.items.iter().map(|d| d.id).filter(|&id| id < 1_000_000).max().unwrap_or(0);
        let max_media_dl_id = downloads.items.iter().map(|d| d.id).filter(|&id| (1_000_000..crate::fast_dl::FAST_DL_ID_BASE).contains(&id)).max().unwrap_or(1_000_000);
        let max_fast_dl_id = downloads.items.iter().map(|d| d.id).filter(|&id| id >= crate::fast_dl::FAST_DL_ID_BASE).max().unwrap_or(crate::fast_dl::FAST_DL_ID_BASE);
        let carbon = crate::carbon::CarbonStats::load(&storage.carbon_path());
        let passwords = PasswordVault::load(&storage.vault_path());
        let notes = NoteStore::load(&storage.notes_path());
        let mut extensions = ExtensionStore::load(&storage.extensions_manifest_path());
        if extensions.ensure_builtin_extensions(&storage.extensions_dir()) {
            let _ = extensions.save(&storage.extensions_manifest_path());
        }
        let mut ext_icons = HashMap::new();
        for ext in &extensions.items {
            if !ext.icon_path.is_empty() {
                if let Some(img) = GdiImage::from_file(Path::new(&ext.icon_path)) {
                    ext_icons.insert(ext.id.clone(), img);
                }
            }
        }
        let custom_wp_img = if !config.custom_wallpaper_path.is_empty() {
            GdiImage::from_file(Path::new(&config.custom_wallpaper_path))
        } else {
            None
        };

        let hinstance = unsafe { HINSTANCE(GetModuleHandleW(None)?.0) };
        let custom_ico = webapp.as_ref().and_then(|wa| {
            if wa.icon_path.is_empty() || !Path::new(&wa.icon_path).is_file() {
                return None;
            }
            let h = unsafe {
                LoadImageW(None, &HSTRING::from(&wa.icon_path), IMAGE_ICON, 0, 0, LR_LOADFROMFILE | LR_DEFAULTSIZE).ok()?
            };
            Some(windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
        });
        let icon_big = custom_ico.unwrap_or_else(|| unsafe {
            LoadImageW(Some(hinstance), PCWSTR(1 as *const u16), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED)
                .ok()
                .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
                .unwrap_or_default()
        });

        let is_webapp = webapp.is_some();
        let other_window_running = !is_webapp && crate::instance::is_instance_running(&storage.root);
        let is_secondary_window = !is_webapp && !is_private_window && other_window_running;
        let window_class_hstr = if is_webapp {
            HSTRING::from(WEBAPP_WINDOW_CLASS)
        } else if is_private_window {
            HSTRING::from(format!("{}_Private", main_window_class_for(&storage.root)))
        } else {
            HSTRING::from(main_window_class_for(&storage.root))
        };
        let window_class_pcwstr = PCWSTR(window_class_hstr.as_ptr());

        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hIcon: icon_big,
            hIconSm: icon_big,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            lpszClassName: window_class_pcwstr,
            ..Default::default()
        };
        unsafe { RegisterClassExW(&wc) };

        let (mut wx, mut wy, mut initial_w, mut initial_h) = (win_state.x, win_state.y, win_state.width.max(820), win_state.height.max(540));
        unsafe {
            let mon = MonitorFromPoint(POINT { x: wx + 40, y: wy + 40 }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let (cx, cy, cw, ch) = win_state.clamped_to_work_area(mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom);
                wx = cx; wy = cy; initial_w = cw; initial_h = ch;
                if (force_new_window || is_private_window) && initial_url.is_none() && other_window_running {
                    let max_x = (mi.rcWork.right - initial_w).max(mi.rcWork.left);
                    let max_y = (mi.rcWork.bottom - initial_h).max(mi.rcWork.top);
                    wx = (wx + 28).min(max_x);
                    wy = (wy + 28).min(max_y);
                }
            }
        }
        let initial_win_title = HSTRING::from(
            webapp
                .as_ref()
                .map(|wa| wa.title.as_str())
                .unwrap_or("KryonWeb"),
        );
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                window_class_pcwstr,
                &initial_win_title,
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                wx,
                wy,
                initial_w,
                initial_h,
                None,
                None,
                Some(hinstance),
                None,
            )?
        };
        if let Some(ref wa) = webapp {
            apply_webapp_window_properties(hwnd, wa);
        } else {
            let browser_app_id = browser_app_id_for(&storage.root);
            apply_browser_window_properties(hwnd, &browser_app_id);
        }

        let win_dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
        let eff_dpi = ((win_dpi * config.ui_scale_pct.clamp(80, 160) + 50) / 100).max(72);
        let assets = GfxAssets::new(eff_dpi);
        let omnibox_brush = unsafe { CreateSolidBrush(COLORREF(theme.omnibox_bg.colorref())) };

        let should_restore_session = !is_webapp && !is_private_window && config.restore_session && !is_secondary_window;
        let saved_session = if should_restore_session {
            load_session(&storage.session_path())
        } else {
            Vec::new()
        };
        let mut tabs = if is_private_window {
            TabManager::new_with_mode(initial_url.clone(), true)
        } else {
            TabManager::init_tabs(
                initial_url.clone(),
                &saved_session,
                should_restore_session,
                is_webapp,
            )
        };
        let active_url = tabs.active().url.clone();
        let initial_settings_section = if is_settings_url(&active_url) {
            tabs.active_mut().title = tr(lang, "settings").to_string();
            SettingsSection::from_url(&active_url)
        } else {
            if is_extensions_url(&active_url) {
                tabs.active_mut().title = tr(lang, "extensions").to_string();
            }
            SettingsSection::General
        };
        for tab in tabs.tabs_mut() {
            if let Some(title) = localized_internal_tab_title(lang, &tab.url, tab.is_private) {
                tab.title = title;
            }
        }

        if !storage.shield_dir().join("manifest.json").is_file() {
            let _ = crate::filter_compiler::compile_from_cached_lists(
                &storage.shield_dir(),
                &storage.shield_raw_dir(),
                &storage.custom_filters_path(),
                config.easylist_enabled,
                config.easyprivacy_enabled,
            );
        }
        let initial_shield_meta = crate::filter_compiler::load_shield_meta(&storage.shield_dir());
        let initial_filter_status = crate::filter_compiler::format_shield_status(
            initial_shield_meta.as_ref(),
            config.easylist_enabled,
            config.easyprivacy_enabled,
        );
        let startup_exts: Vec<crate::engine::StartupExtension> = extensions
            .items
            .iter()
            .filter(|e| e.enabled)
            .map(|e| crate::engine::StartupExtension {
                path: e.path.clone(),
                runtime_id: e.runtime_id.clone(),
            })
            .collect();
        let disabled_ext_ids: Vec<String> = extensions
            .items
            .iter()
            .filter(|e| !e.enabled && !e.runtime_id.is_empty())
            .map(|e| e.runtime_id.clone())
            .collect();
        let vpn = crate::vpn::VpnManager::new(storage.root.clone());
        let last_vpn_status = vpn.status();
        let mut engine_cfg = EngineConfig::from_app(&config, startup_exts);
        engine_cfg.disabled_extension_ids = disabled_ext_ids;
        let port_path = storage.webview_vpn_port_path();
        let saved_live_port = fs::read_to_string(&port_path)
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .filter(|&p| {
                p != 0
                    && std::net::TcpStream::connect_timeout(
                        &std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, p)),
                        std::time::Duration::from_millis(120),
                    )
                    .is_ok()
            });
        let need_vpn_proxy = vpn.is_active() || vpn.kill_switch();
        engine_cfg.vpn_proxy_port = saved_live_port.or_else(|| {
            if need_vpn_proxy {
                let p = vpn.proxy_port();
                if let Some(port) = p {
                    let _ = fs::create_dir_all(storage.webview_default_dir());
                    let _ = fs::write(&port_path, port.to_string());
                }
                p
            } else {
                // Remove stale port file so future windows don't waste 120ms probing a dead port
                let _ = fs::remove_file(&port_path);
                None
            }
        });
        let mut engine = WebViewManager::new(hwnd, storage.clone(), engine_cfg);
        engine.set_next_download_id(max_browser_dl_id.saturating_add(1).max(1));
        let shortcuts = ShortcutMap::from_overrides(&config.custom_shortcuts);
        engine.set_shortcuts(shortcuts.clone());
        let cached_favicons = crate::favicon::load_cached_favicons(&storage.favicons_dir());
        engine.set_bg_color(theme.window_bg.0, theme.window_bg.1, theme.window_bg.2);
        engine.set_preferred_dark(theme.is_dark);
        if let Some(ref wa) = webapp {
            engine.set_webapp_scope_url(Some(wa.url.clone()));
        }

        let pinned_ext_indices: Vec<usize> = extensions
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.enabled && e.pinned)
            .map(|(i, _)| i)
            .collect();
        let layout = LayoutRects::compute(initial_w, initial_h, eff_dpi, assets.edit_height, assets.font_badge, &tabs, &bookmarks, &pinned_ext_indices, &config, false, 0, false, false, is_webapp, 0, false);

        let edit_hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                layout.edit.left,
                layout.edit.top,
                (layout.edit.right - layout.edit.left).max(40),
                (layout.edit.bottom - layout.edit.top).max(18),
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(EDIT_ID as *mut _)),
                Some(hinstance),
                None,
            )?
        };

        let start_edit_hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                layout.start_search_edit.left,
                layout.start_search_edit.top,
                (layout.start_search_edit.right - layout.start_search_edit.left).max(40),
                (layout.start_search_edit.bottom - layout.start_search_edit.top).max(18),
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(START_EDIT_ID as *mut _)),
                Some(hinstance),
                None,
            )?
        };

        let start_edit_bg = if config.wallpaper_id.eq_ignore_ascii_case("blank") && !theme.is_dark {
            theme::Rgb::new(0xFF, 0xFF, 0xFF)
        } else {
            theme::Rgb::new(0x1E, 0x18, 0x2B)
        };
        let start_edit_brush = unsafe { CreateSolidBrush(COLORREF(start_edit_bg.colorref())) };

        MAIN_HWND_FOR_EDIT.with(|cell| *cell.borrow_mut() = hwnd);
        unsafe {
            let prev = SetWindowLongPtrW(edit_hwnd, GWLP_WNDPROC, edit_proc as *const () as isize);
            ORIG_EDIT_PROC.with(|cell| *cell.borrow_mut() = mem::transmute::<isize, WNDPROC>(prev));
            let prev_start = SetWindowLongPtrW(start_edit_hwnd, GWLP_WNDPROC, start_edit_proc as *const () as isize);
            ORIG_START_EDIT_PROC.with(|cell| *cell.borrow_mut() = mem::transmute::<isize, WNDPROC>(prev_start));
            SendMessageW(edit_hwnd, WM_SETFONT, Some(WPARAM(assets.font_ui.0 as usize)), Some(LPARAM(1)));
            SendMessageW(start_edit_hwnd, WM_SETFONT, Some(WPARAM(assets.font_ui.0 as usize)), Some(LPARAM(1)));
            let _ = SetTimer(Some(hwnd), TIMER_EMBER, 15_000, None);
            let _ = SetTimer(Some(hwnd), TIMER_VPN_STATUS, 750, None);
        }

        if !is_webapp {
            let _ = default_browser::heal_registration_if_stale(!storage.portable);
        }
        let (is_browser_registered, is_default_browser) = default_browser::status();
        let mut app = Box::new(App {
            hwnd,
            edit_hwnd,
            start_edit_hwnd,
            win_dpi,
            storage,
            config,
            lang,
            theme,
            tabs,
            bookmarks,
            profiles,
            tab_media: HashMap::new(),
            media_jobs: HashMap::new(),
            next_media_dl_id: max_media_dl_id.saturating_add(1),
            fast_dl_jobs: HashMap::new(),
            next_fast_dl_id: max_fast_dl_id.saturating_add(1),
            pending_dl_retries: Vec::new(),
            last_dl_pill_mode: 0,
            collapsed_bm_folders: HashSet::new(),
            bm_folder_anchor_rc: None,
            history,
            downloads,
            carbon,
            passwords,
            notes,
            extensions,
            ext_icons,
            tab_favicons: HashMap::new(),
            tab_favicon_pngs: HashMap::new(),
            tab_previews: HashMap::new(),
            host_favicons: cached_favicons,
            bm_clipboard: None,
            bm_ctx_anchor_screen: (0, 0),
            tooltip_wnd: TooltipWindow::new(hwnd),
            toast_wnd: ToastWindow::new(hwnd),
            tab_preview_wnd: TabPreviewWindow::new(hwnd),
            preview_pending_tab: None,
            preview_capture_tab_id: None,
            omni_pick_slot: { let s = Rc::new(RefCell::new(None)); s },
            omni_dropdown: None,
            omni_updating_text: false,
            omni_typed_query: String::new(),
            omni_suggest_seq: 0,
            omni_remote_query: String::new(),
            omni_remote_suggestions: Vec::new(),
            webapp: webapp.clone(),
            vpn,
            last_vpn_status,
            last_vpn_traffic: (0, 0),
            engine,
            assets,
            custom_wp_img,
            omnibox_brush,
            start_edit_brush,
            start_edit_bg,
            hover: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
            edit_focused: false,
            start_edit_focused: false,
            fullscreen: false,
            saved_placement: None,
            zoom_pct: 100,
            total_blocked_session: 0,
            panel_open: false,
            panel_tab: PanelTab::Bookmarks,
            panel_scroll: 0,
            panel_max_scroll: 0,
            panel_hits: RefCell::new(Vec::new()),
            panel_bm_slots: RefCell::new(Vec::new()),
            panel_bm_drag: None,
            panel_hover_idx: None,
            page_scroll: 0,
            page_max_scroll: 0,
            page_hits: RefCell::new(Vec::new()),
            page_hover_idx: None,
            settings_section: initial_settings_section,
            settings_search: String::new(),
            show_all_wallpapers: false,
            vtab_scroll: 0,
            vtab_max_scroll: 0,
            vtab_hovered: false,
            tab_drag: None,
            bm_drag: None,
            translate_output: String::new(),
            translate_busy: false,
            ext_busy: false,
            media_status: "Ready — controls apply to active tab.".to_string(),
            async_queue: Arc::new(Mutex::new(VecDeque::new())),
            popup_result: Rc::new(RefCell::new(None)),
            active_popup_hwnd: None,
            single_instance,
            account,
            account_avatar_img,
            oauth_busy: false,
            sync_busy: false,
            update_info: None,
            update_status: "Up to date".to_string(),
            update_busy: false,
            filter_lists_status: initial_filter_status,
            filter_lists_busy: false,
            shortcuts,
            capturing_shortcut: None,
            webview_version,
            toast_msg: None,
            load_progress: 0.0,
            load_fade: 0.0,
            load_phase: 0.0,
            reload_kick: 0.0,
            load_timer_active: false,
            ext_popup_hwnd: None,
            ext_popup_ext_idx: None,
            ext_popup_anchor_screen: (0, 0),
            ext_popup_pending_path: None,
            ext_popup_last_closed: None,
            skip_session_save: is_webapp || is_private_window,
            is_secondary_window,
            is_private_window,
            config_corrupt_lock,
            is_default_browser,
            is_browser_registered,
            welcome_tour: None,
            tour_timer_active: false,
            last_copied_password: None,
            tidy_tab_id: None,
            layout,
        });
        let pick_slot_clone = Rc::clone(&app.omni_pick_slot);
        app.omni_dropdown = OmniDropdownWindow::new(hwnd, pick_slot_clone);

        app.apply_dwm_chrome();
        app.apply_rtl_direction();
        app.apply_cue_banner();
        app.update_layout();
        app.sync_omnibox_text_force();
        app.update_window_title();

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *app as *mut App) as isize);
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = ShowWindow(hwnd, if win_state.maximized { SW_MAXIMIZE } else { SW_SHOW });
        }

        if app.account_avatar_img.is_none() {
            if let Some(ref acct) = app.account {
                if !acct.picture_url.trim().is_empty() {
                    let pic_url = acct.picture_url.clone();
                    let dest = app.storage.account_avatar_path();
                    let queue = Arc::clone(&app.async_queue);
                    let hwnd_raw = app.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let res = download_avatar(&pic_url, &dest).ok();
                        if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::AvatarDownloaded(res)); }
                        unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                    });
                }
            }
        }

        if !is_webapp && app.config.adblock_enabled && (app.config.easylist_enabled || app.config.easyprivacy_enabled) {
            let needs_fetch = match &initial_shield_meta {
                None => true,
                Some(m) => {
                    (app.config.easylist_enabled && !m.has_easylist)
                        || (app.config.easyprivacy_enabled && !m.has_easyprivacy)
                        || now_epoch().saturating_sub(m.updated_epoch) >= crate::filter_compiler::SHIELD_REFRESH_SECS
                }
            };
            if needs_fetch {
                app.start_filter_lists_update(false, true);
            }
        }

        if !is_private_window && app.config.auto_check_updates {
            let queue = Arc::clone(&app.async_queue);
            let hwnd_raw = app.hwnd.0 as isize;
            std::thread::spawn(move || {
                let res = check_latest_release();
                if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::UpdateCheckDone { manual: false, result: res }); }
                unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
            });
        }

        if !is_webapp && !is_private_window && !app.config.welcomed {
            app.start_welcome_tour(false);
        }

        if !is_webapp {
            app.spawn_bookmark_favicon_fetch();
        }

        if let Some(ref warn) = config_load_warning {
            app.show_toast(warn, ToastKind::Warning);
        } else if let Some(ref vault_err) = app.passwords.load_error.clone() {
            app.show_toast(vault_err, ToastKind::Warning);
        }

        let active_url = app.tabs.active().url.clone();
        if !is_internal_url(&active_url) {
            let tab_id = app.tabs.active().id;
            let content = app.layout.content;
            let show_now = app.welcome_tour.is_none();
            app.engine.open_url(tab_id, &active_url, app.tabs.active().is_private, content, show_now);
        }

        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = KillTimer(Some(hwnd), TIMER_EMBER);
            let _ = KillTimer(Some(hwnd), TIMER_LOAD_ANIM);
            let _ = KillTimer(Some(hwnd), TIMER_TOUR_ANIM);
            let _ = KillTimer(Some(hwnd), TIMER_CLIPBOARD_CLEAR);
            let _ = KillTimer(Some(hwnd), TIMER_POST_LOAD_TIDY);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        }

        if let Some(pw) = app.last_copied_password.take() {
            clear_clipboard_if_matches(hwnd, &pw);
        }

        app.engine.close_all();
        app.storage.cleanup_private_dir();
        if !app.omnibox_brush.is_invalid() {
            unsafe { let _ = DeleteObject(HGDIOBJ(app.omnibox_brush.0)); }
        }
        if !app.start_edit_brush.is_invalid() {
            unsafe { let _ = DeleteObject(HGDIOBJ(app.start_edit_brush.0)); }
        }
        Ok(())
    }

    fn apply_dwm_chrome(&self) {
        unsafe {
            let dark: i32 = if self.theme.is_dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, mem::size_of::<i32>() as u32);
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, mem::size_of_val(&corner) as u32);
            let margins = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
            let _ = DwmExtendFrameIntoClientArea(self.hwnd, &margins);
        }
    }

    fn apply_rtl_direction(&self) {
        let rtl = self.lang.is_rtl();
        crate::gfx::set_ui_rtl(rtl);
        let rtl_bits = (WS_EX_RTLREADING.0 | WS_EX_RIGHT.0) as isize;
        for edit in [self.edit_hwnd, self.start_edit_hwnd] {
            unsafe {
                let ex = GetWindowLongPtrW(edit, GWL_EXSTYLE);
                let next = if rtl { ex | rtl_bits } else { ex & !rtl_bits };
                if next != ex {
                    let _ = SetWindowLongPtrW(edit, GWL_EXSTYLE, next);
                    let _ = SetWindowPos(
                        edit,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
                let _ = InvalidateRect(Some(edit), None, true);
            }
        }
    }

    fn trigger_capture(&mut self, purpose: crate::capture::CapturePurpose) {
        let active = self.tabs.active();
        if is_internal_url(&active.url) {
            self.show_toast("Open a web page first to capture or scan QR.", ToastKind::Info);
            return;
        }
        let tab_id = active.id;
        if purpose == crate::capture::CapturePurpose::ScreenshotFullPage {
            self.show_toast("Capturing full page…", ToastKind::Info);
        }
        self.engine.capture_screenshot(tab_id, purpose);
    }

    fn handle_captured_png(&mut self, purpose: crate::capture::CapturePurpose, png_bytes: Vec<u8>) {
        let bgra_res = crate::capture::decode_png_bgra(&png_bytes);
        match purpose {
            crate::capture::CapturePurpose::ScreenshotVisible
            | crate::capture::CapturePurpose::ScreenshotFullPage => {
                let prefix = if purpose == crate::capture::CapturePurpose::ScreenshotFullPage {
                    "fullpage"
                } else {
                    "screenshot"
                };
                if let Ok((w, h, bgra)) = bgra_res {
                    let _ = crate::capture::copy_bgra_to_clipboard(self.hwnd, w, h, &bgra);
                }
                match crate::capture::save_screenshot_png(&self.config.effective_download_dir(), &png_bytes, prefix) {
                    Ok(path) => {
                        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("screenshot.png");
                        self.show_toast(&format!("Saved {name} & copied to clipboard"), ToastKind::Success);
                    }
                    Err(e) => self.show_toast(&format!("Screenshot save failed: {e}"), ToastKind::Error),
                }
            }
            crate::capture::CapturePurpose::ScreenshotRegion => {
                let (w, h, bgra) = match bgra_res {
                    Ok(v) => v,
                    Err(e) => {
                        self.show_toast(&format!("Screenshot decode failed: {e}"), ToastKind::Error);
                        return;
                    }
                };
                let mut tl = POINT { x: self.layout.content.left, y: self.layout.content.top };
                let mut br = POINT { x: self.layout.content.right, y: self.layout.content.bottom };
                unsafe {
                    let _ = ClientToScreen(self.hwnd, &mut tl);
                    let _ = ClientToScreen(self.hwnd, &mut br);
                }
                let screen_rc = RECT { left: tl.x, top: tl.y, right: br.x, bottom: br.y };
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                let res = crate::capture::open_region_select_overlay(
                    self.hwnd,
                    screen_rc,
                    w,
                    h,
                    bgra,
                    Box::new(move |cropped| {
                        if let Ok(mut q) = queue.lock() {
                            q.push_back(AsyncResult::RegionCropDone {
                                purpose: crate::capture::CapturePurpose::ScreenshotRegion,
                                cropped,
                            });
                        }
                        unsafe {
                            let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                        }
                    }),
                );
                if let Err(e) = res {
                    self.show_toast(&e, ToastKind::Error);
                }
            }
            crate::capture::CapturePurpose::QrScan => {
                let (w, h, bgra) = match bgra_res {
                    Ok(v) => v,
                    Err(e) => {
                        self.show_toast(&format!("QR scan decode failed: {e}"), ToastKind::Error);
                        return;
                    }
                };
                match crate::capture::decode_qr_from_bgra(w, h, &bgra) {
                    Ok(found) if !found.is_empty() => {
                        let content = found[0].clone();
                        copy_to_clipboard(self.hwnd, &content);
                        if content.starts_with("http://") || content.starts_with("https://") {
                            let ok = confirm_dialog(
                                self.hwnd,
                                "QR Code Detected",
                                &format!("Copied to clipboard:\n{content}\n\nOpen this URL in a new tab?"),
                                "Open URL",
                                "Close",
                                false,
                                self.theme,
                                self.win_dpi,
                            );
                            if ok {
                                self.open_new_tab(&content, self.tabs.active().is_private);
                            }
                        } else {
                            self.show_toast(&format!("QR copied: {content}"), ToastKind::Success);
                        }
                    }
                    Ok(_) => {
                        self.show_toast("No QR code found in the current view.", ToastKind::Info);
                    }
                    Err(e) => self.show_toast(&format!("QR scan failed: {e}"), ToastKind::Error),
                }
            }
        }
    }

    fn ensure_vpn_proxy_attached(&mut self) {
        if self.engine.vpn_proxy_port().is_some() {
            return;
        }
        let Some(port) = self.vpn.proxy_port() else {
            return;
        };
        let port_path = self.storage.webview_vpn_port_path();
        let _ = fs::create_dir_all(self.storage.webview_default_dir());
        let _ = fs::write(&port_path, port.to_string());
        self.engine.set_vpn_proxy_port(Some(port));
        if self.engine.is_env_initialized() {
            self.engine.reset_all_envs();
            let (tid, url, is_priv) = {
                let t = self.tabs.active();
                (t.id, t.url.clone(), t.is_private)
            };
            if !is_internal_url(&url) {
                self.engine.open_url(tid, &url, is_priv, self.layout.content, true);
            }
        }
    }

    fn sync_fast_dl_progress(&mut self) {
        if self.fast_dl_jobs.is_empty() {
            return;
        }
        for (id, job) in &self.fast_dl_jobs {
            let (state, received, total) = job.snapshot();
            let segs = job.segments_snapshot();
            if let Some(item) = self.downloads.items.iter().find(|d| d.id == *id) {
                let filename = item.filename.clone();
                let path = item.path.clone();
                let url = item.url.clone();
                self.downloads.add_or_update(*id, filename, path, url, received, total, state);
            }
            if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == *id) {
                item.segments = segs;
            }
        }
        self.sync_dl_pill_layout();
    }

    fn spawn_fast_dl(
        &mut self,
        dl_id: u64,
        url: String,
        target_path: std::path::PathBuf,
        filename: String,
        referer: Option<String>,
        cookies: Option<String>,
        proxy_port: Option<u16>,
        probe: crate::fast_dl::ProbeInfo,
        existing_meta: Option<crate::fast_dl::FastDlMeta>,
    ) {
        let initial_recv = existing_meta
            .as_ref()
            .map(|m| m.segments.iter().map(|s| s.downloaded).sum())
            .unwrap_or(0);
        let total = probe.total_bytes;
        let path_str = target_path.to_string_lossy().to_string();
        self.downloads.add_or_update(
            dl_id,
            filename.clone(),
            path_str,
            url.clone(),
            initial_recv.min(i64::MAX as u64) as i64,
            total.min(i64::MAX as u64) as i64,
            crate::downloads::DownloadState::InProgress,
        );
        let _ = self.downloads.save(&self.storage.downloads_path());
        if existing_meta.is_none() && (!self.panel_open || self.panel_tab != PanelTab::Downloads) {
            self.panel_open = true;
            self.panel_tab = PanelTab::Downloads;
            self.update_layout();
        }
        self.sync_dl_pill_layout();
        self.invalidate();

        let job = Arc::new(crate::fast_dl::FastDlJob::new(initial_recv, total));
        self.fast_dl_jobs.insert(dl_id, Arc::clone(&job));

        let req = crate::fast_dl::FastDlRequest {
            url: url.clone(),
            target_path: target_path.clone(),
            filename: filename.clone(),
            cookies,
            referer,
            user_agent: None,
            proxy_port,
            num_connections: (self.config.fast_dl_connections.clamp(1, 16)) as usize,
            speed_limit_kbps: self.config.fast_dl_speed_limit_kbps,
            probe,
            existing_meta,
        };
        let queue = Arc::clone(&self.async_queue);
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let outcome = crate::fast_dl::run_fast_download(req, job);
            if let Ok(mut q) = queue.lock() {
                q.push_back(AsyncResult::FastDlFinished {
                    id: dl_id,
                    filename,
                    url,
                    target_path,
                    outcome,
                });
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut _)),
                    WM_APP_ASYNC_RESULT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    fn sync_media_job_progress(&mut self) {
        if self.media_jobs.is_empty() {
            return;
        }
        for (id, job) in &self.media_jobs {
            let (state, received, total) = job.snapshot();
            if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == *id) {
                item.received_bytes = received.max(item.received_bytes);
                if total > 0 {
                    item.total_bytes = total;
                }
                match state {
                    crate::media::MEDIA_JOB_PAUSED => item.state = crate::downloads::DownloadState::Paused,
                    crate::media::MEDIA_JOB_RUN => item.state = crate::downloads::DownloadState::InProgress,
                    _ => {}
                }
            }
        }
    }

    fn apply_cue_banner(&self) {
        let wide: Vec<u16> = tr(self.lang, "search_placeholder").encode_utf16().chain(std::iter::once(0)).collect();
        let wide_start: Vec<u16> = tr(self.lang, "start_search_placeholder").encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            SendMessageW(self.edit_hwnd, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(wide.as_ptr() as isize)));
            SendMessageW(self.start_edit_hwnd, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(wide_start.as_ptr() as isize)));
        }
    }

    fn rebuild_dpi_assets(&mut self) {
        let eff = self.effective_dpi();
        self.assets.rebuild_fonts(eff);
        unsafe {
            SendMessageW(self.edit_hwnd, WM_SETFONT, Some(WPARAM(self.assets.font_ui.0 as usize)), Some(LPARAM(1)));
            SendMessageW(self.start_edit_hwnd, WM_SETFONT, Some(WPARAM(self.assets.font_ui.0 as usize)), Some(LPARAM(1)));
        }
        self.update_layout();
        self.invalidate();
    }

    fn pinned_ext_indices(&self) -> Vec<usize> {
        self.extensions
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.enabled && e.pinned)
            .map(|(i, _)| i)
            .collect()
    }

    fn reload_extension_icons(&mut self) {
        self.ext_icons.clear();
        for ext in &self.extensions.items {
            if !ext.icon_path.is_empty() {
                if let Some(img) = GdiImage::from_file(Path::new(&ext.icon_path)) {
                    self.ext_icons.insert(ext.id.clone(), img);
                }
            }
        }
    }

    fn trigger_reload_feedback(&mut self) {
        self.reload_kick = 1.0;
        if !self.load_timer_active {
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_LOAD_ANIM, 33, None);
            }
            self.load_timer_active = true;
        }
        self.invalidate();
    }

    fn start_loading_anim(&mut self) {
        self.load_progress = 0.14;
        self.load_fade = 1.0;
        if !self.load_timer_active {
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_LOAD_ANIM, 33, None);
            }
            self.load_timer_active = true;
        }
    }

    fn tick_loading_anim(&mut self) {
        let any_loading = self.tabs.tabs().iter().any(|t| t.is_loading);
        let active_loading = self.tabs.active().is_loading;
        let phase_step = if self.config.reduced_motion { 4.0 } else { 14.0 };
        self.load_phase = (self.load_phase + phase_step) % 360.0;

        if self.reload_kick > 0.001 {
            let kick_step = if self.config.reduced_motion { 0.22 } else { 0.085 };
            self.reload_kick = (self.reload_kick - kick_step).max(0.0);
        }

        if active_loading {
            self.load_fade = 1.0;
            let remain = (0.88 - self.load_progress).max(0.0);
            self.load_progress = (self.load_progress + remain * 0.065 + 0.004).min(0.90);
        } else if self.load_fade > 0.01 {
            self.load_progress = (self.load_progress + (1.0 - self.load_progress) * 0.35 + 0.04).min(1.0);
            if self.load_progress >= 0.99 {
                self.load_fade = (self.load_fade - 0.10).max(0.0);
            }
        }

        if !any_loading && self.load_fade <= 0.01 && self.reload_kick <= 0.001 {
            self.load_fade = 0.0;
            self.load_progress = 0.0;
            self.reload_kick = 0.0;
            if self.load_timer_active {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), TIMER_LOAD_ANIM);
                }
                self.load_timer_active = false;
            }
        }
        self.invalidate();
    }

    fn close_extension_popup(&mut self) {
        self.engine.close_extension_popup();
        if let Some(idx) = self.ext_popup_ext_idx.take() {
            self.ext_popup_last_closed = Some((idx, std::time::Instant::now()));
        }
        self.ext_popup_pending_path = None;
        if let Some(ph) = self.ext_popup_hwnd.take() {
            unsafe {
                let _ = DestroyWindow(ph);
            }
        }
    }

    fn open_extension_popup_for(&mut self, index: usize, anchor_client_rc: RECT) {
        if self.ext_popup_ext_idx == Some(index) && self.ext_popup_hwnd.is_some() {
            self.close_extension_popup();
            return;
        }
        if let Some((last_idx, when)) = self.ext_popup_last_closed.take() {
            if last_idx == index && when.elapsed().as_millis() < 250 {
                return;
            }
        }
        self.close_extension_popup();

        let Some(ext) = self.extensions.items.get(index).cloned() else {
            return;
        };
        if !ext.enabled {
            self.show_toast(&format!("Enable '{}' first.", ext.name), ToastKind::Warning);
            return;
        }
        let page = if !ext.popup_page.is_empty() {
            ext.popup_page.as_str()
        } else {
            ext.options_page.as_str()
        };
        if page.is_empty() {
            self.show_toast(&format!("'{}' does not declare a popup page.", ext.name), ToastKind::Info);
            return;
        }
        let rid = if !ext.runtime_id.is_empty() {
            ext.runtime_id.clone()
        } else if ext.id.len() == 32 && ext.id.bytes().all(|b| (b'a'..=b'p').contains(&b.to_ascii_lowercase())) {
            ext.id.to_ascii_lowercase()
        } else {
            String::new()
        };

        let mut pt = POINT {
            x: anchor_client_rc.right,
            y: anchor_client_rc.bottom + scale(4, self.effective_dpi()),
        };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut pt);
        }
        self.ext_popup_anchor_screen = (pt.x, pt.y);

        let w = scale(380, self.win_dpi);
        let h = scale(540, self.win_dpi);
        let Some(ph) = create_extension_popup_window(
            self.hwnd,
            pt.x,
            pt.y,
            w,
            h,
            self.theme.window_bg,
            self.theme.border,
        ) else {
            self.show_toast("Could not open extension popup window.", ToastKind::Error);
            return;
        };
        self.ext_popup_hwnd = Some(ph);
        self.ext_popup_ext_idx = Some(index);
        self.hover = HitTarget::None;
        self.invalidate();

        let inner = RECT {
            left: 1,
            top: 1,
            right: (w - 1).max(2),
            bottom: (h - 1).max(2),
        };
        if !rid.is_empty() {
            let url = format!("chrome-extension://{rid}/{page}");
            self.engine.open_extension_popup(ph, &url, inner);
        } else {
            self.ext_popup_pending_path = Some((ext.path.clone(), page.to_string()));
            self.engine.load_extension_now(&ext.path);
            self.engine.open_extension_popup(ph, "", inner);
        }
    }

    fn open_extension_page(&mut self, index: usize, prefer_options: bool) {
        if !prefer_options {
            let anchor = self
                .layout
                .pinned_extensions
                .iter()
                .find(|(i, _)| *i == index)
                .map(|(_, rc)| *rc)
                .unwrap_or(self.layout.extensions_btn);
            self.open_extension_popup_for(index, anchor);
            return;
        }
        let Some(ext) = self.extensions.items.get(index).cloned() else {
            return;
        };
        if !ext.enabled {
            self.show_toast(&format!("Enable '{}' first.", ext.name), ToastKind::Warning);
            return;
        }
        if ext.options_page.is_empty() {
            if !ext.popup_page.is_empty() {
                self.open_extension_popup_for(index, self.layout.extensions_btn);
            } else {
                self.show_toast(&format!("'{}' does not declare a settings page.", ext.name), ToastKind::Info);
            }
            return;
        }
        let rid = if !ext.runtime_id.is_empty() {
            ext.runtime_id.clone()
        } else if ext.id.len() == 32 && ext.id.bytes().all(|b| (b'a'..=b'p').contains(&b.to_ascii_lowercase())) {
            ext.id.to_ascii_lowercase()
        } else {
            String::new()
        };
        if rid.is_empty() {
            self.engine.load_extension_now(&ext.path);
            self.show_toast("Open any webpage once so WebView2 initializes this extension.", ToastKind::Info);
            return;
        }
        let url = format!("chrome-extension://{rid}/{}", ext.options_page);
        if let Some(existing_idx) = self.tabs.tabs().iter().position(|t| t.url.eq_ignore_ascii_case(&url)) {
            self.activate_tab_at(existing_idx);
        } else {
            self.open_new_tab(&url, false);
        }
    }

    fn remove_extension_safe(&mut self, index: usize) {
        if self.extensions.items.get(index).map(|e| e.builtin).unwrap_or(false) {
            return;
        }
        if let Some(ext) = self.extensions.remove(index) {
            self.engine.remove_extension_live(&ext.path);
            // Jangan pernah menghapus folder unpacked eksternal milik pengguna!
            if !ext.is_unpacked && Path::new(&ext.path).starts_with(self.storage.extensions_dir()) {
                let _ = fs::remove_dir_all(Path::new(&ext.path));
            }
            let _ = self.extensions.save(&self.storage.extensions_manifest_path());
            self.reload_extension_icons();
            self.update_layout();
            self.show_toast(&format!("Removed extension: {}", ext.name), ToastKind::Info);
        }
    }

    fn sync_dl_pill_layout(&mut self) {
        let mode = self.downloads.toolbar_summary().pill_mode();
        if mode != self.last_dl_pill_mode {
            self.last_dl_pill_mode = mode;
            self.update_layout();
        }
    }

    fn update_layout(&mut self) {
        let mut rc = RECT::default();
        unsafe { let _ = GetClientRect(self.hwnd, &mut rc); }
        let eff_dpi = self.effective_dpi();
        let pinned_ext = self.pinned_ext_indices();
        let dl_pill_mode = self.downloads.toolbar_summary().pill_mode();
        self.last_dl_pill_mode = dl_pill_mode;
        let vpn_show_traffic = self.vpn.status().is_connected();
        self.layout = LayoutRects::compute(
            (rc.right - rc.left).max(0),
            (rc.bottom - rc.top).max(0),
            eff_dpi,
            self.assets.edit_height,
            self.assets.font_badge,
            &self.tabs,
            &self.bookmarks,
            &pinned_ext,
            &self.config,
            self.panel_open,
            self.vtab_scroll,
            self.vtab_hovered,
            self.fullscreen,
            self.webapp.is_some(),
            dl_pill_mode,
            vpn_show_traffic,
        );
        self.vtab_max_scroll = self.layout.vtab_max_scroll;
        if self.vtab_scroll > self.vtab_max_scroll { self.vtab_scroll = self.vtab_max_scroll; }
        unsafe {
            let show_edit = self.welcome_tour.is_none() && !self.fullscreen && !self.layout.webapp_mode && self.layout.header_bar.bottom > 0;
            let _ = ShowWindow(self.edit_hwnd, if show_edit { SW_SHOWNOACTIVATE } else { windows::Win32::UI::WindowsAndMessaging::SW_HIDE });
            let _ = SetWindowPos(self.edit_hwnd, None, self.layout.edit.left, self.layout.edit.top, (self.layout.edit.right - self.layout.edit.left).max(20), (self.layout.edit.bottom - self.layout.edit.top).max(16), SWP_NOZORDER | SWP_NOACTIVATE);

            let show_start_edit = self.welcome_tour.is_none()
                && !self.layout.webapp_mode
                && is_newtab_url(&self.tabs.active().url)
                && self.layout.start_search_edit.right > self.layout.start_search_edit.left;
            let _ = ShowWindow(self.start_edit_hwnd, if show_start_edit { SW_SHOWNOACTIVATE } else { windows::Win32::UI::WindowsAndMessaging::SW_HIDE });
            if show_start_edit {
                let _ = SetWindowPos(
                    self.start_edit_hwnd,
                    None,
                    self.layout.start_search_edit.left,
                    self.layout.start_search_edit.top,
                    (self.layout.start_search_edit.right - self.layout.start_search_edit.left).max(20),
                    (self.layout.start_search_edit.bottom - self.layout.start_search_edit.top).max(16),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        self.sync_start_edit_brush();
        let active = self.tabs.active();
        if self.welcome_tour.is_some() || is_internal_url(&active.url) {
            self.engine.hide_all();
        } else {
            self.engine.resize_active(active.id, self.layout.content);
        }
    }

    fn sync_omnibox_text_force(&mut self) {
        let url = &self.tabs.active().url;
        let display = if is_newtab_url(url) { "" } else { url.as_str() };
        unsafe { let _ = SetWindowTextW(self.edit_hwnd, &HSTRING::from(display)); }
    }

    fn sync_omnibox_text(&mut self) {
        if self.edit_focused { return; }
        self.sync_omnibox_text_force();
    }

    fn update_window_title(&self) {
        if let Some(ref wa) = self.webapp {
            unsafe { let _ = SetWindowTextW(self.hwnd, &HSTRING::from(&wa.title)); }
            return;
        }
        let tab = self.tabs.active();
        let prof_suffix = if self.storage.profile_id != crate::profiles::DEFAULT_PROFILE_ID {
            format!(" ({})", self.profiles.display_name(&self.storage.profile_id))
        } else {
            String::new()
        };
        let priv_suffix = if self.is_private_window {
            format!(" — {}", tr(self.lang, "private_window"))
        } else {
            String::new()
        };
        let title = if is_newtab_url(&tab.url) {
            if self.is_private_window {
                format!("{} — KryonWeb{prof_suffix}", tr(self.lang, "private_window"))
            } else if tab.is_private {
                format!("{} — KryonWeb{prof_suffix}", tr(self.lang, "ember_tab"))
            } else {
                format!("KryonWeb{prof_suffix}")
            }
        } else if is_settings_url(&tab.url) {
            format!("{} — KryonWeb{prof_suffix}{priv_suffix}", tr(self.lang, "settings"))
        } else if is_extensions_url(&tab.url) {
            format!("{} — KryonWeb{prof_suffix}{priv_suffix}", tr(self.lang, "extensions"))
        } else {
            format!("{} — KryonWeb{prof_suffix}{priv_suffix}", tab.display_title())
        };
        unsafe { let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title)); }
    }

    fn invalidate(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }

    fn read_edit_text(target: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(target);
            if len <= 0 { return String::new(); }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(target, &mut buf);
            String::from_utf16_lossy(&buf[..copied as usize])
        }
    }

    fn read_omnibox_text(&self) -> String {
        Self::read_edit_text(self.edit_hwnd)
    }

    fn focus_omnibox(&self) {
        unsafe {
            let _ = SetFocus(Some(self.edit_hwnd));
            SendMessageW(self.edit_hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1isize)));
        }
    }

    fn focus_start_search(&self) {
        unsafe {
            let _ = SetFocus(Some(self.start_edit_hwnd));
            SendMessageW(self.start_edit_hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1isize)));
        }
    }

    fn start_search_colors(&self) -> (theme::Rgb, theme::Rgb) {
        let light_blank = self.config.wallpaper_id.eq_ignore_ascii_case("blank") && !self.theme.is_dark;
        if light_blank {
            (theme::Rgb::new(0xFF, 0xFF, 0xFF), self.theme.text_primary)
        } else {
            (theme::Rgb::new(0x1E, 0x18, 0x2B), theme::Rgb::new(0xF3, 0xF1, 0xF8))
        }
    }

    fn sync_start_edit_brush(&mut self) {
        let (bg, _) = self.start_search_colors();
        if bg != self.start_edit_bg {
            if !self.start_edit_brush.is_invalid() {
                unsafe { let _ = DeleteObject(HGDIOBJ(self.start_edit_brush.0)); }
            }
            self.start_edit_bg = bg;
            self.start_edit_brush = unsafe { CreateSolidBrush(COLORREF(bg.colorref())) };
            unsafe { let _ = InvalidateRect(Some(self.start_edit_hwnd), None, true); }
        }
    }

    fn open_edit_context_menu(&mut self, is_start_search: bool, screen_x: i32, screen_y: i32) {
        self.hide_overlays();
        let target = if is_start_search { self.start_edit_hwnd } else { self.edit_hwnd };
        let (mut sel_start, mut sel_end) = (0u32, 0u32);
        let (can_undo, has_text) = unsafe {
            let _ = SetFocus(Some(target));
            SendMessageW(
                target,
                EM_GETSEL,
                Some(WPARAM(&mut sel_start as *mut u32 as usize)),
                Some(LPARAM(&mut sel_end as *mut u32 as isize)),
            );
            let cu = SendMessageW(target, EM_CANUNDO, Some(WPARAM(0)), Some(LPARAM(0))).0 != 0;
            let len = GetWindowTextLengthW(target);
            (cu, len > 0)
        };
        let has_selection = sel_end > sel_start;
        let has_clipboard = has_clipboard_text();
        show_popup(
            self.hwnd,
            screen_x,
            screen_y,
            false,
            false,
            PopupKind::EditContext {
                is_start_search,
                can_undo,
                has_selection,
                has_text,
                has_clipboard,
            },
            self.effective_dpi(),
            self.theme,
            self.lang,
            &self.config,
            &self.extensions,
            self.zoom_pct,
            self.engine.memory_usage_mb().1.round() as u32,
            Rc::clone(&self.popup_result),
        );
    }

    fn refresh_theme(&mut self) {
        self.theme = theme::resolved_theme(&self.config.theme_id, &self.config.color_mode);
        if !self.omnibox_brush.is_invalid() {
            unsafe { let _ = DeleteObject(HGDIOBJ(self.omnibox_brush.0)); }
        }
        self.omnibox_brush = unsafe { CreateSolidBrush(COLORREF(self.theme.omnibox_bg.colorref())) };
        self.sync_start_edit_brush();
        self.engine.set_bg_color(self.theme.window_bg.0, self.theme.window_bg.1, self.theme.window_bg.2);
        self.engine.set_preferred_dark(self.theme.is_dark);
        self.apply_dwm_chrome();
        crate::devtools::apply_devtools_window_theme(self.theme.is_dark);
        unsafe {
            let _ = InvalidateRect(Some(self.edit_hwnd), None, true);
            let _ = InvalidateRect(Some(self.start_edit_hwnd), None, true);
        }
        self.invalidate();
    }

    fn open_panel(&mut self, tab: PanelTab) {
        if self.panel_open && self.panel_tab == tab {
            self.panel_open = false;
        } else {
            self.panel_open = true;
            if self.panel_tab != tab { self.panel_scroll = 0; }
            self.panel_tab = tab;
        }
        self.panel_hover_idx = None;
        self.update_layout();
        self.invalidate();
    }

    fn open_internal_tab(&mut self, url: &str) {
        if is_settings_url(url) {
            self.settings_section = SettingsSection::from_url(url);
            self.profiles = crate::profiles::ProfileStore::load(&self.storage.base_root);
            self.refresh_default_browser_status();
        }
        // Reuse existing Settings / Extensions tab if already open
        if is_settings_url(url) {
            if let Some(idx) = self.tabs.tabs().iter().position(|t| is_settings_url(&t.url)) {
                self.tabs.activate(idx);
                self.page_scroll = 0;
                self.update_layout();
                self.sync_active_webview_visibility();
                self.sync_omnibox_text_force();
                self.update_window_title();
                self.invalidate();
                return;
            }
        }
        if is_extensions_url(url) {
            if let Some(idx) = self.tabs.tabs().iter().position(|t| is_extensions_url(&t.url)) {
                self.tabs.activate(idx);
                self.page_scroll = 0;
                self.update_layout();
                self.sync_active_webview_visibility();
                self.sync_omnibox_text_force();
                self.update_window_title();
                self.invalidate();
                return;
            }
        }
        self.open_new_tab(url, false);
    }

    fn navigate_active(&mut self, raw_input: &str) {
        if self.welcome_tour.is_some() {
            self.close_welcome_tour(true);
        }
        let resolved = resolve_address_input(raw_input, &self.config.search_engine);
        if is_settings_url(&resolved) {
            self.settings_section = SettingsSection::from_url(&resolved);
            self.profiles = crate::profiles::ProfileStore::load(&self.storage.base_root);
            self.refresh_default_browser_status();
            self.page_scroll = 0;
        }
        let tab_id = self.tabs.active().id;
        let is_private = self.tabs.active().is_private;
        {
            let tab = self.tabs.active_mut();
            tab.url = resolved.clone();
            if is_newtab_url(&resolved) {
                tab.title = tr(self.lang, if is_private { "ember_tab" } else { "new_tab" }).into();
                tab.is_loading = false;
            } else if is_settings_url(&resolved) {
                tab.title = tr(self.lang, "settings").into();
                tab.is_loading = false;
            } else if is_extensions_url(&resolved) {
                tab.title = tr(self.lang, "extensions").into();
                tab.is_loading = false;
            } else {
                tab.is_loading = true;
            }
            tab.blocked_count = 0;
        }
        if self.config.bookmarks_bar_newtab_only {
            self.update_layout();
        }
        if is_internal_url(&resolved) {
            self.tab_favicons.remove(&tab_id);
            self.tab_favicon_pngs.remove(&tab_id);
            self.tab_previews.remove(&tab_id);
            self.engine.hide_all();
        } else {
            self.tab_favicons.remove(&tab_id);
            self.tab_favicon_pngs.remove(&tab_id);
            self.tab_previews.remove(&tab_id);
            self.start_loading_anim();
            self.engine.open_url(tab_id, &resolved, is_private, self.layout.content, true);
            self.engine.focus(tab_id);
        }
        unsafe { let _ = SetWindowTextW(self.start_edit_hwnd, w!("")); }
        self.update_layout();
        self.sync_omnibox_text_force();
        self.update_window_title();
        self.invalidate();
    }

    fn open_url_in_main_browser(&self, url: &str) {
        if crate::instance::try_forward_url_to_existing(&self.storage.root, url) {
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = std::process::Command::new(exe);
            if self.storage.profile_id != crate::profiles::DEFAULT_PROFILE_ID {
                if let Some(clean) = crate::profiles::sanitize_profile_id(&self.storage.profile_id) {
                    cmd.arg(format!("--profile={clean}"));
                }
            }
            if !url.is_empty() && !is_newtab_url(url) {
                cmd.arg(url);
            }
            let _ = cmd.spawn();
        }
    }

    fn open_new_tab(&mut self, url: &str, is_private: bool) {
        let is_private = is_private || self.is_private_window;
        if self.webapp.is_some() {
            self.open_url_in_main_browser(url);
            return;
        }
        if self.welcome_tour.is_some() {
            self.close_welcome_tour(true);
        }
        let id = self.tabs.new_tab(url.to_string(), is_private);
        if is_settings_url(url) {
            self.tabs.active_mut().title = tr(self.lang, "settings").into();
            self.settings_section = SettingsSection::from_url(url);
            self.refresh_default_browser_status();
            self.page_scroll = 0;
        } else if is_extensions_url(url) {
            self.tabs.active_mut().title = tr(self.lang, "extensions").into();
            self.page_scroll = 0;
        } else if is_newtab_url(url) {
            self.tabs.active_mut().title = tr(self.lang, if is_private { "ember_tab" } else { "new_tab" }).into();
            unsafe { let _ = SetWindowTextW(self.start_edit_hwnd, w!("")); }
        }
        self.zoom_pct = self.tabs.active().zoom_pct;
        self.update_layout();
        self.sync_omnibox_text_force();
        if is_internal_url(url) {
            self.engine.hide_all();
            if is_newtab_url(url) { self.focus_start_search(); }
        } else {
            self.tabs.active_mut().is_loading = true;
            self.start_loading_anim();
            self.engine.open_url(id, url, is_private, self.layout.content, true);
        }
        self.update_window_title();
        self.invalidate();
    }

    fn cleanup_tab_caches(&mut self, tab_id: u64) {
        self.tab_favicons.remove(&tab_id);
        self.tab_favicon_pngs.remove(&tab_id);
        self.tab_previews.remove(&tab_id);
        self.tab_media.remove(&tab_id);
        self.engine.close_tab(tab_id);
    }

    fn close_tab_at(&mut self, index: usize) {
        if let Some(removed_id) = self.tabs.close_tab(index) {
            self.cleanup_tab_caches(removed_id);
            self.zoom_pct = self.tabs.active().zoom_pct;
            self.update_layout();
            self.sync_active_webview_visibility();
            self.sync_omnibox_text_force();
            self.update_window_title();
            self.invalidate();
        }
    }

    fn activate_tab_at(&mut self, index: usize) {
        if self.welcome_tour.is_some() {
            self.close_welcome_tour(true);
        }
        if index != self.tabs.active_index() {
            let (old_id, old_internal) = {
                let t = self.tabs.active();
                (t.id, is_internal_url(&t.url))
            };
            if !old_internal && self.engine.has_controller(old_id) {
                self.engine.capture_tab_preview(old_id);
            }
        }
        if self.tabs.activate(index) {
            self.capturing_shortcut = None;
            self.page_scroll = 0;
            self.page_hover_idx = None;
            self.zoom_pct = self.tabs.active().zoom_pct;
            if is_settings_url(&self.tabs.active().url) {
                self.refresh_default_browser_status();
            }
            self.update_layout();
            self.sync_active_webview_visibility();
            self.sync_omnibox_text_force();
            self.update_window_title();
            self.invalidate();
        }
    }

    fn protected_tab_ids(&self) -> Vec<u64> {
        self.tabs
            .tabs()
            .iter()
            .filter(|t| t.is_playing_audio || self.config.is_never_sleep_url(&t.url))
            .map(|t| t.id)
            .collect()
    }

    fn douse_other_tabs_now(&mut self) -> usize {
        let active_id = self.tabs.active().id;
        let protected = self.protected_tab_ids();
        let n = self.engine.douse_other_tabs(active_id, &protected);
        self.tabs.mark_sleeping_except(active_id, &protected);
        n
    }

    fn focus_active_webview_if_ready(&self) {
        if self.welcome_tour.is_none()
            && !self.edit_focused
            && !self.start_edit_focused
            && !self.panel_open
            && !is_internal_url(&self.tabs.active().url)
        {
            self.engine.focus(self.tabs.active().id);
        }
    }

    fn sync_active_webview_visibility(&mut self) {
        let active_url = self.tabs.active().url.clone();
        let on_start = is_newtab_url(&active_url) || self.welcome_tour.is_some();
        let on_appearance = (is_settings_url(&active_url) && self.settings_section == SettingsSection::Appearance)
            || self.welcome_tour.is_some();
        crate::wallpaper::trim_caches(on_start, on_appearance);
        if self.welcome_tour.is_some() || is_internal_url(&active_url) {
            self.engine.hide_all();
        } else if self.engine.has_controller(self.tabs.active().id) {
            self.engine.show_only(self.tabs.active().id, self.layout.content);
            self.focus_active_webview_if_ready();
        } else {
            let active = self.tabs.active();
            let (id, url, pm) = (active.id, active.url.clone(), active.is_private);
            self.engine.open_url(id, &url, pm, self.layout.content, true);
        }
    }

    fn toggle_fullscreen(&mut self) {
        unsafe {
            if !self.fullscreen {
                let mut wp = WINDOWPLACEMENT { length: mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut wp);
                self.saved_placement = Some(wp);
                self.fullscreen = true;
                let _ = ShowWindow(self.hwnd, SW_MAXIMIZE);
            } else {
                self.fullscreen = false;
                if let Some(wp) = self.saved_placement.take() {
                    let _ = SetWindowPlacement(self.hwnd, &wp);
                } else {
                    let _ = ShowWindow(self.hwnd, SW_RESTORE);
                }
            }
        }
        self.update_layout();
        self.invalidate();
    }

    fn update_hover_tooltip(&mut self) {
        if self.ext_popup_hwnd.is_some() || self.hover == HitTarget::None {
            if let Some(ref mut tt) = self.tooltip_wnd { tt.hide(); }
            return;
        }
        let Some((text, anchor, place_right)) = tooltip_for_hover(&self.layout, &self.tabs, &self.bookmarks, &self.extensions, self.account.as_ref(), self.lang, self.hover) else {
            if let Some(ref mut tt) = self.tooltip_wnd { tt.hide(); }
            return;
        };
        let eff_dpi = self.effective_dpi();
        let mut pt = if place_right {
            POINT { x: anchor.right + scale(10, eff_dpi), y: (anchor.top + anchor.bottom - scale(26, eff_dpi)) / 2 }
        } else {
            let est_w = ((text.chars().count() as i32) * scale(6, eff_dpi) + scale(24, eff_dpi)).clamp(scale(64, eff_dpi), scale(300, eff_dpi));
            POINT { x: (anchor.left + anchor.right - est_w) / 2, y: anchor.bottom + scale(6, eff_dpi) }
        };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut pt); }
        if let Some(ref mut tt) = self.tooltip_wnd {
            tt.show(&text, pt.x, pt.y, eff_dpi, self.theme);
        }
    }

    fn hide_overlays(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_TAB_PREVIEW);
            let _ = KillTimer(Some(self.hwnd), TIMER_OMNI_SUGGEST);
        }
        self.preview_pending_tab = None;
        if let Some(ref mut tt) = self.tooltip_wnd { tt.hide(); }
        if let Some(ref mut pw) = self.tab_preview_wnd { pw.hide(); }
        if let Some(ref mut od) = self.omni_dropdown { od.hide(); }
    }

    fn show_tab_preview_for(&mut self, idx: usize) {
        let Some(tab) = self.tabs.tabs().get(idx) else {
            if let Some(ref mut pw) = self.tab_preview_wnd { pw.hide(); }
            return;
        };
        let Some(tab_rc) = self.layout.tabs.iter().find(|t| t.tab_index == idx) else {
            if let Some(ref mut pw) = self.tab_preview_wnd { pw.hide(); }
            return;
        };
        let tab_id = tab.id;
        let title = tab.display_title().to_string();
        let subtitle = if is_newtab_url(&tab.url) {
            tr(self.lang, "new_tab").to_string()
        } else if is_settings_url(&tab.url) {
            format!("KryonWeb {}", tr(self.lang, "settings"))
        } else if is_extensions_url(&tab.url) {
            format!("KryonWeb {}", tr(self.lang, "extensions"))
        } else if let Some(host) = crate::blocker::extract_host(&tab.url) {
            host.strip_prefix("www.").unwrap_or(host).to_string()
        } else {
            tab.url.clone()
        };
        let is_sleeping = tab.is_sleeping;
        let thumb = self.tab_previews.get(&tab_id).cloned();
        let eff_dpi = self.effective_dpi();
        let mut pt = if self.layout.vertical_tabs {
            POINT {
                x: self.layout.vtab_sidebar.right + scale(6, eff_dpi),
                y: tab_rc.bounds.top - scale(6, eff_dpi),
            }
        } else {
            POINT {
                x: tab_rc.bounds.left,
                y: tab_rc.bounds.bottom + scale(6, eff_dpi),
            }
        };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut pt); }
        if let Some(ref mut pw) = self.tab_preview_wnd {
            pw.show(tab_id, &title, &subtitle, is_sleeping, thumb, pt.x, pt.y, eff_dpi, self.theme, self.lang);
        }
    }

    fn update_tab_hover_preview(&mut self) {
        let hovered_tab = if self.ext_popup_hwnd.is_some() {
            None
        } else {
            match self.hover {
                HitTarget::Tab(idx) | HitTarget::TabClose(idx) | HitTarget::TabMute(idx) => Some(idx),
                _ => None,
            }
        };
        if let Some(idx) = hovered_tab {
            if let Some(tab) = self.tabs.tabs().get(idx) {
                if idx == self.tabs.active_index()
                    && !is_internal_url(&tab.url)
                    && !self.tab_previews.contains_key(&tab.id)
                    && self.engine.has_controller(tab.id)
                {
                    self.engine.capture_tab_preview(tab.id);
                }
            }
            let already_visible = self.tab_preview_wnd.as_ref().map(|p| p.is_visible()).unwrap_or(false);
            if already_visible {
                self.preview_pending_tab = None;
                unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_TAB_PREVIEW); }
                self.show_tab_preview_for(idx);
            } else if self.preview_pending_tab != Some(idx) {
                self.preview_pending_tab = Some(idx);
                unsafe { let _ = SetTimer(Some(self.hwnd), TIMER_TAB_PREVIEW, 200, None); }
            }
        } else {
            if self.preview_pending_tab.take().is_some() {
                unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_TAB_PREVIEW); }
            }
            if let Some(ref mut pw) = self.tab_preview_wnd { pw.hide(); }
        }
    }

    fn start_install_store_extension(&mut self, ext_id: String, source_tab_id: Option<u64>) {
        if let Ok(ext_dir) = self.storage.ensure_extensions_dir() {
            self.ext_busy = true;
            let ver = self.webview_version.clone();
            let queue = Arc::clone(&self.async_queue);
            let hwnd_raw = self.hwnd.0 as isize;
            let eid_clone = ext_id.clone();
            self.show_toast("Downloading extension from Chrome Web Store...", ToastKind::Info);
            std::thread::spawn(move || {
                let res = download_and_install_crx_with_ver(&eid_clone, &ext_dir, &ver);
                if let Ok(mut q) = queue.lock() {
                    q.push_back(AsyncResult::ExtensionInstalled {
                        source_tab_id,
                        ext_id: Some(eid_clone),
                        result: res,
                    });
                }
                unsafe {
                    let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                }
            });
        }
    }

    fn all_bookmarks_snapshot(&self) -> Vec<(String, String, String)> {
        self.bookmarks
            .items
            .iter()
            .map(|b| (b.folder.clone(), b.title.clone(), b.url.clone()))
            .collect()
    }

    fn find_inline_autofill(&self, typed: &str) -> Option<(String, OmniSuggestion)> {
        let trimmed = typed.trim();
        if trimmed.is_empty() || trimmed.contains(' ') {
            return None;
        }
        let host_of = |u: &str| crate::blocker::extract_host(u).unwrap_or("").to_string();
        for bm in &self.bookmarks.items {
            if let Some(completed) = match_host_prefix(trimmed, &bm.url) {
                return Some((
                    completed,
                    OmniSuggestion {
                        kind: OmniItemKind::Bookmark,
                        title: bm.title.clone(),
                        url: bm.url.clone(),
                        host: host_of(&bm.url),
                    },
                ));
            }
        }
        for h in &self.history.items {
            if let Some(completed) = match_host_prefix(trimmed, &h.url) {
                return Some((
                    completed,
                    OmniSuggestion {
                        kind: OmniItemKind::History,
                        title: h.title.clone(),
                        url: h.url.clone(),
                        host: host_of(&h.url),
                    },
                ));
            }
        }
        None
    }

    fn refresh_omni_suggestions(&mut self, allow_autofill: bool) {
        if self.omni_updating_text {
            return;
        }
        if !self.edit_focused || !self.config.autocomplete_address || self.webapp.is_some() {
            unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_OMNI_SUGGEST); }
            if let Some(ref mut od) = self.omni_dropdown { od.hide(); }
            return;
        }
        let raw_edit = self.read_omnibox_text();
        let typed = if allow_autofill {
            self.omni_typed_query = raw_edit.clone();
            raw_edit
        } else {
            self.omni_typed_query.clone()
        };
        let q = typed.trim().to_ascii_lowercase();
        let mut items: Vec<OmniSuggestion> = Vec::new();
        let mut seen_urls: HashSet<String> = HashSet::new();
        let mut initial_selected: Option<usize> = None;
        let host_of = |u: &str| crate::blocker::extract_host(u).unwrap_or("").to_string();

        // 0. Firefox-style inline URL autofill when cursor is at the end
        if allow_autofill && !q.is_empty() && !EDIT_SUPPRESS_AUTOFILL.with(|c| c.get()) {
            let mut sel_start: u32 = 0;
            let mut sel_end: u32 = 0;
            unsafe {
                SendMessageW(
                    self.edit_hwnd,
                    EM_GETSEL,
                    Some(WPARAM(&mut sel_start as *mut u32 as usize)),
                    Some(LPARAM(&mut sel_end as *mut u32 as isize)),
                );
            }
            let typed_u16_len = typed.encode_utf16().count() as u32;
            if sel_start == sel_end && sel_end == typed_u16_len {
                if let Some((completed, top_item)) = self.find_inline_autofill(&typed) {
                    let comp_u16_len = completed.encode_utf16().count() as u32;
                    self.omni_updating_text = true;
                    unsafe {
                        let _ = SetWindowTextW(self.edit_hwnd, &HSTRING::from(&completed));
                        SendMessageW(
                            self.edit_hwnd,
                            EM_SETSEL,
                            Some(WPARAM(typed_u16_len as usize)),
                            Some(LPARAM(comp_u16_len as isize)),
                        );
                    }
                    self.omni_updating_text = false;
                    seen_urls.insert(top_item.url.to_ascii_lowercase());
                    items.push(top_item);
                    initial_selected = Some(0);
                }
            }
        } else if !allow_autofill && !q.is_empty() {
            if let Some((_, top_item)) = self.find_inline_autofill(&typed) {
                seen_urls.insert(top_item.url.to_ascii_lowercase());
                items.push(top_item);
                initial_selected = Some(0);
            }
        }

        // 1. Open tabs (Switch to Tab)
        if !q.is_empty() {
            let active_idx = self.tabs.active_index();
            for (idx, t) in self.tabs.tabs().iter().enumerate() {
                if idx == active_idx || is_internal_url(&t.url) { continue; }
                let tl = t.display_title().to_ascii_lowercase();
                let ul = t.url.to_ascii_lowercase();
                if tl.contains(&q) || ul.contains(&q) {
                    if seen_urls.insert(ul) {
                        items.push(OmniSuggestion {
                            kind: OmniItemKind::SwitchTab(idx),
                            title: t.display_title().to_string(),
                            url: t.url.clone(),
                            host: host_of(&t.url),
                        });
                    }
                    if items.len() >= 3 { break; }
                }
            }
        }

        // 2. Bookmarks
        for bm in &self.bookmarks.items {
            if items.len() >= 4 { break; }
            let matches = q.is_empty()
                || bm.title.to_ascii_lowercase().contains(&q)
                || bm.url.to_ascii_lowercase().contains(&q);
            if matches && seen_urls.insert(bm.url.to_ascii_lowercase()) {
                items.push(OmniSuggestion {
                    kind: OmniItemKind::Bookmark,
                    title: bm.title.clone(),
                    url: bm.url.clone(),
                    host: host_of(&bm.url),
                });
            }
            if q.is_empty() && items.len() >= 3 { break; }
        }

        // 3. History (newest first)
        for h in &self.history.items {
            if items.len() >= (if q.is_empty() { 8 } else { 5 }) { break; }
            let matches = q.is_empty()
                || h.title.to_ascii_lowercase().contains(&q)
                || h.url.to_ascii_lowercase().contains(&q);
            if matches && seen_urls.insert(h.url.to_ascii_lowercase()) {
                items.push(OmniSuggestion {
                    kind: OmniItemKind::History,
                    title: h.title.clone(),
                    url: h.url.clone(),
                    host: host_of(&h.url),
                });
            }
        }

        // 4. Live search suggestions (OpenSearch) or fallback Search row
        let mut added_remote = false;
        if !q.is_empty() && self.omni_remote_query == q && !self.omni_remote_suggestions.is_empty() {
            for sug in &self.omni_remote_suggestions {
                if items.len() >= 9 { break; }
                items.push(OmniSuggestion {
                    kind: OmniItemKind::Search,
                    title: sug.clone(),
                    url: sug.clone(),
                    host: String::new(),
                });
                added_remote = true;
            }
        }
        if !q.is_empty() && !added_remote && items.len() < 9 {
            items.push(OmniSuggestion {
                kind: OmniItemKind::Search,
                title: format!("{} \"{}\"", tr(self.lang, "search_for_prefix"), typed.trim()),
                url: typed.trim().to_string(),
                host: String::new(),
            });
        }

        // Schedule remote suggestion fetch when query changes
        if q.len() >= 2 && !q.contains("://") && !q.starts_with("kryon://") {
            if self.omni_remote_query != q {
                unsafe { let _ = SetTimer(Some(self.hwnd), TIMER_OMNI_SUGGEST, 140, None); }
            }
        } else {
            unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_OMNI_SUGGEST); }
        }

        if items.is_empty() {
            if let Some(ref mut od) = self.omni_dropdown { od.hide(); }
            return;
        }
        let mut tl = POINT { x: self.layout.omnibox.left, y: self.layout.omnibox.top };
        let mut br = POINT { x: self.layout.omnibox.right, y: self.layout.omnibox.bottom };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut tl);
            let _ = ClientToScreen(self.hwnd, &mut br);
        }
        let anchor = RECT { left: tl.x, top: tl.y, right: br.x, bottom: br.y };
        let eff_dpi = self.effective_dpi();
        if let Some(ref mut od) = self.omni_dropdown {
            od.update(anchor, items, initial_selected, eff_dpi, self.theme, self.lang);
        }
    }

    fn apply_omni_pick(&mut self, picked: OmniSuggestion) {
        if let Some(ref mut od) = self.omni_dropdown { od.hide(); }
        self.edit_focused = false;
        unsafe { let _ = SetFocus(Some(self.hwnd)); }
        match picked.kind {
            OmniItemKind::SwitchTab(idx) => self.activate_tab_at(idx),
            _ => self.navigate_active(&picked.url),
        }
    }

    fn open_bookmark_folder_popup(&mut self, folder_path: &str, anchor_rc: RECT) {
        let mut subfolders: Vec<String> = Vec::new();
        let mut direct_bms: Vec<(String, String)> = Vec::new();
        let prefix = if folder_path.is_empty() {
            String::new()
        } else {
            format!("{folder_path}/")
        };
        for bm in &self.bookmarks.items {
            let f = bm.folder.trim();
            if f == folder_path {
                direct_bms.push((bm.title.clone(), bm.url.clone()));
            } else if !prefix.is_empty() && f.starts_with(&prefix) {
                let rem = &f[prefix.len()..];
                let next_seg = rem.split('/').next().unwrap_or(rem).trim();
                if !next_seg.is_empty() && !subfolders.iter().any(|s| s.eq_ignore_ascii_case(next_seg)) {
                    subfolders.push(next_seg.to_string());
                }
            }
        }
        let all_bookmarks = self.all_bookmarks_snapshot();
        self.open_popup_at(
            &anchor_rc,
            false,
            false,
            PopupKind::BookmarkFolder {
                folder_path: folder_path.to_string(),
                subfolders,
                bookmarks: direct_bms,
                all_bookmarks,
            },
        );
    }

    fn toggle_bookmark_active(&mut self) {
        let tab = self.tabs.active();
        self.bookmarks.toggle(tab.display_title(), &tab.url);
        let _ = self.bookmarks.save(&self.storage.bookmarks_path());
        self.update_layout();
        self.invalidate();
    }

    fn set_active_tab_zoom(&mut self, pct: u32) {
        let clamped = pct.clamp(25, 500);
        let tab_id = self.tabs.active().id;
        self.tabs.active_mut().zoom_pct = clamped;
        self.zoom_pct = clamped;
        self.engine.set_zoom(tab_id, clamped as f64 / 100.0);
        crate::popup::update_popup_zoom(self.active_popup_hwnd, clamped);
        self.update_layout();
        self.invalidate();
    }

    fn open_popup_at(&mut self, rc: &RECT, align_right: bool, open_upward: bool, kind: PopupKind) {
        self.hide_overlays();
        let mut pt = POINT { x: if align_right { rc.right } else { rc.left }, y: if open_upward { rc.top - 4 } else { rc.bottom + 4 } };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut pt); }
        let ram = self.engine.memory_usage_mb().1.round() as u32;
        let z = self.tabs.active().zoom_pct;
        self.zoom_pct = z;
        self.active_popup_hwnd = show_popup(self.hwnd, pt.x, pt.y, align_right, open_upward, kind, self.effective_dpi(), self.theme, self.lang, &self.config, &self.extensions, z, ram, Rc::clone(&self.popup_result));
    }

    fn handle_popup_action(&mut self) {
        let Some(action) = self.popup_result.borrow_mut().take() else { return };
        match action {
            PopupAction::SetWallpaper(id) => {
                self.config.wallpaper_id = id;
                let _ = self.config.save(&self.storage);
                self.sync_start_edit_brush();
            }
            PopupAction::ChooseWallpaperImage => self.pick_custom_wallpaper(),
            PopupAction::OpenAppearanceSettings => self.open_internal_tab("kryon://settings#appearance"),
            PopupAction::ToggleShowClock => { self.config.show_clock = !self.config.show_clock; let _ = self.config.save(&self.storage); }
            PopupAction::ToggleClock12h => { self.config.clock_12h = !self.config.clock_12h; let _ = self.config.save(&self.storage); }
            PopupAction::ToggleShowGreeting => { self.config.show_greeting = !self.config.show_greeting; let _ = self.config.save(&self.storage); }
            PopupAction::ToggleShowStartBookmarks => { self.config.show_start_bookmarks = !self.config.show_start_bookmarks; let _ = self.config.save(&self.storage); self.update_layout(); }
            PopupAction::ToggleShowBottomButtons => { self.config.show_bottom_buttons = !self.config.show_bottom_buttons; let _ = self.config.save(&self.storage); self.update_layout(); }
            PopupAction::ResetStartDefaults => { self.config.reset_start_page_defaults(); let _ = self.config.save(&self.storage); self.update_layout(); }
            PopupAction::NewTab => self.open_new_tab(INTERNAL_NEWTAB, false),
            PopupAction::NewPrivateWindow => {
                let _ = crate::profiles::ProfileStore::spawn_private_window(&self.storage.profile_id, None);
            }
            PopupAction::NewEmberTab => self.open_new_tab(INTERNAL_NEWTAB, true),
            PopupAction::ReopenClosedTab => self.handle_shortcut(b'T' as u32, true, true, false),
            PopupAction::ZoomOut => {
                let next = crate::tab::step_zoom_pct(self.tabs.active().zoom_pct, false);
                self.set_active_tab_zoom(next);
            }
            PopupAction::ZoomReset => self.set_active_tab_zoom(100),
            PopupAction::ZoomIn => {
                let next = crate::tab::step_zoom_pct(self.tabs.active().zoom_pct, true);
                self.set_active_tab_zoom(next);
            }
            PopupAction::ToggleFullscreen => self.toggle_fullscreen(),
            PopupAction::OpenTranslate => self.open_panel(PanelTab::Translate),
            PopupAction::ToggleReaderMode => {
                let js = r#"(() => { const b = document.body; if (b.dataset.kryonReader) { location.reload(); return; } b.dataset.kryonReader='1'; const a = document.querySelector('article,main') || b; const txt = a.innerHTML; document.head.innerHTML = '<style>body{max-width:720px;margin:48px auto;padding:0 24px;font:19px/1.75 Georgia,serif;background:#161320;color:#eceaf2;}img{max-width:100%;height:auto;border-radius:8px;}a{color:#38bdf8;}</style>'; b.innerHTML = txt; })()"#;
                self.engine.execute_script(self.tabs.active().id, js, ScriptTag::MediaAction);
            }
            PopupAction::OpenMediaPanel => self.open_panel(PanelTab::Media),
            PopupAction::OpenNotesPanel => self.open_panel(PanelTab::Notes),
            PopupAction::SavePage => {
                if !is_internal_url(&self.tabs.active().url) {
                    self.engine.execute_script(
                        self.tabs.active().id,
                        "document.documentElement ? '<!DOCTYPE html>\\n' + document.documentElement.outerHTML : ''",
                        ScriptTag::SavePageHtml,
                    );
                } else {
                    self.show_toast("Cannot save an internal page.", ToastKind::Info);
                }
            }
            PopupAction::PrintPage => { self.engine.execute_script(self.tabs.active().id, "window.print()", ScriptTag::MediaAction); }
            PopupAction::OpenHistoryPanel => self.open_panel(PanelTab::History),
            PopupAction::OpenBookmarksPanel => self.open_panel(PanelTab::Bookmarks),
            PopupAction::OpenDownloadsPanel => self.open_panel(PanelTab::Downloads),
            PopupAction::OpenExtensionsPage => self.open_internal_tab(INTERNAL_EXTENSIONS),
            PopupAction::VpnToggle => {
                match self.vpn.toggle_connect() {
                    Ok(true) => {
                        self.ensure_vpn_proxy_attached();
                        self.show_toast("WireGuard VPN connecting…", ToastKind::Info);
                    }
                    Ok(false) => self.show_toast("WireGuard VPN disconnected", ToastKind::Info),
                    Err(e) => self.show_toast(&e, ToastKind::Error),
                }
                self.last_vpn_status = self.vpn.status();
                self.update_layout();
                self.invalidate();
            }
            PopupAction::VpnSelectProfile(id) => {
                if let Err(e) = self.vpn.select_profile(&id) {
                    self.show_toast(&e, ToastKind::Error);
                } else {
                    let snap = self.vpn.snapshot();
                    self.show_toast(&format!("VPN profile: {}", snap.active_profile_name), ToastKind::Info);
                }
                self.last_vpn_status = self.vpn.status();
                self.update_layout();
                self.invalidate();
            }
            PopupAction::VpnImportConf => {
                if let Some(path) = pick_file(self.hwnd, "Import WireGuard Configuration", "WireGuard Config (*.conf)|*.conf|All Files (*.*)|*.*") {
                    match self.vpn.import_conf_file(&path) {
                        Ok(prof) => {
                            self.show_toast(&format!("Imported VPN: {}", prof.name), ToastKind::Success);
                            let r = self.layout.vpn_btn;
                            self.open_popup_at(&r, false, false, PopupKind::VpnMenu(self.vpn.snapshot()));
                        }
                        Err(e) => self.show_toast(&e, ToastKind::Error),
                    }
                    self.invalidate();
                }
            }
            PopupAction::VpnDeleteProfile(id) => {
                if let Err(e) = self.vpn.delete_profile(&id) {
                    self.show_toast(&e, ToastKind::Error);
                } else {
                    self.show_toast("VPN profile removed", ToastKind::Info);
                }
                self.last_vpn_status = self.vpn.status();
                self.update_layout();
                self.invalidate();
            }
            PopupAction::VpnToggleKillSwitch => {
                let on = self.vpn.toggle_kill_switch();
                if on {
                    self.ensure_vpn_proxy_attached();
                }
                self.show_toast(
                    if on { "VPN Kill-Switch enabled" } else { "VPN Kill-Switch disabled" },
                    if on { ToastKind::Success } else { ToastKind::Info },
                );
                let r = self.layout.vpn_btn;
                self.open_popup_at(&r, false, false, PopupKind::VpnMenu(self.vpn.snapshot()));
            }
            PopupAction::OpenPasswordsPanel => self.open_panel(PanelTab::Passwords),
            PopupAction::OpenSettingsPage => self.open_internal_tab(INTERNAL_SETTINGS),
            PopupAction::InstallExtensionCrx => self.handle_panel_action(PanelAction::InstallExtensionCrx),
            PopupAction::InstallExtensionStore => self.handle_panel_action(PanelAction::InstallExtensionStore),
            PopupAction::InstallExtensionFolder => self.load_extension_from_folder(),
            PopupAction::OpenExtensionAction(i) => self.open_extension_popup_for(i, self.layout.extensions_btn),
            PopupAction::ImportFromBrowser(browser) => {
                let bm_res = self.bookmarks.import_from_browser(&browser);
                let hist_res = self.history.import_from_browser(&browser);
                match (bm_res, hist_res) {
                    (Ok(bm_added), Ok(hist_added)) => {
                        let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                        let _ = self.history.save(&self.storage.history_path());
                        let folders = self.bookmarks.folder_count();
                        self.spawn_bookmark_favicon_fetch();
                        self.update_layout();
                        let kind = if bm_added > 0 || hist_added > 0 { ToastKind::Success } else { ToastKind::Info };
                        self.show_toast(
                            &format!(
                                "Imported {bm_added} bookmark(s) ({folders} folder(s)) and {hist_added} history item(s) from {}.",
                                browser.label
                            ),
                            kind,
                        );
                    }
                    (Err(e), _) => self.show_toast(&format!("Import failed ({}): {e}", browser.label), ToastKind::Error),
                    (Ok(bm_added), Err(e)) => {
                        let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                        self.update_layout();
                        self.show_toast(&format!("Imported {bm_added} bookmark(s) from {}; history error: {e}", browser.label), ToastKind::Warning);
                    }
                }
            }
            PopupAction::ImportFromHtml => {
                if let Some(path) = pick_file(self.hwnd, "Import Bookmarks HTML", "HTML Files (*.html;*.htm)|*.html;*.htm|All Files (*.*)|*.*") {
                    match fs::read(&path) {
                        Ok(bytes) => {
                            let html = String::from_utf8_lossy(&bytes);
                            let added = self.bookmarks.import_bookmarks_html(&html);
                            let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                            let folders = self.bookmarks.folder_count();
                            self.spawn_bookmark_favicon_fetch();
                            self.update_layout();
                            let kind = if added > 0 { ToastKind::Success } else { ToastKind::Info };
                            self.show_toast(&format!("Imported {added} bookmark(s) ({folders} folder(s)) from HTML file."), kind);
                        }
                        Err(e) => self.show_toast(&format!("Failed to read HTML file: {e}"), ToastKind::Error),
                    }
                }
            }
            PopupAction::OpenBookmarkUrl(url) => self.navigate_active(&url),
            PopupAction::OpenBookmarkSubfolder(subpath) => {
                let anchor = self.bm_folder_anchor_rc.unwrap_or(self.layout.bookmarks_bar);
                self.open_bookmark_folder_popup(&subpath, anchor);
            }
            PopupAction::BmOpenAll(f) => {
                let urls: Vec<String> = self.bookmarks.bookmarks_in_folder(&f).into_iter().take(15).map(|b| b.url).collect();
                for u in urls { self.open_new_tab(&u, false); }
            }
            PopupAction::BmOpenNewTab(i) => {
                if let Some(bm) = self.bookmarks.items.get(i).cloned() { self.open_new_tab(&bm.url, false); }
            }
            PopupAction::BmOpenPrivate(i) => {
                if let Some(bm) = self.bookmarks.items.get(i).cloned() { self.open_new_tab(&bm.url, true); }
            }
            PopupAction::BmEditFolder(old_name) => {
                if let Some(new_name) = self.prompt(tr(self.lang, "prompt_edit_folder"), tr(self.lang, "prompt_folder_name"), &old_name) {
                    let clean = new_name.trim().replace('/', " - ");
                    if !clean.is_empty() && clean != old_name {
                        self.bookmarks.rename_folder(&old_name, &clean);
                        for ef in &mut self.config.empty_bookmark_folders {
                            if ef.eq_ignore_ascii_case(&old_name) { *ef = clean.clone(); }
                        }
                        let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                        let _ = self.config.save(&self.storage);
                        self.update_layout();
                        self.show_toast(&format!("Renamed folder to '{clean}'."), ToastKind::Success);
                    }
                }
            }
            PopupAction::BmEditItem(i) => {
                if let Some(bm) = self.bookmarks.items.get(i).cloned() {
                    if let Some(new_title) = self.prompt(tr(self.lang, "prompt_edit_bookmark"), tr(self.lang, "prompt_title"), &bm.title) {
                        if let Some(new_url) = self.prompt(tr(self.lang, "prompt_edit_bookmark"), "URL:", &bm.url) {
                            if self.bookmarks.edit_bookmark(i, new_title, new_url) {
                                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                                self.update_layout();
                                self.show_toast(tr(self.lang, "toast_bm_updated"), ToastKind::Success);
                            }
                        }
                    }
                }
            }
            PopupAction::BmDeleteFolder(name) => {
                let removed = self.bookmarks.delete_folder(&name);
                self.config.empty_bookmark_folders.retain(|f| !f.eq_ignore_ascii_case(&name));
                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                let _ = self.config.save(&self.storage);
                self.update_layout();
                self.show_toast(&format!("Deleted folder '{name}' ({removed} bookmark(s))."), ToastKind::Info);
            }
            PopupAction::BmDeleteItem(i) => {
                self.bookmarks.remove(i);
                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                self.update_layout();
                self.show_toast(tr(self.lang, "toast_bm_deleted"), ToastKind::Info);
            }
            PopupAction::BmSort(folder) => {
                self.bookmarks.sort_folder_by_name(folder.as_deref());
                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                self.update_layout();
                self.show_toast(tr(self.lang, "toast_bm_sorted"), ToastKind::Success);
            }
            PopupAction::BmCutFolder(name) => {
                let items = self.bookmarks.bookmarks_in_folder(&name);
                self.bm_clipboard = Some(BookmarkClipboard::Folder { name: name.clone(), items });
                self.bookmarks.delete_folder(&name);
                self.config.empty_bookmark_folders.retain(|f| !f.eq_ignore_ascii_case(&name));
                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                let _ = self.config.save(&self.storage);
                self.update_layout();
                self.show_toast(&format!("Cut folder '{name}'."), ToastKind::Info);
            }
            PopupAction::BmCutItem(i) => {
                if let Some(bm) = self.bookmarks.items.get(i).cloned() {
                    self.bm_clipboard = Some(BookmarkClipboard::Single(bm));
                    self.bookmarks.remove(i);
                    let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                    self.update_layout();
                    self.show_toast(tr(self.lang, "toast_bm_cut"), ToastKind::Info);
                }
            }
            PopupAction::BmCopyFolder(name) => {
                let items = self.bookmarks.bookmarks_in_folder(&name);
                self.bm_clipboard = Some(BookmarkClipboard::Folder { name: name.clone(), items });
                self.show_toast(&format!("Copied folder '{name}'."), ToastKind::Info);
            }
            PopupAction::BmCopyItem(i) => {
                if let Some(bm) = self.bookmarks.items.get(i).cloned() {
                    copy_to_clipboard(self.hwnd, &bm.url);
                    self.bm_clipboard = Some(BookmarkClipboard::Single(bm));
                    self.show_toast(tr(self.lang, "toast_bm_copied"), ToastKind::Info);
                }
            }
            PopupAction::BmPaste(folder_opt) => {
                if let Some(clip) = self.bm_clipboard.clone() {
                    let dest = folder_opt.unwrap_or_default();
                    match clip {
                        BookmarkClipboard::Single(bm) => {
                            self.bookmarks.add_bookmark_in_folder(bm.title, bm.url, dest);
                        }
                        BookmarkClipboard::Folder { name, items } => {
                            if items.is_empty() {
                                if !self.config.empty_bookmark_folders.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                                    self.config.empty_bookmark_folders.push(name);
                                    let _ = self.config.save(&self.storage);
                                }
                            } else {
                                for bm in items {
                                    let f = if bm.folder.is_empty() { name.clone() } else { bm.folder };
                                    self.bookmarks.add_bookmark_in_folder(bm.title, bm.url, f);
                                }
                            }
                        }
                    }
                    let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                    self.update_layout();
                    self.show_toast(tr(self.lang, "toast_bm_pasted"), ToastKind::Success);
                }
            }
            PopupAction::BmAddBookmark(folder_opt) => {
                let def_url = {
                    let u = &self.tabs.active().url;
                    if is_internal_url(u) { "https://" } else { u.as_str() }
                };
                if let Some(title) = self.prompt(tr(self.lang, "prompt_add_bookmark"), tr(self.lang, "prompt_title"), "") {
                    if let Some(url) = self.prompt(tr(self.lang, "prompt_add_bookmark"), "URL:", def_url) {
                        let folder = folder_opt.unwrap_or_default();
                        self.bookmarks.add_bookmark_in_folder(title, url, folder.clone());
                        if !folder.is_empty() {
                            self.config.empty_bookmark_folders.retain(|f| !f.eq_ignore_ascii_case(&folder));
                            let _ = self.config.save(&self.storage);
                        }
                        let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                        self.update_layout();
                        self.show_toast(tr(self.lang, "toast_bm_added"), ToastKind::Success);
                    }
                }
            }
            PopupAction::BmAddFolder(folder_opt) => {
                if let Some(name) = self.prompt(tr(self.lang, "prompt_add_folder"), tr(self.lang, "prompt_folder_name"), "") {
                    let clean = name.trim().replace('/', " - ");
                    if !clean.is_empty() {
                        let full = match folder_opt {
                            Some(ref p) if !p.is_empty() => format!("{p}/{clean}"),
                            _ => clean.clone(),
                        };
                        if !self.config.empty_bookmark_folders.iter().any(|f| f.eq_ignore_ascii_case(&full)) {
                            self.config.empty_bookmark_folders.push(full);
                            let _ = self.config.save(&self.storage);
                        }
                        self.update_layout();
                        self.show_toast(&format!("Created folder '{clean}'."), ToastKind::Success);
                    }
                }
            }
            PopupAction::BmOpenToolbarSub => {}
            PopupAction::BmToolbarAlways => {
                self.config.show_bookmarks_bar = true;
                self.config.bookmarks_bar_newtab_only = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PopupAction::BmToolbarNewTab => {
                self.config.show_bookmarks_bar = true;
                self.config.bookmarks_bar_newtab_only = true;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PopupAction::BmToolbarNever => {
                self.config.show_bookmarks_bar = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PopupAction::BmToggleShowOther => {
                self.config.show_other_bookmarks = !self.config.show_other_bookmarks;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PopupAction::BmContextMenu { target, screen_x, screen_y, parent_hwnd } => {
                if parent_hwnd != 0 {
                    let opened = crate::popup::open_bookmark_context_submenu(
                        HWND(parent_hwnd as *mut _),
                        target.clone(),
                        screen_x,
                        screen_y,
                        self.bm_clipboard.is_some(),
                    );
                    if !opened {
                        self.show_bookmark_context_menu(target, screen_x, screen_y);
                    }
                } else {
                    self.show_bookmark_context_menu(target, screen_x, screen_y);
                }
            }
            PopupAction::BmOverflowDrop {
                src_idx,
                insert_before_idx,
                into_folder_idx,
            } => {
                let changed = if let Some(src_entry) = self.layout.bookmark_overflow_entries.get(src_idx).cloned() {
                    if let Some(f_idx) = into_folder_idx {
                        match (src_entry, self.layout.bookmark_overflow_entries.get(f_idx).cloned()) {
                            (BookmarkBarEntry::Bookmark(bm_idx), Some(BookmarkBarEntry::Folder(dest_folder))) => {
                                let ok = self.bookmarks.move_bookmark_to_folder(bm_idx, &dest_folder);
                                if ok {
                                    self.config.empty_bookmark_folders.retain(|f| !f.eq_ignore_ascii_case(&dest_folder));
                                    let _ = self.config.save(&self.storage);
                                }
                                ok
                            }
                            _ => false,
                        }
                    } else {
                        let insert_before = insert_before_idx
                            .and_then(|j| self.layout.bookmark_overflow_entries.get(j).cloned());
                        self.bookmarks.reorder_top_entry(&src_entry, insert_before.as_ref())
                    }
                } else {
                    false
                };
                if changed {
                    let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                    self.update_layout();
                    self.invalidate();
                }
                self.open_bookmark_overflow_popup();
            }
            PopupAction::BmFolderDrop {
                folder_path,
                src_is_folder,
                src_target,
                insert_before_target,
                into_folder_path,
            } => {
                let changed = if let Some(dest_folder) = into_folder_path {
                    if !src_is_folder {
                        if let Some(bm_idx) = self.bookmarks.items.iter().position(|bm| {
                            bm.folder.trim().eq_ignore_ascii_case(folder_path.trim())
                                && bm.url.eq_ignore_ascii_case(&src_target)
                        }) {
                            let ok = self.bookmarks.move_bookmark_to_folder(bm_idx, &dest_folder);
                            if ok {
                                self.config
                                    .empty_bookmark_folders
                                    .retain(|f| !f.eq_ignore_ascii_case(&dest_folder));
                                let _ = self.config.save(&self.storage);
                            }
                            ok
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else if src_is_folder {
                    self.bookmarks.reorder_subfolder_in_folder(
                        &folder_path,
                        &src_target,
                        insert_before_target.as_deref(),
                    )
                } else {
                    self.bookmarks.reorder_bookmark_in_folder(
                        &folder_path,
                        &src_target,
                        insert_before_target.as_deref(),
                    )
                };
                if changed {
                    let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                    self.update_layout();
                    self.invalidate();
                }
                if let Some(anchor_rc) = self.bm_folder_anchor_rc {
                    self.open_bookmark_folder_popup(&folder_path, anchor_rc);
                }
            }
            PopupAction::BmNoop => {}
            PopupAction::TabNew => self.open_new_tab(INTERNAL_NEWTAB, false),
            PopupAction::TabDuplicate(index) => {
                if let Some(id) = self.tabs.duplicate_tab(index) {
                    let (u, pm) = (self.tabs.active().url.clone(), self.tabs.active().is_private);
                    self.update_layout();
                    if is_internal_url(&u) {
                        self.engine.hide_all();
                    } else {
                        self.tabs.active_mut().is_loading = true;
                        self.start_loading_anim();
                        self.engine.open_url(id, &u, pm, self.layout.content, true);
                    }
                    self.sync_omnibox_text_force();
                    self.update_window_title();
                }
            }
            PopupAction::TabTogglePin(index) => {
                self.tabs.toggle_pin(index);
                self.update_layout();
            }
            PopupAction::TabToggleMute(index) => {
                if let Some(id) = self.tabs.tabs().get(index).map(|t| t.id) {
                    if let Some(m) = self.engine.toggle_mute(id) {
                        if let Some(t) = self.tabs.by_id_mut(id) {
                            t.is_muted = m;
                        }
                    }
                }
            }
            PopupAction::TabOpenGroupSub(_) => {}
            PopupAction::TabAssignExistingGroup(index, gid) => {
                self.tabs.move_tab_to_group(index, gid);
                self.update_layout();
            }
            PopupAction::TabGroupWork(index) => {
                let g = self.tabs.find_or_create_group(tr(self.lang, "grp_work"), 0);
                self.tabs.assign_group(index, Some(g));
                self.update_layout();
            }
            PopupAction::TabGroupDev(index) => {
                let g = self.tabs.find_or_create_group(tr(self.lang, "grp_dev"), 1);
                self.tabs.assign_group(index, Some(g));
                self.update_layout();
            }
            PopupAction::TabGroupMedia(index) => {
                let g = self.tabs.find_or_create_group(tr(self.lang, "media"), 4);
                self.tabs.assign_group(index, Some(g));
                self.update_layout();
            }
            PopupAction::TabGroupResearch(index) => {
                let g = self.tabs.find_or_create_group(tr(self.lang, "grp_research"), 2);
                self.tabs.assign_group(index, Some(g));
                self.update_layout();
            }
            PopupAction::TabGroupNew(index) => {
                if let Some(name) = self.prompt(tr(self.lang, "prompt_new_tab_group"), tr(self.lang, "prompt_group_name"), "") {
                    if !name.trim().is_empty() {
                        let c = self.tabs.groups().len();
                        let g = self.tabs.create_group(name.trim().to_string(), c);
                        self.tabs.assign_group(index, Some(g));
                        self.update_layout();
                    }
                }
            }
            PopupAction::TabGroupNone(index) => {
                self.tabs.assign_group(index, None);
                self.update_layout();
            }
            PopupAction::GroupNewTab(gid) => {
                let _id = self.tabs.new_tab_in_group(gid, INTERNAL_NEWTAB.to_string());
                self.tabs.active_mut().title = tr(self.lang, "new_tab").into();
                unsafe { let _ = SetWindowTextW(self.start_edit_hwnd, w!("")); }
                self.zoom_pct = self.tabs.active().zoom_pct;
                self.update_layout();
                self.engine.hide_all();
                self.sync_omnibox_text_force();
                self.focus_start_search();
                self.update_window_title();
            }
            PopupAction::GroupRename(gid) => {
                let cur = self.tabs.group_by_id(gid).map(|g| g.name.clone()).unwrap_or_default();
                if let Some(new_name) = self.prompt(tr(self.lang, "grp_rename"), tr(self.lang, "prompt_group_name"), &cur) {
                    if !new_name.trim().is_empty() {
                        self.tabs.rename_group(gid, new_name);
                        self.update_layout();
                    }
                }
            }
            PopupAction::GroupSetColor(gid, color_idx) => {
                self.tabs.set_group_color(gid, color_idx);
                self.update_layout();
            }
            PopupAction::GroupUngroup(gid) => {
                self.tabs.ungroup(gid);
                self.update_layout();
            }
            PopupAction::GroupClose(gid) => {
                for rid in self.tabs.close_group_tabs(gid) {
                    self.cleanup_tab_caches(rid);
                }
                self.zoom_pct = self.tabs.active().zoom_pct;
                self.update_layout();
                self.sync_active_webview_visibility();
                self.sync_omnibox_text_force();
                self.update_window_title();
            }
            PopupAction::TabClose(index) => self.close_tab_at(index),
            PopupAction::TabCloseOthers(index) => {
                for rid in self.tabs.close_other_tabs(index) {
                    self.cleanup_tab_caches(rid);
                }
                self.zoom_pct = self.tabs.active().zoom_pct;
                self.update_layout();
                self.sync_active_webview_visibility();
                self.sync_omnibox_text_force();
                self.update_window_title();
            }
            PopupAction::TabReopenClosed => self.handle_shortcut(b'T' as u32, true, true, false),
            PopupAction::ProfileSignIn => self.handle_page_action(PageAction::GoogleSignIn),
            PopupAction::ProfileSignOut => self.handle_page_action(PageAction::GoogleSignOut),
            PopupAction::ProfileSyncNow => self.handle_page_action(PageAction::GoogleSyncNow),
            PopupAction::ProfileToggleSync => self.handle_page_action(PageAction::ToggleGoogleSync),
            PopupAction::SwitchProfile(id) => self.switch_to_profile(&id),
            PopupAction::CreateProfile => self.create_new_profile(),
            PopupAction::OpenAccountSettings => self.open_internal_tab("kryon://settings#account"),
            PopupAction::DouseOtherTabs => {
                let n = self.douse_other_tabs_now();
                self.show_notice(&format!("{} {n}", tr(self.lang, "toast_douse_prefix")));
            }
            PopupAction::OpenPerformanceSettings => self.open_internal_tab("kryon://settings#performance"),
            PopupAction::ExitApp => unsafe { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            PopupAction::EditUndo(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, WM_UNDO, Some(WPARAM(0)), Some(LPARAM(0))); }
            }
            PopupAction::EditCut(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, WM_CUT, Some(WPARAM(0)), Some(LPARAM(0))); }
            }
            PopupAction::EditCopy(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, WM_COPY, Some(WPARAM(0)), Some(LPARAM(0))); }
            }
            PopupAction::EditPaste(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, WM_PASTE, Some(WPARAM(0)), Some(LPARAM(0))); }
            }
            PopupAction::EditPasteAndGo(is_start) => {
                if let Some(clip) = read_clipboard_text(self.hwnd) {
                    let trimmed = clip.trim().to_string();
                    if !trimmed.is_empty() {
                        if is_start {
                            unsafe { let _ = SetWindowTextW(self.start_edit_hwnd, w!("")); }
                        }
                        self.edit_focused = false;
                        self.start_edit_focused = false;
                        self.navigate_active(&trimmed);
                    }
                }
            }
            PopupAction::EditDelete(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, WM_CLEAR, Some(WPARAM(0)), Some(LPARAM(0))); }
            }
            PopupAction::EditSelectAll(is_start) => {
                let target = if is_start { self.start_edit_hwnd } else { self.edit_hwnd };
                unsafe { let _ = SetFocus(Some(target)); SendMessageW(target, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1isize))); }
            }
            PopupAction::WebOpenLinkNewTab(url) => self.open_new_tab(&url, false),
            PopupAction::WebOpenLinkEmber(url) => self.open_new_tab(&url, true),
            PopupAction::WebCopyText(txt) => {
                copy_to_clipboard(self.hwnd, &txt);
                self.show_toast(tr(self.lang, "toast_addr_copied"), ToastKind::Success);
            }
            PopupAction::WebOpenImgNewTab(url) => self.open_new_tab(&url, false),
            PopupAction::WebSearchSelection(sel) => {
                let url = resolve_address_input(&sel, &self.config.search_engine);
                self.open_new_tab(&url, false);
            }
            PopupAction::WebTranslateSelection => {
                self.engine.execute_script(self.tabs.active().id, GET_SELECTION_JS, ScriptTag::TranslateSelection);
            }
            PopupAction::WebExecCmd(tid, cmd) => {
                if cmd == "paste" {
                    if let Some(clip) = read_clipboard_text(self.hwnd).filter(|s| !s.is_empty()) {
                        self.engine.paste_text_cdp(tid, &clip);
                    } else {
                        self.engine.dispatch_edit_command_cdp(tid, "paste");
                    }
                } else {
                    self.engine.dispatch_edit_command_cdp(tid, &cmd);
                }
            }
            PopupAction::WebBack(tid) => self.engine.go_back(tid),
            PopupAction::WebForward(tid) => self.engine.go_forward(tid),
            PopupAction::WebReload(tid) => {
                if tid == self.tabs.active().id {
                    self.trigger_reload_feedback();
                    if !is_internal_url(&self.tabs.active().url) {
                        self.tabs.active_mut().is_loading = true;
                        self.start_loading_anim();
                    }
                }
                self.engine.reload(tid);
            }
            PopupAction::WebViewSource(url) => {
                if !url.is_empty() && !url.starts_with("view-source:") {
                    self.open_new_tab(&format!("view-source:{url}"), false);
                }
            }
            PopupAction::WebInspect(tid) => self.open_devtools_themed(tid),
            PopupAction::PopupScroll(_) => {}
        }
        self.invalidate();
    }

    fn load_extension_from_folder(&mut self) {
        let Some(path) = pick_folder(self.hwnd, "Select Unpacked Extension Folder") else {
            return;
        };
        if !path.join("manifest.json").exists() {
            self.show_toast("Selected folder does not contain manifest.json.", ToastKind::Error);
            return;
        }
        let id = path.file_name().and_then(|s| s.to_str()).unwrap_or("unpacked").to_string();
        let meta = read_extension_manifest_full(&path, &id);
        let display_name = meta.name.clone();
        let ext = InstalledExtension {
            id,
            name: meta.name,
            version: meta.version,
            description: meta.description,
            path: path.to_string_lossy().to_string(),
            enabled: true,
            pinned: false,
            icon_path: meta.icon_path,
            popup_page: meta.popup_page,
            options_page: meta.options_page,
            runtime_id: String::new(),
            is_unpacked: true,
            builtin: false,
        };
        let epath = ext.path.clone();
        self.extensions.add_or_replace(ext);
        let _ = self.extensions.save(&self.storage.extensions_manifest_path());
        self.reload_extension_icons();
        self.engine.load_extension_now(&epath);
        self.update_layout();
        self.show_toast(&format!("Loaded extension: {display_name}"), ToastKind::Success);
    }

    fn pick_custom_wallpaper(&mut self) {
        if let Some(path) = pick_file(self.hwnd, "Choose Wallpaper Image", "Images (*.png;*.jpg;*.jpeg;*.webp;*.bmp)|*.png;*.jpg;*.jpeg;*.webp;*.bmp|All Files (*.*)|*.*") {
            if let Some(img) = GdiImage::from_file(&path) {
                self.config.custom_wallpaper_path = path.to_string_lossy().to_string();
                self.config.wallpaper_id = "custom".to_string();
                self.custom_wp_img = Some(img);
                let _ = self.config.save(&self.storage);
                self.show_toast(tr(self.lang, "toast_wp_applied"), ToastKind::Success);
            } else {
                self.show_toast(tr(self.lang, "toast_wp_failed"), ToastKind::Error);
            }
        }
    }

    fn start_filter_lists_update(&mut self, manual: bool, download_remote: bool) {
        if self.filter_lists_busy {
            return;
        }
        self.filter_lists_busy = true;
        let shield_dir = self.storage.shield_dir();
        let raw_dir = self.storage.shield_raw_dir();
        let custom_path = self.storage.custom_filters_path();
        let use_el = self.config.easylist_enabled;
        let use_ep = self.config.easyprivacy_enabled;
        let need_download = download_remote
            || (use_el && !raw_dir.join("easylist.txt").is_file())
            || (use_ep && !raw_dir.join("easyprivacy.txt").is_file());
        let queue = Arc::clone(&self.async_queue);
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let res = if need_download && (use_el || use_ep) {
                crate::filter_compiler::download_and_compile_shield(
                    &shield_dir,
                    &raw_dir,
                    &custom_path,
                    use_el,
                    use_ep,
                )
            } else {
                crate::filter_compiler::compile_from_cached_lists(
                    &shield_dir,
                    &raw_dir,
                    &custom_path,
                    use_el,
                    use_ep,
                )
            };
            if let Ok(mut q) = queue.lock() {
                q.push_back(AsyncResult::FilterListsUpdated { manual, result: res });
            }
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn handle_page_action(&mut self, action: PageAction) {
        match action {
            PageAction::SelectSection(sec) => {
                self.capturing_shortcut = None;
                self.settings_section = sec;
                if sec == SettingsSection::General {
                    self.refresh_default_browser_status();
                } else if sec == SettingsSection::AccountData {
                    self.profiles = crate::profiles::ProfileStore::load(&self.storage.base_root);
                }
                if sec != SettingsSection::Appearance {
                    crate::wallpaper::trim_caches(false, false);
                }
                self.page_scroll = 0;
                self.page_hover_idx = None;
            }
            PageAction::SearchSettingsPrompt => {
                if let Some(q) = self.prompt(tr(self.lang, "search_settings"), tr(self.lang, "prompt_search_settings_lbl"), &self.settings_search) {
                    self.settings_search = q.clone();
                    let l = q.to_ascii_lowercase();
                    self.settings_section = if l.contains("app") || l.contains("theme") || l.contains("wall") { SettingsSection::Appearance }
                    else if l.contains("tab") || l.contains("ember") { SettingsSection::Tabs }
                    else if l.contains("down") { SettingsSection::Downloads }
                    else if l.contains("priv") || l.contains("ad") { SettingsSection::Privacy }
                    else if l.contains("dns") || l.contains("doh") { SettingsSection::Dns }
                    else if l.contains("perf") || l.contains("ram") || l.contains("mem") { SettingsSection::Performance }
                    else if l.contains("short") || l.contains("key") { SettingsSection::Shortcuts }
                    else if l.contains("data") || l.contains("pass") { SettingsSection::AccountData }
                    else if l.contains("about") { SettingsSection::About }
                    else { SettingsSection::General };
                    self.page_scroll = 0;
                }
            }
            PageAction::SetLanguage(code) => {
                self.config.language = code.clone();
                self.lang = Lang::from_code(&code);
                self.engine.set_language(code);
                for tab in self.tabs.tabs_mut() {
                    if let Some(title) = localized_internal_tab_title(self.lang, &tab.url, tab.is_private) {
                        tab.title = title;
                    }
                }
                self.apply_rtl_direction();
                self.apply_cue_banner();
                self.update_window_title();
                let _ = self.config.save(&self.storage);
            }
            PageAction::OpenDefaultBrowserSettings => {
                match default_browser::register_current_exe() {
                    Ok(()) => {
                        self.refresh_default_browser_status();
                        self.page_hover_idx = None;
                        self.show_toast(tr(self.lang, "toast_default_registered"), ToastKind::Info);
                        default_browser::open_windows_default_apps(self.hwnd);
                    }
                    Err(e) => self.show_toast(&e, ToastKind::Error),
                }
            }
            PageAction::UnregisterDefaultBrowser => {
                let res = default_browser::unregister();
                self.refresh_default_browser_status();
                self.page_hover_idx = None;
                match res {
                    Ok(()) => {
                        self.show_toast(tr(self.lang, "toast_default_unregistered"), ToastKind::Success);
                    }
                    Err(e) => self.show_toast(&e, ToastKind::Error),
                }
            }
            PageAction::SetSearchEngine(val) => { self.config.search_engine = val; let _ = self.config.save(&self.storage); }
            PageAction::AddCustomSearchEngine => {
                if let Some(name) = self.prompt(tr(self.lang, "prompt_add_search_engine"), tr(self.lang, "prompt_search_name_lbl"), "") {
                    let clean_name = name.trim();
                    if clean_name.is_empty() { return; }
                    if let Some(u) = self.prompt(tr(self.lang, "prompt_add_search_engine"), tr(self.lang, "prompt_search_url_lbl"), "https://") {
                        let clean_url = u.trim();
                        if clean_url.contains("{}") && (clean_url.starts_with("https://") || clean_url.starts_with("http://")) {
                            self.config.custom_search_engines.push(crate::config::CustomSearchEngine {
                                name: clean_name.to_string(),
                                template: clean_url.to_string(),
                            });
                            self.config.search_engine = clean_url.to_string();
                            let _ = self.config.save(&self.storage);
                            self.show_toast(&format!("Added search engine: {clean_name}"), ToastKind::Success);
                        } else {
                            self.show_toast("URL must start with https:// or http:// and contain {}", ToastKind::Warning);
                        }
                    }
                }
            }
            PageAction::RemoveCustomSearchEngine(i) => {
                if i < self.config.custom_search_engines.len() {
                    let removed = self.config.custom_search_engines.remove(i);
                    if self.config.search_engine == removed.template {
                        self.config.search_engine = crate::config::DEFAULT_SEARCH_TEMPLATE.to_string();
                    }
                    let _ = self.config.save(&self.storage);
                    self.show_toast(&format!("Removed search engine: {}", removed.name), ToastKind::Info);
                }
            }
            PageAction::ToggleAutocomplete => { self.config.autocomplete_address = !self.config.autocomplete_address; let _ = self.config.save(&self.storage); }
            PageAction::SetTheme(id) => { self.config.theme_id = id; let _ = self.config.save(&self.storage); self.refresh_theme(); }
            PageAction::SetWallpaper(id) => { self.config.wallpaper_id = id; let _ = self.config.save(&self.storage); self.sync_start_edit_brush(); }
            PageAction::ToggleShowAllWallpapers => { self.show_all_wallpapers = !self.show_all_wallpapers; }
            PageAction::ChooseWallpaperImage => self.pick_custom_wallpaper(),
            PageAction::ToggleLivingWallpaper => { self.config.living_wallpaper = !self.config.living_wallpaper; let _ = self.config.save(&self.storage); }
            PageAction::SetColorMode(m) => { self.config.color_mode = m; let _ = self.config.save(&self.storage); self.refresh_theme(); }
            PageAction::SetUiScale(pct) => { self.config.ui_scale_pct = pct; let _ = self.config.save(&self.storage); self.rebuild_dpi_assets(); }
            PageAction::ToggleCompactLayout => { self.config.compact_layout = !self.config.compact_layout; let _ = self.config.save(&self.storage); self.update_layout(); }
            PageAction::ToggleDarkenWebsites => { self.config.darken_websites = !self.config.darken_websites; self.engine.set_darken_websites(self.config.darken_websites); let _ = self.config.save(&self.storage); }
            PageAction::CustomizeStartPage => {
                let mut pt = POINT { x: self.layout.width / 2, y: self.layout.height / 2 };
                unsafe { let _ = ClientToScreen(self.hwnd, &mut pt); }
                show_popup(self.hwnd, pt.x, pt.y, false, false, PopupKind::StartContext, self.effective_dpi(), self.theme, self.lang, &self.config, &self.extensions, self.zoom_pct, self.engine.memory_usage_mb().1.round() as u32, Rc::clone(&self.popup_result));
            }
            PageAction::ToggleBookmarksBar => { self.config.show_bookmarks_bar = !self.config.show_bookmarks_bar; let _ = self.config.save(&self.storage); self.update_layout(); }
            PageAction::ToggleBookmarksBarNewtabOnly => { self.config.bookmarks_bar_newtab_only = !self.config.bookmarks_bar_newtab_only; let _ = self.config.save(&self.storage); self.update_layout(); }
            PageAction::ToggleBookmarksBarIconsOnly => { self.config.bookmarks_bar_icons_only = !self.config.bookmarks_bar_icons_only; let _ = self.config.save(&self.storage); self.update_layout(); }
            PageAction::ToggleToolbarButton(key) => {
                self.config.toolbar_buttons.toggle_by_key(&key);
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PageAction::ToggleVerticalTabs => {
                let next = if self.config.effective_tab_layout() == "vertical" { "safari" } else { "vertical" };
                self.config.tab_layout = next.to_string();
                self.config.vertical_tabs = next == "vertical";
                self.vtab_hovered = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PageAction::SetTabLayout(mode) => {
                self.config.vertical_tabs = mode == "vertical";
                self.config.tab_layout = mode;
                self.vtab_hovered = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PageAction::SetVerticalTabsMode(mode) => {
                self.config.vertical_tabs_collapsed = mode == "icons";
                self.config.vertical_tabs_mode = mode;
                self.vtab_hovered = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PageAction::ToggleVerticalCollapse => {
                let next_icons = self.config.effective_vertical_mode() != "icons";
                self.config.vertical_tabs_collapsed = next_icons;
                self.config.vertical_tabs_mode = if next_icons { "icons" } else { "always" }.to_string();
                self.vtab_hovered = false;
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PageAction::ToggleRestoreSession => { self.config.restore_session = !self.config.restore_session; let _ = self.config.save(&self.storage); }
            PageAction::SetSleepAfter(s) => { self.config.sleep_after_secs = s; let _ = self.config.save(&self.storage); }
            PageAction::SetUnloadAfter(m) => { self.config.unload_after_mins = m; let _ = self.config.save(&self.storage); }
            PageAction::DouseNow => {
                let n = self.douse_other_tabs_now();
                self.show_notice(&format!("{} {n}", tr(self.lang, "toast_douse_prefix")));
            }
            PageAction::AddNeverSleepSite => {
                if let Some(raw) = self.prompt(tr(self.lang, "prompt_never_sleep_title"), tr(self.lang, "prompt_never_sleep_lbl"), "") {
                    if let Some(domain) = crate::config::normalize_domain_entry(&raw) {
                        if !self.config.never_sleep_sites.iter().any(|d| d.eq_ignore_ascii_case(&domain)) {
                            self.config.never_sleep_sites.push(domain.clone());
                            let _ = self.config.save(&self.storage);
                            self.show_toast(&format!("Added {domain} to never-sleep list."), ToastKind::Success);
                        } else {
                            self.show_toast(&format!("{domain} is already excluded."), ToastKind::Info);
                        }
                    } else {
                        self.show_toast("Please enter a valid domain name (e.g. spotify.com).", ToastKind::Warning);
                    }
                }
            }
            PageAction::RemoveNeverSleepSite(i) => {
                if i < self.config.never_sleep_sites.len() {
                    let dom = self.config.never_sleep_sites.remove(i);
                    let _ = self.config.save(&self.storage);
                    self.show_toast(&format!("Removed {dom} from never-sleep list."), ToastKind::Info);
                }
            }
            PageAction::SetEmberTimeout(m) => { self.config.ember_timeout_mins = m; let _ = self.config.save(&self.storage); }
            PageAction::OpenEmberTab => self.open_new_tab(INTERNAL_NEWTAB, true),
            PageAction::ChangeDownloadFolder => {
                if let Some(dir) = self.prompt(tr(self.lang, "download_folder"), tr(self.lang, "prompt_download_folder_lbl"), &self.config.effective_download_dir().to_string_lossy()) {
                    let trimmed = dir.trim();
                    if !trimmed.is_empty() {
                        self.config.download_folder = trimmed.to_string();
                        self.engine.set_download_folder(trimmed.to_string());
                        let _ = self.config.save(&self.storage);
                    }
                }
            }
            PageAction::ToggleAskDownloadLocation => {
                self.config.ask_download_location = !self.config.ask_download_location;
                self.engine.set_ask_download_location(self.config.ask_download_location);
                let _ = self.config.save(&self.storage);
            }
            PageAction::ToggleDownloadCategorize => {
                self.config.download_categorize = !self.config.download_categorize;
                self.engine.set_download_categorize(self.config.download_categorize);
                if self.config.download_categorize {
                    crate::downloads::ensure_download_category_dirs(&self.config.effective_download_dir());
                }
                let _ = self.config.save(&self.storage);
            }
            PageAction::SetFastDlConnections(n) => {
                self.config.fast_dl_connections = n.clamp(1, 16);
                let _ = self.config.save(&self.storage);
            }
            PageAction::SetFastDlSpeedLimit(kbps) => {
                self.config.fast_dl_speed_limit_kbps = kbps;
                let _ = self.config.save(&self.storage);
            }
            PageAction::ToggleAdBlock => { self.config.adblock_enabled = !self.config.adblock_enabled; self.engine.set_adblock_enabled(self.config.adblock_enabled); let _ = self.config.save(&self.storage); }
            PageAction::ToggleCosmeticAdBlock => { self.config.cosmetic_adblock = !self.config.cosmetic_adblock; self.engine.set_cosmetic_enabled(self.config.cosmetic_adblock); let _ = self.config.save(&self.storage); }
            PageAction::ToggleEasyList => {
                self.config.easylist_enabled = !self.config.easylist_enabled;
                let _ = self.config.save(&self.storage);
                self.start_filter_lists_update(false, false);
            }
            PageAction::ToggleEasyPrivacy => {
                self.config.easyprivacy_enabled = !self.config.easyprivacy_enabled;
                let _ = self.config.save(&self.storage);
                self.start_filter_lists_update(false, false);
            }
            PageAction::UpdateFilterLists => {
                self.start_filter_lists_update(true, true);
            }
            PageAction::ToggleHttpsFirst => {
                self.config.https_first = !self.config.https_first;
                self.engine.set_https_first(self.config.https_first);
                let _ = self.config.save(&self.storage);
            }
            PageAction::ToggleAntiAdblock => {
                self.config.anti_adblock_dismiss = !self.config.anti_adblock_dismiss;
                self.engine.set_anti_adblock_enabled(self.config.anti_adblock_dismiss);
                let _ = self.config.save(&self.storage);
            }
            PageAction::ToggleStopAutoplay => {
                self.config.stop_autoplay = !self.config.stop_autoplay;
                self.engine.set_stop_autoplay(self.config.stop_autoplay);
                let _ = self.config.save(&self.storage);
                if self.engine.is_env_initialized() {
                    self.show_toast("Restart KryonWeb to apply autoplay policy.", ToastKind::Info);
                }
            }
            PageAction::ToggleNotifications => {
                self.config.windows_notifications = !self.config.windows_notifications;
                self.engine.set_windows_notifications(self.config.windows_notifications);
                let _ = self.config.save(&self.storage);
            }
            PageAction::ClearHistory => { self.history.clear(); let _ = self.history.save(&self.storage.history_path()); }
            PageAction::ClearAllSiteData => {
                self.history.clear();
                let _ = self.history.save(&self.storage.history_path());
                self.engine.reset_all_envs();
                let _ = fs::remove_dir_all(self.storage.webview_default_dir());
                self.show_notice(tr(self.lang, "toast_cleared_data"));
            }
            PageAction::SetDoh(id) => {
                self.config.doh_provider = id.clone();
                self.engine.set_doh(id, self.config.custom_doh_url.clone());
                let _ = self.config.save(&self.storage);
                if self.engine.is_env_initialized() {
                    self.show_toast("Restart KryonWeb to apply DNS (DoH) settings.", ToastKind::Info);
                }
            }
            PageAction::SetCustomDoh => {
                if let Some(u) = self.prompt(tr(self.lang, "prompt_custom_doh_title"), tr(self.lang, "prompt_custom_doh_lbl"), &self.config.custom_doh_url) {
                    let trimmed = u.trim();
                    if trimmed.starts_with("https://") {
                        self.config.custom_doh_url = trimmed.to_string();
                        self.config.doh_provider = "custom".to_string();
                        self.engine.set_doh("custom".to_string(), trimmed.to_string());
                        let _ = self.config.save(&self.storage);
                        if self.engine.is_env_initialized() {
                            self.show_toast("Restart KryonWeb to apply DNS (DoH) settings.", ToastKind::Info);
                        }
                    } else {
                        self.show_toast("Custom DoH URL must start with https://", ToastKind::Warning);
                    }
                }
            }
            PageAction::ShowMemoryDetails => {
                let (app_mb, total_mb) = self.engine.memory_usage_mb();
                let engine_mb = (total_mb - app_mb).max(0.0);
                self.show_notice(&format!(
                    "Total memory: {total_mb:.1} MB\nKryonWeb host process: {app_mb:.1} MB\nWebView2 engine: {engine_mb:.1} MB\nLoaded webview tabs: {}\nMemory limit: {} MB",
                    self.engine.loaded_tab_count(),
                    self.config.memory_limit_mb
                ));
            }
            PageAction::SetMemoryLimit(mb) => { self.config.memory_limit_mb = mb; let _ = self.config.save(&self.storage); }
            PageAction::ToggleReduceSsd => {
                self.config.reduce_ssd_writes = !self.config.reduce_ssd_writes;
                self.engine.set_reduce_ssd_writes(self.config.reduce_ssd_writes);
                let _ = self.config.save(&self.storage);
                if self.engine.is_env_initialized() {
                    self.show_toast("Restart KryonWeb to apply SSD cache reduction.", ToastKind::Info);
                }
            }
            PageAction::ToggleHardwareAccel => {
                self.config.hardware_acceleration = !self.config.hardware_acceleration;
                self.engine.set_hardware_acceleration(self.config.hardware_acceleration);
                let _ = self.config.save(&self.storage);
                self.show_toast(tr(self.lang, "toast_restart_hw"), ToastKind::Info);
            }
            PageAction::ToggleForceSmoothAnimations => {
                self.config.force_smooth_animations = !self.config.force_smooth_animations;
                if self.config.force_smooth_animations { self.config.reduced_motion = false; }
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.set_reduced_motion(self.config.reduced_motion);
                }
                self.ensure_tour_timer();
                self.engine.set_motion_prefs(self.config.force_smooth_animations, self.config.reduced_motion);
                let _ = self.config.save(&self.storage);
                self.show_toast(if self.config.force_smooth_animations { tr(self.lang, "toast_smooth_on") } else { tr(self.lang, "toast_smooth_win") }, ToastKind::Success);
            }
            PageAction::ToggleReducedMotion => {
                self.config.reduced_motion = !self.config.reduced_motion;
                if self.config.reduced_motion { self.config.force_smooth_animations = false; }
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.set_reduced_motion(self.config.reduced_motion);
                }
                self.ensure_tour_timer();
                self.engine.set_motion_prefs(self.config.force_smooth_animations, self.config.reduced_motion);
                let _ = self.config.save(&self.storage);
                self.show_toast(if self.config.reduced_motion { tr(self.lang, "toast_reduced_on") } else { tr(self.lang, "toast_reduced_off") }, ToastKind::Info);
            }
            PageAction::ResetCarbonStats => {
                self.carbon.reset();
                let _ = self.carbon.save(&self.storage.carbon_path());
                self.show_toast("Carbon footprint stats reset.", ToastKind::Info);
            }
            PageAction::RebindShortcut(id) => {
                if self.capturing_shortcut.as_deref() == Some(id.as_str()) {
                    self.capturing_shortcut = None;
                } else {
                    self.capturing_shortcut = Some(id);
                    unsafe { let _ = SetFocus(Some(self.hwnd)); }
                }
            }
            PageAction::ResetShortcuts => {
                self.capturing_shortcut = None;
                self.config.custom_shortcuts.clear();
                self.shortcuts = ShortcutMap::default();
                self.engine.set_shortcuts(self.shortcuts.clone());
                let _ = self.config.save(&self.storage);
                self.show_toast("Shortcuts reset to defaults.", ToastKind::Info);
            }
            PageAction::ConfigureGoogleClientId => {
                if let Some(cid) = self.prompt("Google OAuth Client ID", "Desktop OAuth Client ID (*.apps.googleusercontent.com):", &self.config.google_client_id) {
                    self.config.google_client_id = cid.trim().to_string();
                    let _ = self.config.save(&self.storage);
                    self.show_toast("Saved Google OAuth Client ID.", ToastKind::Success);
                }
            }
            PageAction::GoogleSignIn => {
                if self.oauth_busy { return; }
                let mut client_id = effective_google_client_id(&self.config.google_client_id);
                if client_id.is_empty() {
                    if let Some(cid) = self.prompt("Google OAuth Setup", "Enter your Google Desktop OAuth Client ID (*.apps.googleusercontent.com):", "") {
                        if cid.trim().is_empty() { return; }
                        client_id = cid.trim().to_string();
                        self.config.google_client_id = client_id.clone();
                        let _ = self.config.save(&self.storage);
                    } else {
                        return;
                    }
                }
                match prepare_google_oauth(&client_id) {
                    Ok((auth_url, listener, redirect_uri, verifier, state)) => {
                        self.oauth_busy = true;
                        let queue = Arc::clone(&self.async_queue);
                        let hwnd_raw = self.hwnd.0 as isize;
                        std::thread::spawn(move || {
                            let res = complete_google_oauth(client_id, listener, redirect_uri, verifier, state);
                            if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::GoogleOAuthDone(res)); }
                            unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                        });
                        // Buka di browser sistem (Google memblokir OAuth di embedded WebView2)
                        unsafe {
                            ShellExecuteW(Some(self.hwnd), w!("open"), &HSTRING::from(&auth_url), None, None, SW_SHOW);
                        }
                        self.show_toast("Finish signing in with Google in the opened browser window.", ToastKind::Info);
                    }
                    Err(e) => self.show_toast(&e, ToastKind::Error),
                }
            }
            PageAction::GoogleSignOut => {
                self.account = None;
                self.account_avatar_img = None;
                AccountProfile::clear(&self.storage.account_path());
                let _ = fs::remove_file(self.storage.account_avatar_path());
                self.show_toast(tr(self.lang, "toast_signed_out"), ToastKind::Info);
            }
            PageAction::ToggleGoogleSync => {
                self.config.google_sync_enabled = !self.config.google_sync_enabled;
                let _ = self.config.save(&self.storage);
                if self.config.google_sync_enabled && self.account.is_some() {
                    self.handle_page_action(PageAction::GoogleSyncNow);
                }
            }
            PageAction::GoogleSyncNow => {
                if self.sync_busy { return; }
                let Some(mut acct) = self.account.clone() else {
                    self.show_toast(tr(self.lang, "toast_sign_in_first"), ToastKind::Warning);
                    return;
                };
                self.sync_busy = true;
                let cid = effective_google_client_id(&self.config.google_client_id);
                let local = SyncPayload::from_local(&self.bookmarks.items, &self.history.items, &self.config);
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    match sync_with_google_drive(&mut acct, &cid, local) {
                        Ok(merged) => {
                            if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::GoogleSyncDone { profile: Ok(acct), payload: Some(merged) }); }
                        }
                        Err(e) => {
                            if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::GoogleSyncDone { profile: Err(e), payload: None }); }
                        }
                    }
                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                });
                self.show_toast(tr(self.lang, "syncing_drive"), ToastKind::Info);
            }
            PageAction::ImportBookmarks => {
                // Handled with button anchor rect in on_click(); keep fallback if called directly
                let browsers = detect_installed_browsers();
                let mut pt = POINT { x: self.layout.width / 2, y: self.layout.height / 2 };
                unsafe { let _ = ClientToScreen(self.hwnd, &mut pt); }
                show_popup(self.hwnd, pt.x, pt.y, true, false, PopupKind::ImportBookmarks(browsers), self.effective_dpi(), self.theme, self.lang, &self.config, &self.extensions, self.zoom_pct, self.engine.memory_usage_mb().1.round() as u32, Rc::clone(&self.popup_result));
            }
            PageAction::ImportPasswords => self.handle_panel_action(PanelAction::ImportPasswordsCsv),
            PageAction::ExportBookmarks => {
                if self.bookmarks.items.is_empty() {
                    self.show_toast(tr(self.lang, "toast_no_bm_export"), ToastKind::Warning);
                    return;
                }
                if let Some(path) = pick_save_file(self.hwnd, "Export Bookmarks HTML", "HTML Files (*.html)|*.html|All Files (*.*)|*.*", "kryonweb-bookmarks.html") {
                    let count = self.bookmarks.items.len();
                    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("bookmarks.html").to_string();
                    match self.bookmarks.export_bookmarks_html(&path) {
                        Ok(()) => self.show_toast(&format!("Exported {count} bookmark(s) to {fname}."), ToastKind::Success),
                        Err(e) => self.show_toast(&format!("Export failed: {e}"), ToastKind::Error),
                    }
                }
            }
            PageAction::ExportFullBackup => {
                if let Some(path) = pick_save_file(
                    self.hwnd,
                    "Export Full Backup",
                    "KryonWeb Backup (*.kryonbackup)|*.kryonbackup|All Files (*.*)|*.*",
                    "kryonweb-backup.kryonbackup",
                ) {
                    match crate::backup::export_full_backup(
                        &path,
                        &self.storage,
                        &self.config,
                        &self.bookmarks,
                        &self.history,
                        &self.notes,
                    ) {
                        Ok(sum) => self.show_toast(
                            &format!(
                                "Backup saved ({} bookmarks, {} history, {} notes, {}).",
                                sum.bookmarks,
                                sum.history,
                                sum.notes,
                                crate::downloads::format_bytes(sum.bytes as i64)
                            ),
                            ToastKind::Success,
                        ),
                        Err(e) => self.show_toast(&format!("Backup failed: {e}"), ToastKind::Error),
                    }
                }
            }
            PageAction::ImportFullBackup => {
                if let Some(path) = pick_file(
                    self.hwnd,
                    "Restore Full Backup",
                    "KryonWeb Backup (*.kryonbackup)|*.kryonbackup|All Files (*.*)|*.*",
                ) {
                    let payload = match crate::backup::import_full_backup(&path) {
                        Ok(p) => p,
                        Err(e) => {
                            self.show_toast(&format!("Invalid backup: {e}"), ToastKind::Error);
                            return;
                        }
                    };
                    if !confirm_dialog(
                        self.hwnd,
                        "Restore Full Backup",
                        "Restore settings, bookmarks, history, notes, and custom filters from this backup? Current local data will be replaced.",
                        "Restore",
                        "Cancel",
                        true,
                        self.theme,
                        self.effective_dpi(),
                    ) {
                        return;
                    }
                    let pre_restore = self.storage.root.join("pre-restore.kryonbackup");
                    let _ = crate::backup::export_full_backup(
                        &pre_restore,
                        &self.storage,
                        &self.config,
                        &self.bookmarks,
                        &self.history,
                        &self.notes,
                    );
                    if let Err(e) = crate::backup::apply_backup_files(&self.storage, &payload) {
                        self.show_toast(&format!("Restore failed: {e}"), ToastKind::Error);
                        return;
                    }
                    self.config = payload.config;
                    self.bookmarks.items = payload.bookmarks;
                    self.history.items = payload.history;
                    self.notes.items = payload.notes;
                    self.config_corrupt_lock = false;
                    self.lang = Lang::from_code(&self.config.language);
                    self.apply_rtl_direction();
                    for tab in self.tabs.tabs_mut() {
                        if let Some(title) = localized_internal_tab_title(self.lang, &tab.url, tab.is_private) {
                            tab.title = title;
                        }
                    }
                    self.custom_wp_img = if !self.config.custom_wallpaper_path.is_empty() {
                        GdiImage::from_file(Path::new(&self.config.custom_wallpaper_path))
                    } else {
                        None
                    };
                    self.shortcuts = ShortcutMap::from_overrides(&self.config.custom_shortcuts);
                    self.capturing_shortcut = None;
                    self.engine.set_shortcuts(self.shortcuts.clone());
                    self.engine.set_adblock_enabled(self.config.adblock_enabled);
                    self.engine.set_cosmetic_enabled(self.config.cosmetic_adblock);
                    self.engine.set_https_first(self.config.https_first);
                    self.engine.set_anti_adblock_enabled(self.config.anti_adblock_dismiss);
                    self.engine.set_darken_websites(self.config.darken_websites);
                    self.engine.set_download_folder(self.config.effective_download_dir().to_string_lossy().to_string());
                    self.engine.set_ask_download_location(self.config.ask_download_location);
                    self.engine.set_stop_autoplay(self.config.stop_autoplay);
                    self.engine.set_reduce_ssd_writes(self.config.reduce_ssd_writes);
                    self.engine.set_windows_notifications(self.config.windows_notifications);
                    self.engine.set_doh(self.config.doh_provider.clone(), self.config.custom_doh_url.clone());
                    self.engine.set_hardware_acceleration(self.config.hardware_acceleration);
                    self.engine.set_language(self.config.language.clone());
                    self.engine.set_extensions_enabled(self.config.extensions_enabled);
                    self.engine.set_motion_prefs(self.config.force_smooth_animations, self.config.reduced_motion);
                    self.engine.reload_shield_rules_and_extension();
                    self.start_filter_lists_update(false, false);
                    self.refresh_theme();
                    self.rebuild_dpi_assets();
                    self.apply_cue_banner();
                    self.update_layout();
                    self.update_window_title();
                    self.spawn_bookmark_favicon_fetch();
                    self.show_toast(
                        &format!(
                            "Backup restored ({} bookmarks, {} history, {} notes).",
                            self.bookmarks.items.len(),
                            self.history.items.len(),
                            self.notes.items.len()
                        ),
                        ToastKind::Success,
                    );
                }
            }
            PageAction::ToggleAutoCheckUpdates => { self.config.auto_check_updates = !self.config.auto_check_updates; let _ = self.config.save(&self.storage); }
            PageAction::ReplayWelcomeTour => { self.start_welcome_tour(true); }
            PageAction::CheckForUpdates => {
                if self.update_busy { return; }
                self.update_busy = true;
                self.update_status = "Checking GitHub Releases...".to_string();
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = check_latest_release();
                    if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::UpdateCheckDone { manual: true, result: res }); }
                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                });
            }
            PageAction::DownloadAndInstallUpdate => {
                if self.update_busy { return; }
                let Some(info) = self.update_info.clone() else { return };
                self.update_busy = true;
                self.update_status = format!("Downloading v{}...", info.version);
                let updates_dir = self.storage.updates_dir();
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = download_and_stage_update(&info, &updates_dir);
                    if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::UpdateDownloadDone(res)); }
                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                });
            }
            PageAction::OpenExternalUrl(url) => self.open_new_tab(&url, false),
            PageAction::OpenDataFolder => self.handle_panel_action(PanelAction::OpenDataFolder),
            PageAction::OpenPasswordsPanel => self.open_panel(PanelTab::Passwords),
            PageAction::OpenBookmarksPanel => self.open_panel(PanelTab::Bookmarks),
            PageAction::OpenHistoryPanel => self.open_panel(PanelTab::History),
            PageAction::LoadExtensionCrx => self.handle_panel_action(PanelAction::InstallExtensionCrx),
            PageAction::LoadExtensionFolder => self.load_extension_from_folder(),
            PageAction::OpenChromeWebStore => self.open_new_tab("https://chromewebstore.google.com", false),
            PageAction::InstallCuratedExtension(ext_id) => {
                if self.extensions.items.iter().any(|e| e.id == ext_id) {
                    self.show_toast("Extension is already installed.", ToastKind::Info);
                } else {
                    self.start_install_store_extension(ext_id, None);
                }
            }
            PageAction::SwitchProfile(id) => self.switch_to_profile(&id),
            PageAction::CreateProfile => self.create_new_profile(),
            PageAction::DeleteProfile(id) => self.delete_profile(&id),
            PageAction::PinExtension(i) => {
                if let Some(pinned) = self.extensions.toggle_pin(i) {
                    let name = self.extensions.items[i].name.clone();
                    let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                    self.update_layout();
                    self.show_toast(&format!("{} '{}'", if pinned { "Pinned" } else { "Unpinned" }, name), ToastKind::Info);
                }
            }
            PageAction::ReloadExtension(i) => {
                if self.extensions.reload_metadata(i) {
                    let (name, path) = (self.extensions.items[i].name.clone(), self.extensions.items[i].path.clone());
                    let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                    self.reload_extension_icons();
                    self.engine.reload_extension_live(&path);
                    self.update_layout();
                    self.show_toast(&format!("Reloaded extension: {name}"), ToastKind::Success);
                }
            }
            PageAction::ExtensionOptions(i) => self.open_extension_page(i, true),
            PageAction::ToggleExtension(i) => {
                if let Some(en) = self.extensions.toggle(i) {
                    let path = self.extensions.items[i].path.clone();
                    let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                    self.engine.set_extension_enabled(&path, en);
                    self.update_layout();
                }
            }
            PageAction::RemoveExtension(i) => self.remove_extension_safe(i),
        }
        self.invalidate();
    }

    fn record_tab_media(&mut self, tab_id: u64, item: crate::media::DetectedMedia) -> bool {
        let list = self.tab_media.entry(tab_id).or_default();
        if list.iter().any(|existing| existing.url == item.url) {
            return false;
        }
        if list.len() >= 24 {
            list.remove(0);
        }
        list.push(item);
        true
    }

    fn switch_to_profile(&mut self, id: &str) {
        if id == self.storage.profile_id {
            return;
        }
        let name = self.profiles.display_name(id);
        match crate::profiles::ProfileStore::spawn_profile_window(id) {
            Ok(()) => self.show_toast(&format!("Opened profile '{name}'."), ToastKind::Success),
            Err(e) => self.show_toast(&format!("Failed to open profile: {e}"), ToastKind::Error),
        }
    }

    fn create_new_profile(&mut self) {
        let Some(name) = self.prompt("New Profile", "Profile name (e.g. Work, Personal):", "") else {
            return;
        };
        let mut store = crate::profiles::ProfileStore::load(&self.storage.base_root);
        let prof = match store.create_profile(&name) {
            Ok(p) => p,
            Err(e) => {
                self.show_toast(&e, ToastKind::Warning);
                return;
            }
        };
        if let Err(e) = store.save(&self.storage.base_root) {
            self.show_toast(&format!("Failed to save profile: {e}"), ToastKind::Error);
            return;
        }
        self.profiles = store;
        let _ = crate::profiles::ProfileStore::spawn_profile_window(&prof.id);
        self.show_toast(&format!("Created & opened profile '{}'.", prof.name), ToastKind::Success);
    }

    fn delete_profile(&mut self, id: &str) {
        if id == crate::profiles::DEFAULT_PROFILE_ID || id == self.storage.profile_id {
            self.show_toast("Cannot delete the Default or active profile.", ToastKind::Warning);
            return;
        }
        let prof_dir = crate::profiles::ProfileStore::profile_dir(&self.storage.base_root, id);
        if crate::instance::is_instance_running(&prof_dir) {
            self.show_toast("Close the profile window before deleting this profile.", ToastKind::Warning);
            return;
        }
        let name = self.profiles.display_name(id);
        if !confirm_dialog(
            self.hwnd,
            "Delete Profile",
            &format!("Delete profile '{name}' and all of its local browsing data?"),
            "Delete",
            "Cancel",
            true,
            self.theme,
            self.effective_dpi(),
        ) {
            return;
        }
        let mut store = crate::profiles::ProfileStore::load(&self.storage.base_root);
        match store.delete_profile(id, &self.storage.base_root) {
            Ok(()) => {
                let _ = store.save(&self.storage.base_root);
                self.profiles = store;
                self.show_toast(&format!("Deleted profile '{name}'."), ToastKind::Info);
            }
            Err(e) => self.show_toast(&e, ToastKind::Error),
        }
    }

    fn open_devtools_themed(&self, tab_id: u64) {
        self.engine.open_devtools(tab_id);
        let dark = self.theme.is_dark;
        std::thread::spawn(move || {
            for delay_ms in [200u64, 300, 450] {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                crate::devtools::apply_devtools_window_theme(dark);
            }
        });
    }

    fn spawn_bookmark_favicon_fetch(&self) {
        let mut seen = HashSet::new();
        let mut missing = Vec::new();
        for bm in &self.bookmarks.items {
            if let Some(host) = crate::blocker::extract_host(&bm.url) {
                let key = host.to_ascii_lowercase();
                if !self.host_favicons.contains_key(&key) && seen.insert(key.clone()) {
                    missing.push(key);
                    if missing.len() >= 36 {
                        break;
                    }
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        let dir = self.storage.favicons_dir();
        let queue = Arc::clone(&self.async_queue);
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            for host in missing {
                if let Some(bytes) = crate::favicon::fetch_direct_favicon_for_host(&host) {
                    crate::favicon::save_host_favicon(&dir, &host, &bytes);
                    if let Ok(mut q) = queue.lock() {
                        q.push_back(AsyncResult::BookmarkFaviconLoaded { host, bytes });
                    }
                    unsafe {
                        let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                    }
                }
            }
        });
    }

    fn handle_shortcut(&mut self, vk: u32, ctrl: bool, shift: bool, alt: bool) {
        const VK_F5: u32 = 0x74;
        const VK_TAB: u32 = 0x09;
        const VK_LEFT: u32 = 0x25;
        const VK_RIGHT: u32 = 0x27;
        const VK_OEM_PLUS: u32 = 0xBB;
        const VK_ADD: u32 = 0x6B;
        const VK_OEM_MINUS: u32 = 0xBD;
        const VK_SUBTRACT: u32 = 0x6D;
        const VK_NUMPAD0: u32 = 0x60;

        if let Some(action) = self.shortcuts.match_action(vk, ctrl, shift, alt) {
            match action {
                ShortcutAction::ToggleFullscreen => self.toggle_fullscreen(),
                ShortcutAction::ToggleDevTools => self.open_devtools_themed(self.tabs.active().id),
                ShortcutAction::ScreenshotVisible => self.trigger_capture(crate::capture::CapturePurpose::ScreenshotVisible),
                ShortcutAction::ScreenshotFullPage => self.trigger_capture(crate::capture::CapturePurpose::ScreenshotFullPage),
                ShortcutAction::ScreenshotRegion => self.trigger_capture(crate::capture::CapturePurpose::ScreenshotRegion),
                ShortcutAction::ScanQrCode => self.trigger_capture(crate::capture::CapturePurpose::QrScan),
                ShortcutAction::ReloadPage => {
                    if !is_internal_url(&self.tabs.active().url) {
                        self.tabs.active_mut().is_loading = true;
                        self.trigger_reload_feedback();
                        self.start_loading_anim();
                        self.engine.reload(self.tabs.active().id);
                    }
                }
                ShortcutAction::OpenSettings => self.open_internal_tab(INTERNAL_SETTINGS),
                ShortcutAction::ReopenTab => {
                    if let Some(id) = self.tabs.reopen_closed() {
                        let (url, is_private) = (self.tabs.active().url.clone(), self.tabs.active().is_private);
                        self.zoom_pct = self.tabs.active().zoom_pct;
                        self.update_layout();
                        if is_internal_url(&url) {
                            self.engine.hide_all();
                        } else {
                            self.tabs.active_mut().is_loading = true;
                            self.start_loading_anim();
                            self.engine.open_url(id, &url, is_private, self.layout.content, true);
                        }
                        self.sync_omnibox_text_force(); self.update_window_title(); self.invalidate();
                    }
                }
                ShortcutAction::NewTab => self.open_new_tab(INTERNAL_NEWTAB, false),
                ShortcutAction::NewPrivate => {
                    let _ = crate::profiles::ProfileStore::spawn_private_window(&self.storage.profile_id, None);
                }
                ShortcutAction::NewEmber => self.open_new_tab(INTERNAL_NEWTAB, true),
                ShortcutAction::NewWindow => {
                    let _ = crate::profiles::ProfileStore::spawn_profile_window(&self.storage.profile_id);
                }
                ShortcutAction::CloseTab => self.close_tab_at(self.tabs.active_index()),
                ShortcutAction::FocusAddress => self.focus_omnibox(),
                ShortcutAction::BookmarkPage => self.toggle_bookmark_active(),
                ShortcutAction::OpenHistory => self.open_panel(PanelTab::History),
                ShortcutAction::OpenDownloads => self.open_panel(PanelTab::Downloads),
                ShortcutAction::ToggleBookmarksBar => {
                    self.config.show_bookmarks_bar = !self.config.show_bookmarks_bar;
                    let _ = self.config.save(&self.storage);
                    self.update_layout();
                    self.invalidate();
                }
                ShortcutAction::ToggleVerticalTabs => {
                    let next = if self.config.effective_tab_layout() == "vertical" { "safari" } else { "vertical" };
                    self.config.tab_layout = next.to_string();
                    self.config.vertical_tabs = next == "vertical";
                    let _ = self.config.save(&self.storage);
                    self.update_layout();
                    self.invalidate();
                }
            }
            return;
        }

        if vk == VK_F5 {
            if !is_internal_url(&self.tabs.active().url) {
                self.tabs.active_mut().is_loading = true;
                self.trigger_reload_feedback();
                self.start_loading_anim();
                self.engine.reload(self.tabs.active().id);
            }
            return;
        }
        if alt && vk == b'D' as u32 { self.focus_omnibox(); return; }
        if alt && vk == VK_LEFT { self.engine.go_back(self.tabs.active().id); return; }
        if alt && vk == VK_RIGHT { self.engine.go_forward(self.tabs.active().id); return; }
        if !ctrl { return; }

        if !is_internal_url(&self.tabs.active().url) {
            if vk == VK_OEM_PLUS || vk == VK_ADD {
                let next = crate::tab::step_zoom_pct(self.tabs.active().zoom_pct, true);
                self.set_active_tab_zoom(next);
                return;
            }
            if vk == VK_OEM_MINUS || vk == VK_SUBTRACT {
                let next = crate::tab::step_zoom_pct(self.tabs.active().zoom_pct, false);
                self.set_active_tab_zoom(next);
                return;
            }
            if vk == b'0' as u32 || vk == VK_NUMPAD0 {
                self.set_active_tab_zoom(100);
                return;
            }
        }

        if vk == VK_TAB {
            if shift { self.tabs.prev_tab(); } else { self.tabs.next_tab(); }
            self.zoom_pct = self.tabs.active().zoom_pct;
            self.update_layout();
            self.sync_active_webview_visibility(); self.sync_omnibox_text_force(); self.update_window_title(); self.invalidate();
            return;
        }

        match vk as u8 {
            b'1'..=b'8' => { let idx = (vk as u8 - b'1') as usize; if idx < self.tabs.len() { self.activate_tab_at(idx); } }
            b'9' => self.activate_tab_at(self.tabs.len().saturating_sub(1)),
            _ => {}
        }
    }

    fn push_async(&self, res: AsyncResult) {
        if let Ok(mut q) = self.async_queue.lock() { q.push_back(res); }
        unsafe { let _ = PostMessageW(Some(self.hwnd), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
    }

    fn process_async_results(&mut self) {
        let items: Vec<AsyncResult> = self.async_queue.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
        for item in items {
            match item {
                AsyncResult::QuickTranslated(res) => {
                    self.translate_busy = false;
                    self.translate_output = match res { Ok(t) if !t.is_empty() => t, Ok(_) => "No text selected.".into(), Err(e) => format!("Error: {e}") };
                    self.panel_open = true; self.panel_tab = PanelTab::Translate; self.update_layout();
                }
                AsyncResult::PageTranslated { tab_id, result } => {
                    self.translate_busy = false;
                    match result {
                        Ok(segs) => { self.engine.execute_script(tab_id, &build_apply_translations_js(&segs), ScriptTag::TranslateApply); self.translate_output = format!("Translated {} segments.", segs.len()); }
                        Err(e) => { self.translate_output = format!("Translate error: {e}"); }
                    }
                }
                AsyncResult::ExtensionInstalled { source_tab_id, ext_id, result } => {
                    self.ext_busy = false;
                    match result {
                        Ok(ext) => {
                            let (p, n) = (ext.path.clone(), ext.name.clone());
                            self.extensions.add_or_replace(ext);
                            let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                            self.reload_extension_icons();
                            self.engine.load_extension_now(&p);
                            self.update_layout();
                            if let (Some(tid), Some(eid)) = (source_tab_id, ext_id) {
                                let eid_j = serde_json::to_string(&eid).unwrap_or_else(|_| "\"\"".into());
                                let js = format!("window.__kryonCwsResult && window.__kryonCwsResult({eid_j}, true, 'ok')");
                                self.engine.execute_script(tid, &js, ScriptTag::MediaAction);
                            }
                            self.show_toast(&format!("Installed extension: {n}"), ToastKind::Success);
                        }
                        Err(e) => {
                            if let (Some(tid), Some(eid)) = (source_tab_id, ext_id) {
                                let eid_j = serde_json::to_string(&eid).unwrap_or_else(|_| "\"\"".into());
                                let msg_j = serde_json::to_string(&e).unwrap_or_else(|_| "\"\"".into());
                                let js = format!("window.__kryonCwsResult && window.__kryonCwsResult({eid_j}, false, {msg_j})");
                                self.engine.execute_script(tid, &js, ScriptTag::MediaAction);
                            }
                            self.show_toast(&format!("Extension install failed: {e}"), ToastKind::Error);
                        }
                    }
                }
                AsyncResult::GoogleOAuthDone(res) => {
                    self.oauth_busy = false;
                    match res {
                        Ok(acct) => {
                            let label = acct.display_name().to_string();
                            let pic_url = acct.picture_url.clone();
                            let _ = acct.save(&self.storage.account_path());
                            self.account = Some(acct);
                            if !pic_url.trim().is_empty() {
                                let dest = self.storage.account_avatar_path();
                                let queue = Arc::clone(&self.async_queue);
                                let hwnd_raw = self.hwnd.0 as isize;
                                std::thread::spawn(move || {
                                    let res = download_avatar(&pic_url, &dest).ok();
                                    if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::AvatarDownloaded(res)); }
                                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                                });
                            }
                            self.show_toast(&format!("Signed in as {label}"), ToastKind::Success);
                            if self.config.google_sync_enabled {
                                self.handle_page_action(PageAction::GoogleSyncNow);
                            }
                        }
                        Err(e) => self.show_toast(&e, ToastKind::Error),
                    }
                }
                AsyncResult::AvatarDownloaded(bytes_opt) => {
                    if let Some(bytes) = bytes_opt {
                        self.account_avatar_img = GdiImage::from_image_bytes(&bytes);
                    }
                }
                AsyncResult::GoogleSyncDone { profile, payload } => {
                    self.sync_busy = false;
                    match profile {
                        Ok(acct) => {
                            let _ = acct.save(&self.storage.account_path());
                            self.account = Some(acct);
                            if let Some(p) = payload {
                                self.bookmarks.items = p.bookmarks;
                                self.history.items = p.history;
                                let _ = self.bookmarks.save(&self.storage.bookmarks_path());
                                let _ = self.history.save(&self.storage.history_path());
                                if !p.theme_id.is_empty() { self.config.theme_id = p.theme_id; }
                                if !p.wallpaper_id.is_empty() { self.config.wallpaper_id = p.wallpaper_id; }
                                if !p.search_engine.is_empty() { self.config.search_engine = p.search_engine; }
                                if !p.language.is_empty() { self.config.language = p.language; self.lang = Lang::from_code(&self.config.language); self.apply_rtl_direction(); self.apply_cue_banner(); self.update_window_title(); }
                                let _ = self.config.save(&self.storage);
                                self.refresh_theme();
                            }
                            self.show_toast(tr(self.lang, "toast_sync_done"), ToastKind::Success);
                        }
                        Err(e) => self.show_toast(&format!("Sync failed: {e}"), ToastKind::Error),
                    }
                }
                AsyncResult::BookmarkFaviconLoaded { host, bytes } => {
                    if let Some(img) = GdiImage::from_image_bytes(&bytes) {
                        if self.host_favicons.len() >= 96 && !self.host_favicons.contains_key(&host) {
                            if let Some(evict) = self.host_favicons.keys().next().cloned() {
                                self.host_favicons.remove(&evict);
                            }
                        }
                        self.host_favicons.insert(host, img);
                    }
                }
                AsyncResult::RegionCropDone { purpose, cropped } => {
                    let Some((w, h, bgra)) = cropped else {
                        return;
                    };
                    if purpose == crate::capture::CapturePurpose::ScreenshotRegion {
                        let _ = crate::capture::copy_bgra_to_clipboard(self.hwnd, w, h, &bgra);
                        match crate::capture::encode_bgra_to_png(w, h, &bgra)
                            .and_then(|png| crate::capture::save_screenshot_png(&self.config.effective_download_dir(), &png, "region"))
                        {
                            Ok(path) => {
                                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("region.png");
                                self.show_toast(&format!("Saved {name} & copied to clipboard"), ToastKind::Success);
                            }
                            Err(e) => self.show_toast(&format!("Region screenshot failed: {e}"), ToastKind::Error),
                        }
                    }
                }
                AsyncResult::FastDlProbed {
                    prompt_id,
                    url,
                    target_path,
                    filename,
                    referer,
                    cookies,
                    proxy_port,
                    probe,
                } => {
                    match probe {
                        Ok(info) if info.is_acceleratable() => {
                            self.engine.resolve_fast_dl_probe(prompt_id, true);
                            let dl_id = self.next_fast_dl_id;
                            self.next_fast_dl_id = self.next_fast_dl_id.saturating_add(1);
                            self.spawn_fast_dl(
                                dl_id,
                                url,
                                target_path,
                                filename,
                                referer,
                                cookies,
                                proxy_port,
                                info,
                                None,
                            );
                        }
                        _ => {
                            self.engine.resolve_fast_dl_probe(prompt_id, false);
                        }
                    }
                }
                AsyncResult::FastDlFinished {
                    id,
                    filename,
                    url,
                    target_path,
                    outcome,
                } => {
                    self.fast_dl_jobs.remove(&id);
                    let path_str = target_path.to_string_lossy().to_string();
                    match outcome {
                        crate::fast_dl::FastDlOutcome::Completed { total_bytes, .. } => {
                            self.downloads.add_or_update(
                                id,
                                filename.clone(),
                                path_str,
                                url,
                                total_bytes as i64,
                                total_bytes as i64,
                                crate::downloads::DownloadState::Completed,
                            );
                            let _ = self.downloads.save(&self.storage.downloads_path());
                            let msg = format!(
                                "Saved {} ({})",
                                filename,
                                crate::downloads::format_bytes(total_bytes as i64)
                            );
                            self.show_toast(&msg, ToastKind::Success);
                            if self.config.windows_notifications {
                                crate::notify::show_windows_notification(
                                    self.hwnd,
                                    "Download completed",
                                    &msg,
                                );
                            }
                        }
                        crate::fast_dl::FastDlOutcome::Paused { received, total_bytes } => {
                            self.downloads.add_or_update(
                                id,
                                filename,
                                path_str,
                                url,
                                received as i64,
                                total_bytes as i64,
                                crate::downloads::DownloadState::Paused,
                            );
                            let _ = self.downloads.save(&self.storage.downloads_path());
                        }
                        crate::fast_dl::FastDlOutcome::Canceled => {
                            self.downloads.add_or_update(
                                id,
                                filename,
                                path_str,
                                url,
                                0,
                                0,
                                crate::downloads::DownloadState::Canceled,
                            );
                            let _ = self.downloads.save(&self.storage.downloads_path());
                        }
                        crate::fast_dl::FastDlOutcome::Failed {
                            error,
                            received,
                            total_bytes,
                        } => {
                            self.downloads.add_or_update(
                                id,
                                filename,
                                path_str,
                                url,
                                received as i64,
                                total_bytes as i64,
                                crate::downloads::DownloadState::Interrupted,
                            );
                            let _ = self.downloads.save(&self.storage.downloads_path());
                            self.show_toast(&format!("Download failed: {error}"), ToastKind::Error);
                        }
                    }
                    self.sync_dl_pill_layout();
                }
                AsyncResult::MediaDownloaded { id, filename, url, result } => {
                    let was_canceled = self.media_jobs.remove(&id).map(|j| j.is_canceled()).unwrap_or(false);
                    match result {
                        Ok((saved_path, bytes)) => {
                            let path_str = saved_path.to_string_lossy().to_string();
                            self.downloads.add_or_update(id, filename.clone(), path_str, url, bytes as i64, bytes as i64, crate::downloads::DownloadState::Completed);
                            let _ = self.downloads.save(&self.storage.downloads_path());
                            let msg = format!("Saved {} ({})", filename, crate::downloads::format_bytes(bytes as i64));
                            self.show_toast(&msg, ToastKind::Success);
                            if self.config.windows_notifications {
                                crate::notify::show_windows_notification(self.hwnd, "Media downloaded", &msg);
                            }
                        }
                        Err(e) => {
                            self.downloads.add_or_update(id, filename, String::new(), url, 0, 0, crate::downloads::DownloadState::Interrupted);
                            let _ = self.downloads.save(&self.storage.downloads_path());
                            if was_canceled || e.to_ascii_lowercase().contains("canceled") {
                                self.show_toast("Media download canceled.", ToastKind::Info);
                            } else {
                                self.show_toast(&format!("Media download failed: {e}"), ToastKind::Error);
                            }
                        }
                    }
                    self.sync_dl_pill_layout();
                }
                AsyncResult::FilterListsUpdated { manual, result } => {
                    self.filter_lists_busy = false;
                    match result {
                        Ok(meta) => {
                            self.filter_lists_status = crate::filter_compiler::format_shield_status(
                                Some(&meta),
                                self.config.easylist_enabled,
                                self.config.easyprivacy_enabled,
                            );
                            self.engine.reload_shield_rules_and_extension();
                            if manual {
                                self.show_toast(
                                    &format!(
                                        "Filter lists updated ({} DNR rules, {} cosmetic).",
                                        meta.dnr_rules,
                                        meta.cosmetic_generic + meta.cosmetic_sites
                                    ),
                                    ToastKind::Success,
                                );
                            }
                        }
                        Err(e) => {
                            if manual {
                                self.show_toast(&format!("Filter list update failed: {e}"), ToastKind::Error);
                            }
                        }
                    }
                }
                AsyncResult::UpdateCheckDone { manual, result } => {
                    self.update_busy = false;
                    match result {
                        Ok(Some(info)) => {
                            self.update_status = format!("Update available: v{}", info.version);
                            self.show_toast(&format!("KryonWeb v{} is available!", info.version), ToastKind::Info);
                            if self.config.windows_notifications {
                                crate::notify::show_windows_notification(
                                    self.hwnd,
                                    "KryonWeb update available",
                                    &format!("KryonWeb v{} is ready to install.", info.version),
                                );
                            }
                            self.update_info = Some(info);
                        }
                        Ok(None) => {
                            self.update_status = format!("Up to date (v{})", env!("CARGO_PKG_VERSION"));
                            self.update_info = None;
                            if manual { self.show_toast(tr(self.lang, "toast_latest_ver"), ToastKind::Success); }
                        }
                        Err(e) => {
                            self.update_status = format!("Check failed: {e}");
                            if manual { self.show_toast(&format!("Update check failed: {e}"), ToastKind::Error); }
                        }
                    }
                }
                AsyncResult::UpdateDownloadDone(res) => {
                    self.update_busy = false;
                    match res {
                        Ok(staged) => {
                            if let Ok(target) = std::env::current_exe() {
                                if let Some(ref mut si) = self.single_instance { si.release(); }
                                let new_ver = self.update_info.as_ref().map(|i| i.version.as_str());
                                match launch_self_replace_and_restart(&staged, &target, std::process::id(), new_ver) {
                                    Ok(()) => {
                                        self.save_state_on_close();
                                        unsafe { let _ = DestroyWindow(self.hwnd); }
                                    }
                                    Err(e) => self.show_toast(&e, ToastKind::Error),
                                }
                            }
                        }
                        Err(e) => {
                            self.update_status = format!("Update failed: {e}");
                            self.show_toast(&format!("Update failed: {e}"), ToastKind::Error);
                        }
                    }
                }
                AsyncResult::OmniSuggestions { seq, query, suggestions } => {
                    if self.edit_focused && seq == self.omni_suggest_seq {
                        self.omni_remote_query = query;
                        self.omni_remote_suggestions = suggestions;
                        self.refresh_omni_suggestions(false);
                    }
                }
            }
        }
        self.invalidate();
    }

    fn process_webview_events(&mut self) {
        let events = self.engine.drain_events();
        let (mut need_paint, mut need_title, mut need_omni) = (false, false, false);
        for ev in events {
            match ev {
                WebViewEvent::EnvReady { is_private } => {
                    let show_tab = if self.welcome_tour.is_some() || is_internal_url(&self.tabs.active().url) {
                        None
                    } else {
                        Some(self.tabs.active().id)
                    };
                    self.engine.on_env_ready(is_private, show_tab, self.layout.content);
                    need_paint = true;
                }
                WebViewEvent::EnvFailed { message, .. } => self.show_notice(&message),
                WebViewEvent::BrowserProcessExited { is_private } => {
                    self.engine.reset_env(is_private);
                }
                WebViewEvent::ControllerInvalidState {
                    is_private,
                    tab_id,
                    url,
                    bounds,
                    message,
                } => {
                    if !self.engine.try_recover_invalid_state(is_private, tab_id, &url, bounds) {
                        self.show_notice(&message);
                    }
                }
                WebViewEvent::NavigationStarting { tab_id, url } => {
                    let act = tab_id == self.tabs.active().id;
                    let origin_changed = self.tabs.tabs().iter().find(|t| t.id == tab_id)
                        .map(|t| t.url != url)
                        .unwrap_or(true);
                    if origin_changed {
                        self.tab_media.remove(&tab_id);
                    }
                    if let Some(t) = self.tabs.by_id_mut(tab_id) { t.is_loading = true; t.url = url; t.blocked_count = 0; }
                    if act { self.start_loading_anim(); need_omni = true; } need_paint = true;
                }
                WebViewEvent::NavigationCompleted { tab_id, can_go_back, can_go_forward } => {
                    let act = tab_id == self.tabs.active().id;
                    let mut rec = None;
                    let mut is_web = false;
                    if let Some(t) = self.tabs.by_id_mut(tab_id) {
                        t.is_loading = false;
                        t.can_go_back = can_go_back;
                        t.can_go_forward = can_go_forward;
                        is_web = !is_internal_url(&t.url);
                        if !t.is_private { rec = Some((t.display_title().to_string(), t.url.clone())); }
                    }
                    if act {
                        self.load_progress = 1.0;
                        if is_web {
                            self.preview_capture_tab_id = Some(tab_id);
                            self.tidy_tab_id = Some(tab_id);
                            unsafe {
                                let _ = SetTimer(Some(self.hwnd), TIMER_CAPTURE_PREVIEW, 550, None);
                                let _ = SetTimer(Some(self.hwnd), TIMER_POST_LOAD_TIDY, 3_500, None);
                            }
                        }
                    }
                    if let Some((tt, uu)) = rec { self.history.record(&tt, &uu); let _ = self.history.save(&self.storage.history_path()); }
                    need_paint = true;
                }
                WebViewEvent::PreviewCaptured { tab_id, png_bytes } => {
                    if let Some(img) = GdiImage::from_png_bytes_scaled(&png_bytes, 320, 186) {
                        if self.tab_previews.len() >= 6 && !self.tab_previews.contains_key(&tab_id) {
                            let active_id = self.tabs.active().id;
                            if let Some(evict) = self.tab_previews.keys().copied().find(|&id| id != active_id) {
                                self.tab_previews.remove(&evict);
                            }
                        }
                        self.tab_previews.insert(tab_id, Rc::new(img));
                        if self.tab_preview_wnd.as_ref().and_then(|p| p.current_tab_id()) == Some(tab_id) {
                            if let Some(idx) = self.tabs.tabs().iter().position(|t| t.id == tab_id) {
                                self.show_tab_preview_for(idx);
                            }
                        }
                    }
                }
                WebViewEvent::InstallStoreExtension { tab_id, ext_id } => {
                    self.start_install_store_extension(ext_id, Some(tab_id));
                }
                WebViewEvent::ExtensionLoaded { path, runtime_id } => {
                    if self.extensions.set_runtime_id_for_path(&path, &runtime_id) {
                        let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                    }
                    let norm = crate::extensions::normalize_path_key(&path);
                    let nav_url = if self
                        .ext_popup_pending_path
                        .as_ref()
                        .map(|(p, _)| crate::extensions::normalize_path_key(p) == norm)
                        .unwrap_or(false)
                    {
                        self.ext_popup_pending_path
                            .take()
                            .map(|(_, page)| format!("chrome-extension://{runtime_id}/{page}"))
                    } else {
                        None
                    };
                    if let Some(url) = nav_url {
                        self.engine.navigate_extension_popup(&url);
                    }
                }
                WebViewEvent::ExtensionLoadFailed { path, message } => {
                    let norm = crate::extensions::normalize_path_key(&path);
                    let name = self
                        .extensions
                        .items
                        .iter()
                        .find(|e| crate::extensions::normalize_path_key(&e.path) == norm)
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| "Extension".to_string());
                    self.show_toast(&format!("{name} failed to load: {message}"), ToastKind::Error);
                }
                WebViewEvent::ExtPopupCloseRequested => {
                    self.close_extension_popup();
                }
                WebViewEvent::FaviconUpdated { tab_id, png_bytes } => {
                    if let Some(img) = GdiImage::from_image_bytes(&png_bytes) {
                        self.tab_favicons.insert(tab_id, img);
                    }
                    if let Some(tab) = self.tabs.tabs().iter().find(|t| t.id == tab_id) {
                        if let Some(host) = crate::blocker::extract_host(&tab.url) {
                            let host_key = host.to_ascii_lowercase();
                            if let Some(himg) = GdiImage::from_image_bytes(&png_bytes) {
                                if self.host_favicons.len() >= 96 && !self.host_favicons.contains_key(&host_key) {
                                    if let Some(evict) = self.host_favicons.keys().next().cloned() {
                                        self.host_favicons.remove(&evict);
                                    }
                                }
                                self.host_favicons.insert(host_key.clone(), himg);
                            }
                            crate::favicon::save_host_favicon(&self.storage.favicons_dir(), &host_key, &png_bytes);
                        }
                    }
                    self.tab_favicon_pngs.insert(tab_id, png_bytes);
                    need_paint = true;
                }
                WebViewEvent::ExtPopupMeasured { width, height } => {
                    if let Some(ph) = self.ext_popup_hwnd {
                        let (ax, ay) = self.ext_popup_anchor_screen;
                        let pw = scale(width.clamp(320, 480) + 2, self.win_dpi);
                        let ph_px = scale(height.clamp(240, 620) + 2, self.win_dpi);
                        let inner = position_extension_popup_window(ph, ax, ay, pw, ph_px);
                        self.engine.resize_extension_popup(inner);
                    }
                }
                WebViewEvent::SourceChanged { tab_id, url } => {
                    let act = tab_id == self.tabs.active().id;
                    let base_changed = self
                        .tabs
                        .tabs()
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| t.url.split('#').next() != url.split('#').next())
                        .unwrap_or(false);
                    if base_changed {
                        self.tab_media.remove(&tab_id);
                    }
                    if let Some(t) = self.tabs.by_id_mut(tab_id) { t.url = url; }
                    if act { need_omni = true; } need_paint = true;
                }
                WebViewEvent::TitleChanged { tab_id, title } => {
                    let act = tab_id == self.tabs.active().id;
                    if let Some(t) = self.tabs.by_id_mut(tab_id) { t.title = title; }
                    if act { need_title = true; } need_paint = true;
                }
                WebViewEvent::HistoryChanged { tab_id, can_go_back, can_go_forward } => { if let Some(t) = self.tabs.by_id_mut(tab_id) { t.can_go_back = can_go_back; t.can_go_forward = can_go_forward; } need_paint = true; }
                WebViewEvent::ZoomFactorChanged { tab_id, zoom_pct } => {
                    if let Some(t) = self.tabs.by_id_mut(tab_id) {
                        t.zoom_pct = zoom_pct;
                    }
                    if tab_id == self.tabs.active().id {
                        let prev = self.zoom_pct;
                        self.zoom_pct = zoom_pct;
                        crate::popup::update_popup_zoom(self.active_popup_hwnd, zoom_pct);
                        if (prev == 100) != (zoom_pct == 100) || (prev >= 100) != (zoom_pct >= 100) {
                            self.update_layout();
                        }
                        need_paint = true;
                    }
                }
                WebViewEvent::NewTabRequested { url, is_private } => self.open_new_tab(&url, is_private),
                WebViewEvent::AdBlocked { tab_id, count } => {
                    self.total_blocked_session = self.total_blocked_session.saturating_add(count as u64);
                    for _ in 0..count {
                        self.carbon.record_blocked_request();
                    }
                    if let Some(t) = self.tabs.by_id_mut(tab_id) {
                        t.blocked_count = t.blocked_count.saturating_add(count);
                    }
                    need_paint = true;
                }
                WebViewEvent::MediaDetected { tab_id, item } => {
                    self.record_tab_media(tab_id, item);
                    if self.panel_open && self.panel_tab == PanelTab::Media && tab_id == self.tabs.active().id {
                        need_paint = true;
                    }
                }
                WebViewEvent::AudioStateChanged { tab_id, playing, muted } => { if let Some(t) = self.tabs.by_id_mut(tab_id) { t.is_playing_audio = playing; t.is_muted = muted; } need_paint = true; }
                WebViewEvent::DownloadUpdated { id, filename, path, url, received, total, state } => {
                    let prev_state = self.downloads.items.iter().find(|d| d.id == id).map(|d| d.state);
                    if prev_state.is_none()
                        && state == crate::downloads::DownloadState::InProgress
                        && id < 1_000_000
                    {
                        self.downloads.remove_retried_entry(
                            &mut self.pending_dl_retries,
                            id,
                            &url,
                            &filename,
                            crate::downloads::now_millis_epoch(),
                        );
                    }
                    let disp_name = if !filename.is_empty() {
                        filename.clone()
                    } else {
                        self.downloads.items.iter().find(|d| d.id == id).map(|d| d.filename.clone()).unwrap_or_else(|| "Download".to_string())
                    };
                    self.downloads.add_or_update(id, filename, path, url, received, total, state);
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    if state == crate::downloads::DownloadState::Completed
                        && prev_state != Some(crate::downloads::DownloadState::Completed)
                        && self.config.windows_notifications
                    {
                        crate::notify::show_windows_notification(
                            self.hwnd,
                            "Download completed",
                            &format!("{} ({})", disp_name, crate::downloads::format_bytes(received.max(total))),
                        );
                    }
                    if prev_state.is_none() && state == crate::downloads::DownloadState::InProgress && (!self.panel_open || self.panel_tab != PanelTab::Downloads) {
                        self.panel_open = true;
                        self.panel_tab = PanelTab::Downloads;
                        self.update_layout();
                    }
                    self.sync_dl_pill_layout();
                    need_paint = true;
                }
                WebViewEvent::ScreenshotCaptured { tab_id: _, purpose, result } => {
                    match result {
                        Ok(png_bytes) => self.handle_captured_png(purpose, png_bytes),
                        Err(e) => self.show_toast(&e, ToastKind::Error),
                    }
                }
                WebViewEvent::AskDownloadPath { prompt_id, suggested_name } => {
                    let chosen = pick_save_file(
                        self.hwnd,
                        "Save Download As",
                        "All Files (*.*)|*.*",
                        &suggested_name,
                    );
                    self.engine.complete_download_prompt(prompt_id, chosen);
                }
                WebViewEvent::StartFastDlProbe {
                    prompt_id,
                    url,
                    target_path,
                    filename,
                    referer,
                    cookies,
                } => {
                    let proxy_port = self.vpn.proxy_port();
                    let queue = Arc::clone(&self.async_queue);
                    let hwnd_raw = self.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let probe = crate::fast_dl::probe_url(
                            &url,
                            cookies.as_deref(),
                            referer.as_deref(),
                            None,
                            proxy_port,
                        );
                        if let Ok(mut q) = queue.lock() {
                            q.push_back(AsyncResult::FastDlProbed {
                                prompt_id,
                                url,
                                target_path,
                                filename,
                                referer,
                                cookies,
                                proxy_port,
                                probe,
                            });
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut _)),
                                WM_APP_ASYNC_RESULT,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
                }
                WebViewEvent::ScriptResult { tab_id, tag, json_result } => { self.handle_script_result(tab_id, tag, &json_result); need_paint = true; }
                WebViewEvent::AcceleratorKey { vk, ctrl, shift, alt } => self.handle_shortcut(vk, ctrl, shift, alt),
                WebViewEvent::ContextMenuRequested {
                    tab_id,
                    screen_x,
                    screen_y,
                    link_url,
                    img_url,
                    selection,
                    is_editable,
                    page_url,
                } => {
                    self.hide_overlays();
                    let (can_go_back, can_go_forward) = self
                        .tabs
                        .tabs()
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| (t.can_go_back, t.can_go_forward))
                        .unwrap_or((false, false));
                    show_popup(
                        self.hwnd,
                        screen_x,
                        screen_y,
                        false,
                        false,
                        PopupKind::WebContext {
                            tab_id,
                            link_url,
                            img_url,
                            selection,
                            is_editable,
                            can_go_back,
                            can_go_forward,
                            page_url,
                        },
                        self.effective_dpi(),
                        self.theme,
                        self.lang,
                        &self.config,
                        &self.extensions,
                        self.zoom_pct,
                        self.engine.memory_usage_mb().1.round() as u32,
                        Rc::clone(&self.popup_result),
                    );
                }
            }
        }
        if need_omni { self.sync_omnibox_text(); }
        if need_title { self.update_window_title(); }
        if need_paint { self.invalidate(); }
    }

    fn handle_script_result(&mut self, tab_id: u64, tag: ScriptTag, json_result: &str) {
        match tag {
            ScriptTag::TranslateSelection => {
                let text: String = serde_json::from_str(json_result).unwrap_or_default();
                if text.trim().is_empty() { self.translate_output = "Select text on the page first.".into(); self.panel_open = true; self.panel_tab = PanelTab::Translate; self.update_layout(); return; }
                self.translate_busy = true;
                let target = self.config.translate_target.clone();
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = translate_text(&text, &target);
                    if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::QuickTranslated(res)); }
                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                });
            }
            ScriptTag::TranslateExtract => {
                let inner: String = serde_json::from_str(json_result).unwrap_or_default();
                let segments: Vec<String> = serde_json::from_str(&inner).unwrap_or_default();
                if segments.is_empty() { return; }
                self.translate_busy = true;
                let target = self.config.translate_target.clone();
                let queue = Arc::clone(&self.async_queue);
                let hwnd_raw = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = translate_segments_batched(&segments, &target, 1600);
                    if let Ok(mut q) = queue.lock() { q.push_back(AsyncResult::PageTranslated { tab_id, result: res }); }
                    unsafe { let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0)); }
                });
            }
            ScriptTag::MediaAction => { self.media_status = format!("Updated ({})", json_result.trim_matches('"')); }
            ScriptTag::MediaScan => {
                let items = crate::media::parse_dom_media_json(json_result);
                let mut added = 0usize;
                for it in items {
                    if self.record_tab_media(tab_id, it) {
                        added += 1;
                    }
                }
                let total = self.tab_media.get(&tab_id).map(|v| v.len()).unwrap_or(0);
                self.media_status = format!("Scan complete: {total} media item(s) ({added} new).");
            }
            ScriptTag::CarbonMeasure => {
                let raw = json_result.trim().trim_matches('"');
                let bytes = raw
                    .parse::<u64>()
                    .or_else(|_| raw.parse::<f64>().map(|v| v.max(0.0).round() as u64))
                    .unwrap_or(0);
                self.carbon.record_page_transfer(bytes);
            }
            ScriptTag::SavePageHtml => {
                let html: String = serde_json::from_str(json_result).unwrap_or_default();
                if html.is_empty() {
                    self.show_toast("Nothing to save on this page.", ToastKind::Warning);
                    return;
                }
                let default_name = {
                    let title = self
                        .tabs
                        .find_index_by_id(tab_id)
                        .and_then(|i| self.tabs.tabs().get(i))
                        .map(|t| t.title.as_str())
                        .unwrap_or("page");
                    let sanitized: String = title
                        .chars()
                        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
                        .take(64)
                        .collect();
                    let trimmed = sanitized.trim();
                    format!("{}.html", if trimmed.is_empty() { "page" } else { trimmed })
                };
                if let Some(path) = pick_save_file(
                    self.hwnd,
                    tr(self.lang, "save_page"),
                    "HTML Files (*.html;*.htm)|*.html;*.htm|All Files (*.*)|*.*",
                    &default_name,
                ) {
                    match crate::config::atomic_write(&path, html.as_bytes()) {
                        Ok(()) => self.show_toast(&format!("Saved page to {}", path.display()), ToastKind::Success),
                        Err(e) => self.show_toast(&format!("Save failed: {e}"), ToastKind::Error),
                    }
                }
            }
            ScriptTag::Autofill => { if json_result == "true" { self.show_notice(tr(self.lang, "toast_autofill_ok")); } }
            ScriptTag::TranslateApply | ScriptTag::TranslateRestore => {}
        }
    }

    fn handle_panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::SwitchTab(t) => {
                self.panel_tab = t;
                self.panel_scroll = 0;
                self.panel_bm_drag = None;
                self.panel_bm_slots.borrow_mut().clear();
            }
            PanelAction::Close => {
                self.panel_open = false;
                self.panel_bm_drag = None;
                self.panel_bm_slots.borrow_mut().clear();
                self.update_layout();
            }
            PanelAction::OpenUrl(url) => self.navigate_active(&url),
            PanelAction::AddCurrentBookmark => self.toggle_bookmark_active(),
            PanelAction::RemoveBookmark(i) => { self.bookmarks.remove(i); let _ = self.bookmarks.save(&self.storage.bookmarks_path()); self.update_layout(); }
            PanelAction::ToggleBookmarkFolder(f) => {
                if !self.collapsed_bm_folders.remove(&f) {
                    self.collapsed_bm_folders.insert(f);
                }
            }
            PanelAction::RemoveHistory(i) => { self.history.remove(i); let _ = self.history.save(&self.storage.history_path()); }
            PanelAction::ClearHistory => { self.history.clear(); let _ = self.history.save(&self.storage.history_path()); }
            PanelAction::PauseDownload(id) => {
                if let Some(job) = self.fast_dl_jobs.get(&id) {
                    job.pause();
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::Paused;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else if let Some(job) = self.media_jobs.get(&id) {
                    job.pause();
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::Paused;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else {
                    self.engine.pause_download(id);
                }
            }
            PanelAction::ResumeDownload(id) => {
                if let Some(item) = self.downloads.items.iter().find(|d| d.id == id).cloned() {
                    if let Some(meta) = crate::fast_dl::load_meta(std::path::Path::new(&item.path)) {
                        let proxy_port = self.vpn.proxy_port();
                        let info = crate::fast_dl::ProbeInfo {
                            total_bytes: meta.total_bytes,
                            supports_ranges: true,
                            etag: meta.etag.clone(),
                            last_modified: meta.last_modified.clone(),
                        };
                        self.spawn_fast_dl(
                            id,
                            meta.url.clone(),
                            std::path::PathBuf::from(&item.path),
                            item.filename.clone(),
                            None,
                            None,
                            proxy_port,
                            info,
                            Some(meta),
                        );
                        self.invalidate();
                        return;
                    }
                }
                if let Some(job) = self.media_jobs.get(&id) {
                    job.resume();
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::InProgress;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else if !self.engine.resume_download(id) {
                    self.show_toast("Download session expired. Use Retry to restart.", ToastKind::Warning);
                }
            }
            PanelAction::CancelDownload(id) => {
                if let Some(job) = self.fast_dl_jobs.remove(&id) {
                    job.cancel();
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::Canceled;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else if id >= crate::fast_dl::FAST_DL_ID_BASE {
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        crate::fast_dl::cleanup_temp_files(std::path::Path::new(&item.path));
                        item.state = crate::downloads::DownloadState::Canceled;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else if let Some(job) = self.media_jobs.get(&id) {
                    job.cancel();
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::Interrupted;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                } else if !self.engine.cancel_download(id) {
                    if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                        item.state = crate::downloads::DownloadState::Canceled;
                    }
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.sync_dl_pill_layout();
                    self.invalidate();
                }
            }
            PanelAction::ToggleDownloadDetails(id) => {
                if let Some(item) = self.downloads.items.iter_mut().find(|d| d.id == id) {
                    item.show_details = !item.show_details;
                }
                self.invalidate();
            }
            PanelAction::RetryDownload(id) => {
                let info = self.downloads.items.iter().find(|d| d.id == id).map(|d| (d.url.clone(), d.filename.clone()));
                if let Some((url, filename)) = info {
                    if !url.is_empty() {
                        if id >= crate::fast_dl::FAST_DL_ID_BASE {
                            let existing_path = self.downloads.items.iter().find(|d| d.id == id).map(|d| d.path.clone()).unwrap_or_default();
                            if !existing_path.is_empty() {
                                if let Some(meta) = crate::fast_dl::load_meta(std::path::Path::new(&existing_path)) {
                                    let proxy_port = self.vpn.proxy_port();
                                    let info = crate::fast_dl::ProbeInfo {
                                        total_bytes: meta.total_bytes,
                                        supports_ranges: true,
                                        etag: meta.etag.clone(),
                                        last_modified: meta.last_modified.clone(),
                                    };
                                    self.spawn_fast_dl(
                                        id,
                                        meta.url.clone(),
                                        std::path::PathBuf::from(&existing_path),
                                        filename,
                                        None,
                                        None,
                                        proxy_port,
                                        info,
                                        Some(meta),
                                    );
                                    self.invalidate();
                                    return;
                                }
                            }
                            let (tid, is_priv, is_internal) = {
                                let t = self.tabs.active();
                                (t.id, t.is_private, is_internal_url(&t.url))
                            };
                            self.pending_dl_retries.retain(|(old_id, _, _)| *old_id != id);
                            self.pending_dl_retries.push((id, url.clone(), crate::downloads::now_millis_epoch()));
                            self.show_toast(&format!("Retrying {}...", filename), ToastKind::Info);
                            self.engine.open_url(tid, &url, is_priv, self.layout.content, !is_internal);
                            return;
                        }
                        if id >= 1_000_000 {
                            self.downloads.remove(id);
                            let dl_id = self.next_media_dl_id;
                            self.next_media_dl_id += 1;
                            let dest_dir = self.config.effective_download_dir();
                            let disp_name = filename.clone();
                            self.downloads.add_or_update(dl_id, disp_name.clone(), String::new(), url.clone(), 0, 0, crate::downloads::DownloadState::InProgress);
                            let _ = self.downloads.save(&self.storage.downloads_path());
                            self.show_toast(&format!("Retrying {}...", disp_name), ToastKind::Info);
                            let job = crate::media::MediaJob::new();
                            self.media_jobs.insert(dl_id, Arc::clone(&job));
                            let queue = Arc::clone(&self.async_queue);
                            let hwnd_raw = self.hwnd.0 as isize;
                            std::thread::spawn(move || {
                                let res = crate::media::download_media_to_dir_with_job(&url, &disp_name, &dest_dir, &job);
                                if let Ok(mut q) = queue.lock() {
                                    q.push_back(AsyncResult::MediaDownloaded {
                                        id: dl_id,
                                        filename: disp_name,
                                        url,
                                        result: res,
                                    });
                                }
                                unsafe {
                                    let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                                }
                            });
                        } else {
                            let (tid, is_priv, is_internal) = {
                                let t = self.tabs.active();
                                (t.id, t.is_private, is_internal_url(&t.url))
                            };
                            self.pending_dl_retries.retain(|(old_id, _, _)| *old_id != id);
                            self.pending_dl_retries.push((id, url.clone(), crate::downloads::now_millis_epoch()));
                            self.show_toast(&format!("Retrying {}...", filename), ToastKind::Info);
                            self.engine.open_url(tid, &url, is_priv, self.layout.content, !is_internal);
                        }
                        self.sync_dl_pill_layout();
                        self.invalidate();
                    }
                }
            }
            PanelAction::RemoveDownload(id) => {
                if let Some(job) = self.fast_dl_jobs.remove(&id) {
                    job.cancel();
                }
                if let Some(item) = self.downloads.items.iter().find(|d| d.id == id) {
                    if item.id >= crate::fast_dl::FAST_DL_ID_BASE && item.state != crate::downloads::DownloadState::Completed {
                        crate::fast_dl::cleanup_temp_files(std::path::Path::new(&item.path));
                    }
                }
                if let Some(job) = self.media_jobs.remove(&id) {
                    job.cancel();
                }
                self.pending_dl_retries.retain(|(old_id, _, _)| *old_id != id);
                self.downloads.remove(id);
                let _ = self.downloads.save(&self.storage.downloads_path());
                self.sync_dl_pill_layout();
                self.invalidate();
            }
            PanelAction::OpenDownload(path) => {
                if is_executable_download(&path) {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&path);
                    let msg = format!("{fname}\n\n{}", tr(self.lang, "warn_open_exec_body"));
                    let confirmed = confirm_dialog(
                        self.hwnd,
                        tr(self.lang, "warn_open_exec_title"),
                        &msg,
                        tr(self.lang, "open_anyway"),
                        tr(self.lang, "cancel"),
                        true,
                        self.theme,
                        self.effective_dpi(),
                    );
                    if !confirmed {
                        return;
                    }
                }
                unsafe { ShellExecuteW(Some(self.hwnd), w!("open"), &HSTRING::from(path), None, None, SW_SHOW); }
            }
            PanelAction::OpenDownloadFolder(path) => unsafe { ShellExecuteW(Some(self.hwnd), w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{path}\"")), None, SW_SHOW); },
            PanelAction::ClearDownloads => { self.downloads.clear_finished(); let _ = self.downloads.save(&self.storage.downloads_path()); self.sync_dl_pill_layout(); }
            PanelAction::AddPassword => {
                if self.passwords.load_error.is_some() {
                    self.show_toast(tr(self.lang, "toast_vault_locked"), ToastKind::Error);
                    return;
                }
                let def_url = self.tabs.active().url.clone();
                if let Some(url) = self.prompt(tr(self.lang, "prompt_add_password"), tr(self.lang, "prompt_website_url"), if is_internal_url(&def_url) { "https://" } else { &def_url }) {
                    if let Some(user) = self.prompt(tr(self.lang, "prompt_add_password"), tr(self.lang, "prompt_username"), "") {
                        if let Some(pass) = self.prompt_secret(tr(self.lang, "prompt_add_password"), tr(self.lang, "prompt_password")) {
                            let name = crate::blocker::extract_host(&url).unwrap_or(&url).to_string();
                            self.passwords.add(name, url, user, pass);
                            if let Err(err) = self.passwords.save(&self.storage.vault_path()) {
                                self.show_toast(&err, ToastKind::Error);
                            }
                        }
                    }
                }
            }
            PanelAction::ImportPasswordsCsv => {
                if self.passwords.load_error.is_some() {
                    self.show_toast(tr(self.lang, "toast_vault_locked"), ToastKind::Error);
                    return;
                }
                if let Some(path) = pick_file(self.hwnd, "Import Passwords CSV", "CSV Files (*.csv)|*.csv|All Files (*.*)|*.*") {
                    match fs::read(&path) {
                        Ok(bytes) => {
                            let csv = String::from_utf8_lossy(&bytes);
                            let added = self.passwords.import_csv(&csv);
                            if let Err(err) = self.passwords.save(&self.storage.vault_path()) {
                                self.show_toast(&err, ToastKind::Error);
                            } else {
                                let kind = if added > 0 { ToastKind::Success } else { ToastKind::Warning };
                                self.show_toast(&format!("Imported {added} password(s) into encrypted vault."), kind);
                            }
                        }
                        Err(e) => self.show_toast(&format!("Failed to read CSV file: {e}"), ToastKind::Error),
                    }
                }
            }
            PanelAction::CopyPasswordUser(i) => { if let Some(e) = self.passwords.entries.get(i) { copy_to_clipboard(self.hwnd, &e.username); } }
            PanelAction::CopyPasswordPass(i) => {
                if let Some(e) = self.passwords.entries.get(i) {
                    let pw = e.password.clone();
                    if copy_to_clipboard(self.hwnd, &pw) {
                        self.last_copied_password = Some(pw);
                        unsafe {
                            let _ = SetTimer(Some(self.hwnd), TIMER_CLIPBOARD_CLEAR, 30_000, None);
                        }
                    }
                }
            }
            PanelAction::AutofillPassword(i) => {
                let active_url = self.tabs.active().url.clone();
                if let Some(e) = self.passwords.entries.get(i) {
                    if !entry_matches_url(e, &active_url) {
                        self.show_toast(tr(self.lang, "toast_autofill_mismatch"), ToastKind::Warning);
                    } else {
                        self.engine.execute_script(self.tabs.active().id, &build_autofill_script(&e.username, &e.password), ScriptTag::Autofill);
                    }
                }
            }
            PanelAction::RemovePassword(i) => {
                if self.passwords.load_error.is_some() {
                    self.show_toast(tr(self.lang, "toast_vault_locked"), ToastKind::Error);
                    return;
                }
                self.passwords.remove(i);
                if let Err(err) = self.passwords.save(&self.storage.vault_path()) {
                    self.show_toast(&err, ToastKind::Error);
                }
            }
            PanelAction::SetTranslateTarget(code) => { self.config.translate_target = code; let _ = self.config.save(&self.storage); }
            PanelAction::TranslatePage => { if !is_internal_url(&self.tabs.active().url) { self.engine.execute_script(self.tabs.active().id, EXTRACT_PAGE_SEGMENTS_JS, ScriptTag::TranslateExtract); } }
            PanelAction::RestoreOriginalPage => { self.engine.execute_script(self.tabs.active().id, RESTORE_ORIGINAL_JS, ScriptTag::TranslateRestore); self.translate_output = "Restored original text.".into(); }
            PanelAction::QuickTranslateSelection => { self.engine.execute_script(self.tabs.active().id, GET_SELECTION_JS, ScriptTag::TranslateSelection); }
            PanelAction::CopyTranslateOutput => { copy_to_clipboard(self.hwnd, &self.translate_output); }
            PanelAction::MediaPlayPause => { self.engine.execute_script(self.tabs.active().id, r#"(() => { const m = document.querySelector('video,audio'); if (!m) return 'no media'; if (m.paused) { m.play(); return 'playing'; } else { m.pause(); return 'paused'; } })()"#, ScriptTag::MediaAction); }
            PanelAction::MediaMute => { let id = self.tabs.active().id; if let Some(m) = self.engine.toggle_mute(id) { if let Some(t) = self.tabs.by_id_mut(id) { t.is_muted = m; } self.media_status = if m { "Tab muted".into() } else { "Tab unmuted".into() }; } }
            PanelAction::MediaPiP => { self.engine.execute_script(self.tabs.active().id, r#"(() => { const v = document.querySelector('video'); if (!v) return 'no video'; if (document.pictureInPictureElement) { document.exitPictureInPicture(); return 'pip off'; } else if (v.requestPictureInPicture) { v.requestPictureInPicture(); return 'pip on'; } return 'unsupported'; })()"#, ScriptTag::MediaAction); }
            PanelAction::MediaSpeed(spd) => { self.engine.execute_script(self.tabs.active().id, &format!(r#"(() => {{ const m = document.querySelector('video,audio'); if (!m) return 'no media'; m.playbackRate = {spd}; return '{spd}x'; }})()"#), ScriptTag::MediaAction); }
            PanelAction::ScanPageMedia => {
                let tid = self.tabs.active().id;
                self.media_status = "Scanning page media...".to_string();
                self.engine.execute_script(tid, crate::media::SCAN_MEDIA_JS, ScriptTag::MediaScan);
            }
            PanelAction::DownloadMedia(i) => {
                let tid = self.tabs.active().id;
                if let Some(item) = self.tab_media.get(&tid).and_then(|v| v.get(i)).cloned() {
                    let chosen_path = if self.config.ask_download_location {
                        match pick_save_file(
                            self.hwnd,
                            "Save Media As",
                            "All Files (*.*)|*.*",
                            &item.filename,
                        ) {
                            Some(p) => Some(p),
                            None => return,
                        }
                    } else {
                        None
                    };
                    let dl_id = self.next_media_dl_id;
                    self.next_media_dl_id += 1;
                    let dest_dir = self.config.effective_download_dir();
                    let disp_name = chosen_path
                        .as_ref()
                        .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(|s| s.to_string()))
                        .unwrap_or_else(|| item.filename.clone());
                    self.downloads.add_or_update(dl_id, disp_name.clone(), String::new(), item.url.clone(), 0, 0, crate::downloads::DownloadState::InProgress);
                    let _ = self.downloads.save(&self.storage.downloads_path());
                    self.show_toast(&format!("Downloading {}...", disp_name), ToastKind::Info);
                    let job = crate::media::MediaJob::new();
                    self.media_jobs.insert(dl_id, Arc::clone(&job));
                    let queue = Arc::clone(&self.async_queue);
                    let hwnd_raw = self.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let res = match chosen_path {
                            Some(p) => crate::media::download_media_to_path_with_job(&item.url, &p, &job),
                            None => crate::media::download_media_to_dir_with_job(&item.url, &item.filename, &dest_dir, &job),
                        };
                        if let Ok(mut q) = queue.lock() {
                            q.push_back(AsyncResult::MediaDownloaded {
                                id: dl_id,
                                filename: disp_name,
                                url: item.url,
                                result: res,
                            });
                        }
                        unsafe {
                            let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                        }
                    });
                }
            }
            PanelAction::CopyMediaUrl(i) => {
                let tid = self.tabs.active().id;
                if let Some(item) = self.tab_media.get(&tid).and_then(|v| v.get(i)) {
                    copy_to_clipboard(self.hwnd, &item.url);
                    self.show_toast("Media URL copied to clipboard.", ToastKind::Success);
                }
            }
            PanelAction::AddNote => { if let Some(txt) = self.prompt(tr(self.lang, "prompt_quick_note"), tr(self.lang, "prompt_enter_note"), "") { self.notes.add(txt); let _ = self.notes.save(&self.storage.notes_path()); } }
            PanelAction::CopyNote(i) => { if let Some(n) = self.notes.items.get(i) { copy_to_clipboard(self.hwnd, &n.text); } }
            PanelAction::RemoveNote(i) => { self.notes.remove(i); let _ = self.notes.save(&self.storage.notes_path()); }
            PanelAction::InstallExtensionStore => {
                if let Some(input) = self.prompt(tr(self.lang, "prompt_install_ext_title"), tr(self.lang, "prompt_install_ext_lbl"), "") {
                    if let Some(ext_id) = extract_extension_id(&input) {
                        self.start_install_store_extension(ext_id, None);
                    } else {
                        self.show_notice(tr(self.lang, "toast_invalid_ext_id"));
                    }
                }
            }
            PanelAction::InstallExtensionCrx => {
                if let Some(path) = pick_file(self.hwnd, "Install Local .CRX Extension", "CRX Extensions (*.crx)|*.crx|ZIP Archives (*.zip)|*.zip") {
                    if let Ok(ext_dir) = self.storage.ensure_extensions_dir() {
                        self.push_async(AsyncResult::ExtensionInstalled {
                            source_tab_id: None,
                            ext_id: None,
                            result: install_local_crx(&path, &ext_dir),
                        });
                    }
                }
            }
            PanelAction::ToggleExtension(i) => {
                if let Some(en) = self.extensions.toggle(i) {
                    let path = self.extensions.items[i].path.clone();
                    let _ = self.extensions.save(&self.storage.extensions_manifest_path());
                    self.engine.set_extension_enabled(&path, en);
                    self.update_layout();
                }
            }
            PanelAction::RemoveExtension(i) => self.remove_extension_safe(i),
            PanelAction::SetTheme(id) => { self.config.theme_id = id; let _ = self.config.save(&self.storage); self.refresh_theme(); }
            PanelAction::SetLanguage(code) => {
                self.config.language = code.clone();
                self.lang = Lang::from_code(&code);
                self.engine.set_language(code);
                for tab in self.tabs.tabs_mut() {
                    if let Some(title) = localized_internal_tab_title(self.lang, &tab.url, tab.is_private) {
                        tab.title = title;
                    }
                }
                self.apply_rtl_direction();
                self.apply_cue_banner();
                self.update_window_title();
                let _ = self.config.save(&self.storage);
            }
            PanelAction::SetSearchEngine(val) => { self.config.search_engine = val; let _ = self.config.save(&self.storage); }
            PanelAction::SetDoh(id) => {
                if id == "custom" {
                    self.handle_page_action(PageAction::SetCustomDoh);
                } else {
                    self.config.doh_provider = id.clone();
                    self.engine.set_doh(id, self.config.custom_doh_url.clone());
                    let _ = self.config.save(&self.storage);
                    if self.engine.is_env_initialized() {
                        self.show_toast("Restart KryonWeb to apply DNS (DoH) settings.", ToastKind::Info);
                    }
                }
            }
            PanelAction::SetEmberTimeout(m) => { self.config.ember_timeout_mins = m; let _ = self.config.save(&self.storage); }
            PanelAction::ToggleAdBlock => { self.config.adblock_enabled = !self.config.adblock_enabled; self.engine.set_adblock_enabled(self.config.adblock_enabled); let _ = self.config.save(&self.storage); }
            PanelAction::ToggleCosmeticAdBlock => { self.config.cosmetic_adblock = !self.config.cosmetic_adblock; self.engine.set_cosmetic_enabled(self.config.cosmetic_adblock); let _ = self.config.save(&self.storage); }
            PanelAction::ToggleVerticalTabs => {
                let next = if self.config.effective_tab_layout() == "vertical" { "safari" } else { "vertical" };
                self.config.tab_layout = next.to_string();
                self.config.vertical_tabs = next == "vertical";
                let _ = self.config.save(&self.storage);
                self.update_layout();
            }
            PanelAction::ToggleBookmarksBar => { self.config.show_bookmarks_bar = !self.config.show_bookmarks_bar; let _ = self.config.save(&self.storage); self.update_layout(); }
            PanelAction::ToggleRestoreSession => { self.config.restore_session = !self.config.restore_session; let _ = self.config.save(&self.storage); }
            PanelAction::ToggleExtensionsEnabled => {
                self.config.extensions_enabled = !self.config.extensions_enabled;
                self.engine.set_extensions_enabled(self.config.extensions_enabled);
                let _ = self.config.save(&self.storage);
                self.update_layout();
                if self.engine.is_env_initialized() {
                    self.show_toast("Restart KryonWeb to fully apply extension setting.", ToastKind::Info);
                }
            }
            PanelAction::OpenDataFolder => { let _ = self.storage.ensure_root(); unsafe { ShellExecuteW(Some(self.hwnd), w!("open"), &HSTRING::from(self.storage.root.as_os_str()), None, None, SW_SHOW); } }
        }
        self.invalidate();
    }

    fn show_toast(&mut self, msg: &str, kind: ToastKind) {
        let cleaned = msg.replace('\n', "  ");
        let compact: String = if cleaned.chars().count() > 220 {
            let mut s: String = cleaned.chars().take(217).collect();
            s.push_str("...");
            s
        } else {
            cleaned
        };
        self.toast_msg = Some((compact, kind));
        let duration_ms = match kind {
            ToastKind::Error => 5_000,
            ToastKind::Warning => 4_200,
            _ => 3_600,
        };
        unsafe { let _ = SetTimer(Some(self.hwnd), TIMER_TOAST, duration_ms, None); }
        self.sync_toast_window();
        self.invalidate();
    }

    fn sync_toast_window(&mut self) {
        let eff_dpi = self.effective_dpi();
        if let Some(ref mut tw) = self.toast_wnd {
            if let Some((ref msg, kind)) = self.toast_msg {
                tw.show(self.hwnd, self.layout.width, self.layout.height, msg, kind, eff_dpi, self.theme);
            } else {
                tw.hide();
            }
        }
    }

    fn hide_toast_window(&mut self) {
        if let Some(ref mut tw) = self.toast_wnd {
            tw.hide();
        }
    }

    fn show_notice(&mut self, msg: &str) {
        self.show_toast(msg, ToastKind::Info);
    }

    fn refresh_default_browser_status(&mut self) -> bool {
        let (reg, def) = default_browser::status();
        let changed = reg != self.is_browser_registered || def != self.is_default_browser;
        self.is_browser_registered = reg;
        self.is_default_browser = def;
        changed
    }

    fn start_welcome_tour(&mut self, is_replay: bool) {
        self.hide_overlays();
        self.close_extension_popup();
        self.engine.hide_all();
        self.page_hover_idx = None;
        self.hover = HitTarget::None;
        self.welcome_tour = Some(WelcomeTour::new(is_replay, self.config.reduced_motion));
        self.update_layout();
        self.ensure_tour_timer();
        self.invalidate();
    }

    fn close_welcome_tour(&mut self, mark_welcomed: bool) {
        let Some(tour) = self.welcome_tour.take() else { return };
        self.stop_tour_timer();
        if mark_welcomed && !tour.is_replay() && !self.config.welcomed {
            self.config.welcomed = true;
            let _ = self.config.save(&self.storage);
        }
        self.update_layout();
        self.sync_active_webview_visibility();
        self.invalidate();
    }

    fn ensure_tour_timer(&mut self) {
        let needs = self.welcome_tour.as_ref().is_some_and(|t| t.needs_animation());
        if needs && !self.tour_timer_active {
            unsafe { let _ = SetTimer(Some(self.hwnd), TIMER_TOUR_ANIM, TOUR_FPS_INTERVAL_MS, None); }
            self.tour_timer_active = true;
        } else if !needs && self.tour_timer_active {
            self.stop_tour_timer();
        }
    }

    fn stop_tour_timer(&mut self) {
        if self.tour_timer_active {
            unsafe { let _ = KillTimer(Some(self.hwnd), TIMER_TOUR_ANIM); }
            self.tour_timer_active = false;
        }
    }

    fn tick_tour_anim(&mut self) {
        let keep = match self.welcome_tour.as_mut() {
            Some(tour) => tour.tick(),
            None => false,
        };
        if !keep {
            self.stop_tour_timer();
        }
        self.invalidate();
    }

    fn handle_tour_action(&mut self, action: TourAction) {
        match action {
            TourAction::WinMin => {
                unsafe { let _ = ShowWindow(self.hwnd, SW_MINIMIZE); }
                return;
            }
            TourAction::WinMax => {
                unsafe { let _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                return;
            }
            TourAction::WinClose => {
                unsafe { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                return;
            }
            TourAction::SetLanguage(code) => self.handle_page_action(PageAction::SetLanguage(code)),
            TourAction::SetWallpaper(id) => self.handle_page_action(PageAction::SetWallpaper(id)),
            TourAction::WallpaperPagePrev => {
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.prev_wp_page();
                }
            }
            TourAction::WallpaperPageNext => {
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.next_wp_page();
                }
            }
            TourAction::SetTheme(id) => self.handle_page_action(PageAction::SetTheme(id)),
            TourAction::SetColorMode(mode) => self.handle_page_action(PageAction::SetColorMode(mode)),
            TourAction::SetSearchEngine(val) => self.handle_page_action(PageAction::SetSearchEngine(val)),
            TourAction::SetMemoryLimit(mb) => self.handle_page_action(PageAction::SetMemoryLimit(mb)),
            TourAction::ToggleAdBlock => self.handle_page_action(PageAction::ToggleAdBlock),
            TourAction::ToggleRestoreSession => self.handle_page_action(PageAction::ToggleRestoreSession),
            TourAction::ToggleBookmarksBar => self.handle_page_action(PageAction::ToggleBookmarksBar),
            TourAction::GoogleSignIn => self.handle_page_action(PageAction::GoogleSignIn),
            TourAction::GoogleSignOut => self.handle_page_action(PageAction::GoogleSignOut),
            TourAction::NextStep => {
                let advanced = self.welcome_tour.as_mut().map(|t| t.next_step()).unwrap_or(false);
                if !advanced {
                    self.close_welcome_tour(true);
                    return;
                }
            }
            TourAction::PrevStep => {
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.prev_step();
                }
            }
            TourAction::GoToStep(step) => {
                if let Some(ref mut tour) = self.welcome_tour {
                    tour.set_step(step);
                }
            }
            TourAction::Finish | TourAction::Skip => {
                self.close_welcome_tour(true);
                return;
            }
        }
        if let Some(ref mut tour) = self.welcome_tour {
            tour.wake();
        }
        self.ensure_tour_timer();
        self.invalidate();
    }

    fn prompt(&self, title: &str, label: &str, default_value: &str) -> Option<String> {
        prompt_input(self.hwnd, title, label, default_value, self.theme, self.lang, self.effective_dpi())
    }

    fn prompt_secret(&self, title: &str, label: &str) -> Option<String> {
        prompt_password(self.hwnd, title, label, self.theme, self.lang, self.effective_dpi())
    }

    fn show_tab_context_menu(&mut self, index: usize, screen_x: i32, screen_y: i32) {
        self.hide_overlays();
        let Some(tab) = self.tabs.tabs().get(index) else { return };
        let (is_pinned, is_muted) = (tab.is_pinned, tab.is_muted);
        let existing_groups: Vec<(u32, String, usize)> = self
            .tabs
            .groups()
            .iter()
            .map(|g| (g.id, g.name.clone(), g.color_idx))
            .collect();
        show_popup(
            self.hwnd,
            screen_x,
            screen_y,
            false,
            false,
            PopupKind::TabContext {
                index,
                is_pinned,
                is_muted,
                existing_groups,
            },
            self.effective_dpi(),
            self.theme,
            self.lang,
            &self.config,
            &self.extensions,
            self.zoom_pct,
            self.engine.memory_usage_mb().1.round() as u32,
            Rc::clone(&self.popup_result),
        );
    }

    fn show_bookmark_context_menu(&mut self, target: BookmarkContextTarget, screen_x: i32, screen_y: i32) {
        self.hide_overlays();
        self.bm_ctx_anchor_screen = (screen_x, screen_y);
        let has_clipboard = self.bm_clipboard.is_some();
        show_popup(
            self.hwnd,
            screen_x,
            screen_y,
            false,
            false,
            PopupKind::BookmarkContext { target, has_clipboard },
            self.effective_dpi(),
            self.theme,
            self.lang,
            &self.config,
            &self.extensions,
            self.zoom_pct,
            self.engine.memory_usage_mb().1.round() as u32,
            Rc::clone(&self.popup_result),
        );
    }

    fn save_state_on_close(&mut self) {
        let has_other = self.webapp.is_none()
            && crate::instance::has_other_instance_window(&self.storage.root, self.hwnd);
        if self.webapp.is_none() && !self.is_private_window && (!self.is_secondary_window || !has_other) {
            let mut ws = WindowState::load(&self.storage.window_state_path());
            unsafe {
                let zoomed = IsZoomed(self.hwnd).as_bool();
                let mut wr = RECT::default();
                let current_rect = GetWindowRect(self.hwnd, &mut wr).ok().map(|_| wr);
                let (maximized, normal_rect) = resolve_close_window_geometry(
                    self.fullscreen,
                    zoomed,
                    self.saved_placement.map(|p| p.showCmd),
                    self.saved_placement.map(|p| p.rcNormalPosition),
                    current_rect,
                );
                ws.maximized = maximized;
                if let Some(r) = normal_rect {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    if w >= 600 && h >= 400 {
                        ws.x = r.left;
                        ws.y = r.top;
                        ws.width = w;
                        ws.height = h;
                    }
                }
            }
            let _ = ws.save(&self.storage.window_state_path());
        }
        // Do NOT rewrite config.json on close: settings already persist immediately on change,
        // and writing stale in-memory config would clobber changes made in other windows.
        if self.config.restore_session && !self.skip_session_save {
            let exported = self.tabs.export_session();
            if !self.is_secondary_window {
                let _ = save_session(&self.storage.session_path(), &exported);
            } else if !has_other {
                let existing = load_session(&self.storage.session_path());
                let merged = crate::tab::merge_session_tabs(&existing, &exported);
                if !merged.is_empty() && merged != existing {
                    let _ = save_session(&self.storage.session_path(), &merged);
                }
            }
        }
    }

    fn compute_bookmark_drag_target(&self, drag: &BookmarkDragState) -> (TabDragVisual, BookmarkDropAction) {
        let mut vis = TabDragVisual::default();
        if !drag.active {
            return (vis, BookmarkDropAction::None);
        }
        let dpi = self.effective_dpi();
        let bar_th = scale(3, dpi).max(2);
        let x = drag.cur_x;
        let y = drag.cur_y;
        match drag.src {
            BookmarkBarEntry::Bookmark(idx) => vis.dragging_bm_item = Some(idx),
            BookmarkBarEntry::Folder(_) => vis.dragging_bm_folder = drag.src_folder_layout_idx,
        }

        // Dropping a bookmark into the middle 60% of a visible folder moves it into that folder.
        if let BookmarkBarEntry::Bookmark(bm_idx) = drag.src {
            for (i, (name, frc)) in self.layout.bookmark_folders.iter().enumerate() {
                if contains(frc, x, y) {
                    let w = (frc.right - frc.left).max(1);
                    let left_band = frc.left + w / 5;
                    let right_band = frc.right - w / 5;
                    if x >= left_band && x < right_band {
                        vis.bm_highlight_folder = Some(i);
                        return (
                            vis,
                            BookmarkDropAction::MoveToFolder {
                                bm_idx,
                                folder: name.clone(),
                            },
                        );
                    }
                }
            }
        }

        // Collect all visible top-bar entries sorted left-to-right.
        let mut items: Vec<(BookmarkBarEntry, RECT)> =
            Vec::with_capacity(self.layout.bookmark_folders.len() + self.layout.bookmark_items.len());
        for (name, frc) in &self.layout.bookmark_folders {
            items.push((BookmarkBarEntry::Folder(name.clone()), *frc));
        }
        for br in &self.layout.bookmark_items {
            items.push((BookmarkBarEntry::Bookmark(br.index), br.bounds));
        }
        items.sort_by_key(|(_, rc)| rc.left);
        if items.is_empty() {
            return (vis, BookmarkDropAction::None);
        }

        // Dropping on the ">>" overflow button sends the entry to the end of the bar.
        if self.layout.bookmark_overflow_btn.right > self.layout.bookmark_overflow_btn.left
            && contains(&self.layout.bookmark_overflow_btn, x, y)
        {
            let orc = self.layout.bookmark_overflow_btn;
            vis.bm_drop_bar = Some(RECT {
                left: orc.left - bar_th - 1,
                top: orc.top + 2,
                right: orc.left - 1,
                bottom: orc.bottom - 2,
            });
            return (
                vis,
                BookmarkDropAction::Reorder {
                    src: drag.src.clone(),
                    insert_before: None,
                },
            );
        }

        for (entry, rc) in &items {
            if x < (rc.left + rc.right) / 2 {
                vis.bm_drop_bar = Some(RECT {
                    left: rc.left - bar_th - 1,
                    top: rc.top + 2,
                    right: rc.left - 1,
                    bottom: rc.bottom - 2,
                });
                return (
                    vis,
                    BookmarkDropAction::Reorder {
                        src: drag.src.clone(),
                        insert_before: Some(entry.clone()),
                    },
                );
            }
        }

        let (_, last_rc) = items.last().unwrap();
        vis.bm_drop_bar = Some(RECT {
            left: last_rc.right + 1,
            top: last_rc.top + 2,
            right: last_rc.right + 1 + bar_th,
            bottom: last_rc.bottom - 2,
        });
        let insert_before = self.layout.bookmark_overflow_entries.first().cloned();
        (
            vis,
            BookmarkDropAction::Reorder {
                src: drag.src.clone(),
                insert_before,
            },
        )
    }

    fn compute_panel_bm_drag_target(
        &self,
        drag: &PanelBmDragState,
    ) -> (PanelBmDragVisual, PanelBmDropAction) {
        let mut vis = PanelBmDragVisual::default();
        if !drag.active {
            return (vis, PanelBmDropAction::None);
        }
        vis.dragging = Some(drag.src.clone());
        let slots = self.panel_bm_slots.borrow();
        if slots.is_empty() {
            return (vis, PanelBmDropAction::None);
        }
        let y = drag.cur_y;
        let line_left = self.layout.side_panel.left + scale(12, self.effective_dpi());
        let line_right = self.layout.side_panel.right - scale(18, self.effective_dpi());

        let to_top_entry = |item: &PanelBmDragItem| match item {
            PanelBmDragItem::Bookmark(idx) => BookmarkBarEntry::Bookmark(*idx),
            PanelBmDragItem::Folder(name) => BookmarkBarEntry::Folder(name.clone()),
        };

        // 1. Check if pointer is directly inside a slot
        for (si, slot) in slots.iter().enumerate() {
            if y < slot.rect.top || y >= slot.rect.bottom {
                continue;
            }
            let h = (slot.rect.bottom - slot.rect.top).max(1);
            let rel_y = y - slot.rect.top;
            let mid = (slot.rect.top + slot.rect.bottom) / 2;

            match (&drag.src, &slot.item) {
                // Dragging a bookmark onto a folder header
                (PanelBmDragItem::Bookmark(bm_idx), PanelBmDragItem::Folder(folder_name)) => {
                    let top_band = h / 5;
                    let bot_band = h - h / 5;
                    if rel_y >= top_band && rel_y < bot_band {
                        // Middle 60% -> drop INTO folder
                        vis.highlight_folder = Some(folder_name.clone());
                        return (
                            vis,
                            PanelBmDropAction::MoveToFolder {
                                bm_idx: *bm_idx,
                                folder: folder_name.clone(),
                            },
                        );
                    }
                    let before = rel_y < top_band;
                    if before {
                        vis.drop_line = Some((line_left, line_right, slot.rect.top - 2));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Bookmark(*bm_idx),
                                insert_before: Some(BookmarkBarEntry::Folder(folder_name.clone())),
                            },
                        );
                    } else {
                        vis.drop_line = Some((line_left, line_right, slot.rect.bottom + 2));
                        let next_top = slots[si + 1..]
                            .iter()
                            .find(|s| s.parent_folder.is_empty())
                            .map(|s| to_top_entry(&s.item));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Bookmark(*bm_idx),
                                insert_before: next_top,
                            },
                        );
                    }
                }
                // Dragging a folder onto another folder header
                (PanelBmDragItem::Folder(src_folder), PanelBmDragItem::Folder(target_folder)) => {
                    if src_folder.eq_ignore_ascii_case(target_folder) {
                        return (vis, PanelBmDropAction::None);
                    }
                    if y < mid {
                        vis.drop_line = Some((line_left, line_right, slot.rect.top - 2));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Folder(src_folder.clone()),
                                insert_before: Some(BookmarkBarEntry::Folder(target_folder.clone())),
                            },
                        );
                    } else {
                        vis.drop_line = Some((line_left, line_right, slot.rect.bottom + 2));
                        let next_top = slots[si + 1..]
                            .iter()
                            .find(|s| s.parent_folder.is_empty())
                            .map(|s| to_top_entry(&s.item));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Folder(src_folder.clone()),
                                insert_before: next_top,
                            },
                        );
                    }
                }
                // Dragging a folder onto a root bookmark
                (PanelBmDragItem::Folder(src_folder), PanelBmDragItem::Bookmark(target_idx))
                    if slot.parent_folder.is_empty() =>
                {
                    if y < mid {
                        vis.drop_line = Some((line_left, line_right, slot.rect.top - 2));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Folder(src_folder.clone()),
                                insert_before: Some(BookmarkBarEntry::Bookmark(*target_idx)),
                            },
                        );
                    } else {
                        vis.drop_line = Some((line_left, line_right, slot.rect.bottom + 2));
                        let next_top = slots[si + 1..]
                            .iter()
                            .find(|s| s.parent_folder.is_empty())
                            .map(|s| to_top_entry(&s.item));
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Folder(src_folder.clone()),
                                insert_before: next_top,
                            },
                        );
                    }
                }
                // Dragging a bookmark onto another bookmark
                (PanelBmDragItem::Bookmark(src_idx), PanelBmDragItem::Bookmark(target_idx)) => {
                    if src_idx == target_idx {
                        return (vis, PanelBmDropAction::None);
                    }
                    let before = y < mid;
                    let drop_y = if before {
                        slot.rect.top - 2
                    } else {
                        slot.rect.bottom + 2
                    };
                    let indent = if slot.parent_folder.is_empty() {
                        0
                    } else {
                        scale(10, self.effective_dpi())
                    };
                    vis.drop_line = Some((line_left + indent, line_right, drop_y));

                    let target_folder = &slot.parent_folder;
                    if target_folder.is_empty() {
                        // Moving/reordering at root
                        let insert_before = if before {
                            Some(BookmarkBarEntry::Bookmark(*target_idx))
                        } else {
                            slots[si + 1..]
                                .iter()
                                .find(|s| s.parent_folder.is_empty())
                                .map(|s| to_top_entry(&s.item))
                        };
                        return (
                            vis,
                            PanelBmDropAction::ReorderTop {
                                src: BookmarkBarEntry::Bookmark(*src_idx),
                                insert_before,
                            },
                        );
                    } else if drag.src_parent_folder.eq_ignore_ascii_case(target_folder) {
                        // Reordering inside same folder
                        let src_url = self
                            .bookmarks
                            .items
                            .get(*src_idx)
                            .map(|b| b.url.clone())
                            .unwrap_or_default();
                        let target_url = self
                            .bookmarks
                            .items
                            .get(*target_idx)
                            .map(|b| b.url.clone());
                        let insert_before_url = if before {
                            target_url
                        } else {
                            slots[si + 1..]
                                .iter()
                                .find(|s| s.parent_folder.eq_ignore_ascii_case(target_folder))
                                .and_then(|s| match s.item {
                                    PanelBmDragItem::Bookmark(idx) => {
                                        self.bookmarks.items.get(idx).map(|b| b.url.clone())
                                    }
                                    _ => None,
                                })
                        };
                        return (
                            vis,
                            PanelBmDropAction::ReorderInFolder {
                                folder: target_folder.clone(),
                                src_url,
                                insert_before_url,
                            },
                        );
                    } else {
                        // Moving bookmark into another folder at target position
                        let target_url = self
                            .bookmarks
                            .items
                            .get(*target_idx)
                            .map(|b| b.url.clone());
                        let insert_before_url = if before {
                            target_url
                        } else {
                            slots[si + 1..]
                                .iter()
                                .find(|s| s.parent_folder.eq_ignore_ascii_case(target_folder))
                                .and_then(|s| match s.item {
                                    PanelBmDragItem::Bookmark(idx) => {
                                        self.bookmarks.items.get(idx).map(|b| b.url.clone())
                                    }
                                    _ => None,
                                })
                        };
                        return (
                            vis,
                            PanelBmDropAction::MoveToFolderAndReorder {
                                bm_idx: *src_idx,
                                folder: target_folder.clone(),
                                insert_before_url,
                            },
                        );
                    }
                }
                _ => return (vis, PanelBmDropAction::None),
            }
        }

        // 2. Pointer is in the gap above/below slots -> drop at first or last top-level position
        let first = slots.first().unwrap();
        let last = slots.last().unwrap();
        if y < first.rect.top {
            vis.drop_line = Some((line_left, line_right, first.rect.top - 2));
            return (
                vis,
                PanelBmDropAction::ReorderTop {
                    src: to_top_entry(&drag.src),
                    insert_before: Some(to_top_entry(&first.item)),
                },
            );
        }
        if y >= last.rect.bottom {
            vis.drop_line = Some((line_left, line_right, last.rect.bottom + 2));
            return (
                vis,
                PanelBmDropAction::ReorderTop {
                    src: to_top_entry(&drag.src),
                    insert_before: None,
                },
            );
        }

        (vis, PanelBmDropAction::None)
    }

    fn apply_panel_bm_drop(&mut self, action: PanelBmDropAction) -> bool {
        match action {
            PanelBmDropAction::None => false,
            PanelBmDropAction::ReorderTop { src, insert_before } => {
                // If dragging a bookmark out of a folder to root, clear its folder first
                if let BookmarkBarEntry::Bookmark(bm_idx) = src {
                    if let Some(bm) = self.bookmarks.items.get(bm_idx) {
                        if !bm.folder.trim().is_empty() {
                            self.bookmarks.move_bookmark_to_folder(bm_idx, "");
                        }
                    }
                }
                self.bookmarks
                    .reorder_top_entry(&src, insert_before.as_ref())
            }
            PanelBmDropAction::ReorderInFolder {
                folder,
                src_url,
                insert_before_url,
            } => self.bookmarks.reorder_bookmark_in_folder(
                &folder,
                &src_url,
                insert_before_url.as_deref(),
            ),
            PanelBmDropAction::MoveToFolder { bm_idx, folder } => {
                let ok = self.bookmarks.move_bookmark_to_folder(bm_idx, &folder);
                if ok && !folder.is_empty() {
                    self.config
                        .empty_bookmark_folders
                        .retain(|f| !f.eq_ignore_ascii_case(&folder));
                    let _ = self.config.save(&self.storage);
                }
                ok
            }
            PanelBmDropAction::MoveToFolderAndReorder {
                bm_idx,
                folder,
                insert_before_url,
            } => {
                let src_url = self
                    .bookmarks
                    .items
                    .get(bm_idx)
                    .map(|b| b.url.clone())
                    .unwrap_or_default();
                let moved = self.bookmarks.move_bookmark_to_folder(bm_idx, &folder);
                if moved && !folder.is_empty() {
                    self.config
                        .empty_bookmark_folders
                        .retain(|f| !f.eq_ignore_ascii_case(&folder));
                    let _ = self.config.save(&self.storage);
                }
                let reordered = if !src_url.is_empty() {
                    self.bookmarks.reorder_bookmark_in_folder(
                        &folder,
                        &src_url,
                        insert_before_url.as_deref(),
                    )
                } else {
                    false
                };
                moved || reordered
            }
        }
    }

    fn open_bookmark_overflow_popup(&mut self) {
        let btn_rc = self.layout.bookmark_overflow_btn;
        if btn_rc.right > btn_rc.left && !self.layout.bookmark_overflow_entries.is_empty() {
            let entries: Vec<(bool, String, String)> = self
                .layout
                .bookmark_overflow_entries
                .iter()
                .filter_map(|e| match e {
                    BookmarkBarEntry::Folder(name) => Some((true, name.clone(), name.clone())),
                    BookmarkBarEntry::Bookmark(idx) => self
                        .bookmarks
                        .items
                        .get(*idx)
                        .map(|bm| (false, bm.title.clone(), bm.url.clone())),
                })
                .collect();
            if !entries.is_empty() {
                let all_bookmarks = self.all_bookmarks_snapshot();
                self.bm_folder_anchor_rc = Some(btn_rc);
                self.open_popup_at(&btn_rc, true, false, PopupKind::BookmarkOverflow { entries, all_bookmarks });
            }
        }
    }

    fn compute_tab_drag_target(&self, drag: &TabDragState) -> (TabDragVisual, TabDropAction) {
        let mut vis = TabDragVisual::default();
        if !drag.active {
            return (vis, TabDropAction::None);
        }
        let dpi = self.effective_dpi();
        let bar_th = scale(3, dpi).max(2);
        let is_vert = self.layout.vertical_tabs;
        let x = drag.cur_x;
        let y = drag.cur_y;
        let pin_count = self.tabs.pinned_count();

        match drag.kind {
            DragKind::Tab(from_idx) => {
                vis.dragging_tab = Some(from_idx);
                let Some(src_tab) = self.tabs.tabs().get(from_idx) else {
                    return (vis, TabDropAction::None);
                };
                let src_pinned = src_tab.is_pinned;

                if !src_pinned {
                    for gr in &self.layout.group_headers {
                        if contains(&gr.bounds, x, y) {
                            vis.highlight_group = Some(gr.group_id);
                            return (vis, TabDropAction::MoveTabToGroup(from_idx, gr.group_id));
                        }
                    }
                }

                let candidates: Vec<_> = self
                    .layout
                    .tabs
                    .iter()
                    .filter(|tr| {
                        self.tabs
                            .tabs()
                            .get(tr.tab_index)
                            .map(|t| t.is_pinned == src_pinned)
                            .unwrap_or(false)
                    })
                    .collect();
                if candidates.is_empty() {
                    return (vis, TabDropAction::None);
                }

                let mut insert_idx = candidates.last().unwrap().tab_index + 1;
                let mut bar_rect = if is_vert && !self.layout.vtab_collapsed {
                    let b = candidates.last().unwrap().bounds;
                    RECT { left: b.left, top: b.bottom + 1, right: b.right, bottom: b.bottom + 1 + bar_th }
                } else if is_vert {
                    let b = candidates.last().unwrap().bounds;
                    RECT { left: b.left, top: b.bottom + 2, right: b.right, bottom: b.bottom + 2 + bar_th }
                } else {
                    let b = candidates.last().unwrap().bounds;
                    RECT { left: b.right + 1, top: b.top + 3, right: b.right + 1 + bar_th, bottom: b.bottom - 3 }
                };
                let mut inferred_group: Option<Option<u32>> = if src_pinned {
                    None
                } else {
                    Some(None)
                };

                for tr in &candidates {
                    let b = tr.bounds;
                    let before = if is_vert {
                        y < (b.top + b.bottom) / 2
                    } else {
                        x < (b.left + b.right) / 2
                    };
                    if before {
                        insert_idx = tr.tab_index;
                        bar_rect = if is_vert {
                            RECT { left: b.left, top: b.top - bar_th - 1, right: b.right, bottom: b.top - 1 }
                        } else {
                            RECT { left: b.left - bar_th - 1, top: b.top + 3, right: b.left - 1, bottom: b.bottom - 3 }
                        };
                        if !src_pinned {
                            let right_g = self.tabs.tabs().get(tr.tab_index).and_then(|t| t.group_id);
                            let left_g = if tr.tab_index > pin_count {
                                self.tabs.tabs().get(tr.tab_index - 1).and_then(|t| t.group_id)
                            } else {
                                None
                            };
                            inferred_group = if left_g.is_some() && left_g == right_g {
                                Some(left_g)
                            } else if src_tab.group_id == right_g && right_g.is_some() {
                                Some(right_g)
                            } else {
                                Some(None)
                            };
                        }
                        break;
                    }
                }
                if !src_pinned && insert_idx == candidates.last().unwrap().tab_index + 1 {
                    let last_g = self.tabs.tabs().get(candidates.last().unwrap().tab_index).and_then(|t| t.group_id);
                    inferred_group = if last_g.is_some() && y >= candidates.last().unwrap().bounds.top && y <= candidates.last().unwrap().bounds.bottom {
                        Some(last_g)
                    } else {
                        Some(None)
                    };
                }

                vis.drop_bar = Some(bar_rect);
                (vis, TabDropAction::MoveTab(from_idx, insert_idx, inferred_group))
            }
            DragKind::Group(gid) => {
                vis.dragging_group = Some(gid);
                let Some((orig_start, orig_end)) = self.tabs.group_tab_range(gid) else {
                    return (vis, TabDropAction::None);
                };

                // Collect visual top-level unpinned slots (other group spans + ungrouped tabs)
                let mut slots: Vec<(usize, usize, RECT)> = Vec::new();
                let mut seen: Vec<u32> = Vec::new();
                for (i, tab) in self.tabs.tabs().iter().enumerate() {
                    if tab.is_pinned || tab.group_id == Some(gid) {
                        continue;
                    }
                    if let Some(ogid) = tab.group_id {
                        if seen.contains(&ogid) {
                            continue;
                        }
                        seen.push(ogid);
                        if let Some((gs, ge)) = self.tabs.group_tab_range(ogid) {
                            let gr_opt = self.layout.group_headers.iter().find(|g| g.group_id == ogid).map(|g| g.bounds);
                            let last_opt = self.layout.tabs.iter().filter(|tr| tr.tab_index >= gs && tr.tab_index < ge).map(|tr| tr.bounds).last();
                            if let Some(gb) = gr_opt {
                                let merged = if let Some(lb) = last_opt {
                                    RECT {
                                        left: gb.left.min(lb.left),
                                        top: gb.top.min(lb.top),
                                        right: gb.right.max(lb.right),
                                        bottom: gb.bottom.max(lb.bottom),
                                    }
                                } else {
                                    gb
                                };
                                slots.push((gs, ge, merged));
                            }
                        }
                    } else if let Some(tr) = self.layout.tabs.iter().find(|tr| tr.tab_index == i) {
                        slots.push((i, i + 1, tr.bounds));
                    }
                }

                if slots.is_empty() {
                    return (vis, TabDropAction::None);
                }

                let mut target_idx = self.tabs.len();
                let last_b = slots.last().unwrap().2;
                let mut bar_rect = if is_vert {
                    RECT { left: last_b.left, top: last_b.bottom + 1, right: last_b.right, bottom: last_b.bottom + 1 + bar_th }
                } else {
                    RECT { left: last_b.right + 1, top: last_b.top + 3, right: last_b.right + 1 + bar_th, bottom: last_b.bottom - 3 }
                };

                for &(gs, _ge, b) in &slots {
                    let before = if is_vert {
                        y < (b.top + b.bottom) / 2
                    } else {
                        x < (b.left + b.right) / 2
                    };
                    if before {
                        target_idx = gs;
                        bar_rect = if is_vert {
                            RECT { left: b.left, top: b.top - bar_th - 1, right: b.right, bottom: b.top - 1 }
                        } else {
                            RECT { left: b.left - bar_th - 1, top: b.top + 3, right: b.left - 1, bottom: b.bottom - 3 }
                        };
                        break;
                    }
                }
                if target_idx == orig_start || target_idx == orig_end {
                    return (vis, TabDropAction::None);
                }
                vis.drop_bar = Some(bar_rect);
                (vis, TabDropAction::MoveGroup(gid, target_idx))
            }
        }
    }

    fn show_group_context_menu(&mut self, group_id: u32, screen_x: i32, screen_y: i32) {
        self.hide_overlays();
        let Some(grp) = self.tabs.group_by_id(group_id) else { return };
        let (name, color_idx) = (grp.name.clone(), grp.color_idx);
        show_popup(
            self.hwnd,
            screen_x,
            screen_y,
            false,
            false,
            PopupKind::GroupContext {
                group_id,
                name,
                color_idx,
            },
            self.effective_dpi(),
            self.theme,
            self.lang,
            &self.config,
            &self.extensions,
            self.tabs.active().zoom_pct,
            self.engine.memory_usage_mb().1.round() as u32,
            Rc::clone(&self.popup_result),
        );
    }

    fn on_paint(&mut self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc: HDC = BeginPaint(self.hwnd, &mut ps);
            if !hdc.is_invalid() {
                if let Some(buf) = DoubleBuffer::new(hdc, self.layout.width, self.layout.height) {
                    if let Some(canvas) = Canvas::from_hdc(buf.hdc()) {
                        let is_max = IsZoomed(self.hwnd).as_bool();
                        let active_url = self.tabs.active().url.clone();
                        let is_bm = self.bookmarks.is_bookmarked(&active_url);
                        let eff_dpi = self.effective_dpi();
                        let (ram_app, ram_total) = self.engine.memory_usage_mb();
                        let mem_ratio = if self.config.memory_limit_mb > 0 { (ram_total / self.config.memory_limit_mb as f64) as f32 } else { 0.1 };

                        if let Some(ref mut tour) = self.welcome_tour {
                            let tctx = TourPaintCtx {
                                viewport: RECT { left: 0, top: 0, right: self.layout.width, bottom: self.layout.height },
                                dpi: eff_dpi,
                                is_maximized: is_max,
                                theme: &self.theme,
                                lang: self.lang,
                                config: &self.config,
                                custom_wp_img: self.custom_wp_img.as_ref(),
                                account: self.account.as_ref(),
                                account_avatar: self.account_avatar_img.as_ref(),
                                oauth_busy: self.oauth_busy,
                                mem_ratio,
                            };
                            tour.paint(buf.hdc(), &canvas, &self.assets, &tctx);
                            self.page_hits.borrow_mut().clear();
                            self.page_max_scroll = 0;
                            self.panel_hits.borrow_mut().clear();
                            self.panel_max_scroll = 0;
                        } else {
                            let drag_vis = self
                                .tab_drag
                                .as_ref()
                                .filter(|d| d.active)
                                .map(|d| self.compute_tab_drag_target(d).0)
                                .or_else(|| {
                                    self.bm_drag
                                        .as_ref()
                                        .filter(|d| d.active)
                                        .map(|d| self.compute_bookmark_drag_target(d).0)
                                });
                            let dl_summary = self.downloads.toolbar_summary();
                            let vpn_snap = self.vpn.snapshot();
                            paint_chrome(buf.hdc(), &canvas, &self.assets, &self.layout, &self.theme, self.lang, &self.config, &self.tabs, &self.bookmarks, &self.extensions, &self.ext_icons, &self.tab_favicons, &self.host_favicons, self.account.as_ref(), self.account_avatar_img.as_ref(), self.hover, self.pressed, self.edit_focused, is_bm, is_max, ram_total.round() as u32, mem_ratio, self.vtab_scroll, self.panel_open, self.load_progress, self.load_fade, self.load_phase, self.reload_kick, dl_summary, &vpn_snap.status, vpn_snap.rx_bytes, vpn_snap.tx_bytes, drag_vis.as_ref());

                            if is_newtab_url(&active_url) {
                                paint_start_page(buf.hdc(), &canvas, &self.assets, &self.layout, &self.theme, self.lang, &self.config, &self.bookmarks, self.custom_wp_img.as_ref(), self.hover, self.tabs.active().is_private, mem_ratio);
                                self.page_hits.borrow_mut().clear();
                                self.page_max_scroll = 0;
                            } else if is_extensions_url(&active_url) {
                                let (hits, max_s) = paint_extensions_page(buf.hdc(), &canvas, &self.assets, self.layout.content, eff_dpi, &self.theme, self.lang, &self.extensions, &self.ext_icons, self.page_scroll, self.page_hover_idx);
                                *self.page_hits.borrow_mut() = hits;
                                self.page_max_scroll = max_s;
                                if self.page_scroll > self.page_max_scroll {
                                    self.page_scroll = self.page_max_scroll.max(0);
                                    self.invalidate();
                                }
                            } else if is_settings_url(&active_url) {
                                let loaded = self.engine.loaded_tab_count();
                                let unloaded = self.tabs.tabs().iter().filter(|t| !is_internal_url(&t.url)).count().saturating_sub(loaded);
                                let app_dir = self.storage.app_dir().to_string_lossy().to_string();
                                let data_dir = self.storage.root.to_string_lossy().to_string();
                                let rt = SettingsRuntime {
                                    account: self.account.as_ref(),
                                    account_avatar: self.account_avatar_img.as_ref(),
                                    sync_busy: self.sync_busy,
                                    oauth_busy: self.oauth_busy,
                                    update_status: &self.update_status,
                                    update_available_version: self.update_info.as_ref().map(|i| i.version.as_str()),
                                    update_busy: self.update_busy,
                                    webview_version: &self.webview_version,
                                    app_dir: &app_dir,
                                    data_dir: &data_dir,
                                    is_portable: self.storage.portable,
                                    is_default_browser: self.is_default_browser,
                                    is_browser_registered: self.is_browser_registered,
                                    filter_lists_status: &self.filter_lists_status,
                                    filter_lists_busy: self.filter_lists_busy,
                                    capturing_shortcut: self.capturing_shortcut.as_deref(),
                                    active_profile_id: &self.storage.profile_id,
                                    profiles: &self.profiles.profiles,
                                    carbon: &self.carbon,
                                };
                                let (hits, max_s) = paint_settings_page(
                                    buf.hdc(), &canvas, &self.assets, self.layout.content, eff_dpi, &self.theme, self.lang, &self.config,
                                    self.settings_section, &self.settings_search, self.show_all_wallpapers, self.custom_wp_img.as_ref(),
                                    self.total_blocked_session, self.history.items.len(), ram_total, ram_app, self.tabs.sleeping_count(), unloaded,
                                    self.engine.rule_count(), &rt, self.page_scroll, self.page_hover_idx,
                                );
                                *self.page_hits.borrow_mut() = hits;
                                self.page_max_scroll = max_s;
                                if self.page_scroll > self.page_max_scroll {
                                    self.page_scroll = self.page_max_scroll.max(0);
                                    self.invalidate();
                                }
                            } else {
                                self.page_hits.borrow_mut().clear();
                                self.page_max_scroll = 0;
                            }

                            if self.panel_open && !self.fullscreen {
                                self.sync_media_job_progress();
                                let detected_media = self.tab_media.get(&self.tabs.active().id).map(|v| v.as_slice()).unwrap_or(&[]);
                                let pbm_vis = self
                                    .panel_bm_drag
                                    .as_ref()
                                    .filter(|d| d.active)
                                    .map(|d| self.compute_panel_bm_drag_target(d).0);
                                let (hits, max_s, bm_slots) = paint_side_panel(
                                    buf.hdc(), &canvas, &self.assets, self.layout.side_panel, eff_dpi, &self.theme, self.lang,
                                    self.panel_tab, self.panel_scroll, self.panel_hover_idx, &self.config, &self.bookmarks, &self.collapsed_bm_folders,
                                    &self.history, &self.downloads, &self.passwords, &self.notes, &self.extensions,
                                    &self.translate_output, self.translate_busy, self.ext_busy, &self.media_status, detected_media, self.engine.rule_count(),
                                    pbm_vis.as_ref(),
                                );
                                *self.panel_hits.borrow_mut() = hits;
                                *self.panel_bm_slots.borrow_mut() = bm_slots;
                                self.panel_max_scroll = max_s;
                                if self.panel_scroll > max_s { self.panel_scroll = max_s; }
                            } else {
                                self.panel_hits.borrow_mut().clear();
                                self.panel_bm_slots.borrow_mut().clear();
                                self.panel_max_scroll = 0;
                            }
                        }

                        if self.toast_wnd.is_none() {
                            if let Some((ref msg, kind)) = self.toast_msg {
                                paint_toast(buf.hdc(), &canvas, &self.assets, self.layout.width, self.layout.height, msg, kind, eff_dpi, &self.theme);
                            }
                        }
                    }
                }
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn on_click(&mut self, x: i32, y: i32) {
        if self.welcome_tour.is_some() {
            let act = self.welcome_tour.as_ref().and_then(|t| t.hit_test(x, y));
            if let Some(a) = act {
                self.handle_tour_action(a);
            }
            return;
        }

        if self.panel_open && contains(&self.layout.side_panel, x, y) {
            let found = self.panel_hits.borrow().iter().find(|h| contains(&h.rect, x, y)).map(|h| h.action.clone());
            if let Some(act) = found { self.handle_panel_action(act); }
            return;
        }

        let active_url = self.tabs.active().url.clone();
        if (is_settings_url(&active_url) || is_extensions_url(&active_url)) && contains(&self.layout.content, x, y) {
            let found = self.page_hits.borrow().iter().find(|h| contains(&h.rect, x, y)).map(|h| (h.rect, h.action.clone()));
            if let Some((rc, act)) = found {
                if act == PageAction::ImportBookmarks {
                    let browsers = detect_installed_browsers();
                    self.open_popup_at(&rc, true, false, PopupKind::ImportBookmarks(browsers));
                } else {
                    self.handle_page_action(act);
                }
            }
            return;
        }

        let hit = self.layout.hit_test(x, y, is_newtab_url(&active_url));
        match hit {
            HitTarget::Tab(i) => self.activate_tab_at(i),
            HitTarget::TabClose(i) => self.close_tab_at(i),
            HitTarget::TabMute(i) => { if let Some(tab) = self.tabs.tabs().get(i) { let id = tab.id; if let Some(m) = self.engine.toggle_mute(id) { if let Some(t) = self.tabs.by_id_mut(id) { t.is_muted = m; } self.invalidate(); } } }
            HitTarget::GroupHeader(gid) => { self.tabs.toggle_group_collapse(gid); self.update_layout(); self.invalidate(); }
            HitTarget::NewTab => self.open_new_tab(INTERNAL_NEWTAB, false),
            HitTarget::NewPrivateTab | HitTarget::EmberBottomBtn => self.open_new_tab(INTERNAL_NEWTAB, true),
            HitTarget::WallpaperBottomBtn => { let r = self.layout.wallpaper_bottom_btn; self.open_popup_at(&r, true, true, PopupKind::Wallpaper); }
            HitTarget::PinnedExtension(i) => {
                let anchor = self
                    .layout
                    .pinned_extensions
                    .iter()
                    .find(|(idx, _)| *idx == i)
                    .map(|(_, rc)| *rc)
                    .unwrap_or(self.layout.extensions_btn);
                self.open_extension_popup_for(i, anchor);
            }
            HitTarget::ExtensionsBtn => { let r = self.layout.extensions_btn; self.open_popup_at(&r, true, false, PopupKind::Extensions); }
            HitTarget::VpnBtn => {
                let r = self.layout.vpn_btn;
                self.open_popup_at(&r, false, false, PopupKind::VpnMenu(self.vpn.snapshot()));
            }
            HitTarget::ProfileBtn => {
                self.profiles = crate::profiles::ProfileStore::load(&self.storage.base_root);
                let r = self.layout.profile_btn;
                let (name, email, signed_in) = match &self.account {
                    Some(a) => (a.display_name().to_string(), a.email.clone(), true),
                    None => (String::new(), String::new(), false),
                };
                let avatar_path = self.storage.account_avatar_path().to_string_lossy().to_string();
                let profiles_list: Vec<(String, String, usize)> = self
                    .profiles
                    .profiles
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone(), p.color_idx))
                    .collect();
                let kind = PopupKind::ProfileMenu {
                    name,
                    email,
                    signed_in,
                    sync_enabled: self.config.google_sync_enabled,
                    sync_busy: self.sync_busy,
                    avatar_path,
                    active_profile_id: self.storage.profile_id.clone(),
                    profiles: profiles_list,
                };
                self.open_popup_at(&r, true, false, kind);
            }
            HitTarget::MediaBtn => self.open_panel(PanelTab::Media),
            HitTarget::HistoryBtn => self.open_panel(PanelTab::History),
            HitTarget::DownloadsBtn => self.open_panel(PanelTab::Downloads),
            HitTarget::CopyUrlBtn => {
                let u = self.tabs.active().url.clone();
                if !u.is_empty() {
                    copy_to_clipboard(self.hwnd, &u);
                    self.show_toast(tr(self.lang, "toast_addr_copied"), ToastKind::Success);
                }
            }
            HitTarget::MemoryPill => { let r = self.layout.memory_pill; self.open_popup_at(&r, true, false, PopupKind::Memory); }
            HitTarget::Menu => { let r = self.layout.menu; self.open_popup_at(&r, true, false, PopupKind::MainMenu); }
            HitTarget::WinMin => unsafe { let _ = ShowWindow(self.hwnd, SW_MINIMIZE); },
            HitTarget::WinMax => unsafe { let _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            HitTarget::WinClose => unsafe { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            HitTarget::Back => self.engine.go_back(self.tabs.active().id),
            HitTarget::Forward => self.engine.go_forward(self.tabs.active().id),
            HitTarget::Reload => {
                let (id, loading, internal) = {
                    let t = self.tabs.active();
                    (t.id, t.is_loading, is_internal_url(&t.url))
                };
                if loading {
                    self.engine.stop(id);
                    if let Some(t) = self.tabs.by_id_mut(id) { t.is_loading = false; }
                    self.reload_kick = 0.0;
                    self.load_progress = 1.0;
                    self.invalidate();
                } else if !internal {
                    if let Some(t) = self.tabs.by_id_mut(id) { t.is_loading = true; }
                    self.trigger_reload_feedback();
                    self.start_loading_anim();
                    self.engine.reload(id);
                } else {
                    self.trigger_reload_feedback();
                }
            }
            HitTarget::Home => { let h = self.config.home_page.clone(); self.navigate_active(&h); }
            HitTarget::VerticalToggle | HitTarget::VerticalCollapseToggle => {
                if self.config.effective_tab_layout() == "vertical" {
                    let next_icons = self.config.effective_vertical_mode() != "icons";
                    self.config.vertical_tabs_collapsed = next_icons;
                    self.config.vertical_tabs_mode = if next_icons { "icons" } else { "always" }.to_string();
                    self.vtab_hovered = false;
                    let _ = self.config.save(&self.storage);
                } else if matches!(hit, HitTarget::VerticalToggle) {
                    self.panel_open = !self.panel_open;
                }
                self.update_layout();
                self.invalidate();
            }
            HitTarget::ZoomPill => self.set_active_tab_zoom(100),
            HitTarget::AddToTaskbar => {
                let (tab_id, url, title) = {
                    let t = self.tabs.active();
                    (t.id, t.url.clone(), t.display_title().to_string())
                };
                if is_internal_url(&url) { return; }
                let default_name = if title.is_empty() || title.starts_with("http") {
                    crate::blocker::extract_host(&url).unwrap_or("KryonWeb App").to_string()
                } else {
                    title
                };
                if let Some(name) = self.prompt(tr(self.lang, "prompt_add_taskbar_title"), tr(self.lang, "prompt_app_name"), &default_name) {
                    let fav = self.tab_favicon_pngs.get(&tab_id).map(|v| v.as_slice());
                    match create_webapp_shortcut(&name, &url, fav, &self.storage) {
                        Ok((launch, _lnk)) => {
                            let _ = spawn_webapp_process(&launch);
                            self.show_toast(
                                &format!("Created '{}' app. Right-click its taskbar icon → Pin to taskbar.", launch.title),
                                ToastKind::Success,
                            );
                        }
                        Err(e) => self.show_toast(&format!("Failed to add app: {e}"), ToastKind::Error),
                    }
                }
            }
            HitTarget::OpenInMainBrowser => {
                let url = self.tabs.active().url.clone();
                self.open_url_in_main_browser(&url);
            }
            HitTarget::BookmarkStar => self.toggle_bookmark_active(),
            HitTarget::QuickTranslateBtn => self.engine.execute_script(self.tabs.active().id, GET_SELECTION_JS, ScriptTag::TranslateSelection),
            HitTarget::AdBlock => self.handle_panel_action(PanelAction::ToggleAdBlock),
            HitTarget::BookmarkFolder(i) => {
                if let Some((name, rc)) = self.layout.bookmark_folders.get(i).cloned() {
                    self.bm_folder_anchor_rc = Some(rc);
                    self.open_bookmark_folder_popup(&name, rc);
                }
            }
            HitTarget::BookmarkOverflow => {
                self.open_bookmark_overflow_popup();
            }
            HitTarget::BookmarkItem(i) | HitTarget::StartBookmark(i) => { if let Some(bm) = self.bookmarks.items.get(i).cloned() { self.navigate_active(&bm.url); } }
            HitTarget::StartSearch => self.focus_start_search(),
            HitTarget::StartSearchSubmit => {
                let text = Self::read_edit_text(self.start_edit_hwnd);
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    self.focus_start_search();
                } else {
                    unsafe { let _ = SetWindowTextW(self.start_edit_hwnd, w!("")); }
                    self.start_edit_focused = false;
                    self.navigate_active(&trimmed);
                }
            }
            HitTarget::Omnibox => self.focus_omnibox(),
            HitTarget::None | HitTarget::CaptionDrag | HitTarget::SidePanelArea => {}
        }
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CONTEXTMENU => {
            MAIN_HWND_FOR_EDIT.with(|c| {
                let _ = PostMessageW(Some(*c.borrow()), WM_APP_EDIT_CONTEXT, WPARAM(0), lparam);
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            if vk == 0x08 || vk == 0x2E || (ctrl && (vk == b'X' as u32 || vk == b'V' as u32)) {
                EDIT_SUPPRESS_AUTOFILL.with(|c| c.set(true));
            }
            if vk == VK_RETURN.0 as u32 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_OMNIBOX_ENTER, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if vk == VK_ESCAPE.0 as u32 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_OMNIBOX_ESCAPE, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if vk == 0x28 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_OMNI_KEY_DOWN, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if vk == 0x26 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_OMNI_KEY_UP, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if ctrl && vk == b'A' as u32 { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1isize))); return LRESULT(0); }
        }
        WM_CHAR => {
            if wparam.0 == 13 || wparam.0 == 27 || wparam.0 == 1 { return LRESULT(0); }
            if wparam.0 >= 0x20 && wparam.0 != 0x7F {
                EDIT_SUPPRESS_AUTOFILL.with(|c| c.set(false));
            }
        }
        _ => {}
    }
    CallWindowProcW(ORIG_EDIT_PROC.with(|c| *c.borrow()), hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn start_edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CONTEXTMENU => {
            MAIN_HWND_FOR_EDIT.with(|c| {
                let _ = PostMessageW(Some(*c.borrow()), WM_APP_EDIT_CONTEXT, WPARAM(1), lparam);
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            if vk == VK_RETURN.0 as u32 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_START_SEARCH_ENTER, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if vk == VK_ESCAPE.0 as u32 { MAIN_HWND_FOR_EDIT.with(|c| { let _ = PostMessageW(Some(*c.borrow()), WM_APP_START_SEARCH_ESCAPE, WPARAM(0), LPARAM(0)); }); return LRESULT(0); }
            if ctrl && vk == b'A' as u32 { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1isize))); return LRESULT(0); }
        }
        WM_CHAR => { if wparam.0 == 13 || wparam.0 == 27 || wparam.0 == 1 { return LRESULT(0); } }
        _ => {}
    }
    CallWindowProcW(ORIG_START_EDIT_PROC.with(|c| *c.borrow()), hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE || msg == WM_CREATE { return DefWindowProcW(hwnd, msg, wparam, lparam); }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() { return DefWindowProcW(hwnd, msg, wparam, lparam); }
    let app = &mut *ptr;

    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 && IsZoomed(hwnd).as_bool() {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let dpi = GetDpiForWindow(hwnd).max(96);
                let px = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                let py = GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                params.rgrc[0].left += px; params.rgrc[0].right -= px; params.rgrc[0].top += py; params.rgrc[0].bottom -= py;
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let mut wr = RECT::default(); let _ = GetWindowRect(hwnd, &mut wr);
            if !IsZoomed(hwnd).as_bool() && !app.fullscreen {
                let b = scale(6, app.win_dpi);
                let (l, r, t, bt) = (x < wr.left + b, x >= wr.right - b, y < wr.top + b, y >= wr.bottom - b);
                if t && l { return LRESULT(HTTOPLEFT as isize); }
                if t && r { return LRESULT(HTTOPRIGHT as isize); }
                if bt && l { return LRESULT(HTBOTTOMLEFT as isize); }
                if bt && r { return LRESULT(HTBOTTOMRIGHT as isize); }
                if l { return LRESULT(HTLEFT as isize); }
                if r { return LRESULT(HTRIGHT as isize); }
                if t { return LRESULT(HTTOP as isize); }
                if bt { return LRESULT(HTBOTTOM as isize); }
            }
            let mut pt = POINT { x, y }; let _ = ScreenToClient(hwnd, &mut pt);
            if let Some(ref tour) = app.welcome_tour {
                if tour.is_caption_drag_at(pt.x, pt.y, app.layout.width, app.effective_dpi()) {
                    return LRESULT(HTCAPTION as isize);
                }
                return LRESULT(HTCLIENT as isize);
            }
            if app.layout.hit_test(pt.x, pt.y, is_newtab_url(&app.tabs.active().url)) == HitTarget::CaptionDrag { LRESULT(HTCAPTION as isize) } else { LRESULT(HTCLIENT as isize) }
        }
        WM_GETMINMAXINFO => { let mmi = &mut *(lparam.0 as *mut MINMAXINFO); mmi.ptMinTrackSize.x = scale(640, app.win_dpi); mmi.ptMinTrackSize.y = scale(420, app.win_dpi); LRESULT(0) }
        WM_DPICHANGED => {
            app.win_dpi = (wparam.0 & 0xFFFF) as u32;
            let sug = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, sug.left, sug.top, sug.right - sug.left, sug.bottom - sug.top, SWP_NOZORDER | SWP_NOACTIVATE);
            app.rebuild_dpi_assets();
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            app.hide_overlays();
            app.close_extension_popup();
            app.update_layout();
            if wparam.0 == 1 {
                app.hide_toast_window();
                crate::wallpaper::trim_caches(false, false);
                app.tab_previews.clear();
            } else {
                app.sync_toast_window();
            }
            app.invalidate();
            LRESULT(0)
        }
        WM_MOVE => {
            app.hide_overlays();
            app.close_extension_popup();
            app.sync_toast_window();
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                app.hide_overlays();
            } else {
                if is_settings_url(&app.tabs.active().url) && app.refresh_default_browser_status() {
                    app.page_hover_idx = None;
                    app.invalidate();
                }
                app.focus_active_webview_if_ready();
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => { app.on_paint(); LRESULT(0) }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut _);
            let ctrl = HWND(lparam.0 as *mut _);
            if ctrl == app.start_edit_hwnd {
                let (bg, fg) = app.start_search_colors();
                let _ = SetTextColor(hdc, COLORREF(fg.colorref()));
                let _ = SetBkColor(hdc, COLORREF(bg.colorref()));
                LRESULT(app.start_edit_brush.0 as isize)
            } else {
                let _ = SetTextColor(hdc, COLORREF(app.theme.text_primary.colorref()));
                let _ = SetBkColor(hdc, COLORREF(app.theme.omnibox_bg.colorref()));
                LRESULT(app.omnibox_brush.0 as isize)
            }
        }
        WM_COMMAND => {
            let (id, code) = ((wparam.0 & 0xFFFF) as usize, ((wparam.0 >> 16) & 0xFFFF) as u32);
            if id == EDIT_ID {
                if code == EN_SETFOCUS {
                    app.edit_focused = true;
                    EDIT_SUPPRESS_AUTOFILL.with(|c| c.set(false));
                    app.refresh_omni_suggestions(false);
                    app.invalidate();
                } else if code == EN_CHANGE_CODE && app.edit_focused && !app.omni_updating_text {
                    app.refresh_omni_suggestions(true);
                } else if code == EN_KILLFOCUS {
                    app.edit_focused = false;
                    let _ = KillTimer(Some(hwnd), TIMER_OMNI_SUGGEST);
                    if let Some(ref mut od) = app.omni_dropdown { od.hide(); }
                    app.sync_omnibox_text();
                    app.invalidate();
                }
            } else if id == START_EDIT_ID {
                if code == EN_SETFOCUS {
                    app.start_edit_focused = true;
                    app.invalidate();
                } else if code == EN_KILLFOCUS {
                    app.start_edit_focused = false;
                    app.invalidate();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if app.welcome_tour.is_some() {
                return LRESULT(0);
            }
            let mut pt = POINT { x: (lparam.0 & 0xFFFF) as i16 as i32, y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 };
            let _ = ScreenToClient(hwnd, &mut pt);
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let step = scale(48, app.effective_dpi());
            if app.panel_open && contains(&app.layout.side_panel, pt.x, pt.y) {
                app.panel_scroll = (app.panel_scroll - delta.signum() * step).clamp(0, app.panel_max_scroll);
                app.panel_hover_idx = None;
                app.invalidate();
                return LRESULT(0);
            }
            if app.config.vertical_tabs && contains(&app.layout.vtab_sidebar, pt.x, pt.y) {
                app.vtab_scroll = (app.vtab_scroll - delta.signum() * step).clamp(0, app.vtab_max_scroll);
                app.update_layout();
                app.invalidate();
                return LRESULT(0);
            }
            let url = app.tabs.active().url.clone();
            if (is_settings_url(&url) || is_extensions_url(&url)) && contains(&app.layout.content, pt.x, pt.y) {
                app.page_scroll = (app.page_scroll - delta.signum() * step).clamp(0, app.page_max_scroll);
                app.page_hover_idx = None;
                app.invalidate();
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if !app.tracking_mouse { let mut tme = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut tme); app.tracking_mouse = true; }
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let thresh = scale(6, app.effective_dpi());
            let drag_update = if let Some(ref mut drag) = app.tab_drag {
                drag.cur_x = x;
                drag.cur_y = y;
                let just_started = !drag.active
                    && ((x - drag.start_x).abs() > thresh || (y - drag.start_y).abs() > thresh);
                if just_started {
                    drag.active = true;
                }
                Some((just_started, drag.active))
            } else {
                None
            };
            if let Some((just_started, is_active)) = drag_update {
                if just_started {
                    app.hide_overlays();
                }
                if is_active {
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            let bm_drag_update = if let Some(ref mut drag) = app.bm_drag {
                drag.cur_x = x;
                drag.cur_y = y;
                let just_started = !drag.active
                    && ((x - drag.start_x).abs() > thresh || (y - drag.start_y).abs() > thresh);
                if just_started {
                    drag.active = true;
                }
                Some((just_started, drag.active))
            } else {
                None
            };
            if let Some((just_started, is_active)) = bm_drag_update {
                if just_started {
                    app.hide_overlays();
                }
                if is_active {
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            let pbm_drag_update = if let Some(ref mut drag) = app.panel_bm_drag {
                drag.cur_x = x;
                drag.cur_y = y;
                let just_started = !drag.active
                    && ((x - drag.start_x).abs() > thresh || (y - drag.start_y).abs() > thresh);
                if just_started {
                    drag.active = true;
                }
                Some((just_started, drag.active))
            } else {
                None
            };
            if let Some((just_started, is_active)) = pbm_drag_update {
                if just_started {
                    app.hide_overlays();
                }
                if is_active {
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            if let Some(ref mut tour) = app.welcome_tour {
                let tour_dirty = tour.on_mouse_move(x, y);
                app.hover = HitTarget::None;
                app.panel_hover_idx = None;
                app.page_hover_idx = None;
                app.ensure_tour_timer();
                if tour_dirty {
                    app.invalidate();
                }
                return LRESULT(0);
            }
            let mut need_relayout = false;
            if app.config.effective_tab_layout() == "vertical" && app.config.effective_vertical_mode() == "hover" {
                let in_rail = app.layout.vtab_sidebar.right > app.layout.vtab_sidebar.left
                    && contains(&app.layout.vtab_sidebar, x, y);
                if in_rail != app.vtab_hovered {
                    app.vtab_hovered = in_rail;
                    app.update_layout();
                    need_relayout = true;
                }
            }
            let hit = app.layout.hit_test(x, y, is_newtab_url(&app.tabs.active().url));
            let p_hov = if app.panel_open && contains(&app.layout.side_panel, x, y) { app.panel_hits.borrow().iter().position(|h| contains(&h.rect, x, y)) } else { None };
            let url = app.tabs.active().url.clone();
            let pg_hov = if (is_settings_url(&url) || is_extensions_url(&url)) && contains(&app.layout.content, x, y) { app.page_hits.borrow().iter().position(|h| contains(&h.rect, x, y)) } else { None };
            if need_relayout || hit != app.hover || p_hov != app.panel_hover_idx || pg_hov != app.page_hover_idx {
                app.hover = hit; app.panel_hover_idx = p_hov; app.page_hover_idx = pg_hov;
                app.update_hover_tooltip();
                app.update_tab_hover_preview();
                app.invalidate();
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let tour_hov = app.welcome_tour.as_ref().is_some_and(|t| t.is_hovering());
                let clickable = tour_hov || app.panel_hover_idx.is_some() || app.page_hover_idx.is_some() || !matches!(app.hover, HitTarget::None | HitTarget::CaptionDrag | HitTarget::Omnibox | HitTarget::SidePanelArea);
                if clickable { if let Ok(cur) = LoadCursorW(None, IDC_HAND) { let _ = SetCursor(Some(cur)); return LRESULT(1); } }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSELEAVE => {
            app.tracking_mouse = false;
            let mut dirty = false;
            if let Some(ref mut tour) = app.welcome_tour {
                if tour.on_mouse_leave() {
                    dirty = true;
                }
            }
            if dirty {
                app.ensure_tour_timer();
            }
            if app.vtab_hovered {
                app.vtab_hovered = false;
                app.update_layout();
                dirty = true;
            }
            if app.pressed != HitTarget::None {
                app.pressed = HitTarget::None;
                dirty = true;
            }
            if app.hover != HitTarget::None || app.panel_hover_idx.is_some() || app.page_hover_idx.is_some() {
                app.hover = HitTarget::None; app.panel_hover_idx = None; app.page_hover_idx = None;
                dirty = true;
            }
            if dirty {
                let _ = KillTimer(Some(hwnd), TIMER_TAB_PREVIEW);
                app.preview_pending_tab = None;
                if let Some(ref mut tt) = app.tooltip_wnd { tt.hide(); }
                if let Some(ref mut pw) = app.tab_preview_wnd { pw.hide(); }
                app.invalidate();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            app.hide_overlays();
            if app.welcome_tour.is_some() {
                return LRESULT(0);
            }
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let hit = app.layout.hit_test(x, y, is_newtab_url(&app.tabs.active().url));
            app.pressed = hit;
            if hit != HitTarget::None {
                app.invalidate();
            }
            if hit == HitTarget::Omnibox {
                app.focus_omnibox();
            } else if hit == HitTarget::StartSearch {
                app.focus_start_search();
            } else if !app.layout.webapp_mode {
                match hit {
                    HitTarget::Tab(i) => {
                        app.tab_drag = Some(TabDragState { kind: DragKind::Tab(i), start_x: x, start_y: y, cur_x: x, cur_y: y, active: false });
                        let _ = SetCapture(hwnd);
                    }
                    HitTarget::GroupHeader(gid) => {
                        app.tab_drag = Some(TabDragState { kind: DragKind::Group(gid), start_x: x, start_y: y, cur_x: x, cur_y: y, active: false });
                        let _ = SetCapture(hwnd);
                    }
                    HitTarget::BookmarkFolder(i) => {
                        if let Some((name, _)) = app.layout.bookmark_folders.get(i).cloned() {
                            app.bm_drag = Some(BookmarkDragState {
                                src: BookmarkBarEntry::Folder(name),
                                src_folder_layout_idx: Some(i),
                                start_x: x,
                                start_y: y,
                                cur_x: x,
                                cur_y: y,
                                active: false,
                            });
                            let _ = SetCapture(hwnd);
                        }
                    }
                    HitTarget::BookmarkItem(idx) => {
                        app.bm_drag = Some(BookmarkDragState {
                            src: BookmarkBarEntry::Bookmark(idx),
                            src_folder_layout_idx: None,
                            start_x: x,
                            start_y: y,
                            cur_x: x,
                            cur_y: y,
                            active: false,
                        });
                        let _ = SetCapture(hwnd);
                    }
                    HitTarget::SidePanelArea
                        if app.panel_open && app.panel_tab == PanelTab::Bookmarks =>
                    {
                        let hit_delete = app
                            .panel_hits
                            .borrow()
                            .iter()
                            .any(|h| contains(&h.rect, x, y) && matches!(h.action, PanelAction::RemoveBookmark(_) | PanelAction::AddCurrentBookmark));
                        if !hit_delete {
                            let found_slot = app
                                .panel_bm_slots
                                .borrow()
                                .iter()
                                .find(|s| contains(&s.rect, x, y))
                                .cloned();
                            if let Some(slot) = found_slot {
                                app.panel_bm_drag = Some(PanelBmDragState {
                                    src: slot.item,
                                    src_parent_folder: slot.parent_folder,
                                    start_x: x,
                                    start_y: y,
                                    cur_x: x,
                                    cur_y: y,
                                    active: false,
                                });
                                let _ = SetCapture(hwnd);
                            }
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let had_press = app.pressed != HitTarget::None;
            app.pressed = HitTarget::None;
            if had_press {
                app.invalidate();
            }
            if let Some(mut drag) = app.tab_drag.take() {
                let _ = ReleaseCapture();
                drag.cur_x = x;
                drag.cur_y = y;
                if drag.active {
                    let (_, drop_action) = app.compute_tab_drag_target(&drag);
                    let changed = match drop_action {
                        TabDropAction::MoveTab(from_idx, to_idx, target_g) => app.tabs.move_tab(from_idx, to_idx, target_g),
                        TabDropAction::MoveTabToGroup(from_idx, gid) => app.tabs.move_tab_to_group(from_idx, gid),
                        TabDropAction::MoveGroup(gid, target_idx) => app.tabs.move_group(gid, target_idx),
                        TabDropAction::None => false,
                    };
                    if changed {
                        app.update_layout();
                    }
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            if let Some(mut drag) = app.bm_drag.take() {
                let _ = ReleaseCapture();
                drag.cur_x = x;
                drag.cur_y = y;
                if drag.active {
                    let (_, drop_action) = app.compute_bookmark_drag_target(&drag);
                    let changed = match drop_action {
                        BookmarkDropAction::Reorder { src, insert_before } => {
                            app.bookmarks.reorder_top_entry(&src, insert_before.as_ref())
                        }
                        BookmarkDropAction::MoveToFolder { bm_idx, folder } => {
                            let ok = app.bookmarks.move_bookmark_to_folder(bm_idx, &folder);
                            if ok {
                                app.config.empty_bookmark_folders.retain(|f| !f.eq_ignore_ascii_case(&folder));
                                let _ = app.config.save(&app.storage);
                            }
                            ok
                        }
                        BookmarkDropAction::None => false,
                    };
                    if changed {
                        let _ = app.bookmarks.save(&app.storage.bookmarks_path());
                        app.update_layout();
                    }
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            if let Some(mut drag) = app.panel_bm_drag.take() {
                let _ = ReleaseCapture();
                drag.cur_x = x;
                drag.cur_y = y;
                if drag.active {
                    let (_, drop_action) = app.compute_panel_bm_drag_target(&drag);
                    if app.apply_panel_bm_drop(drop_action) {
                        let _ = app.bookmarks.save(&app.storage.bookmarks_path());
                        app.update_layout();
                    }
                    app.invalidate();
                    return LRESULT(0);
                }
            }
            app.on_click(x, y);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            let changed = app.tab_drag.take().is_some()
                || app.bm_drag.take().is_some()
                || app.panel_bm_drag.take().is_some()
                || app.pressed != HitTarget::None;
            app.pressed = HitTarget::None;
            if changed {
                app.invalidate();
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            app.hide_overlays();
            if app.welcome_tour.is_some() {
                return LRESULT(0);
            }
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let active_url = app.tabs.active().url.clone();
            let hit = app.layout.hit_test(x, y, is_newtab_url(&active_url));
            let mut pt = POINT { x, y };
            let _ = ClientToScreen(hwnd, &mut pt);
            if let HitTarget::GroupHeader(gid) = hit {
                app.show_group_context_menu(gid, pt.x, pt.y);
            } else if let HitTarget::Tab(i) | HitTarget::TabClose(i) | HitTarget::TabMute(i) = hit {
                app.show_tab_context_menu(i, pt.x, pt.y);
            } else if let HitTarget::BookmarkFolder(i) = hit {
                if let Some((name, _)) = app.layout.bookmark_folders.get(i).cloned() {
                    app.show_bookmark_context_menu(BookmarkContextTarget::Folder(name), pt.x, pt.y);
                }
            } else if let HitTarget::BookmarkItem(i) = hit {
                app.show_bookmark_context_menu(BookmarkContextTarget::Item(i), pt.x, pt.y);
            } else if app.layout.bookmarks_bar.bottom > app.layout.bookmarks_bar.top && contains(&app.layout.bookmarks_bar, x, y) {
                app.show_bookmark_context_menu(BookmarkContextTarget::BarEmpty, pt.x, pt.y);
            } else if is_newtab_url(&active_url) && contains(&app.layout.content, x, y) {
                // Image 3: Right-click Start Page opens custom Context Menu popup!
                show_popup(hwnd, pt.x, pt.y, false, false, PopupKind::StartContext, app.effective_dpi(), app.theme, app.lang, &app.config, &app.extensions, app.zoom_pct, app.engine.memory_usage_mb().1.round() as u32, Rc::clone(&app.popup_result));
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            if app.welcome_tour.is_some() {
                return LRESULT(0);
            }
            let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            if let HitTarget::Tab(i) | HitTarget::TabClose(i) = app.layout.hit_test(x, y, is_newtab_url(&app.tabs.active().url)) { app.close_tab_at(i); }
            LRESULT(0)
        }
        WM_COPYDATA => {
            if app.webapp.is_some() {
                return LRESULT(0);
            }
            let cds = &*(lparam.0 as *const COPYDATASTRUCT);
            if cds.dwData == COPYDATA_KRYON_MAGIC {
                if cds.cbData > 0 && !cds.lpData.is_null() {
                    let slice = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                    let url = String::from_utf8_lossy(slice).trim().to_string();
                    if !url.is_empty() {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(hwnd);
                        app.open_new_tab(&url, false);
                        return LRESULT(1);
                    }
                }
                app.show_toast(tr(app.lang, "toast_already_running"), ToastKind::Info);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_VPN_STATUS {
                let snap = app.vpn.snapshot();
                let cur = snap.status;
                let traffic = (snap.rx_bytes, snap.tx_bytes);
                if cur != app.last_vpn_status {
                    match &cur {
                        crate::vpn::VpnStatus::Connected => {
                            app.show_toast(&format!("WireGuard VPN connected ({})", snap.active_profile_name), ToastKind::Success);
                        }
                        crate::vpn::VpnStatus::Error(err) => {
                            app.show_toast(&format!("VPN error: {err}"), ToastKind::Error);
                        }
                        _ => {}
                    }
                    let was_conn = app.last_vpn_status.is_connected();
                    let is_conn = cur.is_connected();
                    app.last_vpn_status = cur;
                    app.last_vpn_traffic = traffic;
                    if was_conn != is_conn {
                        app.update_layout();
                    }
                    app.invalidate();
                } else if cur.is_connected() && traffic != app.last_vpn_traffic {
                    app.last_vpn_traffic = traffic;
                    app.invalidate();
                }
                let mut dl_dirty = false;
                if !app.media_jobs.is_empty() {
                    app.sync_media_job_progress();
                    dl_dirty = true;
                }
                if !app.fast_dl_jobs.is_empty() {
                    app.sync_fast_dl_progress();
                    dl_dirty = true;
                }
                if dl_dirty {
                    app.invalidate();
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_TOUR_ANIM {
                app.tick_tour_anim();
                return LRESULT(0);
            }
            if wparam.0 == TIMER_LOAD_ANIM {
                app.tick_loading_anim();
                return LRESULT(0);
            }
            if wparam.0 == TIMER_TAB_PREVIEW {
                let _ = KillTimer(Some(hwnd), TIMER_TAB_PREVIEW);
                if let Some(idx) = app.preview_pending_tab.take() {
                    app.show_tab_preview_for(idx);
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_CAPTURE_PREVIEW {
                let _ = KillTimer(Some(hwnd), TIMER_CAPTURE_PREVIEW);
                if let Some(tid) = app.preview_capture_tab_id.take() {
                    if tid == app.tabs.active().id && !is_internal_url(&app.tabs.active().url) {
                        app.engine.capture_tab_preview(tid);
                    }
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_TOAST {
                let _ = KillTimer(Some(hwnd), TIMER_TOAST);
                app.toast_msg = None;
                app.hide_toast_window();
                app.invalidate();
                return LRESULT(0);
            }
            if wparam.0 == TIMER_OMNI_SUGGEST {
                let _ = KillTimer(Some(hwnd), TIMER_OMNI_SUGGEST);
                if app.edit_focused {
                    let q = app.omni_typed_query.trim().to_ascii_lowercase();
                    if q.len() >= 2 && !q.contains("://") && !q.starts_with("kryon://") {
                        app.omni_suggest_seq = app.omni_suggest_seq.wrapping_add(1);
                        let seq = app.omni_suggest_seq;
                        let engine = app.config.search_engine.clone();
                        let queue = Arc::clone(&app.async_queue);
                        let hwnd_raw = hwnd.0 as isize;
                        std::thread::spawn(move || {
                            let suggestions = fetch_search_suggestions(&q, &engine);
                            if let Ok(mut queue_g) = queue.lock() {
                                queue_g.push_back(AsyncResult::OmniSuggestions {
                                    seq,
                                    query: q,
                                    suggestions,
                                });
                            }
                            unsafe {
                                let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_ASYNC_RESULT, WPARAM(0), LPARAM(0));
                            }
                        });
                    }
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_CLIPBOARD_CLEAR {
                let _ = KillTimer(Some(hwnd), TIMER_CLIPBOARD_CLEAR);
                if let Some(pw) = app.last_copied_password.take() {
                    clear_clipboard_if_matches(hwnd, &pw);
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_POST_LOAD_TIDY {
                let _ = KillTimer(Some(hwnd), TIMER_POST_LOAD_TIDY);
                if let Some(tid) = app.tidy_tab_id.take() {
                    app.engine.post_load_tidy(tid);
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_EMBER {
                let now = now_epoch();
                let mut need_paint = is_newtab_url(&app.tabs.active().url) || app.config.effective_tab_layout() == "vertical";
                if app.config.ember_timeout_mins > 0 {
                    let expired = app.tabs.expire_idle_private_tabs(now, app.config.ember_timeout_mins as u64 * 60);
                    if !expired.is_empty() { for rid in expired { app.cleanup_tab_caches(rid); } app.update_layout(); need_paint = true; }
                }
                let sleep_secs = app.config.sleep_after_secs as u64;
                let unload_secs = app.config.unload_after_mins as u64 * 60;
                if sleep_secs > 0 || unload_secs > 0 {
                    let cfg_ref = app.config.clone();
                    let (to_sleep, to_unload) = app.tabs.idle_tabs_to_sleep(now, sleep_secs, unload_secs, |u| cfg_ref.is_never_sleep_url(u));
                    if !to_sleep.is_empty() || !to_unload.is_empty() {
                        for id in to_sleep { app.engine.suspend_tab(id); }
                        for id in to_unload { app.engine.close_tab(id); }
                        need_paint = true;
                    }
                }
                if app.config.memory_limit_mb > 0 && app.engine.memory_usage_mb().1 > app.config.memory_limit_mb as f64 {
                    app.douse_other_tabs_now();
                    need_paint = true;
                }
                if need_paint { app.invalidate(); }
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            let (ctrl, shift, alt) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0 || msg == WM_SYSKEYDOWN);
            if msg == WM_KEYDOWN && app.welcome_tour.is_some() && !ctrl && !alt {
                match vk {
                    0x1B => { app.close_welcome_tour(true); return LRESULT(0); } // Escape
                    0x0D => { app.handle_tour_action(TourAction::NextStep); return LRESULT(0); } // Enter
                    0x25 => { app.handle_tour_action(TourAction::PrevStep); return LRESULT(0); } // Left
                    0x27 => {
                        if app.welcome_tour.as_ref().is_some_and(|t| t.step() + 1 < 4) {
                            app.handle_tour_action(TourAction::NextStep);
                        }
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
            if let Some(target_id) = app.capturing_shortcut.clone() {
                if handle_shortcut_capture(app, target_id, vk, ctrl, shift, alt) {
                    return LRESULT(0);
                }
            }
            if app.shortcuts.is_intercepted(vk, ctrl, shift, alt) { app.handle_shortcut(vk, ctrl, shift, alt); return LRESULT(0); }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APP_WEBVIEW_EVENT => { app.process_webview_events(); LRESULT(0) }
        WM_APP_ASYNC_RESULT => { app.process_async_results(); LRESULT(0) }
        WM_APP_POPUP_ACTION => { app.handle_popup_action(); LRESULT(0) }
        WM_APP_CLOSE_EXT_POPUP => { app.close_extension_popup(); LRESULT(0) }
        WM_APP_OMNI_PICK => {
            let picked_opt = app.omni_pick_slot.borrow_mut().take();
            if let Some(picked) = picked_opt {
                app.apply_omni_pick(picked);
            }
            LRESULT(0)
        }
        WM_APP_OMNI_KEY_DOWN => {
            let visible = app.omni_dropdown.as_ref().map(|od| od.is_visible()).unwrap_or(false);
            if !visible { app.refresh_omni_suggestions(false); }
            if let Some(ref mut od) = app.omni_dropdown { od.move_selection(1); }
            LRESULT(0)
        }
        WM_APP_OMNI_KEY_UP => {
            if let Some(ref mut od) = app.omni_dropdown { od.move_selection(-1); }
            LRESULT(0)
        }
        WM_APP_OMNIBOX_ENTER => {
            let picked = app.omni_dropdown.as_ref().and_then(|od| od.selected_item());
            if let Some(p) = picked {
                app.apply_omni_pick(p);
            } else {
                if let Some(ref mut od) = app.omni_dropdown { od.hide(); }
                let text = app.read_omnibox_text();
                app.edit_focused = false;
                let _ = SetFocus(Some(hwnd));
                app.navigate_active(&text);
                app.focus_active_webview_if_ready();
            }
            LRESULT(0)
        }
        WM_APP_OMNIBOX_ESCAPE => {
            if let Some(ref mut od) = app.omni_dropdown { od.hide(); }
            app.edit_focused = false;
            app.sync_omnibox_text_force();
            let _ = SetFocus(Some(hwnd));
            if !is_internal_url(&app.tabs.active().url) { app.engine.focus(app.tabs.active().id); }
            app.invalidate();
            LRESULT(0)
        }
        WM_APP_START_SEARCH_ENTER => {
            let text = App::read_edit_text(app.start_edit_hwnd);
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                let _ = SetWindowTextW(app.start_edit_hwnd, w!(""));
                app.start_edit_focused = false;
                let _ = SetFocus(Some(hwnd));
                app.navigate_active(&trimmed);
                app.focus_active_webview_if_ready();
            }
            LRESULT(0)
        }
        WM_APP_START_SEARCH_ESCAPE => {
            app.start_edit_focused = false;
            let _ = SetFocus(Some(hwnd));
            app.invalidate();
            LRESULT(0)
        }
        WM_APP_EDIT_CONTEXT => {
            let is_start = wparam.0 != 0;
            let mut sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let mut sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if sx == -1 && sy == -1 {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                sx = pt.x;
                sy = pt.y;
            }
            app.open_edit_context_menu(is_start, sx, sy);
            LRESULT(0)
        }
        WM_SETFOCUS => { app.focus_active_webview_if_ready(); app.invalidate(); LRESULT(0) }
        WM_KILLFOCUS => {
            app.capturing_shortcut = None;
            app.invalidate();
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if app.config.color_mode == "automatic" {
                let matches_color_set = if lparam.0 == 0 {
                    true
                } else {
                    let p = lparam.0 as *const u16;
                    let mut len = 0usize;
                    while len < 64 && *p.add(len) != 0 {
                        len += 1;
                    }
                    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
                        .eq_ignore_ascii_case("ImmersiveColorSet")
                };
                if matches_color_set {
                    app.refresh_theme();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => { app.hide_overlays(); app.hide_toast_window(); app.close_extension_popup(); app.save_state_on_close(); let _ = DestroyWindow(hwnd); LRESULT(0) }
        WM_DESTROY => {
            let _ = app.carbon.save(&app.storage.carbon_path());
            clear_window_app_properties(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_shortcut_capture(
    app: &mut App,
    target_id: String,
    vk: u32,
    ctrl: bool,
    shift: bool,
    alt: bool,
) -> bool {
    if vk == crate::shortcuts::VK_ESCAPE {
        app.capturing_shortcut = None;
        app.invalidate();
        return true;
    }
    if matches!(
        vk,
        crate::shortcuts::VK_SHIFT | crate::shortcuts::VK_CONTROL | crate::shortcuts::VK_MENU
    ) {
        return true;
    }
    let candidate = KeyBinding::new(vk, ctrl, shift, alt);
    if candidate.is_safe_for_rebind() {
        let conflicting: Vec<String> = app
            .config
            .custom_shortcuts
            .iter()
            .filter(|(k, v)| k.as_str() != target_id && **v == candidate)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &conflicting {
            app.config.custom_shortcuts.remove(k);
        }
        app.config.custom_shortcuts.insert(target_id, candidate);
        app.shortcuts = ShortcutMap::from_overrides(&app.config.custom_shortcuts);
        app.engine.set_shortcuts(app.shortcuts.clone());
        let _ = app.config.save(&app.storage);
        app.capturing_shortcut = None;
        app.show_toast(
            &format!("Shortcut updated to {}", candidate.format_label()),
            ToastKind::Success,
        );
    } else {
        app.show_toast(
            "That key combo cannot be bound (reserved for typing/clipboard).",
            ToastKind::Warning,
        );
    }
    app.invalidate();
    true
}

pub fn match_host_prefix(typed: &str, url: &str) -> Option<String> {
    let t = typed.trim();
    if t.is_empty() || t.contains(' ') || t.contains("://") || t.starts_with("kryon://") {
        return None;
    }
    let host = crate::blocker::extract_host(url)?;
    let t_low = t.to_ascii_lowercase();
    let host_low = host.to_ascii_lowercase();
    let candidate = if t_low.starts_with("www.") {
        host_low.as_str()
    } else {
        host_low.strip_prefix("www.").unwrap_or(host_low.as_str())
    };
    if candidate.starts_with(&t_low) && candidate.len() > t_low.len() {
        Some(format!("{t}{}/", &candidate[t_low.len()..]))
    } else {
        None
    }
}

pub fn parse_opensearch_suggestions(body: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array().and_then(|a| a.get(1)).and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|v| v.as_str().map(str::trim))
        .filter(|s| !s.is_empty())
        .take(6)
        .map(|s| s.to_string())
        .collect()
}

fn fetch_search_suggestions(query: &str, search_engine: &str) -> Vec<String> {
    let enc = crate::config::percent_encode(query);
    let url = if search_engine.contains("duckduckgo.com") {
        format!("https://duckduckgo.com/ac/?q={enc}&type=list")
    } else if search_engine.contains("bing.com") {
        format!("https://api.bing.com/osjson.aspx?query={enc}")
    } else {
        format!("https://suggestqueries.google.com/complete/search?client=firefox&q={enc}")
    };
    crate::http::http_get_text(&url)
        .map(|body| parse_opensearch_suggestions(&body))
        .unwrap_or_default()
}

fn resolve_close_window_geometry(
    fullscreen: bool,
    is_zoomed: bool,
    saved_show_cmd: Option<u32>,
    saved_normal_rect: Option<RECT>,
    current_rect: Option<RECT>,
) -> (bool, Option<RECT>) {
    if fullscreen {
        (saved_show_cmd == Some(SW_SHOWMAXIMIZED.0 as u32), saved_normal_rect)
    } else if is_zoomed {
        (true, None)
    } else {
        (false, current_rect)
    }
}

#[cfg(test)]
mod omni_tests {
    use super::*;

    #[test]
    fn matches_host_prefix_and_strips_www() {
        assert_eq!(
            match_host_prefix("memon", "https://memonotepad.com/notes").as_deref(),
            Some("memonotepad.com/")
        );
        assert_eq!(
            match_host_prefix("you", "https://www.youtube.com/watch?v=1").as_deref(),
            Some("youtube.com/")
        );
        assert_eq!(
            match_host_prefix("www.you", "https://www.youtube.com/").as_deref(),
            Some("www.youtube.com/")
        );
        assert_eq!(match_host_prefix("my query", "https://example.com/"), None);
        assert_eq!(match_host_prefix("kryon://", "kryon://settings"), None);
    }

    #[test]
    fn parses_opensearch_json_suggestions() {
        let sample = r#"["memon",["memonotepad","memonopoli artinya","memo notepad",""]]"#;
        assert_eq!(
            parse_opensearch_suggestions(sample),
            vec!["memonotepad", "memonopoli artinya", "memo notepad"]
        );
        assert!(parse_opensearch_suggestions("invalid").is_empty());
    }

    #[test]
    fn resolve_close_window_geometry_handles_fullscreen_without_forcing_maximized() {
        let normal = RECT { left: 100, top: 80, right: 1380, bottom: 900 };
        let cur = RECT { left: 20, top: 20, right: 1200, bottom: 800 };
        // Fullscreen entered from normal window must NOT persist as maximized
        assert_eq!(
            resolve_close_window_geometry(true, true, Some(SW_SHOW.0 as u32), Some(normal), Some(cur)),
            (false, Some(normal))
        );
        // Fullscreen entered from maximized window preserves maximized
        assert_eq!(
            resolve_close_window_geometry(true, true, Some(SW_SHOWMAXIMIZED.0 as u32), Some(normal), Some(cur)),
            (true, Some(normal))
        );
        // Normal close keeps current rect
        assert_eq!(
            resolve_close_window_geometry(false, false, None, None, Some(cur)),
            (false, Some(cur))
        );
        // Maximized close preserves maximized flag without overwriting normal rect
        assert_eq!(
            resolve_close_window_geometry(false, true, None, None, Some(cur)),
            (true, None)
        );
    }
}
