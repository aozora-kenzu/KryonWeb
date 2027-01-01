use crate::blocker::Blocker;
use crate::config::{doh_template_for_config, AppConfig, Storage};
use crate::downloads::DownloadState;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, GetAvailableCoreWebView2BrowserVersionString,
    ICoreWebView2,
    ICoreWebView2AcceleratorKeyPressedEventHandler, ICoreWebView2BrowserExtension,
    ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2Deferral,
    ICoreWebView2DownloadOperation, ICoreWebView2DownloadStartingEventArgs,
    ICoreWebView2Environment, ICoreWebView2Environment5, ICoreWebView2Environment10,
    ICoreWebView2EnvironmentOptions,
    ICoreWebView2NewWindowRequestedEventHandler, ICoreWebView2Profile7,
    ICoreWebView2WebResourceRequestedEventHandler,
    ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2_4, ICoreWebView2_8,
    ICoreWebView2_11, ICoreWebView2_13, ICoreWebView2_15, ICoreWebView2_19,
    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, COREWEBVIEW2_COLOR,
    COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND, COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    BrowserProcessExitedEventHandler,
    BytesReceivedChangedEventHandler, CallDevToolsProtocolMethodCompletedHandler,
    CapturePreviewCompletedHandler, ContextMenuRequestedEventHandler,
    CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    FaviconChangedEventHandler, GetCookiesCompletedHandler, GetFaviconCompletedHandler,
    HistoryChangedEventHandler, IsDocumentPlayingAudioChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
    ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler,
    SourceChangedEventHandler, StateChangedEventHandler, TrySuspendCompletedHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    ZoomFactorChangedEventHandler,
};
use windows::core::{w, Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::STREAM_SEEK_SET;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, PostMessageW, WM_APP};

pub const WM_APP_WEBVIEW_EVENT: u32 = WM_APP + 1;

const COSMETIC_JS: &str = include_str!("../assets/cosmetic.js");
const ANTI_ADBLOCK_JS: &str = include_str!("../assets/anti_adblock.js");
const JSON_VIEWER_JS: &str = include_str!("../assets/json_viewer.js");
const CWS_HELPER_JS: &str = include_str!("../assets/cws_helper.js");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptTag {
    TranslateExtract,
    TranslateSelection,
    TranslateApply,
    TranslateRestore,
    Autofill,
    MediaAction,
    MediaScan,
    CarbonMeasure,
    SavePageHtml,
}

#[derive(Debug, Clone)]
pub enum WebViewEvent {
    EnvReady {
        is_private: bool,
    },
    EnvFailed {
        #[allow(dead_code)]
        is_private: bool,
        message: String,
    },
    BrowserProcessExited {
        is_private: bool,
    },
    ControllerInvalidState {
        is_private: bool,
        tab_id: u64,
        url: String,
        bounds: RECT,
        message: String,
    },
    NavigationStarting {
        tab_id: u64,
        url: String,
    },
    NavigationCompleted {
        tab_id: u64,
        can_go_back: bool,
        can_go_forward: bool,
    },
    SourceChanged {
        tab_id: u64,
        url: String,
    },
    TitleChanged {
        tab_id: u64,
        title: String,
    },
    HistoryChanged {
        tab_id: u64,
        can_go_back: bool,
        can_go_forward: bool,
    },
    ZoomFactorChanged {
        tab_id: u64,
        zoom_pct: u32,
    },
    NewTabRequested {
        url: String,
        is_private: bool,
    },
    AdBlocked {
        tab_id: u64,
        count: u32,
    },
    MediaDetected {
        tab_id: u64,
        item: crate::media::DetectedMedia,
    },
    AudioStateChanged {
        tab_id: u64,
        playing: bool,
        muted: bool,
    },
    DownloadUpdated {
        id: u64,
        filename: String,
        path: String,
        url: String,
        received: i64,
        total: i64,
        state: DownloadState,
    },
    AskDownloadPath {
        prompt_id: u64,
        suggested_name: String,
    },
    StartFastDlProbe {
        prompt_id: u64,
        url: String,
        target_path: std::path::PathBuf,
        filename: String,
        referer: Option<String>,
        cookies: Option<String>,
    },
    ScriptResult {
        tab_id: u64,
        tag: ScriptTag,
        json_result: String,
    },
    ExtensionLoaded {
        path: String,
        runtime_id: String,
    },
    ExtensionLoadFailed {
        path: String,
        message: String,
    },
    FaviconUpdated {
        tab_id: u64,
        png_bytes: Vec<u8>,
    },
    PreviewCaptured {
        tab_id: u64,
        png_bytes: Vec<u8>,
    },
    ScreenshotCaptured {
        #[allow(dead_code)]
        tab_id: u64,
        purpose: crate::capture::CapturePurpose,
        result: Result<Vec<u8>, String>,
    },
    InstallStoreExtension {
        tab_id: u64,
        ext_id: String,
    },
    ExtPopupCloseRequested,
    ExtPopupMeasured {
        width: i32,
        height: i32,
    },
    AcceleratorKey {
        vk: u32,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    ContextMenuRequested {
        tab_id: u64,
        screen_x: i32,
        screen_y: i32,
        link_url: Option<String>,
        img_url: Option<String>,
        selection: Option<String>,
        is_editable: bool,
        page_url: String,
    },
}

struct TabController {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    #[allow(dead_code)]
    is_private: bool,
    cosmetic_script_id: Rc<RefCell<Option<String>>>,
}

#[derive(Clone)]
struct PendingNav {
    url: String,
    is_private: bool,
    bounds: RECT,
}

#[derive(Clone)]
struct PendingExtPopup {
    hwnd: HWND,
    url: String,
    bounds: RECT,
}

#[derive(Clone)]
struct PendingDownloadPrompt {
    args: ICoreWebView2DownloadStartingEventArgs,
    deferral: ICoreWebView2Deferral,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupExtension {
    pub path: String,
    pub runtime_id: String,
}

enum ExtSyncState {
    NotStarted,
    InProgress(Vec<Box<dyn FnOnce()>>),
    Done,
}

#[derive(Clone)]
pub struct EngineConfig {
    pub adblock_enabled: bool,
    pub cosmetic_adblock: bool,
    pub anti_adblock_dismiss: bool,
    pub https_first: bool,
    pub darken_websites: bool,
    pub hardware_acceleration: bool,
    pub stop_autoplay: bool,
    pub reduce_ssd_writes: bool,
    pub ask_download_location: bool,
    pub windows_notifications: bool,
    pub force_smooth_animations: bool,
    pub reduced_motion: bool,
    pub download_folder: String,
    pub download_categorize: bool,
    pub doh_provider: String,
    pub custom_doh_url: String,
    pub vpn_proxy_port: Option<u16>,
    pub extensions_enabled: bool,
    pub language: String,
    pub startup_extensions: Vec<StartupExtension>,
    pub disabled_extension_ids: Vec<String>,
}

impl EngineConfig {
    pub fn from_app(cfg: &AppConfig, startup_extensions: Vec<StartupExtension>) -> Self {
        Self {
            adblock_enabled: cfg.adblock_enabled,
            cosmetic_adblock: cfg.cosmetic_adblock,
            anti_adblock_dismiss: cfg.anti_adblock_dismiss,
            https_first: cfg.https_first,
            darken_websites: cfg.darken_websites,
            hardware_acceleration: cfg.hardware_acceleration,
            stop_autoplay: cfg.stop_autoplay,
            reduce_ssd_writes: cfg.reduce_ssd_writes,
            ask_download_location: cfg.ask_download_location,
            windows_notifications: cfg.windows_notifications,
            force_smooth_animations: cfg.force_smooth_animations,
            reduced_motion: cfg.reduced_motion,
            download_folder: cfg.effective_download_dir().to_string_lossy().to_string(),
            download_categorize: cfg.download_categorize,
            doh_provider: cfg.doh_provider.clone(),
            custom_doh_url: cfg.custom_doh_url.clone(),
            vpn_proxy_port: None,
            extensions_enabled: cfg.extensions_enabled,
            language: cfg.language.clone(),
            startup_extensions,
            disabled_extension_ids: Vec::new(),
        }
    }
}

pub fn webview2_runtime_version() -> String {
    unsafe {
        let mut ver = PWSTR::null();
        if GetAvailableCoreWebView2BrowserVersionString(None, &mut ver).is_ok() && !ver.is_null() {
            let s = pwstr_to_string(ver);
            if !s.is_empty() {
                return s;
            }
        }
    }
    "Unknown".to_string()
}

fn motion_cdp_json(force_smooth: bool, reduced_motion: bool) -> &'static str {
    if reduced_motion {
        r#"{"features":[{"name":"prefers-reduced-motion","value":"reduce"}]}"#
    } else if force_smooth {
        r#"{"features":[{"name":"prefers-reduced-motion","value":"no-preference"}]}"#
    } else {
        r#"{"features":[]}"#
    }
}

fn apply_motion_cdp(webview: &ICoreWebView2, force_smooth: bool, reduced_motion: bool) {
    let params = HSTRING::from(motion_cdp_json(force_smooth, reduced_motion));
    let cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_hr, _res| Ok(())));
    unsafe {
        let _ = webview.CallDevToolsProtocolMethod(w!("Emulation.setEmulatedMedia"), &params, &cb);
    }
}

/// Reads a process's Private Working Set (matching Windows Task Manager's Memory column),
/// falling back to PrivateUsage and then WorkingSetSize if unavailable.
fn process_private_working_set_bytes(hproc: windows::Win32::Foundation::HANDLE) -> Option<u64> {
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
        PROCESS_MEMORY_COUNTERS_EX2,
    };
    unsafe {
        let mut pmc2 = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(
            hproc,
            &mut pmc2 as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            pmc2.cb,
        )
        .as_bool()
            && pmc2.PrivateWorkingSetSize > 0
        {
            return Some(pmc2.PrivateWorkingSetSize as u64);
        }
        let mut pmc_ex = PROCESS_MEMORY_COUNTERS_EX {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(
            hproc,
            &mut pmc_ex as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            pmc_ex.cb,
        )
        .as_bool()
            && pmc_ex.PrivateUsage > 0
        {
            return Some(pmc_ex.PrivateUsage as u64);
        }
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(hproc, &mut pmc, pmc.cb).as_bool() {
            return Some(pmc.WorkingSetSize as u64);
        }
        None
    }
}

pub fn current_app_memory_mb() -> f64 {
    use windows::Win32::System::Threading::GetCurrentProcess;
    let bytes = unsafe { process_private_working_set_bytes(GetCurrentProcess()) };
    bytes
        .map(|b| b as f64 / (1024.0 * 1024.0))
        .unwrap_or(6.5)
}

// Samples visible background luminance on a 6x5 viewport grid so already-dark sites
// (e.g. GitHub Dark, YouTube Dark) are left untouched instead of getting inverted.
const DETECT_DARK_PAGE_JS: &str = r#"(() => {
  const d = document, E = d.documentElement, C = e => getComputedStyle(e), W = innerWidth, H = innerHeight;
  if (!d.body || W < 40 || H < 40) return 'unknown';
  const baseDark = C(E).colorScheme.includes('dark') && matchMedia('(prefers-color-scheme: dark)').matches;
  let total = 0, dark = 0;
  for (let i = 1; i < 7; i++) {
    for (let j = 1; j < 6; j++) {
      let e = d.elementFromPoint(W * i / 7, H * j / 6), v = baseDark;
      if (e && /^(IMG|VIDEO|CANVAS|IFRAME|SVG|svg)$/.test(e.tagName)) continue;
      for (; e; e = e.parentElement) {
        const s = C(e);
        const m = s.backgroundColor.match(/^rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?/);
        if (m && (m[4] === undefined || +m[4] > 0.5)) {
          v = (0.2126 * +m[1] + 0.7152 * +m[2] + 0.0722 * +m[3]) < 85;
          break;
        }
        if (s.backgroundImage && s.backgroundImage !== 'none') {
          v = null;
          break;
        }
      }
      if (v !== null) {
        total++;
        if (v) dark++;
      }
    }
  }
  if (total < 4) return 'unknown';
  return (dark / total >= 0.75) ? 'dark' : 'light';
})()"#;

const RESOURCE_URLS_JS: &str =
    "JSON.stringify(performance.getEntriesByType('resource').slice(-250).map(e => e.name))";

fn apply_auto_dark_cdp(webview: &ICoreWebView2, enabled: bool) {
    let params = HSTRING::from(if enabled {
        r#"{"enabled":true}"#
    } else {
        "{}"
    });
    let cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_hr, _res| Ok(())));
    unsafe {
        let _ = webview.CallDevToolsProtocolMethod(
            w!("Emulation.setAutoDarkModeOverride"),
            &params,
            &cb,
        );
    }
}

fn apply_smart_darken(webview: &ICoreWebView2, darken_enabled: bool) {
    let clear_legacy =
        HSTRING::from("document.getElementById('kryon-darken-style')?.remove();");
    let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(&clear_legacy, &noop);
    }
    if !darken_enabled {
        apply_auto_dark_cdp(webview, false);
        return;
    }
    let wv_cb = webview.clone();
    let js_w = HSTRING::from(DETECT_DARK_PAGE_JS);
    let cb = ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
        if hr.is_ok() {
            let verdict: String = serde_json::from_str(&result).unwrap_or_default();
            apply_auto_dark_cdp(&wv_cb, verdict == "light");
        }
        Ok(())
    }));
    unsafe {
        let _ = webview.ExecuteScript(&js_w, &cb);
    }
}

fn apply_preferred_color_scheme(webview: &ICoreWebView2, is_dark: bool) {
    if let Ok(wv13) = webview.cast::<ICoreWebView2_13>() {
        unsafe {
            if let Ok(profile) = wv13.Profile() {
                let scheme = if is_dark {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
                };
                let _ = profile.SetPreferredColorScheme(scheme);
            }
        }
    }
}

fn sync_cosmetic_doc_script(
    webview: &ICoreWebView2,
    script_id_slot: &Rc<RefCell<Option<String>>>,
    active: bool,
) {
    if active {
        if script_id_slot.borrow().is_some() {
            return;
        }
        let slot = Rc::clone(script_id_slot);
        let js_w = HSTRING::from(COSMETIC_JS);
        let cb = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |hr, id| {
                if hr.is_ok() && !id.is_empty() {
                    *slot.borrow_mut() = Some(id);
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = webview.AddScriptToExecuteOnDocumentCreated(&js_w, &cb);
        }
    } else if let Some(id) = script_id_slot.borrow_mut().take() {
        let id_w = HSTRING::from(id);
        unsafe {
            let _ = webview.RemoveScriptToExecuteOnDocumentCreated(&id_w);
        }
    }
}

fn tally_shield_blocked(
    webview: &ICoreWebView2,
    tab_id: u64,
    is_private: bool,
    hwnd: HWND,
    blocker: &Rc<RefCell<Blocker>>,
    counted_ad_urls: &Rc<RefCell<HashMap<u64, HashSet<String>>>>,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
) {
    if is_private || !blocker.borrow().enabled {
        return;
    }
    let page_url = unsafe {
        let mut uri = PWSTR::null();
        if webview.Source(&mut uri).is_ok() {
            pwstr_to_string(uri)
        } else {
            String::new()
        }
    };
    if page_url.is_empty() || crate::config::is_internal_url(&page_url) {
        return;
    }
    let blocker_cb = Rc::clone(blocker);
    let counted_cb = Rc::clone(counted_ad_urls);
    let events_cb = Rc::clone(events);
    let js_w = HSTRING::from(RESOURCE_URLS_JS);
    let cb = ExecuteScriptCompletedHandler::create(Box::new(move |hr, json_result| {
        if hr.is_err() || !blocker_cb.borrow().enabled {
            return Ok(());
        }
        let inner: String = serde_json::from_str(&json_result).unwrap_or_default();
        let urls: Vec<String> = serde_json::from_str(&inner).unwrap_or_default();
        if urls.is_empty() {
            return Ok(());
        }
        let mut new_urls: Vec<String> = Vec::new();
        {
            let mut map = counted_cb.borrow_mut();
            let set = map.entry(tab_id).or_default();
            if set.len() > 512 {
                set.clear();
            }
            for u in urls {
                if set.insert(u.clone()) {
                    new_urls.push(u);
                }
            }
        }
        if new_urls.is_empty() {
            return Ok(());
        }
        let refs: Vec<&str> = new_urls.iter().map(|s| s.as_str()).collect();
        let count = blocker_cb.borrow().count_blocked_urls(&refs, &page_url);
        if count > 0 {
            push_event(&events_cb, hwnd, WebViewEvent::AdBlocked { tab_id, count });
        }
        Ok(())
    }));
    unsafe {
        let _ = webview.ExecuteScript(&js_w, &cb);
    }
}

pub struct WebViewManager {
    hwnd: HWND,
    storage: Storage,
    blocker: Rc<RefCell<Blocker>>,
    cosmetic_enabled: Rc<RefCell<bool>>,
    anti_adblock_enabled: Rc<RefCell<bool>>,
    https_first: Rc<RefCell<bool>>,
    https_bypass_hosts: Rc<RefCell<HashSet<String>>>,
    pending_https_upgrades: Rc<RefCell<HashMap<u64, (String, String)>>>,
    darken_websites: Rc<RefCell<bool>>,
    preferred_dark: Rc<RefCell<bool>>,
    counted_ad_urls: Rc<RefCell<HashMap<u64, HashSet<String>>>>,
    hardware_acceleration: bool,
    stop_autoplay: bool,
    reduce_ssd_writes: bool,
    ask_download_location: Rc<RefCell<bool>>,
    windows_notifications: Rc<RefCell<bool>>,
    pending_download_prompts: Rc<RefCell<HashMap<u64, PendingDownloadPrompt>>>,
    next_dl_prompt_id: Rc<RefCell<u64>>,
    mem_cache: RefCell<(Option<std::time::Instant>, f64, f64)>,
    motion_prefs: Rc<RefCell<(bool, bool)>>,
    shortcut_map: Rc<RefCell<crate::shortcuts::ShortcutMap>>,
    download_folder: Rc<RefCell<String>>,
    download_categorize: Rc<RefCell<bool>>,
    doh_provider: String,
    custom_doh_url: String,
    vpn_proxy_port: Option<u16>,
    extensions_enabled: bool,
    language: String,
    startup_extensions: Vec<StartupExtension>,
    disabled_extension_ids: Vec<String>,
    ext_sync: Rc<RefCell<ExtSyncState>>,
    loaded_extensions: Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
    shield_extension: Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,
    events: Rc<RefCell<VecDeque<WebViewEvent>>>,
    env_normal: Rc<RefCell<Option<ICoreWebView2Environment>>>,
    env_private: Rc<RefCell<Option<ICoreWebView2Environment>>>,
    env_normal_init: bool,
    env_private_init: bool,
    env_recovery_attempted: [bool; 2],
    controllers: Rc<RefCell<HashMap<u64, TabController>>>,
    ext_popup_controller: Rc<RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>>>,
    ext_popup_creating: Rc<RefCell<bool>>,
    pending_ext_popup: Option<PendingExtPopup>,
    downloads: Rc<RefCell<HashMap<u64, ICoreWebView2DownloadOperation>>>,
    next_download_id: Rc<RefCell<u64>>,
    pending: Rc<RefCell<HashMap<u64, PendingNav>>>,
    creating: Rc<RefCell<HashMap<u64, bool>>>,
    active_visible_tab: Rc<RefCell<Option<u64>>>,
    latest_bounds: Rc<RefCell<RECT>>,
    webapp_scope_url: Option<String>,
    bg_color: COREWEBVIEW2_COLOR,
}

impl WebViewManager {
    pub fn new(hwnd: HWND, storage: Storage, cfg: EngineConfig) -> Self {
        let mut blocker = Blocker::new(cfg.adblock_enabled);
        blocker.reload_from_shield(&storage.shield_dir(), &storage.custom_filters_path());
        Self {
            hwnd,
            storage,
            blocker: Rc::new(RefCell::new(blocker)),
            cosmetic_enabled: Rc::new(RefCell::new(cfg.cosmetic_adblock)),
            anti_adblock_enabled: Rc::new(RefCell::new(cfg.anti_adblock_dismiss)),
            https_first: Rc::new(RefCell::new(cfg.https_first)),
            https_bypass_hosts: Rc::new(RefCell::new(HashSet::new())),
            pending_https_upgrades: Rc::new(RefCell::new(HashMap::new())),
            darken_websites: Rc::new(RefCell::new(cfg.darken_websites)),
            preferred_dark: Rc::new(RefCell::new(true)),
            counted_ad_urls: Rc::new(RefCell::new(HashMap::new())),
            hardware_acceleration: cfg.hardware_acceleration,
            stop_autoplay: cfg.stop_autoplay,
            reduce_ssd_writes: cfg.reduce_ssd_writes,
            ask_download_location: Rc::new(RefCell::new(cfg.ask_download_location)),
            windows_notifications: Rc::new(RefCell::new(cfg.windows_notifications)),
            pending_download_prompts: Rc::new(RefCell::new(HashMap::new())),
            next_dl_prompt_id: Rc::new(RefCell::new(1)),
            mem_cache: RefCell::new((None, 0.0, 0.0)),
            motion_prefs: Rc::new(RefCell::new((cfg.force_smooth_animations, cfg.reduced_motion))),
            shortcut_map: Rc::new(RefCell::new(crate::shortcuts::ShortcutMap::default())),
            download_folder: Rc::new(RefCell::new(cfg.download_folder)),
            download_categorize: Rc::new(RefCell::new(cfg.download_categorize)),
            doh_provider: cfg.doh_provider,
            custom_doh_url: cfg.custom_doh_url,
            vpn_proxy_port: cfg.vpn_proxy_port,
            extensions_enabled: cfg.extensions_enabled,
            language: cfg.language,
            startup_extensions: cfg.startup_extensions,
            disabled_extension_ids: cfg.disabled_extension_ids,
            ext_sync: Rc::new(RefCell::new(ExtSyncState::NotStarted)),
            loaded_extensions: Rc::new(RefCell::new(HashMap::new())),
            shield_extension: Rc::new(RefCell::new(None)),
            events: Rc::new(RefCell::new(VecDeque::new())),
            env_normal: Rc::new(RefCell::new(None)),
            env_private: Rc::new(RefCell::new(None)),
            env_normal_init: false,
            env_private_init: false,
            env_recovery_attempted: [false, false],
            controllers: Rc::new(RefCell::new(HashMap::new())),
            ext_popup_controller: Rc::new(RefCell::new(None)),
            ext_popup_creating: Rc::new(RefCell::new(false)),
            pending_ext_popup: None,
            downloads: Rc::new(RefCell::new(HashMap::new())),
            next_download_id: Rc::new(RefCell::new(1)),
            pending: Rc::new(RefCell::new(HashMap::new())),
            creating: Rc::new(RefCell::new(HashMap::new())),
            active_visible_tab: Rc::new(RefCell::new(None)),
            latest_bounds: Rc::new(RefCell::new(RECT::default())),
            webapp_scope_url: None,
            bg_color: COREWEBVIEW2_COLOR {
                A: 255,
                R: 0x0B,
                G: 0x0D,
                B: 0x14,
            },
        }
    }

    pub fn set_webapp_scope_url(&mut self, url: Option<String>) {
        self.webapp_scope_url = url;
    }

    pub fn set_adblock_enabled(&self, enabled: bool) {
        self.blocker.borrow_mut().enabled = enabled;
        if let Some(ext) = self.shield_extension.borrow().clone() {
            let cb = BrowserExtensionEnableCompletedHandler::create(Box::new(|_hr| Ok(())));
            unsafe {
                let _ = ext.Enable(enabled, &cb);
            }
        }
        let cosmetic_active = enabled && *self.cosmetic_enabled.borrow();
        let js = HSTRING::from(if cosmetic_active {
            COSMETIC_JS
        } else if !enabled {
            "window.__kryonCosmeticEnabled=false;window.__kryonAntiAdblockEnabled=false;document.getElementById('kryon-cosmetic-style')?.remove();document.getElementById('kryon-site-cosmetic')?.remove();"
        } else {
            "window.__kryonCosmeticEnabled=false;document.getElementById('kryon-cosmetic-style')?.remove();document.getElementById('kryon-site-cosmetic')?.remove();"
        });
        for tc in self.controllers.borrow().values() {
            sync_cosmetic_doc_script(&tc.webview, &tc.cosmetic_script_id, cosmetic_active);
            let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
            unsafe {
                let _ = tc.webview.ExecuteScript(&js, &noop);
            }
        }
    }

    pub fn reload_shield_rules_and_extension(&mut self) {
        let shield_dir = self.storage.shield_dir();
        let stamp_path = self.storage.webview_default_dir().join("shield_loaded.stamp");
        let custom_path = self.storage.custom_filters_path();
        self.blocker.borrow_mut().reload_from_shield(&shield_dir, &custom_path);
        let enabled = self.blocker.borrow().enabled;
        let webview_opt = self
            .controllers
            .borrow()
            .values()
            .find(|c| !c.is_private)
            .map(|c| c.webview.clone());
        let Some(webview) = webview_opt else {
            let _ = std::fs::remove_file(&stamp_path);
            let mut st = self.ext_sync.borrow_mut();
            if matches!(*st, ExtSyncState::Done) {
                *st = ExtSyncState::NotStarted;
            }
            return;
        };
        let slot = Rc::clone(&self.shield_extension);
        let old_ext = slot.borrow_mut().take();
        if let Some(ext) = old_ext {
            let wv_cb = webview.clone();
            let sd_cb = shield_dir.clone();
            let sp_cb = stamp_path.clone();
            let sl_cb = Rc::clone(&slot);
            let cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_hr| {
                load_shield_extension_with_cb(&wv_cb, &sd_cb, &sp_cb, enabled, &sl_cb, Box::new(|| {}));
                Ok(())
            }));
            let res = unsafe { ext.Remove(&cb) };
            if res.is_err() {
                load_shield_extension_with_cb(&webview, &shield_dir, &stamp_path, enabled, &slot, Box::new(|| {}));
            }
        } else {
            load_shield_extension_with_cb(&webview, &shield_dir, &stamp_path, enabled, &slot, Box::new(|| {}));
        }
    }

    pub fn set_preferred_dark(&self, is_dark: bool) {
        *self.preferred_dark.borrow_mut() = is_dark;
        let darken_on = *self.darken_websites.borrow();
        for tc in self.controllers.borrow().values() {
            apply_preferred_color_scheme(&tc.webview, is_dark);
            if darken_on {
                apply_smart_darken(&tc.webview, true);
            }
        }
    }

    pub fn set_darken_websites(&self, enabled: bool) {
        *self.darken_websites.borrow_mut() = enabled;
        for tc in self.controllers.borrow().values() {
            apply_smart_darken(&tc.webview, enabled);
        }
    }

    /// Runs post-load V8 GC, lazy-ad Shield tally, and SPA auto-dark re-check.
    pub fn post_load_tidy(&self, tab_id: u64) {
        let Some((webview, is_private)) = self
            .controllers
            .borrow()
            .get(&tab_id)
            .map(|tc| (tc.webview.clone(), tc.is_private))
        else {
            return;
        };
        let gc_cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_hr, _res| Ok(())));
        unsafe {
            let _ = webview.CallDevToolsProtocolMethod(
                w!("HeapProfiler.collectGarbage"),
                w!("{}"),
                &gc_cb,
            );
        }
        self.mem_cache.borrow_mut().0 = None;
        tally_shield_blocked(
            &webview,
            tab_id,
            is_private,
            self.hwnd,
            &self.blocker,
            &self.counted_ad_urls,
            &self.events,
        );
        if *self.darken_websites.borrow() {
            apply_smart_darken(&webview, true);
        }
    }

    pub fn set_next_download_id(&self, next_id: u64) {
        *self.next_download_id.borrow_mut() = next_id.max(1);
    }

    pub fn set_windows_notifications(&self, enabled: bool) {
        *self.windows_notifications.borrow_mut() = enabled;
    }

    pub fn set_doh(&mut self, provider: String, custom_url: String) {
        self.doh_provider = provider;
        self.custom_doh_url = custom_url;
    }

    pub fn vpn_proxy_port(&self) -> Option<u16> {
        self.vpn_proxy_port
    }

    pub fn set_vpn_proxy_port(&mut self, port: Option<u16>) {
        self.vpn_proxy_port = port;
    }

    pub fn set_hardware_acceleration(&mut self, enabled: bool) {
        self.hardware_acceleration = enabled;
    }

    pub fn set_language(&mut self, lang: String) {
        self.language = lang;
    }

    pub fn set_extensions_enabled(&mut self, enabled: bool) {
        self.extensions_enabled = enabled;
        for ext in self.loaded_extensions.borrow().values() {
            let cb = BrowserExtensionEnableCompletedHandler::create(Box::new(|_hr| Ok(())));
            unsafe {
                let _ = ext.Enable(enabled, &cb);
            }
        }
    }

    pub fn set_motion_prefs(&mut self, force_smooth: bool, reduced_motion: bool) {
        *self.motion_prefs.borrow_mut() = (force_smooth, reduced_motion);
        let map = self.controllers.borrow();
        for tc in map.values() {
            apply_motion_cdp(&tc.webview, force_smooth, reduced_motion);
        }
    }

    pub fn set_shortcuts(&self, map: crate::shortcuts::ShortcutMap) {
        *self.shortcut_map.borrow_mut() = map;
    }

    pub fn is_env_initialized(&self) -> bool {
        self.env_normal_init || self.env_private_init
    }

    pub fn set_stop_autoplay(&mut self, enabled: bool) {
        self.stop_autoplay = enabled;
    }

    pub fn set_reduce_ssd_writes(&mut self, enabled: bool) {
        self.reduce_ssd_writes = enabled;
    }

    pub fn set_ask_download_location(&self, enabled: bool) {
        *self.ask_download_location.borrow_mut() = enabled;
    }

    pub fn complete_download_prompt(&self, prompt_id: u64, chosen_path: Option<std::path::PathBuf>) {
        let Some(prompt) = self.pending_download_prompts.borrow_mut().remove(&prompt_id) else {
            return;
        };
        unsafe {
            match chosen_path {
                Some(path) => {
                    let target_w = HSTRING::from(path.as_os_str());
                    let _ = prompt.args.SetResultFilePath(&target_w);
                    if let Ok(op) = prompt.args.DownloadOperation() {
                        let mut dl_uri = String::new();
                        let mut uri_pw = PWSTR::null();
                        if op.Uri(&mut uri_pw).is_ok() {
                            dl_uri = pwstr_to_string(uri_pw);
                        }
                        if crate::fast_dl::is_eligible_url(&dl_uri) {
                            let filename = Path::new(&path)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("download.bin")
                                .to_string();
                            self.pending_download_prompts
                                .borrow_mut()
                                .insert(prompt_id, prompt);
                            push_event(
                                &self.events,
                                self.hwnd,
                                WebViewEvent::StartFastDlProbe {
                                    prompt_id,
                                    url: dl_uri,
                                    target_path: path,
                                    filename,
                                    referer: None,
                                    cookies: None,
                                },
                            );
                            return;
                        }
                        attach_download_operation(
                            self.hwnd,
                            &op,
                            &self.downloads,
                            &self.next_download_id,
                            &self.events,
                        );
                    }
                }
                None => {
                    let _ = prompt.args.SetCancel(true);
                }
            }
            let _ = prompt.deferral.Complete();
        }
    }

    pub fn resolve_fast_dl_probe(&self, prompt_id: u64, accelerate: bool) {
        let Some(prompt) = self.pending_download_prompts.borrow_mut().remove(&prompt_id) else {
            return;
        };
        unsafe {
            if accelerate {
                let _ = prompt.args.SetCancel(true);
            } else if let Ok(op) = prompt.args.DownloadOperation() {
                attach_download_operation(
                    self.hwnd,
                    &op,
                    &self.downloads,
                    &self.next_download_id,
                    &self.events,
                );
            }
            let _ = prompt.deferral.Complete();
        }
    }

    /// Returns `(host_app_mb, total_including_webview2_mb)` with a 2-second TTL cache.
    pub fn memory_usage_mb(&self) -> (f64, f64) {
        let now = std::time::Instant::now();
        {
            let cache = self.mem_cache.borrow();
            if let Some(ts) = cache.0 {
                if now.duration_since(ts) < std::time::Duration::from_secs(2) {
                    return (cache.1, cache.2);
                }
            }
        }
        let app_mb = current_app_memory_mb();
        let mut root_pids: HashSet<u32> = HashSet::new();
        for tc in self.controllers.borrow().values() {
            let mut pid = 0u32;
            unsafe {
                if tc.webview.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    root_pids.insert(pid);
                }
            }
        }
        let engine_mb = if root_pids.is_empty() {
            0.0
        } else {
            sum_process_tree_private_mb(&root_pids)
        };
        let total_mb = app_mb + engine_mb;
        *self.mem_cache.borrow_mut() = (Some(now), app_mb, total_mb);
        (app_mb, total_mb)
    }

    pub fn set_https_first(&self, enabled: bool) {
        let was_enabled = *self.https_first.borrow();
        *self.https_first.borrow_mut() = enabled;
        if enabled && !was_enabled {
            self.https_bypass_hosts.borrow_mut().clear();
        }
    }

    pub fn set_anti_adblock_enabled(&self, enabled: bool) {
        *self.anti_adblock_enabled.borrow_mut() = enabled;
        let flag_js = HSTRING::from(format!(
            "window.__kryonAntiAdblockEnabled = {};",
            if enabled { "true" } else { "false" }
        ));
        let inject_now = enabled && self.blocker.borrow().enabled;
        let script_js = HSTRING::from(ANTI_ADBLOCK_JS);
        let map = self.controllers.borrow();
        for tc in map.values() {
            let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
            unsafe {
                let _ = tc.webview.ExecuteScript(&flag_js, &noop);
                if inject_now {
                    let noop2 = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
                    let _ = tc.webview.ExecuteScript(&script_js, &noop2);
                }
            }
        }
    }

    pub fn set_download_folder(&self, folder: String) {
        *self.download_folder.borrow_mut() = folder;
    }

    pub fn set_download_categorize(&self, enabled: bool) {
        *self.download_categorize.borrow_mut() = enabled;
    }

    pub fn set_zoom(&self, tab_id: u64, factor: f64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.controller.SetZoomFactor(factor);
            }
        }
    }

    pub fn loaded_tab_count(&self) -> usize {
        self.controllers.borrow().len()
    }

    pub fn suspend_tab(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.controller.SetIsVisible(false);
                if let Ok(wv19) = tc.webview.cast::<ICoreWebView2_19>() {
                    let _ = wv19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                }
            }
            if let Ok(wv3) = tc.webview.cast::<ICoreWebView2_3>() {
                let cb = TrySuspendCompletedHandler::create(Box::new(|_hr, _ok| Ok(())));
                unsafe {
                    let _ = wv3.TrySuspend(&cb);
                }
            }
            self.mem_cache.borrow_mut().0 = None;
        }
    }

    pub fn douse_other_tabs(&mut self, active_tab_id: u64, protected_ids: &[u64]) -> usize {
        let to_close: Vec<u64> = self
            .controllers
            .borrow()
            .keys()
            .copied()
            .filter(|&id| id != active_tab_id && !protected_ids.contains(&id))
            .collect();
        let count = to_close.len();
        for id in to_close {
            self.close_tab(id);
        }
        count
    }

    pub fn set_cosmetic_enabled(&self, enabled: bool) {
        *self.cosmetic_enabled.borrow_mut() = enabled;
        let active = enabled && self.blocker.borrow().enabled;
        let js = HSTRING::from(if active {
            COSMETIC_JS
        } else {
            "window.__kryonCosmeticEnabled=false;document.getElementById('kryon-cosmetic-style')?.remove();document.getElementById('kryon-site-cosmetic')?.remove();"
        });
        for tc in self.controllers.borrow().values() {
            sync_cosmetic_doc_script(&tc.webview, &tc.cosmetic_script_id, active);
            let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
            unsafe {
                let _ = tc.webview.ExecuteScript(&js, &noop);
            }
        }
    }

    #[allow(dead_code)]
    pub fn reload_custom_filters(&self) -> usize {
        self.blocker
            .borrow_mut()
            .load_custom_rules_from_file(&self.storage.custom_filters_path())
    }

    pub fn rule_count(&self) -> usize {
        self.blocker.borrow().rule_count()
    }

    pub fn set_bg_color(&mut self, r: u8, g: u8, b: u8) {
        self.bg_color = COREWEBVIEW2_COLOR {
            A: 255,
            R: r,
            G: g,
            B: b,
        };
        let map = self.controllers.borrow();
        for tc in map.values() {
            if let Ok(c2) = tc.controller.cast::<ICoreWebView2Controller2>() {
                unsafe {
                    let _ = c2.SetDefaultBackgroundColor(self.bg_color);
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn is_engine_active(&self) -> bool {
        self.env_normal.borrow().is_some()
            || self.env_private.borrow().is_some()
            || !self.controllers.borrow().is_empty()
    }

    pub fn drain_events(&self) -> Vec<WebViewEvent> {
        self.events.borrow_mut().drain(..).collect()
    }

    pub fn on_env_ready(&mut self, is_private: bool, active_tab_id: Option<u64>, bounds: RECT) {
        *self.latest_bounds.borrow_mut() = bounds;
        *self.active_visible_tab.borrow_mut() = active_tab_id;
        let ready_ids: Vec<u64> = self
            .pending
            .borrow()
            .iter()
            .filter(|(_, p)| p.is_private == is_private)
            .map(|(id, _)| *id)
            .collect();
        for tab_id in ready_ids {
            let nav_opt = self.pending.borrow_mut().remove(&tab_id);
            if let Some(nav) = nav_opt {
                self.create_controller(tab_id, &nav.url, nav.is_private, bounds);
            }
        }
        if !is_private {
            if let Some(p) = self.pending_ext_popup.take() {
                self.create_ext_popup_controller(p.hwnd, &p.url, p.bounds);
            }
        }
        if let Some(id) = active_tab_id {
            self.show_only(id, bounds);
        } else {
            self.hide_all();
        }
    }

    fn hide_other_controllers(&self, except_tab_id: u64) {
        for (&id, tc) in self.controllers.borrow().iter() {
            if id != except_tab_id {
                unsafe {
                    let _ = tc.controller.SetIsVisible(false);
                }
            }
        }
    }

    pub fn open_url(
        &mut self,
        tab_id: u64,
        url: &str,
        is_private: bool,
        bounds: RECT,
        visible: bool,
    ) {
        *self.latest_bounds.borrow_mut() = bounds;
        if visible {
            *self.active_visible_tab.borrow_mut() = Some(tab_id);
            self.hide_other_controllers(tab_id);
        } else if *self.active_visible_tab.borrow() == Some(tab_id) {
            *self.active_visible_tab.borrow_mut() = None;
        }
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                if visible {
                    if let Ok(wv19) = tc.webview.cast::<ICoreWebView2_19>() {
                        let _ = wv19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                    }
                    if let Ok(wv3) = tc.webview.cast::<ICoreWebView2_3>() {
                        let _ = wv3.Resume();
                    }
                }
                let _ = tc.controller.SetBounds(bounds);
                let _ = tc.controller.SetIsVisible(visible);
            }
            if !tc.is_private && matches!(*self.ext_sync.borrow(), ExtSyncState::InProgress(_)) {
                self.pending.borrow_mut().insert(
                    tab_id,
                    PendingNav {
                        url: url.to_string(),
                        is_private,
                        bounds,
                    },
                );
            } else {
                let wide = HSTRING::from(url);
                unsafe {
                    let _ = tc.webview.Navigate(&wide);
                }
            }
            return;
        }

        if self.creating.borrow().contains_key(&tab_id) {
            self.pending.borrow_mut().insert(
                tab_id,
                PendingNav {
                    url: url.to_string(),
                    is_private,
                    bounds,
                },
            );
            return;
        }

        let env_ready = if is_private {
            self.env_private.borrow().is_some()
        } else {
            self.env_normal.borrow().is_some()
        };

        if env_ready {
            self.create_controller(tab_id, url, is_private, bounds);
        } else {
            self.pending.borrow_mut().insert(
                tab_id,
                PendingNav {
                    url: url.to_string(),
                    is_private,
                    bounds,
                },
            );
            self.ensure_env(is_private);
        }
    }

    pub fn show_only(&self, active_tab_id: u64, bounds: RECT) {
        *self.latest_bounds.borrow_mut() = bounds;
        *self.active_visible_tab.borrow_mut() = Some(active_tab_id);
        let map = self.controllers.borrow();
        for (&id, tc) in map.iter() {
            unsafe {
                if id == active_tab_id {
                    if let Ok(wv19) = tc.webview.cast::<ICoreWebView2_19>() {
                        let _ = wv19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                    }
                    if let Ok(wv3) = tc.webview.cast::<ICoreWebView2_3>() {
                        let _ = wv3.Resume();
                    }
                    let _ = tc.controller.SetBounds(bounds);
                    let _ = tc.controller.SetIsVisible(true);
                } else {
                    let _ = tc.controller.SetIsVisible(false);
                }
            }
        }
    }

    pub fn hide_all(&self) {
        *self.active_visible_tab.borrow_mut() = None;
        for tc in self.controllers.borrow().values() {
            unsafe {
                let _ = tc.controller.SetIsVisible(false);
            }
        }
    }

    pub fn resize_active(&mut self, active_tab_id: u64, bounds: RECT) {
        *self.latest_bounds.borrow_mut() = bounds;
        for p in self.pending.borrow_mut().values_mut() {
            p.bounds = bounds;
        }
        if let Some(tc) = self.controllers.borrow().get(&active_tab_id) {
            unsafe {
                let _ = tc.controller.SetBounds(bounds);
            }
        }
    }

    pub fn go_back(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.webview.GoBack();
            }
        }
    }

    pub fn go_forward(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.webview.GoForward();
            }
        }
    }

    pub fn reload(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.webview.Reload();
            }
        }
    }

    pub fn stop(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.webview.Stop();
            }
        }
    }

    pub fn focus(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc
                    .controller
                    .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
    }

    /// Inserts text directly into the focused editable field inside WebView2 via CDP
    /// (works reliably for right-click Paste even when `document.execCommand('paste')` is blocked).
    pub fn paste_text_cdp(&self, tab_id: u64, text: &str) {
        self.focus(tab_id);
        let Some(webview) = self.controllers.borrow().get(&tab_id).map(|tc| tc.webview.clone()) else {
            return;
        };
        let params = HSTRING::from(serde_json::json!({ "text": text }).to_string());
        let cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_hr, _res| Ok(())));
        unsafe {
            let _ = webview.CallDevToolsProtocolMethod(w!("Input.insertText"), &params, &cb);
        }
    }

    /// Dispatches a trusted Chromium editing command (`paste`, `copy`, `cut`, `selectAll`)
    /// through CDP `Input.dispatchKeyEvent` so right-click menu editing actions work cleanly.
    pub fn dispatch_edit_command_cdp(&self, tab_id: u64, cmd: &str) {
        let (vk, code, key) = match cmd {
            "paste" => (86, "KeyV", "v"),
            "copy" => (67, "KeyC", "c"),
            "cut" => (88, "KeyX", "x"),
            "selectAll" => (65, "KeyA", "a"),
            _ => return,
        };
        self.focus(tab_id);
        let Some(webview) = self.controllers.borrow().get(&tab_id).map(|tc| tc.webview.clone()) else {
            return;
        };
        let down_json = serde_json::json!({
            "type": "rawKeyDown",
            "modifiers": 2,
            "windowsVirtualKeyCode": vk,
            "nativeVirtualKeyCode": vk,
            "code": code,
            "key": key,
            "commands": [cmd]
        })
        .to_string();
        let up_json = serde_json::json!({
            "type": "keyUp",
            "modifiers": 2,
            "windowsVirtualKeyCode": vk,
            "nativeVirtualKeyCode": vk,
            "code": code,
            "key": key
        })
        .to_string();
        let down_h = HSTRING::from(down_json);
        let up_h = HSTRING::from(up_json);
        let wv_for_up = webview.clone();
        let cb_down = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_hr, _res| {
            let cb_up =
                CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_hr, _res| Ok(())));
            unsafe {
                let _ = wv_for_up.CallDevToolsProtocolMethod(
                    w!("Input.dispatchKeyEvent"),
                    &up_h,
                    &cb_up,
                );
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.CallDevToolsProtocolMethod(w!("Input.dispatchKeyEvent"), &down_h, &cb_down);
        }
    }

    pub fn open_devtools(&self, tab_id: u64) {
        if let Some(tc) = self.controllers.borrow().get(&tab_id) {
            unsafe {
                let _ = tc.webview.OpenDevToolsWindow();
            }
        }
    }

    pub fn toggle_mute(&self, tab_id: u64) -> Option<bool> {
        let map = self.controllers.borrow();
        let tc = map.get(&tab_id)?;
        let wv8 = tc.webview.cast::<ICoreWebView2_8>().ok()?;
        unsafe {
            let mut muted = windows::core::BOOL(0);
            if wv8.IsMuted(&mut muted).is_ok() {
                let next = !muted.as_bool();
                let _ = wv8.SetIsMuted(next);
                return Some(next);
            }
        }
        None
    }

    pub fn capture_screenshot(&self, tab_id: u64, purpose: crate::capture::CapturePurpose) {
        let map = self.controllers.borrow();
        let Some(tc) = map.get(&tab_id) else {
            return;
        };
        let events = Rc::clone(&self.events);
        let hwnd = self.hwnd;

        if purpose == crate::capture::CapturePurpose::ScreenshotFullPage {
            let params = HSTRING::from(
                serde_json::json!({
                    "format": "png",
                    "captureBeyondViewport": true,
                    "fromSurface": true
                })
                .to_string(),
            );
            let cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json_res| {
                let result = if let Err(e) = hr {
                    Err(format!("Full-page capture failed: {e}"))
                } else {
                    let raw = json_res.to_string();
                    serde_json::from_str::<serde_json::Value>(&raw)
                        .ok()
                        .and_then(|v| v.get("data").and_then(|d| d.as_str()).map(str::to_string))
                        .ok_or_else(|| "Full-page capture returned empty image data".to_string())
                        .and_then(|b64| crate::crypto::base64_decode(&b64))
                };
                push_event(
                    &events,
                    hwnd,
                    WebViewEvent::ScreenshotCaptured {
                        tab_id,
                        purpose,
                        result,
                    },
                );
                Ok(())
            }));
            unsafe {
                let _ = tc.webview.CallDevToolsProtocolMethod(w!("Page.captureScreenshot"), &params, &cb);
            }
            return;
        }

        let Some(stream) = (unsafe { SHCreateMemStream(None) }) else {
            push_event(
                &events,
                hwnd,
                WebViewEvent::ScreenshotCaptured {
                    tab_id,
                    purpose,
                    result: Err("Failed to allocate capture stream".to_string()),
                },
            );
            return;
        };
        let stream_read = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            let result = if let Err(e) = hr {
                Err(format!("Capture failed: {e}"))
            } else {
                unsafe {
                    let _ = stream_read.Seek(0, STREAM_SEEK_SET, None);
                }
                let mut png_bytes = Vec::new();
                let mut chunk = [0u8; 32768];
                loop {
                    let mut read: u32 = 0;
                    let status = unsafe {
                        stream_read.Read(
                            chunk.as_mut_ptr() as *mut _,
                            chunk.len() as u32,
                            Some(&mut read),
                        )
                    };
                    if status.is_err() || read == 0 {
                        break;
                    }
                    png_bytes.extend_from_slice(&chunk[..read as usize]);
                    if png_bytes.len() > 32 * 1024 * 1024 {
                        break;
                    }
                }
                if png_bytes.is_empty() {
                    Err("Captured image was empty".to_string())
                } else {
                    Ok(png_bytes)
                }
            };
            push_event(
                &events,
                hwnd,
                WebViewEvent::ScreenshotCaptured {
                    tab_id,
                    purpose,
                    result,
                },
            );
            Ok(())
        }));
        unsafe {
            let _ = tc.webview.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            );
        }
    }

    pub fn capture_tab_preview(&self, tab_id: u64) {
        let map = self.controllers.borrow();
        let Some(tc) = map.get(&tab_id) else {
            return;
        };
        let Some(stream) = (unsafe { SHCreateMemStream(None) }) else {
            return;
        };
        let stream_read = stream.clone();
        let events = Rc::clone(&self.events);
        let hwnd = self.hwnd;
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            if hr.is_err() {
                return Ok(());
            }
            unsafe {
                let _ = stream_read.Seek(0, STREAM_SEEK_SET, None);
            }
            let mut png_bytes = Vec::new();
            let mut chunk = [0u8; 16384];
            loop {
                let mut read: u32 = 0;
                let status = unsafe {
                    stream_read.Read(
                        chunk.as_mut_ptr() as *mut _,
                        chunk.len() as u32,
                        Some(&mut read),
                    )
                };
                if status.is_err() || read == 0 {
                    break;
                }
                png_bytes.extend_from_slice(&chunk[..read as usize]);
                if png_bytes.len() > 4 * 1024 * 1024 {
                    break;
                }
            }
            if !png_bytes.is_empty() {
                push_event(
                    &events,
                    hwnd,
                    WebViewEvent::PreviewCaptured { tab_id, png_bytes },
                );
            }
            Ok(())
        }));
        unsafe {
            let _ = tc.webview.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            );
        }
    }

    pub fn execute_script(&self, tab_id: u64, js: &str, tag: ScriptTag) {
        let map = self.controllers.borrow();
        let Some(tc) = map.get(&tab_id) else {
            return;
        };
        let events = Rc::clone(&self.events);
        let hwnd = self.hwnd;
        let script_w = HSTRING::from(js);
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
            if hr.is_ok() {
                push_event(
                    &events,
                    hwnd,
                    WebViewEvent::ScriptResult {
                        tab_id,
                        tag,
                        json_result: result,
                    },
                );
            }
            Ok(())
        }));
        unsafe {
            let _ = tc.webview.ExecuteScript(&script_w, &handler);
        }
    }

    pub fn pause_download(&self, id: u64) -> bool {
        let op = self.downloads.borrow().get(&id).cloned();
        if let Some(op) = op {
            unsafe {
                let _ = op.Pause();
            }
            emit_download_update(self.hwnd, id, &op, &self.events);
            true
        } else {
            false
        }
    }

    pub fn resume_download(&self, id: u64) -> bool {
        let op = self.downloads.borrow().get(&id).cloned();
        if let Some(op) = op {
            unsafe {
                let _ = op.Resume();
            }
            emit_download_update(self.hwnd, id, &op, &self.events);
            true
        } else {
            false
        }
    }

    pub fn cancel_download(&self, id: u64) -> bool {
        let op = self.downloads.borrow().get(&id).cloned();
        if let Some(op) = op {
            unsafe {
                let _ = op.Cancel();
            }
            emit_download_update(self.hwnd, id, &op, &self.events);
            true
        } else {
            false
        }
    }

    pub fn load_extension_now(&mut self, path: &str) {
        let key = crate::extensions::normalize_path_key(path);
        if !self.startup_extensions.iter().any(|e| crate::extensions::normalize_path_key(&e.path) == key) {
            self.startup_extensions.push(StartupExtension {
                path: path.to_string(),
                runtime_id: String::new(),
            });
        }
        if !self.extensions_enabled {
            return;
        }
        let map = self.controllers.borrow();
        let Some(tc) = map.values().find(|c| !c.is_private) else {
            return;
        };
        load_extension_on_webview(&tc.webview, path, self.hwnd, &self.events, &self.loaded_extensions);
    }

    pub fn set_extension_enabled(&mut self, path: &str, enabled: bool) {
        let key = crate::extensions::normalize_path_key(path);
        if enabled {
            if !self.startup_extensions.iter().any(|e| crate::extensions::normalize_path_key(&e.path) == key) {
                self.startup_extensions.push(StartupExtension {
                    path: path.to_string(),
                    runtime_id: String::new(),
                });
            }
        } else {
            self.startup_extensions.retain(|e| crate::extensions::normalize_path_key(&e.path) != key);
        }
        let existing = self.loaded_extensions.borrow().get(&key).cloned();
        if let Some(ext) = existing {
            let cb = BrowserExtensionEnableCompletedHandler::create(Box::new(|_hr| Ok(())));
            unsafe {
                let _ = ext.Enable(enabled, &cb);
            }
        } else if enabled {
            self.load_extension_now(path);
        }
    }

    pub fn remove_extension_live(&mut self, path: &str) {
        let key = crate::extensions::normalize_path_key(path);
        self.startup_extensions.retain(|e| crate::extensions::normalize_path_key(&e.path) != key);
        if let Some(ext) = self.loaded_extensions.borrow_mut().remove(&key) {
            let cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(|_hr| Ok(())));
            unsafe {
                let _ = ext.Remove(&cb);
            }
        }
    }

    pub fn reload_extension_live(&mut self, path: &str) {
        let key = crate::extensions::normalize_path_key(path);
        if !self.extensions_enabled {
            return;
        }
        let webview_opt = self
            .controllers
            .borrow()
            .values()
            .find(|c| !c.is_private)
            .map(|c| c.webview.clone());
        let Some(webview) = webview_opt else {
            if !self.startup_extensions.iter().any(|e| crate::extensions::normalize_path_key(&e.path) == key) {
                self.startup_extensions.push(StartupExtension {
                    path: path.to_string(),
                    runtime_id: String::new(),
                });
            }
            return;
        };
        if let Some(ext) = self.loaded_extensions.borrow_mut().remove(&key) {
            let path_owned = path.to_string();
            let hwnd = self.hwnd;
            let events = Rc::clone(&self.events);
            let loaded_map = Rc::clone(&self.loaded_extensions);
            let cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_hr| {
                load_extension_on_webview(&webview, &path_owned, hwnd, &events, &loaded_map);
                Ok(())
            }));
            unsafe {
                let _ = ext.Remove(&cb);
            }
        } else {
            load_extension_on_webview(&webview, path, self.hwnd, &self.events, &self.loaded_extensions);
        }
    }

    pub fn close_tab(&mut self, tab_id: u64) {
        self.pending.borrow_mut().remove(&tab_id);
        self.creating.borrow_mut().remove(&tab_id);
        self.pending_https_upgrades.borrow_mut().remove(&tab_id);
        self.counted_ad_urls.borrow_mut().remove(&tab_id);
        if *self.active_visible_tab.borrow() == Some(tab_id) {
            *self.active_visible_tab.borrow_mut() = None;
        }
        let removed = self.controllers.borrow_mut().remove(&tab_id);
        if let Some(tc) = removed {
            self.mem_cache.borrow_mut().0 = None;
            unsafe {
                let _ = tc.controller.Close();
            }
        }
    }

    pub fn has_controller(&self, tab_id: u64) -> bool {
        self.controllers.borrow().contains_key(&tab_id)
    }

    pub fn close_all(&mut self) {
        self.close_extension_popup();
        self.pending.borrow_mut().clear();
        self.creating.borrow_mut().clear();
        self.downloads.borrow_mut().clear();
        self.counted_ad_urls.borrow_mut().clear();
        self.mem_cache.borrow_mut().0 = None;
        let drained: Vec<TabController> = self
            .controllers
            .borrow_mut()
            .drain()
            .map(|(_, v)| v)
            .collect();
        for tc in drained {
            unsafe {
                let _ = tc.controller.Close();
            }
        }
    }

    pub fn reset_env(&mut self, is_private: bool) {
        if !is_private {
            self.close_extension_popup();
            *self.ext_sync.borrow_mut() = ExtSyncState::NotStarted;
            *self.loaded_extensions.borrow_mut() = HashMap::new();
            *self.shield_extension.borrow_mut() = None;
            self.env_normal_init = false;
            *self.env_normal.borrow_mut() = None;
        } else {
            self.env_private_init = false;
            *self.env_private.borrow_mut() = None;
        }
        let ids_to_remove: Vec<u64> = self
            .controllers
            .borrow()
            .iter()
            .filter(|(_, tc)| tc.is_private == is_private)
            .map(|(&id, _)| id)
            .collect();
        for id in ids_to_remove {
            self.creating.borrow_mut().remove(&id);
            if *self.active_visible_tab.borrow() == Some(id) {
                *self.active_visible_tab.borrow_mut() = None;
            }
            if let Some(tc) = self.controllers.borrow_mut().remove(&id) {
                unsafe {
                    let _ = tc.controller.Close();
                }
            }
        }
        self.mem_cache.borrow_mut().0 = None;
    }

    pub fn reset_all_envs(&mut self) {
        self.close_all();
        self.env_normal_init = false;
        self.env_private_init = false;
        self.env_recovery_attempted = [false, false];
        *self.env_normal.borrow_mut() = None;
        *self.env_private.borrow_mut() = None;
        *self.ext_sync.borrow_mut() = ExtSyncState::NotStarted;
        *self.loaded_extensions.borrow_mut() = HashMap::new();
        *self.shield_extension.borrow_mut() = None;
    }

    pub fn try_recover_invalid_state(
        &mut self,
        is_private: bool,
        tab_id: u64,
        url: &str,
        bounds: RECT,
    ) -> bool {
        let slot = usize::from(is_private);
        if self.env_recovery_attempted[slot] {
            return false;
        }
        self.env_recovery_attempted[slot] = true;
        self.reset_env(is_private);
        self.pending.borrow_mut().insert(
            tab_id,
            PendingNav {
                url: url.to_string(),
                is_private,
                bounds,
            },
        );
        self.ensure_env(is_private);
        true
    }

    pub fn open_extension_popup(&mut self, popup_hwnd: HWND, url: &str, bounds: RECT) {
        self.close_extension_popup();
        if self.env_normal.borrow().is_some() {
            self.create_ext_popup_controller(popup_hwnd, url, bounds);
        } else {
            self.pending_ext_popup = Some(PendingExtPopup {
                hwnd: popup_hwnd,
                url: url.to_string(),
                bounds,
            });
            self.ensure_env(false);
        }
    }

    pub fn navigate_extension_popup(&self, url: &str) {
        if url.is_empty() {
            return;
        }
        if let Some((_, ref wv)) = *self.ext_popup_controller.borrow() {
            let wide = HSTRING::from(url);
            unsafe {
                let _ = wv.Navigate(&wide);
            }
        }
    }

    pub fn resize_extension_popup(&mut self, bounds: RECT) {
        if let Some((ref ctrl, _)) = *self.ext_popup_controller.borrow() {
            unsafe {
                let _ = ctrl.SetBounds(bounds);
            }
        }
        if let Some(ref mut p) = self.pending_ext_popup {
            p.bounds = bounds;
        }
    }

    pub fn close_extension_popup(&mut self) {
        self.pending_ext_popup = None;
        *self.ext_popup_creating.borrow_mut() = false;
        let existing = self.ext_popup_controller.borrow_mut().take();
        if let Some((ctrl, _)) = existing {
            unsafe {
                let _ = ctrl.Close();
            }
        }
    }

    fn create_ext_popup_controller(&mut self, popup_hwnd: HWND, url: &str, bounds: RECT) {
        let Some(env) = self.env_normal.borrow().clone() else {
            return;
        };
        *self.ext_popup_creating.borrow_mut() = true;
        let owner_hwnd = self.hwnd;
        let events = Rc::clone(&self.events);
        let popup_ctrl_slot = Rc::clone(&self.ext_popup_controller);
        let creating_flag = Rc::clone(&self.ext_popup_creating);
        let bg_color = self.bg_color;
        let motion_prefs = Rc::clone(&self.motion_prefs);
        let extensions_enabled = self.extensions_enabled;
        let ext_sync = Rc::clone(&self.ext_sync);
        let loaded_extensions = Rc::clone(&self.loaded_extensions);
        let shield_extension = Rc::clone(&self.shield_extension);
        let shield_dir = self.storage.shield_dir();
        let shield_stamp_path = self.storage.webview_default_dir().join("shield_loaded.stamp");
        let shield_blocker = Rc::clone(&self.blocker);
        let startup_exts = self.startup_extensions.clone();
        let disabled_ext_ids = self.disabled_extension_ids.clone();
        let initial_url = url.to_string();

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |hr, ctrl_opt| {
                if !*creating_flag.borrow() {
                    if let Some(ctrl) = ctrl_opt {
                        unsafe {
                            let _ = ctrl.Close();
                        }
                    }
                    return Ok(());
                }
                *creating_flag.borrow_mut() = false;
                if hr.is_err() {
                    return Ok(());
                }
                let Some(controller) = ctrl_opt else {
                    return Ok(());
                };
                let webview = unsafe { controller.CoreWebView2()? };

                unsafe {
                    if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                        let _ = c2.SetDefaultBackgroundColor(bg_color);
                    }
                    let _ = controller.SetBounds(bounds);
                    let _ = controller.SetIsVisible(true);
                    let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }

                let (fs, rm) = *motion_prefs.borrow();
                apply_motion_cdp(&webview, fs, rm);

                let mut token = 0i64;
                // Escape inside extension popup closes it cleanly
                {
                    let ev = Rc::clone(&events);
                    let h: ICoreWebView2AcceleratorKeyPressedEventHandler =
                        AcceleratorKeyPressedEventHandler::create(Box::new(move |_s, args| {
                            let Some(args) = args else { return Ok(()) };
                            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                            let mut vk = 0u32;
                            unsafe {
                                if args.KeyEventKind(&mut kind).is_ok()
                                    && (kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN)
                                    && args.VirtualKey(&mut vk).is_ok()
                                    && vk == 0x1B
                                {
                                    let _ = args.SetHandled(true);
                                    push_event(&ev, owner_hwnd, WebViewEvent::ExtPopupCloseRequested);
                                }
                            }
                            Ok(())
                        }));
                    unsafe {
                        let _ = controller.add_AcceleratorKeyPressed(&h, &mut token);
                    }
                }

                // External links (e.g. Web Vault) open in a new browser tab & close popup
                {
                    let ev = Rc::clone(&events);
                    let h: ICoreWebView2NewWindowRequestedEventHandler =
                        NewWindowRequestedEventHandler::create(Box::new(move |_s, args| {
                            let Some(args) = args else { return Ok(()) };
                            let mut uri = PWSTR::null();
                            unsafe {
                                let _ = args.SetHandled(true);
                                if args.Uri(&mut uri).is_ok() {
                                    let u = pwstr_to_string(uri);
                                    if !u.is_empty() {
                                        push_event(
                                            &ev,
                                            owner_hwnd,
                                            WebViewEvent::NewTabRequested {
                                                url: u,
                                                is_private: false,
                                            },
                                        );
                                        push_event(&ev, owner_hwnd, WebViewEvent::ExtPopupCloseRequested);
                                    }
                                }
                            }
                            Ok(())
                        }));
                    unsafe {
                        let _ = webview.add_NewWindowRequested(&h, &mut token);
                    }
                }

                // Auto-measure rendered popup dimensions after navigation finishes
                {
                    let ev = Rc::clone(&events);
                    let h = NavigationCompletedEventHandler::create(Box::new(move |sender, _args| {
                        let Some(wv) = sender else { return Ok(()) };
                        let ev_cb = Rc::clone(&ev);
                        let js = w!("JSON.stringify([Math.ceil(Math.max(document.body ? document.body.getBoundingClientRect().width : 0, document.body ? document.body.scrollWidth : 0)), Math.ceil(Math.max(document.body ? document.body.getBoundingClientRect().height : 0, document.body ? document.body.scrollHeight : 0))])");
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |hr, res| {
                            if hr.is_ok() {
                                if let Ok(inner) = serde_json::from_str::<String>(&res) {
                                    if let Ok(arr) = serde_json::from_str::<Vec<f64>>(&inner) {
                                        if arr.len() == 2 && arr[0] > 20.0 && arr[1] > 20.0 {
                                            push_event(
                                                &ev_cb,
                                                owner_hwnd,
                                                WebViewEvent::ExtPopupMeasured {
                                                    width: arr[0].round() as i32,
                                                    height: arr[1].round() as i32,
                                                },
                                            );
                                        }
                                    }
                                }
                            }
                            Ok(())
                        }));
                        unsafe {
                            let _ = wv.ExecuteScript(js, &cb);
                        }
                        Ok(())
                    }));
                    unsafe {
                        let _ = webview.add_NavigationCompleted(&h, &mut token);
                    }
                }

                let wv_for_sync = webview.clone();
                let slot_for_nav = Rc::clone(&popup_ctrl_slot);
                *popup_ctrl_slot.borrow_mut() = Some((controller, webview));
                let blocker_enabled = shield_blocker.borrow().enabled;
                ensure_profile_extensions_synced(
                    &wv_for_sync,
                    false,
                    &ext_sync,
                    &shield_dir,
                    &shield_stamp_path,
                    blocker_enabled,
                    extensions_enabled,
                    &startup_exts,
                    &disabled_ext_ids,
                    owner_hwnd,
                    &events,
                    &loaded_extensions,
                    &shield_extension,
                    Box::new(move || {
                        if initial_url.is_empty() {
                            return;
                        }
                        if let Some((_, ref wv)) = *slot_for_nav.borrow() {
                            let wide = HSTRING::from(&initial_url);
                            unsafe {
                                let _ = wv.Navigate(&wide);
                            }
                        }
                    }),
                );
                Ok(())
            },
        ));

        let res = unsafe { env.CreateCoreWebView2Controller(popup_hwnd, &handler) };
        if res.is_err() {
            *self.ext_popup_creating.borrow_mut() = false;
        }
    }

    fn ensure_env(&mut self, is_private: bool) {
        if is_private {
            if self.env_private_init {
                return;
            }
            self.env_private_init = true;
        } else {
            if self.env_normal_init {
                return;
            }
            self.env_normal_init = true;
        }

        let data_dir = match self.storage.ensure_webview_dir(is_private) {
            Ok(p) => p,
            Err(e) => {
                push_event(
                    &self.events,
                    self.hwnd,
                    WebViewEvent::EnvFailed {
                        is_private,
                        message: format!("Failed to create WebView2 profile folder: {e}"),
                    },
                );
                return;
            }
        };

        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_enable_tracking_prevention(true);
            opts.set_are_browser_extensions_enabled(
                (self.extensions_enabled || self.blocker.borrow().enabled) && !is_private,
            );
            if !self.language.is_empty() {
                let locale = crate::i18n::Lang::from_code(&self.language).webview_locale();
                opts.set_language(locale.to_string());
            }
            let mut args = vec![
                "--process-per-site".to_string(),
                "--mse-video-buffer-size-limit-mb=60".to_string(),
                "--mse-audio-buffer-size-limit-mb=6".to_string(),
                "--disable-features=msWebOOUI,msPdfOOUI".to_string(),
                "--enable-features=BackForwardCache,BackForwardCacheSize:cache_size/2/foreground_cache_size/2,BackForwardCacheTimeToLiveControl:time_to_live_seconds/180".to_string(),
            ];
            let tmp_cfg = AppConfig {
                doh_provider: self.doh_provider.clone(),
                custom_doh_url: self.custom_doh_url.clone(),
                ..Default::default()
            };
            if let Some(template) = doh_template_for_config(&tmp_cfg) {
                args.push(format!(
                    "--dns-over-https-mode=secure --dns-over-https-templates=\"{template}\""
                ));
            }
            if let Some(port) = self.vpn_proxy_port {
                args.push(format!("--proxy-server=http://127.0.0.1:{port}"));
                args.push("--proxy-bypass-list=<-loopback>".to_string());
                args.push("--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string());
            }
            if !self.hardware_acceleration {
                args.push("--disable-gpu".to_string());
            }
            if self.stop_autoplay {
                args.push("--autoplay-policy=document-user-activation-required".to_string());
            }
            if self.reduce_ssd_writes {
                args.push("--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache".to_string());
            } else {
                args.push("--disk-cache-size=104857600".to_string());
            }
            if !args.is_empty() {
                opts.set_additional_browser_arguments(args.join(" "));
            }
        }
        let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();

        let dir_wide = HSTRING::from(data_dir.as_os_str());
        let env_slot = if is_private {
            Rc::clone(&self.env_private)
        } else {
            Rc::clone(&self.env_normal)
        };
        let events = Rc::clone(&self.events);
        let hwnd = self.hwnd;

        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |hr, env_opt| {
                if let Err(err) = hr {
                    push_event(
                        &events,
                        hwnd,
                        WebViewEvent::EnvFailed {
                            is_private,
                            message: format!("WebView2 initialization failed: {err}"),
                        },
                    );
                    return Ok(());
                }
                if let Some(env) = env_opt {
                    if let Ok(env5) = env.cast::<ICoreWebView2Environment5>() {
                        let ev_exit = Rc::clone(&events);
                        let exit_handler = BrowserProcessExitedEventHandler::create(Box::new(
                            move |_sender, _args| {
                                push_event(
                                    &ev_exit,
                                    hwnd,
                                    WebViewEvent::BrowserProcessExited { is_private },
                                );
                                Ok(())
                            },
                        ));
                        let mut token = 0i64;
                        unsafe {
                            let _ = env5.add_BrowserProcessExited(&exit_handler, &mut token);
                        }
                    }
                    *env_slot.borrow_mut() = Some(env);
                    push_event(&events, hwnd, WebViewEvent::EnvReady { is_private });
                } else {
                    push_event(
                        &events,
                        hwnd,
                        WebViewEvent::EnvFailed {
                            is_private,
                            message: "WebView2 Runtime returned an empty environment.".to_string(),
                        },
                    );
                }
                Ok(())
            },
        ));

        let res = unsafe {
            CreateCoreWebView2EnvironmentWithOptions(None, &dir_wide, &opts_iface, &handler)
        };
        if let Err(err) = res {
            push_event(
                &self.events,
                self.hwnd,
                WebViewEvent::EnvFailed {
                    is_private,
                    message: format!("WebView2 Runtime not available: {err}"),
                },
            );
        }
    }

    fn create_controller(
        &mut self,
        tab_id: u64,
        url: &str,
        is_private: bool,
        bounds: RECT,
    ) {
        let env_opt = if is_private {
            self.env_private.borrow().clone()
        } else {
            self.env_normal.borrow().clone()
        };
        let Some(env) = env_opt else { return };

        self.creating.borrow_mut().insert(tab_id, true);
        let hwnd = self.hwnd;
        let events = Rc::clone(&self.events);
        let blocker = Rc::clone(&self.blocker);
        let controllers = Rc::clone(&self.controllers);
        let downloads = Rc::clone(&self.downloads);
        let next_download_id = Rc::clone(&self.next_download_id);
        let ask_download_location = Rc::clone(&self.ask_download_location);
        let pending_download_prompts = Rc::clone(&self.pending_download_prompts);
        let next_dl_prompt_id = Rc::clone(&self.next_dl_prompt_id);
        let pending = Rc::clone(&self.pending);
        let creating = Rc::clone(&self.creating);
        let active_visible_tab = Rc::clone(&self.active_visible_tab);
        let latest_bounds = Rc::clone(&self.latest_bounds);
        let env_for_block = env.clone();
        let initial_url = url.to_string();
        let bg_color = self.bg_color;
        let cosmetic_enabled = Rc::clone(&self.cosmetic_enabled);
        let darken_websites = Rc::clone(&self.darken_websites);
        let preferred_dark = Rc::clone(&self.preferred_dark);
        let counted_ad_urls = Rc::clone(&self.counted_ad_urls);
        let motion_prefs = Rc::clone(&self.motion_prefs);
        let shortcut_map = Rc::clone(&self.shortcut_map);
        let anti_adblock_enabled = Rc::clone(&self.anti_adblock_enabled);
        let https_first = Rc::clone(&self.https_first);
        let https_bypass_hosts = Rc::clone(&self.https_bypass_hosts);
        let pending_https_upgrades = Rc::clone(&self.pending_https_upgrades);
        let dl_folder = Rc::clone(&self.download_folder);
        let dl_categorize = Rc::clone(&self.download_categorize);
        let windows_notifications = Rc::clone(&self.windows_notifications);
        let extensions_enabled = self.extensions_enabled;
        let ext_sync = Rc::clone(&self.ext_sync);
        let loaded_extensions = Rc::clone(&self.loaded_extensions);
        let shield_extension = Rc::clone(&self.shield_extension);
        let shield_dir = self.storage.shield_dir();
        let shield_stamp_path = self.storage.webview_default_dir().join("shield_loaded.stamp");
        let startup_exts = self.startup_extensions.clone();
        let disabled_ext_ids = self.disabled_extension_ids.clone();
        let webapp_scope_url = self.webapp_scope_url.clone();

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |hr, ctrl_opt| {
                if creating.borrow_mut().remove(&tab_id).is_none() {
                    if let Some(ctrl) = ctrl_opt {
                        unsafe {
                            let _ = ctrl.Close();
                        }
                    }
                    return Ok(());
                }

                if let Err(err) = hr {
                    let message = format!("Failed to create WebView2 tab: {err}");
                    if err.code().0 as u32 == 0x8007139F {
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::ControllerInvalidState {
                                is_private,
                                tab_id,
                                url: initial_url,
                                bounds,
                                message,
                            },
                        );
                    } else {
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::EnvFailed {
                                is_private,
                                message,
                            },
                        );
                    }
                    return Ok(());
                }

                let Some(controller) = ctrl_opt else {
                    return Ok(());
                };

                let webview = unsafe { controller.CoreWebView2()? };

                let should_be_visible = should_show_tab(*active_visible_tab.borrow(), tab_id);
                unsafe {
                    if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                        let _ = c2.SetDefaultBackgroundColor(bg_color);
                    }
                    if should_be_visible {
                        for (&other_id, other_tc) in controllers.borrow().iter() {
                            if other_id != tab_id {
                                let _ = other_tc.controller.SetIsVisible(false);
                            }
                        }
                    }
                    let cur_bounds = *latest_bounds.borrow();
                    let apply_bounds = if cur_bounds.right > cur_bounds.left && cur_bounds.bottom > cur_bounds.top {
                        cur_bounds
                    } else {
                        bounds
                    };
                    let _ = controller.SetBounds(apply_bounds);
                    let _ = controller.SetIsVisible(should_be_visible);
                    if should_be_visible && GetForegroundWindow() == hwnd {
                        let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                }

                // Built-in Firefox-style JSON pretty-print viewer
                {
                    let js_w = HSTRING::from(JSON_VIEWER_JS);
                    let noop = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_hr, _id| Ok(())));
                    unsafe { let _ = webview.AddScriptToExecuteOnDocumentCreated(&js_w, &noop); }
                }

                // Chrome Web Store install helper (routes Add to Chrome through native CRX installer)
                {
                    let js_w = HSTRING::from(CWS_HELPER_JS);
                    let noop = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_hr, _id| Ok(())));
                    unsafe { let _ = webview.AddScriptToExecuteOnDocumentCreated(&js_w, &noop); }
                }

                let (fs, rm) = *motion_prefs.borrow();
                apply_motion_cdp(&webview, fs, rm);
                apply_preferred_color_scheme(&webview, *preferred_dark.borrow());

                attach_handlers(
                    hwnd,
                    tab_id,
                    is_private,
                    &controller,
                    &webview,
                    &env_for_block,
                    &blocker,
                    &counted_ad_urls,
                    &downloads,
                    &next_download_id,
                    &ask_download_location,
                    &pending_download_prompts,
                    &next_dl_prompt_id,
                    &dl_folder,
                    &dl_categorize,
                    &cosmetic_enabled,
                    &anti_adblock_enabled,
                    &darken_websites,
                    &windows_notifications,
                    &motion_prefs,
                    &shortcut_map,
                    &https_first,
                    &https_bypass_hosts,
                    &pending_https_upgrades,
                    webapp_scope_url.clone(),
                    &events,
                );

                let cosmetic_script_id = Rc::new(RefCell::new(None));
                if *cosmetic_enabled.borrow() && blocker.borrow().enabled {
                    sync_cosmetic_doc_script(&webview, &cosmetic_script_id, true);
                }

                let wv_for_sync = webview.clone();
                let wv_for_nav = webview.clone();
                let ctrl_for_nav = controller.clone();
                let controllers_for_nav = Rc::clone(&controllers);
                let pending_for_nav = Rc::clone(&pending);
                let bounds_for_nav = Rc::clone(&latest_bounds);
                let blocker_enabled = blocker.borrow().enabled;

                controllers.borrow_mut().insert(
                    tab_id,
                    TabController {
                        controller,
                        webview,
                        is_private,
                        cosmetic_script_id,
                    },
                );

                // Gate initial Navigate behind one-time extension reconciliation so
                // Edge WebView2 never aborts the uncommitted first navigation mid-DNR-indexing.
                ensure_profile_extensions_synced(
                    &wv_for_sync,
                    is_private,
                    &ext_sync,
                    &shield_dir,
                    &shield_stamp_path,
                    blocker_enabled,
                    extensions_enabled,
                    &startup_exts,
                    &disabled_ext_ids,
                    hwnd,
                    &events,
                    &loaded_extensions,
                    &shield_extension,
                    Box::new(move || {
                        if !controllers_for_nav.borrow().contains_key(&tab_id) {
                            return;
                        }
                        let nav_url = if let Some(latest) = pending_for_nav.borrow_mut().remove(&tab_id) {
                            let cur_b = *bounds_for_nav.borrow();
                            if (cur_b.right <= cur_b.left || cur_b.bottom <= cur_b.top)
                                && latest.bounds.right > latest.bounds.left
                                && latest.bounds.bottom > latest.bounds.top
                            {
                                unsafe {
                                    let _ = ctrl_for_nav.SetBounds(latest.bounds);
                                }
                            }
                            latest.url
                        } else {
                            initial_url
                        };
                        let wide_url = HSTRING::from(&nav_url);
                        unsafe {
                            let _ = wv_for_nav.Navigate(&wide_url);
                        }
                    }),
                );

                Ok(())
            },
        ));

        let res = unsafe {
            if is_private {
                if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
                    if let Ok(opts) = env10.CreateCoreWebView2ControllerOptions() {
                        let _ = opts.SetIsInPrivateModeEnabled(true);
                        env10.CreateCoreWebView2ControllerWithOptions(hwnd, &opts, &handler)
                    } else {
                        env.CreateCoreWebView2Controller(hwnd, &handler)
                    }
                } else {
                    env.CreateCoreWebView2Controller(hwnd, &handler)
                }
            } else {
                env.CreateCoreWebView2Controller(hwnd, &handler)
            }
        };

        if let Err(err) = res {
            self.creating.borrow_mut().remove(&tab_id);
            push_event(
                &self.events,
                self.hwnd,
                WebViewEvent::EnvFailed {
                    is_private,
                    message: format!("Failed to launch WebView2 controller: {err}"),
                },
            );
        }
    }
}

pub fn shield_dir_signature(shield_dir: &Path) -> String {
    if !shield_dir.join("manifest.json").is_file() {
        return String::new();
    }
    let mut parts = vec![crate::extensions::normalize_path_key(&shield_dir.to_string_lossy())];
    for name in ["manifest.json", "ads.json", "hide.css"] {
        let p = shield_dir.join(name);
        match std::fs::metadata(&p) {
            Ok(meta) => {
                let len = meta.len();
                let (secs, nanos) = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| (d.as_secs(), d.subsec_nanos()))
                    .unwrap_or((0, 0));
                parts.push(format!("{name}:{len}:{secs}:{nanos}"));
            }
            Err(_) => parts.push(format!("{name}:missing")),
        }
    }
    parts.join("|")
}

pub fn needs_shield_reinstall(
    already_installed: bool,
    current_sig: &str,
    saved_sig: Option<&str>,
) -> bool {
    !already_installed || current_sig.is_empty() || saved_sig != Some(current_sig)
}

fn read_shield_stamp(stamp_path: &Path) -> Option<String> {
    std::fs::read_to_string(stamp_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn write_shield_stamp(stamp_path: &Path, sig: &str) {
    if sig.is_empty() {
        return;
    }
    if let Some(parent) = stamp_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = crate::config::atomic_write(stamp_path, sig.as_bytes());
}

fn finish_ext_sync(sync_state: &Rc<RefCell<ExtSyncState>>) {
    let waiters = {
        let mut st = sync_state.borrow_mut();
        match std::mem::replace(&mut *st, ExtSyncState::Done) {
            ExtSyncState::InProgress(w) => w,
            _ => Vec::new(),
        }
    };
    for waiter in waiters {
        waiter();
    }
}

fn load_shield_extension_with_cb(
    webview: &ICoreWebView2,
    shield_dir: &Path,
    stamp_path: &Path,
    enabled: bool,
    shield_slot: &Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,
    on_done: Box<dyn FnOnce()>,
) {
    if !shield_dir.join("manifest.json").is_file() {
        on_done();
        return;
    }
    let done = Rc::new(RefCell::new(Some(on_done)));
    let call_done = |d: &Rc<RefCell<Option<Box<dyn FnOnce()>>>>| {
        if let Some(f) = d.borrow_mut().take() {
            f();
        }
    };
    let Ok(wv13) = webview.cast::<ICoreWebView2_13>() else {
        call_done(&done);
        return;
    };
    let profile = unsafe { wv13.Profile() };
    let Ok(profile) = profile else {
        call_done(&done);
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        call_done(&done);
        return;
    };
    let folder = HSTRING::from(shield_dir.as_os_str());
    let slot = Rc::clone(shield_slot);
    let sd_owned = shield_dir.to_path_buf();
    let sp_owned = stamp_path.to_path_buf();
    let done_cb = Rc::clone(&done);
    let cb = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext_opt| {
        if hr.is_ok() {
            if let Some(ext) = ext_opt {
                let sig = shield_dir_signature(&sd_owned);
                write_shield_stamp(&sp_owned, &sig);
                *slot.borrow_mut() = Some(ext.clone());
                if !enabled {
                    let done_en = Rc::clone(&done_cb);
                    let en_cb = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_hr| {
                        if let Some(f) = done_en.borrow_mut().take() {
                            f();
                        }
                        Ok(())
                    }));
                    let res = unsafe { ext.Enable(false, &en_cb) };
                    if res.is_ok() {
                        return Ok(());
                    }
                }
            }
        }
        if let Some(f) = done_cb.borrow_mut().take() {
            f();
        }
        Ok(())
    }));
    if unsafe { p7.AddBrowserExtension(&folder, &cb) }.is_err() {
        call_done(&done);
    }
}

fn load_extension_on_webview(
    webview: &ICoreWebView2,
    path: &str,
    hwnd: HWND,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
    loaded_extensions: &Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
) {
    load_extension_on_webview_with_cb(
        webview,
        path,
        hwnd,
        events,
        loaded_extensions,
        Box::new(|| {}),
    );
}

fn load_extension_on_webview_with_cb(
    webview: &ICoreWebView2,
    path: &str,
    hwnd: HWND,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
    loaded_extensions: &Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
    on_done: Box<dyn FnOnce()>,
) {
    if !Path::new(path).exists() {
        on_done();
        return;
    }
    let done = Rc::new(RefCell::new(Some(on_done)));
    let call_done = |d: &Rc<RefCell<Option<Box<dyn FnOnce()>>>>| {
        if let Some(f) = d.borrow_mut().take() {
            f();
        }
    };
    let Ok(wv13) = webview.cast::<ICoreWebView2_13>() else {
        call_done(&done);
        return;
    };
    let profile = unsafe { wv13.Profile() };
    let Ok(profile) = profile else {
        call_done(&done);
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        call_done(&done);
        return;
    };
    let folder = HSTRING::from(path);
    let path_owned = path.to_string();
    let key = crate::extensions::normalize_path_key(path);
    let ev_clone = Rc::clone(events);
    let map_clone = Rc::clone(loaded_extensions);
    let done_cb = Rc::clone(&done);
    let cb = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext_opt| {
        if hr.is_ok() {
            if let Some(ext) = ext_opt {
                let mut id_pw = PWSTR::null();
                let runtime_id = if unsafe { ext.Id(&mut id_pw) }.is_ok() {
                    pwstr_to_string(id_pw)
                } else {
                    String::new()
                };
                map_clone.borrow_mut().insert(key.clone(), ext);
                if !runtime_id.is_empty() {
                    push_event(
                        &ev_clone,
                        hwnd,
                        WebViewEvent::ExtensionLoaded {
                            path: path_owned.clone(),
                            runtime_id,
                        },
                    );
                }
            }
        } else if let Err(err) = hr {
            push_event(
                &ev_clone,
                hwnd,
                WebViewEvent::ExtensionLoadFailed {
                    path: path_owned.clone(),
                    message: format!("{err}"),
                },
            );
        }
        if let Some(f) = done_cb.borrow_mut().take() {
            f();
        }
        Ok(())
    }));
    if unsafe { p7.AddBrowserExtension(&folder, &cb) }.is_err() {
        call_done(&done);
    }
}

#[allow(clippy::too_many_arguments)]
fn ensure_profile_extensions_synced(
    webview: &ICoreWebView2,
    is_private: bool,
    ext_sync: &Rc<RefCell<ExtSyncState>>,
    shield_dir: &Path,
    shield_stamp_path: &Path,
    blocker_enabled: bool,
    extensions_enabled: bool,
    startup_exts: &[StartupExtension],
    disabled_ext_ids: &[String],
    hwnd: HWND,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
    loaded_extensions: &Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
    shield_extension: &Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,
    on_ready: Box<dyn FnOnce()>,
) {
    if is_private {
        on_ready();
        return;
    }
    let run_now = {
        let mut st = ext_sync.borrow_mut();
        match &mut *st {
            ExtSyncState::Done => Some(on_ready),
            ExtSyncState::InProgress(waiters) => {
                waiters.push(on_ready);
                return;
            }
            ExtSyncState::NotStarted => {
                *st = ExtSyncState::InProgress(vec![on_ready]);
                None
            }
        }
    };
    if let Some(cb) = run_now {
        cb();
        return;
    }

    let Ok(wv13) = webview.cast::<ICoreWebView2_13>() else {
        finish_ext_sync(ext_sync);
        return;
    };
    let profile = unsafe { wv13.Profile() };
    let Ok(profile) = profile else {
        finish_ext_sync(ext_sync);
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        finish_ext_sync(ext_sync);
        return;
    };

    let wv_cb = webview.clone();
    let sync_cb = Rc::clone(ext_sync);
    let sd_cb = shield_dir.to_path_buf();
    let sp_cb = shield_stamp_path.to_path_buf();
    let startup_cb = startup_exts.to_vec();
    let disabled_cb = disabled_ext_ids.to_vec();
    let ev_cb = Rc::clone(events);
    let loaded_cb = Rc::clone(loaded_extensions);
    let shield_cb = Rc::clone(shield_extension);

    let cb = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
        if hr.is_err() {
            finish_ext_sync(&sync_cb);
            return Ok(());
        }
        let Some(list) = list_opt else {
            finish_ext_sync(&sync_cb);
            return Ok(());
        };
        let mut count = 0u32;
        if unsafe { list.Count(&mut count) }.is_err() {
            finish_ext_sync(&sync_cb);
            return Ok(());
        }

        // Initial sentinel count of 1 keeps waiters paused until every async op finishes.
        let pending_ops = Rc::new(std::cell::Cell::new(1usize));
        let complete_one = {
            let pending_ops = Rc::clone(&pending_ops);
            let sync_done = Rc::clone(&sync_cb);
            Rc::new(move || {
                let cur = pending_ops.get();
                if cur <= 1 {
                    pending_ops.set(0);
                    finish_ext_sync(&sync_done);
                } else {
                    pending_ops.set(cur - 1);
                }
            })
        };

        let mut installed_shield: Option<(ICoreWebView2BrowserExtension, bool)> = None;
        let mut installed_by_id: HashMap<String, (ICoreWebView2BrowserExtension, bool)> =
            HashMap::new();

        for i in 0..count {
            let Ok(ext) = (unsafe { list.GetValueAtIndex(i) }) else {
                continue;
            };
            let mut name_pw = PWSTR::null();
            let name = if unsafe { ext.Name(&mut name_pw) }.is_ok() {
                pwstr_to_string(name_pw)
            } else {
                String::new()
            };
            let mut id_pw = PWSTR::null();
            let id = if unsafe { ext.Id(&mut id_pw) }.is_ok() {
                pwstr_to_string(id_pw)
            } else {
                String::new()
            };
            let mut en_bool = windows::core::BOOL(1);
            let _ = unsafe { ext.IsEnabled(&mut en_bool) };
            let is_enabled = en_bool.as_bool();

            if name == "KryonWeb Shield" {
                installed_shield = Some((ext, is_enabled));
            } else {
                if !id.is_empty() {
                    installed_by_id.insert(id.clone(), (ext.clone(), is_enabled));
                }
                let should_disable = !extensions_enabled
                    || (!id.is_empty() && disabled_cb.iter().any(|d| d == &id));
                if should_disable && is_enabled {
                    pending_ops.set(pending_ops.get() + 1);
                    let done_en = Rc::clone(&complete_one);
                    let en_cb = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_hr| {
                        done_en();
                        Ok(())
                    }));
                    if unsafe { ext.Enable(false, &en_cb) }.is_err() {
                        complete_one();
                    }
                }
            }
        }

        // KryonWeb Shield: skip AddBrowserExtension when already installed & files unchanged.
        if sd_cb.join("manifest.json").is_file() {
            let current_sig = shield_dir_signature(&sd_cb);
            let saved_sig = read_shield_stamp(&sp_cb);
            if needs_shield_reinstall(
                installed_shield.is_some(),
                &current_sig,
                saved_sig.as_deref(),
            ) {
                pending_ops.set(pending_ops.get() + 1);
                let done_sh = Rc::clone(&complete_one);
                if let Some((old_ext, _)) = installed_shield {
                    let wv_sh = wv_cb.clone();
                    let sd_sh = sd_cb.clone();
                    let sp_sh = sp_cb.clone();
                    let slot_sh = Rc::clone(&shield_cb);
                    let done_rm = Rc::clone(&done_sh);
                    let rm_cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_hr| {
                        let done_inner = Rc::clone(&done_rm);
                        load_shield_extension_with_cb(
                            &wv_sh,
                            &sd_sh,
                            &sp_sh,
                            blocker_enabled,
                            &slot_sh,
                            Box::new(move || done_inner()),
                        );
                        Ok(())
                    }));
                    if unsafe { old_ext.Remove(&rm_cb) }.is_err() {
                        load_shield_extension_with_cb(
                            &wv_cb,
                            &sd_cb,
                            &sp_cb,
                            blocker_enabled,
                            &shield_cb,
                            Box::new(move || done_sh()),
                        );
                    }
                } else {
                    load_shield_extension_with_cb(
                        &wv_cb,
                        &sd_cb,
                        &sp_cb,
                        blocker_enabled,
                        &shield_cb,
                        Box::new(move || done_sh()),
                    );
                }
            } else if let Some((ext, is_enabled)) = installed_shield {
                *shield_cb.borrow_mut() = Some(ext.clone());
                if is_enabled != blocker_enabled {
                    pending_ops.set(pending_ops.get() + 1);
                    let done_en = Rc::clone(&complete_one);
                    let en_cb = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_hr| {
                        done_en();
                        Ok(())
                    }));
                    if unsafe { ext.Enable(blocker_enabled, &en_cb) }.is_err() {
                        complete_one();
                    }
                }
            }
        }

        // Enabled startup extensions: skip AddBrowserExtension when runtime_id is already installed.
        if extensions_enabled {
            for ext_entry in &startup_cb {
                if !Path::new(&ext_entry.path).exists() {
                    continue;
                }
                let key = crate::extensions::normalize_path_key(&ext_entry.path);
                if !ext_entry.runtime_id.is_empty() {
                    if let Some((existing, is_enabled)) = installed_by_id.get(&ext_entry.runtime_id) {
                        loaded_cb.borrow_mut().insert(key, existing.clone());
                        if !*is_enabled {
                            pending_ops.set(pending_ops.get() + 1);
                            let done_en = Rc::clone(&complete_one);
                            let en_cb = BrowserExtensionEnableCompletedHandler::create(Box::new(
                                move |_hr| {
                                    done_en();
                                    Ok(())
                                },
                            ));
                            if unsafe { existing.Enable(true, &en_cb) }.is_err() {
                                complete_one();
                            }
                        }
                        continue;
                    }
                }
                pending_ops.set(pending_ops.get() + 1);
                let done_ext = Rc::clone(&complete_one);
                load_extension_on_webview_with_cb(
                    &wv_cb,
                    &ext_entry.path,
                    hwnd,
                    &ev_cb,
                    &loaded_cb,
                    Box::new(move || done_ext()),
                );
            }
        }

        complete_one();
        Ok(())
    }));

    if unsafe { p7.GetBrowserExtensions(&cb) }.is_err() {
        finish_ext_sync(ext_sync);
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_handlers(
    hwnd: HWND,
    tab_id: u64,
    is_private: bool,
    controller: &ICoreWebView2Controller,
    webview: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    blocker: &Rc<RefCell<Blocker>>,
    counted_ad_urls: &Rc<RefCell<HashMap<u64, HashSet<String>>>>,
    downloads: &Rc<RefCell<HashMap<u64, ICoreWebView2DownloadOperation>>>,
    next_download_id: &Rc<RefCell<u64>>,
    ask_download_location: &Rc<RefCell<bool>>,
    pending_download_prompts: &Rc<RefCell<HashMap<u64, PendingDownloadPrompt>>>,
    next_dl_prompt_id: &Rc<RefCell<u64>>,
    download_folder: &Rc<RefCell<String>>,
    download_categorize: &Rc<RefCell<bool>>,
    cosmetic_enabled: &Rc<RefCell<bool>>,
    anti_adblock_enabled: &Rc<RefCell<bool>>,
    darken_websites: &Rc<RefCell<bool>>,
    windows_notifications: &Rc<RefCell<bool>>,
    motion_prefs: &Rc<RefCell<(bool, bool)>>,
    shortcut_map: &Rc<RefCell<crate::shortcuts::ShortcutMap>>,
    https_first: &Rc<RefCell<bool>>,
    https_bypass_hosts: &Rc<RefCell<HashSet<String>>>,
    pending_https_upgrades: &Rc<RefCell<HashMap<u64, (String, String)>>>,
    webapp_scope_url: Option<String>,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
) {
    let mut token = 0i64;
    let seen_media: Rc<RefCell<HashSet<String>>> = Rc::new(RefCell::new(HashSet::new()));
    let last_source: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));

    // NavigationStarting
    {
        let events = Rc::clone(events);
        let https_first = Rc::clone(https_first);
        let https_bypass_hosts = Rc::clone(https_bypass_hosts);
        let pending_https_upgrades = Rc::clone(pending_https_upgrades);
        let seen_media_nav = Rc::clone(&seen_media);
        let counted_nav = Rc::clone(counted_ad_urls);
        let h = NavigationStartingEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            unsafe {
                if args.Uri(&mut uri).is_ok() {
                    let url = pwstr_to_string(uri);
                    if let Some(ref scope_url) = webapp_scope_url {
                        if !crate::webapp::is_url_in_webapp_scope(&url, scope_url) {
                            let _ = args.SetCancel(true);
                            push_event(
                                &events,
                                hwnd,
                                WebViewEvent::NewTabRequested {
                                    url,
                                    is_private: false,
                                },
                            );
                            return Ok(());
                        }
                    }
                    if *https_first.borrow() {
                        let mut redirected = windows::core::BOOL(0);
                        let is_redir = args.IsRedirected(&mut redirected).is_ok() && redirected.as_bool();
                        if is_redir && url.len() >= 8 && url.as_bytes()[..7].eq_ignore_ascii_case(b"http://") {
                            let host_opt = crate::blocker::extract_host(&url).map(|h| h.to_ascii_lowercase());
                            if let Some(ref h) = host_opt {
                                let matches_pending = pending_https_upgrades
                                    .borrow()
                                    .get(&tab_id)
                                    .is_some_and(|(ph, _)| ph == h);
                                if matches_pending {
                                    pending_https_upgrades.borrow_mut().remove(&tab_id);
                                    https_bypass_hosts.borrow_mut().insert(h.clone());
                                }
                            }
                        } else if let Some((https_url, host_lower)) =
                            upgrade_http_to_https_if_eligible(&url, &https_bypass_hosts.borrow())
                        {
                            if let Some(wv) = sender {
                                pending_https_upgrades
                                    .borrow_mut()
                                    .insert(tab_id, (host_lower, url));
                                let _ = args.SetCancel(true);
                                let next = HSTRING::from(&https_url);
                                let _ = wv.Navigate(&next);
                                return Ok(());
                            }
                        }
                    }
                    let mut redir_flag = windows::core::BOOL(0);
                    let is_redir_nav = args.IsRedirected(&mut redir_flag).is_ok() && redir_flag.as_bool();
                    if !is_redir_nav {
                        seen_media_nav.borrow_mut().clear();
                        counted_nav.borrow_mut().remove(&tab_id);
                    }
                    push_event(&events, hwnd, WebViewEvent::NavigationStarting { tab_id, url });
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.add_NavigationStarting(&h, &mut token);
        }
    }

    // NavigationCompleted
    {
        let events = Rc::clone(events);
        let motion_prefs = Rc::clone(motion_prefs);
        let site_blocker = Rc::clone(blocker);
        let counted_nc = Rc::clone(counted_ad_urls);
        let cosmetic_enabled = Rc::clone(cosmetic_enabled);
        let anti_adblock_enabled = Rc::clone(anti_adblock_enabled);
        let darken_websites = Rc::clone(darken_websites);
        let https_bypass_hosts = Rc::clone(https_bypass_hosts);
        let pending_https_upgrades = Rc::clone(pending_https_upgrades);
        let h = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            let (mut back, mut fwd) = (false, false);
            let mut nav_ok = true;
            let mut err_status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            if let Some(args) = args {
                unsafe {
                    let mut ok = windows::core::BOOL(1);
                    if args.IsSuccess(&mut ok).is_ok() {
                        nav_ok = ok.as_bool();
                    }
                    let _ = args.WebErrorStatus(&mut err_status);
                }
            }
            // Do NOT discard pending_https_upgrades on OPERATION_CANCELED fired by canceling the HTTP request!
            if err_status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                if let Some((host_lower, orig_http_url)) =
                    pending_https_upgrades.borrow_mut().remove(&tab_id)
                {
                    if !nav_ok {
                        https_bypass_hosts.borrow_mut().insert(host_lower);
                        if let Some(wv) = sender {
                            let fallback = HSTRING::from(&orig_http_url);
                            unsafe {
                                let _ = wv.Navigate(&fallback);
                            }
                            return Ok(());
                        }
                    }
                }
            }
            if let Some(wv) = sender {
                let (fs, rm) = *motion_prefs.borrow();
                apply_motion_cdp(&wv, fs, rm);
                request_favicon(&wv, hwnd, tab_id, &events);
                unsafe {
                    let blocker_on = site_blocker.borrow().enabled;
                    if *cosmetic_enabled.borrow() && blocker_on {
                        let js_w = HSTRING::from(COSMETIC_JS);
                        let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
                        let _ = wv.ExecuteScript(&js_w, &noop);
                    }
                    if *anti_adblock_enabled.borrow() && blocker_on {
                        let js_w = HSTRING::from(ANTI_ADBLOCK_JS);
                        let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
                        let _ = wv.ExecuteScript(&js_w, &noop);
                    }
                    if *darken_websites.borrow() {
                        apply_smart_darken(&wv, true);
                    }
                    if nav_ok && !is_private {
                        tally_shield_blocked(
                            &wv,
                            tab_id,
                            is_private,
                            hwnd,
                            &site_blocker,
                            &counted_nc,
                            &events,
                        );
                    }
                    let mut uri = PWSTR::null();
                    if wv.Source(&mut uri).is_ok() {
                        let page_url = pwstr_to_string(uri);
                        if *cosmetic_enabled.borrow() && blocker_on {
                            if let Some(css) = site_blocker.borrow().site_cosmetic_css(&page_url) {
                                if let Ok(css_json) = serde_json::to_string(&css) {
                                    let js = format!(
                                        "(() => {{ let s = document.getElementById('kryon-site-cosmetic'); if (!s) {{ s = document.createElement('style'); s.id = 'kryon-site-cosmetic'; (document.head || document.documentElement).appendChild(s); }} s.textContent = {css_json}; }})()"
                                    );
                                    let js_w = HSTRING::from(js);
                                    let noop = ExecuteScriptCompletedHandler::create(Box::new(|_hr, _r| Ok(())));
                                    let _ = wv.ExecuteScript(&js_w, &noop);
                                }
                            }
                        }
                        if nav_ok && !page_url.is_empty() && !crate::config::is_internal_url(&page_url) {
                            let ev_carbon = Rc::clone(&events);
                            let js_c = HSTRING::from(crate::carbon::MEASURE_TRANSFER_JS);
                            let cb_c = ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
                                if hr.is_ok() {
                                    push_event(
                                        &ev_carbon,
                                        hwnd,
                                        WebViewEvent::ScriptResult {
                                            tab_id,
                                            tag: ScriptTag::CarbonMeasure,
                                            json_result: result,
                                        },
                                    );
                                }
                                Ok(())
                            }));
                            let _ = wv.ExecuteScript(&js_c, &cb_c);
                        }
                    }
                    let mut b = windows::core::BOOL(0);
                    if wv.CanGoBack(&mut b).is_ok() {
                        back = b.as_bool();
                    }
                    let mut f = windows::core::BOOL(0);
                    if wv.CanGoForward(&mut f).is_ok() {
                        fwd = f.as_bool();
                    }
                }
            }
            push_event(
                &events,
                hwnd,
                WebViewEvent::NavigationCompleted {
                    tab_id,
                    can_go_back: back,
                    can_go_forward: fwd,
                },
            );
            Ok(())
        }));
        unsafe {
            let _ = webview.add_NavigationCompleted(&h, &mut token);
        }
    }

    // FaviconChanged (ICoreWebView2_15) -> fetch real PNG favicon
    if let Ok(wv15) = webview.cast::<ICoreWebView2_15>() {
        let events = Rc::clone(events);
        let h = FaviconChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(wv) = sender {
                request_favicon(&wv, hwnd, tab_id, &events);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv15.add_FaviconChanged(&h, &mut token);
        }
    }

    // SourceChanged
    {
        let events = Rc::clone(events);
        let seen_media_sc = Rc::clone(&seen_media);
        let last_source_sc = Rc::clone(&last_source);
        let counted_sc = Rc::clone(counted_ad_urls);
        let h = SourceChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(wv) = sender {
                let mut uri = PWSTR::null();
                unsafe {
                    if wv.Source(&mut uri).is_ok() {
                        let url = pwstr_to_string(uri);
                        let base = url.split('#').next().unwrap_or(&url);
                        {
                            let mut prev = last_source_sc.borrow_mut();
                            if prev.as_str() != base {
                                prev.clear();
                                prev.push_str(base);
                                seen_media_sc.borrow_mut().clear();
                                counted_sc.borrow_mut().remove(&tab_id);
                            }
                        }
                        push_event(&events, hwnd, WebViewEvent::SourceChanged { tab_id, url });
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.add_SourceChanged(&h, &mut token);
        }
    }

    // DocumentTitleChanged
    {
        let events = Rc::clone(events);
        let h = DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(wv) = sender {
                let mut title = PWSTR::null();
                unsafe {
                    if wv.DocumentTitle(&mut title).is_ok() {
                        let title = pwstr_to_string(title);
                        push_event(&events, hwnd, WebViewEvent::TitleChanged { tab_id, title });
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.add_DocumentTitleChanged(&h, &mut token);
        }
    }

    // HistoryChanged
    {
        let events = Rc::clone(events);
        let h = HistoryChangedEventHandler::create(Box::new(move |sender, _args| {
            let (mut back, mut fwd) = (false, false);
            if let Some(wv) = sender {
                unsafe {
                    let mut b = windows::core::BOOL(0);
                    if wv.CanGoBack(&mut b).is_ok() {
                        back = b.as_bool();
                    }
                    let mut f = windows::core::BOOL(0);
                    if wv.CanGoForward(&mut f).is_ok() {
                        fwd = f.as_bool();
                    }
                }
            }
            push_event(
                &events,
                hwnd,
                WebViewEvent::HistoryChanged {
                    tab_id,
                    can_go_back: back,
                    can_go_forward: fwd,
                },
            );
            Ok(())
        }));
        unsafe {
            let _ = webview.add_HistoryChanged(&h, &mut token);
        }
    }

    // ZoomFactorChanged (Ctrl+Scroll, pinch zoom, keyboard zoom, SetZoomFactor)
    {
        let events = Rc::clone(events);
        let h = ZoomFactorChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(ctrl) = sender {
                unsafe {
                    let mut factor = 1.0f64;
                    if ctrl.ZoomFactor(&mut factor).is_ok() {
                        let pct = (factor * 100.0).round().clamp(25.0, 500.0) as u32;
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::ZoomFactorChanged {
                                tab_id,
                                zoom_pct: pct,
                            },
                        );
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = controller.add_ZoomFactorChanged(&h, &mut token);
        }
    }

    // Web notification permission enforcement
    {
        let notif_flag = Rc::clone(windows_notifications);
        let h = PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let mut kind = COREWEBVIEW2_PERMISSION_KIND(0);
                if args.PermissionKind(&mut kind).is_ok()
                    && kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS
                    && !*notif_flag.borrow()
                {
                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.add_PermissionRequested(&h, &mut token);
        }
    }

    // NewWindowRequested -> open as new tab
    {
        let events = Rc::clone(events);
        let h: ICoreWebView2NewWindowRequestedEventHandler =
            NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                unsafe {
                    let _ = args.SetHandled(true);
                    if args.Uri(&mut uri).is_ok() {
                        let url = pwstr_to_string(uri);
                        if !url.is_empty() {
                            push_event(
                                &events,
                                hwnd,
                                WebViewEvent::NewTabRequested { url, is_private },
                            );
                        }
                    }
                }
                Ok(())
            }));
        unsafe {
            let _ = webview.add_NewWindowRequested(&h, &mut token);
        }
    }

    // Audio playback state (ICoreWebView2_8)
    if let Ok(wv8) = webview.cast::<ICoreWebView2_8>() {
        let events = Rc::clone(events);
        let h = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(wv) = sender {
                if let Ok(w8) = wv.cast::<ICoreWebView2_8>() {
                    unsafe {
                        let mut playing = windows::core::BOOL(0);
                        let mut muted = windows::core::BOOL(0);
                        let _ = w8.IsDocumentPlayingAudio(&mut playing);
                        let _ = w8.IsMuted(&mut muted);
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::AudioStateChanged {
                                tab_id,
                                playing: playing.as_bool(),
                                muted: muted.as_bool(),
                            },
                        );
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv8.add_IsDocumentPlayingAudioChanged(&h, &mut token);
        }
    }

    // Download manager hook (ICoreWebView2_4)
    if let Ok(wv4) = webview.cast::<ICoreWebView2_4>() {
        let events = Rc::clone(events);
        let downloads = Rc::clone(downloads);
        let next_download_id = Rc::clone(next_download_id);
        let ask_download_location = Rc::clone(ask_download_location);
        let pending_download_prompts = Rc::clone(pending_download_prompts);
        let next_dl_prompt_id = Rc::clone(next_dl_prompt_id);
        let dl_dir_ref = Rc::clone(download_folder);
        let dl_cat_ref = Rc::clone(download_categorize);
        let wv_for_dl = webview.clone();
        let h = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            let dl_dir = dl_dir_ref.borrow().clone();
            unsafe {
                let _ = args.SetHandled(true);
                let mut orig_str = String::new();
                let mut orig_path = PWSTR::null();
                if args.ResultFilePath(&mut orig_path).is_ok() {
                    orig_str = pwstr_to_string(orig_path);
                }
                let Ok(op) = args.DownloadOperation() else {
                    return Ok(());
                };
                let mut dl_uri = String::new();
                let mut uri_pw = PWSTR::null();
                if op.Uri(&mut uri_pw).is_ok() {
                    dl_uri = pwstr_to_string(uri_pw);
                }
                let dl_uri_l = dl_uri.to_ascii_lowercase();
                let is_crx_dl = dl_uri_l.contains("clients2.google.com/service/update2/crx")
                    || dl_uri_l.contains("clients2.googleusercontent.com/crx/")
                    || dl_uri_l.contains("edge.microsoft.com/extensionwebstorebase/")
                    || orig_str.to_ascii_lowercase().ends_with(".crx");
                if is_crx_dl {
                    let decoded = dl_uri
                        .replace("%3D", "=")
                        .replace("%3d", "=")
                        .replace("%26", "&");
                    let ext_id = crate::extensions::extract_extension_id(&decoded)
                        .or_else(|| {
                            Path::new(&orig_str)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .and_then(crate::extensions::extract_extension_id)
                        });
                    if let Some(eid) = ext_id {
                        let _ = args.SetCancel(true);
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::InstallStoreExtension {
                                tab_id,
                                ext_id: eid,
                            },
                        );
                        return Ok(());
                    }
                }
                if *ask_download_location.borrow() {
                    if let Ok(deferral) = args.GetDeferral() {
                        let prompt_id = {
                            let mut n = next_dl_prompt_id.borrow_mut();
                            let id = *n;
                            *n += 1;
                            id
                        };
                        let suggested_name = Path::new(&orig_str)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("download.bin")
                            .to_string();
                        pending_download_prompts.borrow_mut().insert(
                            prompt_id,
                            PendingDownloadPrompt {
                                args: args.clone(),
                                deferral,
                            },
                        );
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::AskDownloadPath {
                                prompt_id,
                                suggested_name,
                            },
                        );
                        return Ok(());
                    }
                }
                if !dl_dir.is_empty() && !orig_str.is_empty() {
                    if let Some(fname) = Path::new(&orig_str).file_name() {
                        let filename = fname.to_string_lossy().to_string();
                        let target = if *dl_cat_ref.borrow() {
                            crate::downloads::categorized_target_path(Path::new(&dl_dir), &filename)
                        } else {
                            let _ = std::fs::create_dir_all(&dl_dir);
                            Path::new(&dl_dir).join(fname)
                        };
                        let target_w = HSTRING::from(target.as_os_str());
                        let _ = args.SetResultFilePath(&target_w);

                        if crate::fast_dl::is_eligible_url(&dl_uri) {
                            if let Ok(deferral) = args.GetDeferral() {
                                let prompt_id = {
                                    let mut n = next_dl_prompt_id.borrow_mut();
                                    let id = *n;
                                    *n += 1;
                                    id
                                };
                                let mut ref_pw = PWSTR::null();
                                let referer = if wv_for_dl.Source(&mut ref_pw).is_ok() {
                                    let s = pwstr_to_string(ref_pw);
                                    if s.starts_with("http://") || s.starts_with("https://") {
                                        Some(s)
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                pending_download_prompts.borrow_mut().insert(
                                    prompt_id,
                                    PendingDownloadPrompt {
                                        args: args.clone(),
                                        deferral,
                                    },
                                );
                                let ev_cb = Rc::clone(&events);
                                let url_cb = dl_uri.clone();
                                let target_cb = target.clone();
                                let fn_cb = filename.clone();
                                let ref_cb = referer.clone();
                                let mut dispatched = false;
                                if let Ok(wv2) = wv_for_dl.cast::<ICoreWebView2_2>() {
                                    if let Ok(mgr) = wv2.CookieManager() {
                                        let url_w = HSTRING::from(&dl_uri);
                                        let ch = GetCookiesCompletedHandler::create(Box::new(
                                            move |hr, list_opt| {
                                                let cookies = if hr.is_ok() {
                                                    list_opt.and_then(|list| {
                                                        let mut count = 0u32;
                                                        if list.Count(&mut count).is_err() || count == 0 {
                                                            return None;
                                                        }
                                                        let mut pairs = Vec::with_capacity(count as usize);
                                                        for i in 0..count {
                                                            if let Ok(c) = list.GetValueAtIndex(i) {
                                                                let mut npw = PWSTR::null();
                                                                let mut vpw = PWSTR::null();
                                                                if c.Name(&mut npw).is_ok() && c.Value(&mut vpw).is_ok() {
                                                                    let n = pwstr_to_string(npw);
                                                                    let v = pwstr_to_string(vpw);
                                                                    if !n.is_empty() {
                                                                        pairs.push(format!("{n}={v}"));
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        if pairs.is_empty() { None } else { Some(pairs.join("; ")) }
                                                    })
                                                } else {
                                                    None
                                                };
                                                push_event(
                                                    &ev_cb,
                                                    hwnd,
                                                    WebViewEvent::StartFastDlProbe {
                                                        prompt_id,
                                                        url: url_cb.clone(),
                                                        target_path: target_cb.clone(),
                                                        filename: fn_cb.clone(),
                                                        referer: ref_cb.clone(),
                                                        cookies,
                                                    },
                                                );
                                                Ok(())
                                            },
                                        ));
                                        if mgr.GetCookies(&url_w, &ch).is_ok() {
                                            dispatched = true;
                                        }
                                    }
                                }
                                if !dispatched {
                                    push_event(
                                        &events,
                                        hwnd,
                                        WebViewEvent::StartFastDlProbe {
                                            prompt_id,
                                            url: dl_uri,
                                            target_path: target,
                                            filename,
                                            referer,
                                            cookies: None,
                                        },
                                    );
                                }
                                return Ok(());
                            }
                        }
                    }
                }
                attach_download_operation(hwnd, &op, &downloads, &next_download_id, &events);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv4.add_DownloadStarting(&h, &mut token);
        }
    }

    // Custom Context Menu hook (ICoreWebView2_11) — menggantikan menu klik kanan bawaan WebView2
    if let Ok(wv11) = webview.cast::<ICoreWebView2_11>() {
        let events = Rc::clone(events);
        let h = ContextMenuRequestedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let _ = args.SetHandled(true);
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);

                let mut link_url = None;
                let mut img_url = None;
                let mut selection = None;
                let mut is_editable = false;
                let mut page_url = String::new();

                if let Ok(target) = args.ContextMenuTarget() {
                    let mut has_link = windows::core::BOOL(0);
                    if target.HasLinkUri(&mut has_link).is_ok() && has_link.as_bool() {
                        let mut pw = PWSTR::null();
                        if target.LinkUri(&mut pw).is_ok() {
                            let s = pwstr_to_string(pw);
                            if !s.is_empty() {
                                link_url = Some(s);
                            }
                        }
                    }

                    let mut kind = COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND(0);
                    let mut has_src = windows::core::BOOL(0);
                    if target.Kind(&mut kind).is_ok()
                        && kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE
                        && target.HasSourceUri(&mut has_src).is_ok()
                        && has_src.as_bool()
                    {
                        let mut pw = PWSTR::null();
                        if target.SourceUri(&mut pw).is_ok() {
                            let s = pwstr_to_string(pw);
                            if !s.is_empty() {
                                img_url = Some(s);
                            }
                        }
                    }

                    let mut has_sel = windows::core::BOOL(0);
                    if target.HasSelection(&mut has_sel).is_ok() && has_sel.as_bool() {
                        let mut pw = PWSTR::null();
                        if target.SelectionText(&mut pw).is_ok() {
                            let s = pwstr_to_string(pw).trim().to_string();
                            if !s.is_empty() {
                                selection = Some(s);
                            }
                        }
                    }

                    let mut ed = windows::core::BOOL(0);
                    if target.IsEditable(&mut ed).is_ok() {
                        is_editable = ed.as_bool();
                    }

                    let mut page_pw = PWSTR::null();
                    if target.PageUri(&mut page_pw).is_ok() {
                        page_url = pwstr_to_string(page_pw);
                    }
                }

                if page_url.is_empty() {
                    if let Some(wv) = sender {
                        let mut uri = PWSTR::null();
                        if wv.Source(&mut uri).is_ok() {
                            page_url = pwstr_to_string(uri);
                        }
                    }
                }

                push_event(
                    &events,
                    hwnd,
                    WebViewEvent::ContextMenuRequested {
                        tab_id,
                        screen_x: pt.x,
                        screen_y: pt.y,
                        link_url,
                        img_url,
                        selection,
                        is_editable,
                        page_url,
                    },
                );
            }
            Ok(())
        }));
        unsafe {
            let _ = wv11.add_ContextMenuRequested(&h, &mut token);
        }
    }

    // Chrome Web Store helper bridge (strictly scoped to CWS origins)
    {
        let events = Rc::clone(events);
        let h = WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let mut src_pw = PWSTR::null();
                let src = if args.Source(&mut src_pw).is_ok() {
                    pwstr_to_string(src_pw).to_ascii_lowercase()
                } else {
                    String::new()
                };
                let trusted_cws = src.starts_with("https://chromewebstore.google.com/")
                    || src.starts_with("https://chrome.google.com/webstore");
                if !trusted_cws {
                    return Ok(());
                }
                let mut msg_pw = PWSTR::null();
                let msg = if args.TryGetWebMessageAsString(&mut msg_pw).is_ok() {
                    pwstr_to_string(msg_pw)
                } else if args.WebMessageAsJson(&mut msg_pw).is_ok() {
                    pwstr_to_string(msg_pw)
                } else {
                    String::new()
                };
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&msg) {
                    if val.get("type").and_then(|v| v.as_str()) == Some("kryon_install_cws") {
                        if let Some(raw_id) = val.get("id").and_then(|v| v.as_str()) {
                            if let Some(ext_id) = crate::extensions::extract_extension_id(raw_id) {
                                push_event(
                                    &events,
                                    hwnd,
                                    WebViewEvent::InstallStoreExtension { tab_id, ext_id },
                                );
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = webview.add_WebMessageReceived(&h, &mut token);
        }
    }

    // Ad & Tracker request filter: Private tabs run direct interception (MV3 extensions don't
    // run in private mode); normal tabs let MV3 Shield block natively and only watch media URLs.
    unsafe {
        if is_private {
            let _ =
                webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        } else {
            let _ = webview
                .AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA);
            for pat in [
                w!("*m3u8*"),
                w!("*mpd*"),
                w!("*mp4*"),
                w!("*webm*"),
                w!("*m4a*"),
                w!("*mp3*"),
            ] {
                let _ = webview
                    .AddWebResourceRequestedFilter(pat, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
            }
        }
    }
    {
        let events = Rc::clone(events);
        let blocker = Rc::clone(blocker);
        let env_clone = env.clone();
        let seen_media_wr = Rc::clone(&seen_media);
        let h: ICoreWebView2WebResourceRequestedEventHandler =
            WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let req_url = unsafe {
                    if let Ok(req) = args.Request() {
                        let mut uri = PWSTR::null();
                        if req.Uri(&mut uri).is_ok() {
                            Some(pwstr_to_string(uri))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                let should_block = req_url
                    .as_deref()
                    .map(|u| blocker.borrow().should_block(u))
                    .unwrap_or(false);
                if should_block {
                    unsafe {
                        if let Ok(resp) =
                            env_clone.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))
                        {
                            let _ = args.SetResponse(&resp);
                            push_event(&events, hwnd, WebViewEvent::AdBlocked { tab_id, count: 1 });
                        }
                    }
                } else if let Some(url) = req_url {
                    if let Some(item) = crate::media::classify_media_url(&url) {
                        let mut seen = seen_media_wr.borrow_mut();
                        if seen.len() > 128 {
                            seen.clear();
                        }
                        if seen.insert(item.url.clone()) {
                            push_event(&events, hwnd, WebViewEvent::MediaDetected { tab_id, item });
                        }
                    }
                }
                Ok(())
            }));
        unsafe {
            let _ = webview.add_WebResourceRequested(&h, &mut token);
        }
    }

    // Browser keyboard shortcut forwarding
    {
        let events = Rc::clone(events);
        let shortcut_map = Rc::clone(shortcut_map);
        let h: ICoreWebView2AcceleratorKeyPressedEventHandler =
            AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                let mut vk = 0u32;
                unsafe {
                    if args.KeyEventKind(&mut kind).is_err() {
                        return Ok(());
                    }
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        return Ok(());
                    }
                    if args.VirtualKey(&mut vk).is_err() {
                        return Ok(());
                    }
                    let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                    let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    let alt = GetKeyState(VK_MENU.0 as i32) < 0;

                    if shortcut_map.borrow().is_intercepted(vk, ctrl, shift, alt) {
                        let _ = args.SetHandled(true);
                        push_event(
                            &events,
                            hwnd,
                            WebViewEvent::AcceleratorKey {
                                vk,
                                ctrl,
                                shift,
                                alt,
                            },
                        );
                    }
                }
                Ok(())
            }));
        unsafe {
            let _ = controller.add_AcceleratorKeyPressed(&h, &mut token);
        }
    }
}

#[cfg(test)]
pub fn is_browser_shortcut(vk: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
    const VK_F5: u32 = 0x74;
    const VK_F12: u32 = 0x7B;
    const VK_TAB: u32 = 0x09;
    const VK_LEFT: u32 = 0x25;
    const VK_RIGHT: u32 = 0x27;
    const VK_OEM_COMMA: u32 = 0xBC;

    if vk == VK_F5 || vk == VK_F12 {
        return true;
    }
    if alt && (vk == b'D' as u32 || vk == VK_LEFT || vk == VK_RIGHT) {
        return true;
    }
    if ctrl && !alt {
        if vk == VK_TAB || vk == VK_OEM_COMMA {
            return true;
        }
        // Only intercept Ctrl+Shift+V / Ctrl+Shift+B / Ctrl+Shift+E so plain
        // Ctrl+V (Paste), Ctrl+B (Bold), Ctrl+C (Copy), Ctrl+X (Cut), Ctrl+A (Select All)
        // pass straight through to WebView2.
        if shift && matches!(vk as u8, b'V' | b'B' | b'E') {
            return true;
        }
        if matches!(
            vk as u8,
            b'T' | b'W' | b'N' | b'L' | b'R' | b'D' | b'H' | b'J' | b'1'..=b'9'
        ) {
            return true;
        }
    }
    false
}

fn emit_download_update(
    hwnd: HWND,
    dl_id: u64,
    op_ref: &ICoreWebView2DownloadOperation,
    ev: &Rc<RefCell<VecDeque<WebViewEvent>>>,
) {
    unsafe {
        let mut path_pw = PWSTR::null();
        let mut uri_pw = PWSTR::null();
        let mut recv: i64 = 0;
        let mut total: i64 = 0;
        let mut raw_state = COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
        let _ = op_ref.ResultFilePath(&mut path_pw);
        let _ = op_ref.Uri(&mut uri_pw);
        let _ = op_ref.BytesReceived(&mut recv);
        let _ = op_ref.TotalBytesToReceive(&mut total);
        let _ = op_ref.State(&mut raw_state);
        let path = pwstr_to_string(path_pw);
        let url = pwstr_to_string(uri_pw);
        let filename = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download")
            .to_string();
        let state = if raw_state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            DownloadState::Completed
        } else if raw_state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
            let mut reason = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;
            let _ = op_ref.InterruptReason(&mut reason);
            if reason == webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
                DownloadState::Canceled
            } else if reason == webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
                DownloadState::Paused
            } else {
                DownloadState::Interrupted
            }
        } else {
            let mut can_resume = windows::core::BOOL(0);
            let _ = op_ref.CanResume(&mut can_resume);
            if can_resume.as_bool() {
                DownloadState::Paused
            } else {
                DownloadState::InProgress
            }
        };
        push_event(
            ev,
            hwnd,
            WebViewEvent::DownloadUpdated {
                id: dl_id,
                filename,
                path,
                url,
                received: recv,
                total,
                state,
            },
        );
    }
}

fn request_favicon(
    webview: &ICoreWebView2,
    hwnd: HWND,
    tab_id: u64,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
) {
    let Ok(wv15) = webview.cast::<ICoreWebView2_15>() else {
        return;
    };
    let ev = Rc::clone(events);
    let cb = GetFaviconCompletedHandler::create(Box::new(move |hr, stream_opt| {
        if hr.is_err() {
            return Ok(());
        }
        let Some(stream) = stream_opt else {
            return Ok(());
        };
        let mut png_bytes = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut read: u32 = 0;
            let status = unsafe {
                stream.Read(
                    chunk.as_mut_ptr() as *mut _,
                    chunk.len() as u32,
                    Some(&mut read),
                )
            };
            if status.is_err() || read == 0 {
                break;
            }
            png_bytes.extend_from_slice(&chunk[..read as usize]);
            if png_bytes.len() > 512 * 1024 {
                break;
            }
        }
        if !png_bytes.is_empty() {
            push_event(&ev, hwnd, WebViewEvent::FaviconUpdated { tab_id, png_bytes });
        }
        Ok(())
    }));
    unsafe {
        let _ = wv15.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &cb);
    }
}

fn push_event(events: &Rc<RefCell<VecDeque<WebViewEvent>>>, hwnd: HWND, event: WebViewEvent) {
    events.borrow_mut().push_back(event);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_APP_WEBVIEW_EVENT, WPARAM(0), LPARAM(0));
    }
}

fn should_show_tab(active_visible_tab: Option<u64>, tab_id: u64) -> bool {
    active_visible_tab == Some(tab_id)
}

fn pwstr_to_string(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let s = unsafe { ptr.to_string().unwrap_or_default() };
    unsafe {
        windows::Win32::System::Com::CoTaskMemFree(Some(ptr.0 as *const _));
    }
    s
}

fn is_local_or_private_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    if h.is_empty() || h == "localhost" {
        return true;
    }
    if h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".lan")
        || h.ends_with(".home")
        || h.ends_with(".internal")
    {
        return true;
    }
    // IPv6 literal
    if let Some(inner) = h.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return inner == "::1"
            || inner.starts_with("fe80:")
            || inner.starts_with("fc")
            || inner.starts_with("fd");
    }
    // Single-label intranet hostname
    if !h.contains('.') {
        return true;
    }
    // IPv4 loopback / private / link-local
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() == 4 {
        if let (Ok(a), Ok(b), Ok(_c), Ok(_d)) = (
            parts[0].parse::<u8>(),
            parts[1].parse::<u8>(),
            parts[2].parse::<u8>(),
            parts[3].parse::<u8>(),
        ) {
            return a == 0
                || a == 10
                || a == 127
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168);
        }
    }
    false
}

/// Upgrades public `http://` URLs to `https://` unless the host is local/private or bypassed.
fn sum_process_tree_private_mb(root_pids: &HashSet<u32>) -> f64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return 0.0;
        };
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                children
                    .entry(pe.th32ParentProcessID)
                    .or_default()
                    .push(pe.th32ProcessID);
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);

        let mut seen = HashSet::new();
        let mut stack: Vec<u32> = root_pids.iter().copied().collect();
        let mut total_bytes = 0u64;
        while let Some(pid) = stack.pop() {
            if !seen.insert(pid) {
                continue;
            }
            if let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                if let Some(bytes) = process_private_working_set_bytes(hproc) {
                    total_bytes = total_bytes.saturating_add(bytes);
                }
                let _ = CloseHandle(hproc);
            }
            if let Some(kids) = children.get(&pid) {
                stack.extend_from_slice(kids);
            }
        }
        total_bytes as f64 / (1024.0 * 1024.0)
    }
}

unsafe fn attach_download_operation(
    hwnd: HWND,
    op: &ICoreWebView2DownloadOperation,
    downloads: &Rc<RefCell<HashMap<u64, ICoreWebView2DownloadOperation>>>,
    next_download_id: &Rc<RefCell<u64>>,
    events: &Rc<RefCell<VecDeque<WebViewEvent>>>,
) {
    let dl_id = {
        let mut n = next_download_id.borrow_mut();
        let id = *n;
        *n += 1;
        id
    };
    downloads.borrow_mut().insert(dl_id, op.clone());

    emit_download_update(hwnd, dl_id, op, events);

    let ev_bytes = Rc::clone(events);
    let bh = BytesReceivedChangedEventHandler::create(Box::new(move |s, _a| {
        if let Some(op_s) = s {
            emit_download_update(hwnd, dl_id, &op_s, &ev_bytes);
        }
        Ok(())
    }));
    let mut t1 = 0i64;
    let _ = op.add_BytesReceivedChanged(&bh, &mut t1);

    let ev_state = Rc::clone(events);
    let dls_cleanup = Rc::clone(downloads);
    let sh = StateChangedEventHandler::create(Box::new(move |s, _a| {
        if let Some(op_s) = s {
            emit_download_update(hwnd, dl_id, &op_s, &ev_state);
            let mut st = COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
            if op_s.State(&mut st).is_ok() {
                let remove = if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                    true
                } else if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                    let mut reason = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;
                    let _ = op_s.InterruptReason(&mut reason);
                    let mut can_resume = windows::core::BOOL(0);
                    let _ = op_s.CanResume(&mut can_resume);
                    reason == webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED
                        || (reason != webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED
                            && !can_resume.as_bool())
                } else {
                    false
                };
                if remove {
                    dls_cleanup.borrow_mut().remove(&dl_id);
                }
            }
        }
        Ok(())
    }));
    let mut t2 = 0i64;
    let _ = op.add_StateChanged(&sh, &mut t2);
}

pub fn upgrade_http_to_https_if_eligible(
    url: &str,
    bypassed_hosts: &HashSet<String>,
) -> Option<(String, String)> {
    if url.len() < 8 || !url.as_bytes()[..7].eq_ignore_ascii_case(b"http://") {
        return None;
    }
    let rest = &url[7..];
    let authority_end = rest.find(&['/', '?', '#'][..]).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host_part = if let Some(at) = authority.rfind('@') {
        &authority[at + 1..]
    } else {
        authority
    };
    let host = if host_part.starts_with('[') {
        host_part
            .find(']')
            .map(|end| &host_part[..=end])
            .unwrap_or(host_part)
    } else {
        host_part.split(':').next().unwrap_or(host_part)
    };
    let host_lower = host.trim().to_ascii_lowercase();
    if host_lower.is_empty() || is_local_or_private_host(&host_lower) {
        return None;
    }
    if bypassed_hosts.contains(&host_lower) {
        return None;
    }
    Some((format!("https://{rest}"), host_lower))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_visible_tab_only_shows_matching_tab() {
        assert!(!should_show_tab(None, 1));
        assert!(should_show_tab(Some(2), 2));
        assert!(!should_show_tab(Some(2), 1));
    }

    #[test]
    fn browser_shortcuts_never_swallow_clipboard_or_editor_keys() {
        assert!(!is_browser_shortcut(b'V' as u32, true, false, false));
        assert!(!is_browser_shortcut(b'C' as u32, true, false, false));
        assert!(!is_browser_shortcut(b'X' as u32, true, false, false));
        assert!(!is_browser_shortcut(b'A' as u32, true, false, false));
        assert!(!is_browser_shortcut(b'B' as u32, true, false, false));
        assert!(!is_browser_shortcut(b'E' as u32, true, false, false));

        assert!(is_browser_shortcut(b'V' as u32, true, true, false));
        assert!(is_browser_shortcut(b'B' as u32, true, true, false));
        assert!(is_browser_shortcut(b'E' as u32, true, true, false));
        assert!(is_browser_shortcut(b'T' as u32, true, false, false));
        assert!(is_browser_shortcut(b'W' as u32, true, false, false));
        assert!(is_browser_shortcut(b'L' as u32, true, false, false));
    }

    #[test]
    fn https_first_upgrades_public_http_and_skips_local_private_and_bypassed() {
        let mut bypassed = HashSet::new();
        bypassed.insert("http-only.example".to_string());

        let up = upgrade_http_to_https_if_eligible("http://Example.com/path?a=1", &bypassed)
            .expect("should upgrade public http");
        assert_eq!(up.0, "https://Example.com/path?a=1");
        assert_eq!(up.1, "example.com");

        assert!(upgrade_http_to_https_if_eligible("https://example.com/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://http-only.example/test", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://localhost:8080/app", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://127.0.0.1:3000/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://192.168.1.1/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://10.0.0.5/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://172.16.4.2/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://169.254.1.2/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://[::1]:5000/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://nas.local/", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("http://intranet/", &bypassed).is_none());
        // Non-ASCII strings whose byte index 7 falls inside a multi-byte char must never panic
        assert!(upgrade_http_to_https_if_eligible("データテストテスト", &bypassed).is_none());
        assert!(upgrade_http_to_https_if_eligible("https://日本語.jp/", &bypassed).is_none());
    }

    #[test]
    fn current_app_memory_returns_positive_private_mb() {
        let mb = current_app_memory_mb();
        assert!(mb.is_finite() && mb > 0.1 && mb < 4096.0, "unexpected app mb: {mb}");
    }

    #[test]
    fn shield_reinstall_decision_skips_when_installed_and_signature_matches() {
        assert!(needs_shield_reinstall(false, "sig", Some("sig")));
        assert!(needs_shield_reinstall(true, "", Some("")));
        assert!(needs_shield_reinstall(true, "sig2", Some("sig1")));
        assert!(needs_shield_reinstall(true, "sig", None));
        assert!(!needs_shield_reinstall(true, "sig", Some("sig")));
    }

    #[test]
    fn shield_dir_signature_detects_missing_and_file_changes() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb-shield-sig-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp shield dir");

        assert!(shield_dir_signature(&dir).is_empty());

        std::fs::write(dir.join("manifest.json"), b"{}").expect("write manifest");
        std::fs::write(dir.join("ads.json"), b"[]").expect("write ads");
        std::fs::write(dir.join("hide.css"), b"").expect("write hide");

        let sig1 = shield_dir_signature(&dir);
        assert!(!sig1.is_empty());
        assert_eq!(sig1, shield_dir_signature(&dir));

        std::fs::write(dir.join("ads.json"), b"[{\"id\":1}]").expect("modify ads");
        let sig2 = shield_dir_signature(&dir);
        assert!(!sig2.is_empty());
        assert_ne!(sig1, sig2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
