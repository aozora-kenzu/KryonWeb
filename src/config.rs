use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

static ATOMIC_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Menulis file secara atomic: tulis ke sibling temporary file, flush & sync ke disk,
/// lalu ganti file tujuan memakai `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)`.
/// Jika penulisan atau penggantian gagal, file sementara dihapus dan file lama tetap utuh.
pub fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => {
            fs::create_dir_all(p)?;
            p
        }
        _ => Path::new("."),
    };

    let base_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let pid = std::process::id();
    let seq = ATOMIC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{base_name}.{pid}.{seq}.tmp"));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(data)?;
        f.flush()?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    let src_w = HSTRING::from(tmp_path.as_os_str());
    let dst_w = HSTRING::from(path.as_os_str());
    let mut last_err: Option<std::io::Error> = None;

    for attempt in 0..5 {
        let res = unsafe {
            MoveFileExW(
                &src_w,
                &dst_w,
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        match res {
            Ok(()) => return Ok(()),
            Err(win_err) => {
                last_err = Some(std::io::Error::from_raw_os_error(win_err.code().0));
                if attempt < 4 {
                    std::thread::sleep(Duration::from_millis(15 * (attempt as u64 + 1)));
                }
            }
        }
    }

    let _ = fs::remove_file(&tmp_path);
    Err(last_err.unwrap_or_else(|| std::io::Error::other("atomic replace failed")))
}

pub const INTERNAL_NEWTAB: &str = "kryon://newtab";
pub const INTERNAL_SETTINGS: &str = "kryon://settings";
pub const INTERNAL_EXTENSIONS: &str = "kryon://extensions";
pub const DEFAULT_SEARCH_TEMPLATE: &str = "https://www.google.com/search?q={}";

pub struct Preset {
    #[allow(dead_code)]
    pub id: &'static str,
    pub label: &'static str,
    pub value: &'static str,
}

pub struct DohPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub url: &'static str,
}

pub const SEARCH_ENGINES: &[Preset] = &[
    Preset { id: "google", label: "Google", value: "https://www.google.com/search?q={}" },
    Preset { id: "ddg", label: "DuckDuckGo", value: "https://duckduckgo.com/?q={}" },
    Preset { id: "bing", label: "Bing", value: "https://www.bing.com/search?q={}" },
    Preset { id: "brave", label: "Brave", value: "https://search.brave.com/search?q={}" },
    Preset { id: "ecosia", label: "Ecosia", value: "https://www.ecosia.org/search?q={}" },
];

pub const DOH_PROVIDERS: &[DohPreset] = &[
    DohPreset { id: "off", label: "System", desc: "Follows Windows", url: "" },
    DohPreset { id: "google", label: "Google", desc: "8.8.8.8", url: "https://dns.google/dns-query" },
    DohPreset { id: "cloudflare", label: "Cloudflare", desc: "1.1.1.1", url: "https://cloudflare-dns.com/dns-query" },
    DohPreset { id: "quad9", label: "Quad9", desc: "Blocks harmful sites", url: "https://dns.quad9.net/dns-query" },
    DohPreset { id: "adguard", label: "AdGuard", desc: "Blocks ads", url: "https://dns.adguard-dns.com/dns-query" },
    DohPreset { id: "opendns", label: "OpenDNS", desc: "208.67.222.222", url: "https://doh.opendns.com/dns-query" },
    DohPreset { id: "cleanbrowsing", label: "CleanBrowsing", desc: "Family friendly", url: "https://doh.cleanbrowsing.org/doh/family-filter/" },
    DohPreset { id: "custom", label: "Custom", desc: "Your own DoH server", url: "" },
];

pub const EMBER_TIMEOUT_OPTIONS: &[u32] = &[5, 10, 30, 60];
pub const SLEEP_AFTER_OPTIONS: &[u32] = &[15, 30, 60, 300];
pub const UNLOAD_AFTER_OPTIONS: &[u32] = &[0, 5, 15, 30];
pub const UI_SCALE_OPTIONS: &[u32] = &[90, 100, 110, 125, 150];
pub const MEMORY_LIMIT_OPTIONS: &[u32] = &[0, 500, 800, 1500];

pub fn doh_template(id: &str) -> Option<&'static str> {
    DOH_PROVIDERS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id))
        .filter(|p| !p.url.is_empty())
        .map(|p| p.url)
}

pub fn doh_template_for_config(cfg: &AppConfig) -> Option<String> {
    if cfg.doh_provider.eq_ignore_ascii_case("custom") {
        let u = cfg.custom_doh_url.trim();
        if u.starts_with("https://") {
            return Some(u.to_string());
        }
        return None;
    }
    doh_template(&cfg.doh_provider).map(|s| s.to_string())
}

#[derive(Debug, Clone)]
pub struct Storage {
    pub root: PathBuf,
    pub base_root: PathBuf,
    pub profile_id: String,
    #[allow(dead_code)]
    pub portable: bool,
}

fn normalize_dir_for_cmp(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.trim_end_matches('\\').to_ascii_lowercase()
}

impl Storage {
    pub fn detect() -> Self {
        let mut storage = if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
                Self::detect_for(exe_dir, local_app.as_deref())
            } else {
                let root = PathBuf::from(".").join("data");
                Self {
                    base_root: root.clone(),
                    root,
                    profile_id: crate::profiles::DEFAULT_PROFILE_ID.to_string(),
                    portable: true,
                }
            }
        } else {
            let root = PathBuf::from(".").join("data");
            Self {
                base_root: root.clone(),
                root,
                profile_id: crate::profiles::DEFAULT_PROFILE_ID.to_string(),
                portable: true,
            }
        };

        if let Some(pid) = crate::profiles::parse_profile_arg() {
            storage.root = storage.base_root.join("profiles").join(&pid);
            storage.profile_id = pid;
        }
        storage
    }

    pub fn detect_for(exe_dir: &Path, local_appdata: Option<&Path>) -> Self {
        if exe_dir.join("installed.flag").exists() {
            if let Some(base) = local_appdata {
                let expected_install_dir = base.join("KryonWeb");
                if normalize_dir_for_cmp(exe_dir) == normalize_dir_for_cmp(&expected_install_dir) {
                    let root = expected_install_dir.join("data");
                    return Self {
                        base_root: root.clone(),
                        root,
                        profile_id: crate::profiles::DEFAULT_PROFILE_ID.to_string(),
                        portable: false,
                    };
                }
            }
        }
        // Portable by default: simpan seluruh data di folder `data/` di sebelah .exe
        let root = exe_dir.join("data");
        Self {
            base_root: root.clone(),
            root,
            profile_id: crate::profiles::DEFAULT_PROFILE_ID.to_string(),
            portable: true,
        }
    }

    pub fn app_dir(&self) -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn config_path(&self) -> PathBuf { self.root.join("config.json") }
    pub fn window_state_path(&self) -> PathBuf { self.root.join("window-state.json") }
    pub fn bookmarks_path(&self) -> PathBuf { self.root.join("bookmarks.json") }
    pub fn history_path(&self) -> PathBuf { self.root.join("history.json") }
    pub fn downloads_path(&self) -> PathBuf { self.root.join("downloads.json") }
    pub fn notes_path(&self) -> PathBuf { self.root.join("notes.json") }
    pub fn session_path(&self) -> PathBuf { self.root.join("session.json") }
    pub fn vault_path(&self) -> PathBuf { self.root.join("passwords.vault") }
    pub fn account_path(&self) -> PathBuf { self.root.join("account.vault") }
    pub fn account_avatar_path(&self) -> PathBuf { self.root.join("account-avatar.img") }
    pub fn updates_dir(&self) -> PathBuf { self.root.join("updates") }
    pub fn extensions_dir(&self) -> PathBuf { self.root.join("extensions") }
    pub fn extensions_manifest_path(&self) -> PathBuf { self.root.join("extensions.json") }
    pub fn carbon_path(&self) -> PathBuf { self.root.join("carbon.json") }
    #[allow(dead_code)]
    pub fn profiles_path(&self) -> PathBuf { self.base_root.join("profiles.json") }
    pub fn favicons_dir(&self) -> PathBuf { self.root.join("favicons") }
    pub fn custom_filters_path(&self) -> PathBuf { self.root.join("filters.txt") }
    pub fn shield_dir(&self) -> PathBuf { self.root.join("shield") }
    pub fn shield_raw_dir(&self) -> PathBuf { self.root.join("shield").join("raw") }
    pub fn webview_default_dir(&self) -> PathBuf { self.root.join("webview2").join("default") }
    pub fn webview_vpn_port_path(&self) -> PathBuf { self.webview_default_dir().join("vpn-proxy.port") }
    pub fn webview_private_dir(&self) -> PathBuf {
        self.root
            .join("webview2")
            .join(format!("private-{}", std::process::id()))
    }

    pub fn ensure_root(&self) -> std::io::Result<()> { fs::create_dir_all(&self.root) }

    pub fn ensure_webview_dir(&self, is_private: bool) -> std::io::Result<PathBuf> {
        let dir = if is_private { self.webview_private_dir() } else { self.webview_default_dir() };
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn ensure_extensions_dir(&self) -> std::io::Result<PathBuf> {
        let dir = self.extensions_dir();
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn cleanup_private_dir(&self) {
        let dir = self.webview_private_dir();
        if dir.exists() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    /// Bersihkan folder `data/webview2/private-<pid>` yatim dari proses yang sudah mati/crash.
    pub fn cleanup_stale_private_dirs(&self) {
        let wv_root = self.root.join("webview2");
        cleanup_stale_private_dirs_in(&wv_root, std::process::id());
    }
}

fn is_pid_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code: u32 = 0;
        let alive = GetExitCodeProcess(handle, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(handle);
        alive
    }
}

fn cleanup_stale_private_dirs_in(wv_root: &Path, current_pid: u32) -> usize {
    let Ok(entries) = fs::read_dir(wv_root) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        let Some(pid_str) = name.strip_prefix("private-") else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == current_pid || is_pid_alive(pid) {
            continue;
        }
        if fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ToolbarButtons {
    pub forward: bool,
    pub reload: bool,
    pub home: bool,
    pub translate: bool,
    pub bookmark: bool,
    pub memory: bool,
    pub vpn: bool,
    pub extensions: bool,
    pub history: bool,
    pub downloads: bool,
    pub copy_url: bool,
    pub media: bool,
}

impl Default for ToolbarButtons {
    fn default() -> Self {
        Self {
            forward: true,
            reload: true,
            home: true,
            translate: true,
            bookmark: true,
            memory: true,
            vpn: true,
            extensions: true,
            history: false,
            downloads: false,
            copy_url: false,
            media: false,
        }
    }
}

impl ToolbarButtons {
    pub fn toggle_by_key(&mut self, key: &str) -> bool {
        let slot = match key {
            "forward" => &mut self.forward,
            "reload" => &mut self.reload,
            "home" => &mut self.home,
            "translate" => &mut self.translate,
            "bookmark" => &mut self.bookmark,
            "memory" => &mut self.memory,
            "vpn" => &mut self.vpn,
            "extensions" => &mut self.extensions,
            "history" => &mut self.history,
            "downloads" => &mut self.downloads,
            "copy_url" => &mut self.copy_url,
            "media" => &mut self.media,
            _ => return false,
        };
        *slot = !*slot;
        *slot
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomSearchEngine {
    pub name: String,
    pub template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub theme_id: String,
    pub language: String,
    pub search_engine: String,
    pub home_page: String,
    pub adblock_enabled: bool,
    pub cosmetic_adblock: bool,
    pub easylist_enabled: bool,
    pub easyprivacy_enabled: bool,
    pub https_first: bool,
    pub anti_adblock_dismiss: bool,
    pub doh_provider: String,
    pub custom_doh_url: String,
    pub vertical_tabs: bool,
    pub tab_layout: String,
    pub vertical_tabs_collapsed: bool,
    pub vertical_tabs_mode: String,
    pub show_bookmarks_bar: bool,
    pub bookmarks_bar_newtab_only: bool,
    pub bookmarks_bar_icons_only: bool,
    pub show_other_bookmarks: bool,
    pub empty_bookmark_folders: Vec<String>,
    pub never_sleep_sites: Vec<String>,
    pub toolbar_buttons: ToolbarButtons,
    pub custom_search_engines: Vec<CustomSearchEngine>,
    pub restore_session: bool,
    pub ember_timeout_mins: u32,
    pub translate_target: String,
    pub extensions_enabled: bool,
    // New v2 settings matching reference suite
    pub wallpaper_id: String,
    pub custom_wallpaper_path: String,
    pub living_wallpaper: bool,
    pub color_mode: String,
    pub ui_scale_pct: u32,
    pub compact_layout: bool,
    pub darken_websites: bool,
    pub show_clock: bool,
    pub clock_12h: bool,
    pub show_greeting: bool,
    pub show_start_bookmarks: bool,
    pub show_bottom_buttons: bool,
    pub autocomplete_address: bool,
    pub sleep_after_secs: u32,
    pub unload_after_mins: u32,
    pub download_folder: String,
    pub ask_download_location: bool,
    pub download_categorize: bool,
    pub fast_dl_connections: u8,
    pub fast_dl_speed_limit_kbps: u32,
    pub stop_autoplay: bool,
    pub windows_notifications: bool,
    pub memory_limit_mb: u32,
    pub reduce_ssd_writes: bool,
    pub hardware_acceleration: bool,
    pub force_smooth_animations: bool,
    pub reduced_motion: bool,
    pub google_sync_enabled: bool,
    pub google_client_id: String,
    pub auto_check_updates: bool,
    pub custom_shortcuts: HashMap<String, crate::shortcuts::KeyBinding>,
    #[serde(default, alias = "welcome_tour_shown")]
    pub welcomed: bool,
    pub window_width: i32,
    pub window_height: i32,
    pub window_maximized: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme_id: "kryon".to_string(),
            language: "en".to_string(),
            search_engine: DEFAULT_SEARCH_TEMPLATE.to_string(),
            home_page: INTERNAL_NEWTAB.to_string(),
            adblock_enabled: true,
            cosmetic_adblock: true,
            easylist_enabled: true,
            easyprivacy_enabled: true,
            https_first: true,
            anti_adblock_dismiss: true,
            doh_provider: "off".to_string(),
            custom_doh_url: String::new(),
            vertical_tabs: false,
            tab_layout: "safari".to_string(),
            vertical_tabs_collapsed: false,
            vertical_tabs_mode: String::new(),
            show_bookmarks_bar: false,
            bookmarks_bar_newtab_only: false,
            bookmarks_bar_icons_only: false,
            show_other_bookmarks: true,
            empty_bookmark_folders: Vec::new(),
            never_sleep_sites: Vec::new(),
            toolbar_buttons: ToolbarButtons::default(),
            custom_search_engines: Vec::new(),
            restore_session: true,
            ember_timeout_mins: 10,
            translate_target: "id".to_string(),
            extensions_enabled: true,
            wallpaper_id: "kryon-current".to_string(),
            custom_wallpaper_path: String::new(),
            living_wallpaper: true,
            color_mode: "dark".to_string(),
            ui_scale_pct: 100,
            compact_layout: false,
            darken_websites: false,
            show_clock: true,
            clock_12h: false,
            show_greeting: true,
            show_start_bookmarks: false,
            show_bottom_buttons: true,
            autocomplete_address: true,
            sleep_after_secs: 30,
            unload_after_mins: 0,
            download_folder: String::new(),
            ask_download_location: false,
            download_categorize: true,
            fast_dl_connections: crate::fast_dl::DEFAULT_CONNECTIONS as u8,
            fast_dl_speed_limit_kbps: 0,
            stop_autoplay: false,
            windows_notifications: true,
            memory_limit_mb: 800,
            reduce_ssd_writes: false,
            hardware_acceleration: true,
            force_smooth_animations: true,
            reduced_motion: false,
            google_sync_enabled: false,
            google_client_id: String::new(),
            auto_check_updates: true,
            custom_shortcuts: HashMap::new(),
            welcomed: false,
            window_width: 1280,
            window_height: 820,
            window_maximized: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: 120,
            y: 80,
            width: 1280,
            height: 820,
            maximized: false,
        }
    }
}

impl WindowState {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write(path, json.as_bytes())
    }

    /// Validasi posisi jendela agar tetap berada di area monitor aktif.
    pub fn clamped_to_work_area(&self, work_left: i32, work_top: i32, work_right: i32, work_bottom: i32) -> (i32, i32, i32, i32) {
        let max_w = (work_right - work_left).max(820);
        let max_h = (work_bottom - work_top).max(540);
        let w = self.width.clamp(820, max_w);
        let h = self.height.clamp(540, max_h);
        let x = self.x.clamp(work_left, (work_right - w).max(work_left));
        let y = self.y.clamp(work_top, (work_bottom - h).max(work_top));
        (x, y, w, h)
    }
}

pub fn backup_corrupted_file(path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let seq = ATOMIC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let bak_name = format!("{file_name}.corrupt-{ts}-{seq}.bak");
    let bak_path = path.with_file_name(bak_name);
    fs::copy(path, &bak_path).ok()?;
    Some(bak_path)
}

impl AppConfig {
    #[allow(dead_code)]
    pub fn load(storage: &Storage) -> Self {
        Self::load_checked(storage).0
    }

    pub fn load_checked(storage: &Storage) -> (Self, Option<String>) {
        Self::load_from_path_checked(&storage.config_path())
    }

    #[allow(dead_code)]
    pub fn load_from_path(path: &Path) -> Self {
        Self::load_from_path_checked(path).0
    }

    pub fn load_from_path_checked(path: &Path) -> (Self, Option<String>) {
        match fs::read_to_string(path) {
            Ok(content) => {
                if content.trim().is_empty() {
                    return (Self::default(), None);
                }
                match serde_json::from_str(&content) {
                    Ok(cfg) => (cfg, None),
                    Err(err) => {
                        let bak = backup_corrupted_file(path);
                        let msg = match bak {
                            Some(b) => format!(
                                "Corrupted config backed up to {} ({err})",
                                b.file_name().and_then(|n| n.to_str()).unwrap_or("config.json.bak")
                            ),
                            None => format!("Failed to parse config.json ({err})"),
                        };
                        (Self::default(), Some(msg))
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(err) => {
                let bak = backup_corrupted_file(path);
                let msg = match bak {
                    Some(b) => format!(
                        "Unreadable config backed up to {} ({err})",
                        b.file_name().and_then(|n| n.to_str()).unwrap_or("config.json.bak")
                    ),
                    None => format!("Failed to read config.json ({err})"),
                };
                (Self::default(), Some(msg))
            }
        }
    }

    pub fn save(&self, storage: &Storage) -> std::io::Result<()> {
        storage.ensure_root()?;
        self.save_to_path(&storage.config_path())
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write(path, json.as_bytes())
    }

    pub fn effective_download_dir(&self) -> PathBuf {
        let custom = self.download_folder.trim();
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Downloads")
            .join("KryonWeb Downloads")
    }

    pub fn reset_start_page_defaults(&mut self) {
        self.show_clock = true;
        self.clock_12h = false;
        self.show_greeting = true;
        self.show_start_bookmarks = false;
        self.show_bottom_buttons = true;
    }

    pub fn effective_tab_layout(&self) -> &'static str {
        match self.tab_layout.trim().to_ascii_lowercase().as_str() {
            "vertical" => "vertical",
            "horizontal" => "horizontal",
            "" if self.vertical_tabs => "vertical",
            _ => "safari",
        }
    }

    pub fn effective_vertical_mode(&self) -> &'static str {
        match self.vertical_tabs_mode.trim().to_ascii_lowercase().as_str() {
            "hover" => "hover",
            "icons" => "icons",
            "always" => "always",
            _ if self.vertical_tabs_collapsed => "icons",
            _ => "always",
        }
    }

    pub fn is_never_sleep_url(&self, url: &str) -> bool {
        let Some(host_raw) = crate::blocker::extract_host(url) else {
            return false;
        };
        let host = host_raw.to_ascii_lowercase();
        let host_bare = host.strip_prefix("www.").unwrap_or(&host);
        self.never_sleep_sites.iter().any(|entry| {
            let rule = entry.trim().to_ascii_lowercase();
            let rule_bare = rule.strip_prefix("www.").unwrap_or(&rule);
            !rule_bare.is_empty()
                && (host_bare == rule_bare || host_bare.ends_with(&format!(".{rule_bare}")))
        })
    }

    #[allow(dead_code)]
    pub fn search_engine_label(&self) -> &'static str {
        SEARCH_ENGINES
            .iter()
            .find(|p| p.value == self.search_engine)
            .map(|p| p.label)
            .unwrap_or("Custom")
    }

    #[allow(dead_code)]
    pub fn doh_label(&self) -> &'static str {
        DOH_PROVIDERS
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(&self.doh_provider))
            .map(|p| p.label)
            .unwrap_or("System")
    }
}

pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for byte in input.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

pub fn is_newtab_url(url: &str) -> bool {
    let t = url.trim().to_ascii_lowercase();
    t.is_empty() || t == INTERNAL_NEWTAB || t == "kryon://home"
}

pub fn is_settings_url(url: &str) -> bool {
    let t = url.trim().to_ascii_lowercase();
    t == INTERNAL_SETTINGS || t.starts_with("kryon://settings#") || t.starts_with("kryon://settings/")
}

pub fn is_extensions_url(url: &str) -> bool {
    let t = url.trim().to_ascii_lowercase();
    t == INTERNAL_EXTENSIONS || t.starts_with("kryon://extensions/")
}

pub fn is_internal_url(url: &str) -> bool {
    is_newtab_url(url) || is_settings_url(url) || is_extensions_url(url)
}

fn looks_like_ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
}

fn looks_like_host(candidate: &str) -> bool {
    if candidate.is_empty() || candidate.contains(' ') || candidate.contains('\t') {
        return false;
    }
    let authority_end = candidate.find(['/', '?', '#']).unwrap_or(candidate.len());
    let authority = &candidate[..authority_end];
    if authority.is_empty() {
        return false;
    }
    let host = if authority.starts_with('[') && authority.contains(']') {
        return true;
    } else if let Some((h, port)) = authority.rsplit_once(':') {
        if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) { h } else { authority }
    } else {
        authority
    };
    let host_lower = host.to_ascii_lowercase();
    if host_lower == "localhost" || looks_like_ipv4(&host_lower) {
        return true;
    }
    if !host_lower.contains('.') || host_lower.starts_with('.') || host_lower.ends_with('.') {
        return false;
    }
    if !host_lower.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return false;
    }
    let tld = host_lower.rsplit('.').next().unwrap_or("");
    tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic())
}

pub fn resolve_address_input(raw: &str, search_template: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return INTERNAL_NEWTAB.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == INTERNAL_NEWTAB || lower == "kryon://home" {
        return INTERNAL_NEWTAB.to_string();
    }
    if lower == INTERNAL_SETTINGS || lower.starts_with("kryon://settings#") {
        return lower;
    }
    if lower == INTERNAL_EXTENSIONS {
        return INTERNAL_EXTENSIONS.to_string();
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("about:")
        || lower.starts_with("data:")
    {
        return trimmed.to_string();
    }
    if let Some(file_url) = crate::default_browser::local_path_to_file_url(trimmed) {
        return file_url;
    }
    if looks_like_host(trimmed) {
        let authority_end = trimmed.find(['/', '?', '#']).unwrap_or(trimmed.len());
        let authority = &trimmed[..authority_end].to_ascii_lowercase();
        let host_only = authority.split(':').next().unwrap_or(authority);
        if host_only == "localhost" || looks_like_ipv4(host_only) {
            return format!("http://{trimmed}");
        }
        return format!("https://{trimmed}");
    }
    let template = if search_template.contains("{}") { search_template } else { DEFAULT_SEARCH_TEMPLATE };
    template.replace("{}", &percent_encode(trimmed))
}

pub fn normalize_domain_entry(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let host = if trimmed.contains("://") {
        crate::blocker::extract_host(trimmed)?.to_string()
    } else {
        let cut = trimmed.find(['/', '?', '#', ':']).unwrap_or(trimmed.len());
        trimmed[..cut].trim().to_string()
    };
    let lower = host.to_ascii_lowercase();
    let bare = lower.strip_prefix("www.").unwrap_or(&lower);
    if bare.is_empty() || bare.contains(' ') || (!bare.contains('.') && bare != "localhost") {
        return None;
    }
    Some(bare.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_internal_urls() {
        assert_eq!(resolve_address_input("", DEFAULT_SEARCH_TEMPLATE), INTERNAL_NEWTAB);
        assert_eq!(resolve_address_input("kryon://settings", DEFAULT_SEARCH_TEMPLATE), INTERNAL_SETTINGS);
        assert_eq!(resolve_address_input("KRYON://EXTENSIONS", DEFAULT_SEARCH_TEMPLATE), INTERNAL_EXTENSIONS);
        assert!(is_internal_url(INTERNAL_SETTINGS));
        assert!(is_internal_url(INTERNAL_EXTENSIONS));
    }

    #[test]
    fn resolves_hosts_and_searches() {
        assert_eq!(resolve_address_input("example.com", DEFAULT_SEARCH_TEMPLATE), "https://example.com");
        assert_eq!(resolve_address_input("localhost:3000/api", DEFAULT_SEARCH_TEMPLATE), "http://localhost:3000/api");
        assert_eq!(
            resolve_address_input("rust webview2", DEFAULT_SEARCH_TEMPLATE),
            "https://www.google.com/search?q=rust%20webview2"
        );
    }

    #[test]
    fn config_round_trip_and_doh_lookup() {
        let cfg = AppConfig {
            theme_id: "ocean".to_string(),
            doh_provider: "custom".to_string(),
            custom_doh_url: "https://dns.example/dns-query".to_string(),
            color_mode: "amoled".to_string(),
            ..Default::default()
        };
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(cfg, parsed);
        assert_eq!(doh_template_for_config(&cfg).as_deref(), Some("https://dns.example/dns-query"));
        assert_eq!(doh_template("cloudflare"), Some("https://cloudflare-dns.com/dns-query"));
    }

    #[test]
    fn never_sleep_domain_matching_and_normalization() {
        assert_eq!(normalize_domain_entry("https://www.Spotify.com/playlist/123").as_deref(), Some("spotify.com"));
        assert_eq!(normalize_domain_entry("web.whatsapp.com").as_deref(), Some("web.whatsapp.com"));
        assert_eq!(normalize_domain_entry("not a domain"), None);

        let cfg = AppConfig {
            never_sleep_sites: vec!["spotify.com".to_string(), "discord.com".to_string()],
            ..Default::default()
        };
        assert!(cfg.is_never_sleep_url("https://open.spotify.com/track/1"));
        assert!(cfg.is_never_sleep_url("https://www.spotify.com/"));
        assert!(cfg.is_never_sleep_url("https://discord.com/app"));
        assert!(!cfg.is_never_sleep_url("https://notspotify.com/"));
    }

    #[test]
    fn vertical_mode_and_toolbar_button_toggles() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.effective_vertical_mode(), "always");
        cfg.vertical_tabs_collapsed = true;
        assert_eq!(cfg.effective_vertical_mode(), "icons");
        cfg.vertical_tabs_mode = "hover".to_string();
        assert_eq!(cfg.effective_vertical_mode(), "hover");

        assert!(cfg.toolbar_buttons.forward);
        assert!(!cfg.toolbar_buttons.toggle_by_key("forward"));
        assert!(!cfg.toolbar_buttons.forward);
        assert!(cfg.toolbar_buttons.toggle_by_key("copy_url"));
        assert!(cfg.toolbar_buttons.copy_url);
    }

    #[test]
    fn atomic_write_creates_replaces_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_atomic_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join("nested").join("state.json");

        atomic_write(&target, br#"{"v":1}"#).expect("first write");
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"v":1}"#);

        atomic_write(&target, br#"{"v":2,"ok":true}"#).expect("replace write");
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"v":2,"ok":true}"#);

        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "unexpected leftover tmp files: {leftovers:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn welcomed_defaults_false_and_reads_legacy_alias() {
        let def = AppConfig::default();
        assert!(!def.welcomed);

        let from_new: AppConfig = serde_json::from_str(r#"{"welcomed":true}"#).unwrap();
        assert!(from_new.welcomed);

        let from_legacy: AppConfig = serde_json::from_str(r#"{"welcome_tour_shown":true}"#).unwrap();
        assert!(from_legacy.welcomed);
    }

    #[test]
    fn corrupt_config_creates_backup_and_returns_warning() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_corrupt_cfg_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        fs::write(&cfg_path, "{broken json").unwrap();

        let (cfg, warn) = AppConfig::load_from_path_checked(&cfg_path);
        assert_eq!(cfg, AppConfig::default());
        assert!(warn.is_some());

        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().ends_with(".bak"));
        assert!(has_bak, "expected corrupted config backup file");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleans_up_stale_private_dirs_but_keeps_current_and_default() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_stale_priv_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let cur_pid = std::process::id();
        let stale = dir.join("private-99999991");
        let current = dir.join(format!("private-{cur_pid}"));
        let default_dir = dir.join("default");
        fs::create_dir_all(&stale).unwrap();
        fs::create_dir_all(&current).unwrap();
        fs::create_dir_all(&default_dir).unwrap();

        let removed = cleanup_stale_private_dirs_in(&dir, cur_pid);
        assert_eq!(removed, 1);
        assert!(!stale.exists());
        assert!(current.exists());
        assert!(default_dir.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn installed_flag_only_activates_in_localappdata_install_dir() {
        let root = std::env::temp_dir().join(format!(
            "kryonweb_storage_guard_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let local_app = root.join("LocalAppData");
        let installed_dir = local_app.join("KryonWeb");
        let portable_dir = root.join("PortableCopy");
        fs::create_dir_all(&installed_dir).unwrap();
        fs::create_dir_all(&portable_dir).unwrap();
        fs::write(installed_dir.join("installed.flag"), "installed").unwrap();
        fs::write(portable_dir.join("installed.flag"), "installed").unwrap();

        let st_installed = Storage::detect_for(&installed_dir, Some(&local_app));
        assert!(!st_installed.portable);
        assert_eq!(st_installed.root, installed_dir.join("data"));

        let st_portable = Storage::detect_for(&portable_dir, Some(&local_app));
        assert!(st_portable.portable);
        assert_eq!(st_portable.root, portable_dir.join("data"));

        let _ = fs::remove_dir_all(&root);
    }
}
