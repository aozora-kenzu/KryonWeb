# Changelog

All notable changes to **KryonWeb** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.5] - 2027-01-01
Independent WebApp/Browser Startup and On-Demand VPN Proxy Routing

### Fixed
- **WebApp-First Startup `0x8007139F` Error (`src/app.rs`, `src/engine.rs`):** Removed the `is_webapp || is_secondary_window` restriction when checking `data/webview2/default/vpn-proxy.port`, so opening the main browser while a taskbar WebApp is already running reuses the active proxy port instead of triggering `ERROR_INVALID_STATE`.
- **On-Demand VPN Proxy Mode (`src/app.rs`, `src/engine.rs`):** When WireGuard VPN and Kill-Switch are both Off (and no sibling window has an active proxy), WebView2 launches directly without `--proxy-server`, cleaning up any stale `vpn-proxy.port` so closing a WebApp never disconnects the main browser (and vice versa). Added `ensure_vpn_proxy_attached()` to attach the proxy and re-initialize the WebView2 environment automatically when connecting VPN or enabling Kill-Switch.

## [2.0.4] - 2027-01-01
Fix Stale VPN Proxy Port Self-Detection

### Fixed
- **`ERR_PROXY_CONNECTION_FAILED` on Startup (`src/app.rs`):** Avoided calling `is_instance_running()` after `CreateWindowExW` (which previously detected the browser's own window and reused a dead port from `data/webview2/default/vpn-proxy.port`). Switched reuse check to `is_webapp || is_secondary_window` and added a `120 ms` loopback reachability check before reusing a saved proxy port.

## [2.0.3] - 2027-01-01
Taskbar WebApp Profile Sharing and Multi-Window VPN Proxy Fix

### Fixed
- **WebApp `0x8007139F` Error & Shared Login/Profile (`src/config.rs`, `src/app.rs`):** Persisted the owning browser process's local VPN proxy port in `data/webview2/default/vpn-proxy.port` (scoped per `storage.root` so separate browser profiles remain completely isolated). Secondary windows and taskbar WebApps reuse the active instance's proxy port when joining the shared WebView2 profile, preventing `ERROR_INVALID_STATE` (`0x8007139F`) while preserving signed-in cookies and sessions (e.g., YouTube WebApp).

## [2.0.2] - 2027-01-01
Segmented Fast Downloads, Category Folders, Screenshot Tools, and QR Scanner

### Added
- **Multi-Connection Segmented Downloader (`src/fast_dl.rs`, `src/engine.rs`, `src/app.rs`):** Added clean-room WinHTTP parallel HTTP/HTTPS downloading (configurable 2–16 connections, default 6) for range-capable files `>= 2 MB` with dynamic work-stealing, 256 KB read / 512 KB write buffering, persistent `.part`/`.part.json` resume across restarts, WebView2 cookie forwarding, WireGuard VPN proxy routing, and a shared `SpeedLimiter`. Automatically falls back to WebView2 when ranges are unsupported.
- **IDM/MDM-Style Download Categories & Details View (`src/downloads.rs`, `src/panel.rs`, `src/pages.rs`, `src/config.rs`):** Automatically creates and sorts downloads into `Compressed`, `Documents`, `Music`, `Programs`, and `Video` subfolders under `KryonWeb Downloads`. Added a **`Details` / `Hide`** toggle on parallel download cards showing a segmented progress map and live per-connection bars, plus **Auto-categorize**, **Parallel connections**, and **Speed limit** controls in *Settings → Downloads*.
- **Screenshot Tools & Offline QR Code Scanner (`src/capture.rs`, `src/engine.rs`, `src/shortcuts.rs`, `src/i18n.rs`, `src/i18n_extra.rs`, `Cargo.toml`):** Added Visible (`Ctrl+Shift+S`), Full Page (`Ctrl+Shift+F`), and interactive Region Select (`Ctrl+Shift+X`) screenshots saving PNGs to `Screenshots\` and copying `CF_DIB` to the clipboard, plus offline QR Code scanning (`Ctrl+Shift+Q`) powered by `rqrr` with clipboard copy and URL launch confirmation. All shortcuts are customizable in *Settings → Shortcuts* and translated across 12 languages.

### Fixed
- **Download Side Panel Auto-Open & Live Progress Tick (`src/app.rs`):** Automatically opens and switches the side panel to the **Downloads** tab whenever a new fast or WebView2 download starts. Moved `sync_fast_dl_progress()` / `sync_media_job_progress()` from the 15s `TIMER_EMBER` timer to the 750ms `TIMER_VPN_STATUS` timer for responsive live speed, ETA, and progress updates.

## [2.0.1] - 2027-01-01
WebView2 Invalid-State Recovery and Download Pause/Resume/Cancel Fix

### Fixed
- **WebView2 `0x8007139F` (`ERROR_INVALID_STATE`) Tab Creation Error (`src/engine.rs`, `src/app.rs`):** Added `ICoreWebView2Environment5::add_BrowserProcessExited` handling, `reset_env`/`reset_all_envs`, and one-time automatic environment recovery when `CreateCoreWebView2Controller` fails with `0x8007139F`. Updated `ClearAllSiteData` to reset WebView2 environments before deleting `data/webview2/default`, and cleared pending `creating` entries inside `close_all()`.
- **Download Resume and Cancel After Pause (`src/engine.rs`, `src/app.rs`):** Kept paused `ICoreWebView2DownloadOperation` handles alive in `StateChangedEventHandler` when `InterruptReason` is `USER_PAUSED` (or resumable) instead of removing them on any `INTERRUPTED` state. Cloned handles before calling `Pause`/`Resume`/`Cancel` to prevent re-entrant borrow panics, emitted immediate download state updates, and handled stale paused downloads from prior sessions cleanly.

## [2.0.0] - 2026-12-31
Built-in WireGuard VPN and Toolbar Icon Polish

### Added
- **Built-in Userspace WireGuard VPN (`src/vpn.rs`, `Cargo.toml`):** Added zero-UAC WireGuard VPN tunneling powered by `boringtun` (`0.7`) and `smoltcp` (`0.12`) with local loopback HTTP proxy routing for WebView2, live upload/download traffic counters, and DPAPI-encrypted profile storage (`data/vpn.bin`).
- **Official WireGuard Icon (`assets/icons/wireguard.svg`):** Embedded the official WireGuard SVG logo for the toolbar VPN button and UI.

### Changed
- **Toolbar Traffic & Icon Alignment Polish:** Refined spacing around live VPN traffic counters and adjusted toolbar icon positioning for balanced visual alignment.

## [1.0.4] - 2026-12-31
Bookmarks Bar Drag-and-Drop, Nested Context Menus, and Spacing Polish

### Added
- **Bookmark & Folder Drag-and-Drop (`src/data.rs`, `src/popup.rs`, `src/ui.rs`, `src/app.rs`):** Drag to reorder bookmarks and folders, or drop bookmarks directly into folders, across the Bookmarks Bar, the "More bookmarks" (`»`) overflow menu, and inside Bookmark Folder popups (including nested subfolders) with live drop-line and target-folder indicators.
- **Right-Click Context Menus Inside Bookmark Popups (`src/popup.rs`, `src/app.rs`):** Added right-click context menu support for subfolders, bookmark items, and empty/header areas inside Bookmark Folder and "More bookmarks" popups, opening as a nested child popup so the parent menu stays open.

### Changed
- **Proportional Bookmarks Bar Spacing (`src/ui.rs`, `src/app.rs`):** Replaced character-count width estimation with actual `Segoe UI` GDI+ text width measurement (`measure_text_width` using `font_badge`), eliminating uneven trailing padding on bookmark folders and items.

### Fixed
- **Popup Drag-and-Drop Drop Cancellation (`src/popup.rs`):** Captured and cleared `bm_drag_active` before calling `ReleaseCapture()` in `WM_LBUTTONUP` so `WM_CAPTURECHANGED` no longer cancels valid drops inside "More bookmarks" and Bookmark Folder popups.
- **Safe WebView2 Controller Close (`src/engine.rs`):** Released the `controllers` mutable borrow and cleared `mem_cache` before calling `ICoreWebView2Controller::Close()` to prevent re-entrant borrow panics.

## [1.0.3] - 2026-12-30
WebApp Cold-Start Fix, Shield Stamp Cache, and Animated Refresh Button

### Added
- **Animated Refresh / Reload Button (`src/ui.rs`, `src/app.rs`, `src/svg_icon.rs`, `src/gfx.rs`):** Added tactile press feedback (`-25°` pre-cock + accent highlight), eased `360°` click-spin with fading accent pulse ring on click/F5/reload, hover `+28°` micro-tilt, orbiting loading arc around the Stop (`×`) button, and dynamic `"Stop loading"` tooltip in both Normal Browser and Web App headers.

### Changed
- **Faster Cold Startup with Persisted Extension & Shield Stamp Cache (`src/engine.rs`, `src/app.rs`):** Reconciles already-installed WebView2 profile extensions by persisted `runtime_id` and tracks KryonWeb Shield's on-disk signature (`shield_loaded.stamp`) so `AddBrowserExtension` and 4.19 MB MV3 DNR re-indexing are skipped when unchanged.

### Fixed
- **Fixed Blank Web App & Cold-Start URL Stall (`src/engine.rs`):** Gated initial `ICoreWebView2::Navigate` behind a unified one-time `ExtSyncState` extension reconciliation barrier so Edge WebView2 no longer aborts the first uncommitted navigation (`DidFinishNavigation uncommitted navigation: 2`) during startup extension loading, fixing taskbar Web Apps (such as YouTube) hanging on a dark blank screen.

## [1.0.2] - 2026-12-30
MV3 Shield, Tab Groups, Multi-Profile, 12 Languages, and RAM Optimization

### Added
- **Tab Groups & Drag-and-Drop:** Reorder tabs and entire color-coded group blocks smoothly with visual drop indicators and improved group-boundary snapping.
- **EasyList + EasyPrivacy MV3 Shield (`src/filter_compiler.rs`):** Compiles `easylist.txt`, `easyprivacy.txt`, and custom filters into a scriptless MV3 `declarativeNetRequest` package (`ads.json` + `hide.css`) plus `hosts.txt` / `sites.txt` with live update controls and global/per-site exception support.
- **HTTPS-First Mode & Anti-Adblock Dismisser:** Automatic HTTP→HTTPS upgrade with redirect-loop prevention and fallback (`OPERATION_CANCELED`-safe), plus anti-adblock overlay removal (`assets/anti_adblock.js`).
- **Media Sniffer & Stream Downloader (`src/media.rs`):** Targeted WebView2 media stream detection with engine-side deduplication and SPA reset, downloadable directly from the Media side panel.
- **Multi-Profile Switcher (`src/profiles.rs`):** Create, switch, and delete isolated profiles (`--profile=<id>`) with running-window delete protection and live `profiles.json` reloading.
- **1-File `.kryonbackup` Backup & Restore (`src/backup.rs`):** Checksum-verified backup and live restore of config, bookmarks, history, notes, and custom filters.
- **Carbon Footprint Meter SWD v4 (`src/carbon.rs`):** Tracks estimated CO2e emissions, eco grade badge (`A+` to `F`), and Shield savings in *Settings → Performance*.
- **12-Language Localization (`src/i18n.rs`, `src/i18n_extra.rs`):** Expanded UI and Welcome Tour pill grid from 6 to 12 complete languages (`EN`, `ID`, `ES`, `ZH`, `VI`, `RU`, `JA`, `KO`, `DE`, `FR`, `PT`, `AR`).
- **Curated Extensions Catalog, Customizable Shortcuts, Live Download ETA, Direct Bookmark Favicons, Themed F12 DevTools, Dynamic Sky Wallpaper & Native Windows Notifications.**

### Changed
- **Binary Size Cut by ~52% (`9.77 MB → 4.64 MB`):** Re-encoded all 16 embedded WebP wallpapers from `2048×1152` (`6.00 MB`) to crisp `1600×900` (`0.97 MB`, `-83.9%`), reducing `KryonWeb-Setup.exe` to `~5.8 MB` and the portable zip to `~3.4 MB`.
- **Accurate Private Working Set RAM Meter & WebView2 Tuning:** Switched RAM reporting from `WorkingSetSize` to `PROCESS_MEMORY_COUNTERS_EX2::PrivateWorkingSetSize` (matching Windows Task Manager), added `--process-per-site`, bounded MSE/BFCache flags, `100 MB` disk cache cap, `SetMemoryUsageTargetLevel(LOW/NORMAL)`, post-load `HeapProfiler.collectGarbage`, and targeted media IPC filters on normal tabs.
- **Compacted Host RAM Footprint:** Replaced `Blocker` domain `HashSet<String>` and site cosmetic `HashMap`s with sorted FNV-1a `u64` hashes and streaming `sites.txt` lookup; capped favicon (`96`) and tab preview (`6` × `320×186`) caches with automatic trim on minimize and tab switch.
- **Refreshed Screenshots:** Updated all 7 README screenshots (`1280×800`) and added `settings-privacy.png` and `settings-shortcuts.png`.

### Fixed
- **YouTube Ad Stall Fix (`assets/cosmetic.js`, `src/engine.rs`):** Registered `COSMETIC_JS` via `AddScriptToExecuteOnDocumentCreated` (with live toggle removal) to strip `adPlacements`/`adSlots`/`playerAds`/`adBreakHeartbeatParams` before YouTube's player reads them, plus auto-recovery via `player.loadVideoById()` if a blocked ad stream ever stalls on a yellow spinner.
- **KryonWeb Shield Counter Fix:** Added post-load resource-timing tally on normal tabs (deduplicated per tab) so the Shield badge counts MV3 DNR blocked requests instead of staying at `0`.
- **Smart Auto-Dark Mode ("Darken Websites"):** Replaced CSS `invert(0.92)` (which flipped dark sites like GitHub/YouTube to light) with CDP `Emulation.setAutoDarkModeOverride`, 6×5 luminance detection, and synced `SetPreferredColorScheme`.
- **Multi-Window & Fullscreen Fixes:** Prevented secondary `--new-window` instances from duplicating the old session or overwriting `session.json` / `config.json` / `window-state.json`, and prevented closing from fullscreen from saving `maximized: true`.
- **Audit Batches 1–3:** Fixed UTF-8 boundary panics, use-after-`GdiplusShutdown`, dead settings wiring (`stop_autoplay`, `reduce_ssd_writes`, `ask_download_location`, `windows_notifications`, `doh`, `hardware_acceleration`, `language`, `extensions_enabled`, `SavePage`), `LR_SHARED` icon handles, `copy_to_clipboard` `GlobalFree` leak, `WM_SETTINGCHANGE` live theme sync, `WM_DPICHANGED` in setup, `TabManager` group contiguity/wake/pin-prune/move fixes, responsive segmented controls, and narrow-width layout polish.

## [1.0.1] - 2026-12-29
Built-in BotSec Password Manager, Firefox zoom bar, and Web App link routing

### Added
- Built-in **BotSec Password Manager v2.0.0** extension embedded directly in `KryonWeb.exe` (`assets/extensions/botsec-password-manager.zip`), auto-extracted to `data/extensions/botsec-password-manager/`, enabled and pinned in the toolbar by default, and protected from accidental removal (Enable/Disable and Pin/Unpin supported).
- Firefox-style rounded zoom indicator pill inside the URL address bar when active tab zoom differs from `100%`, with hover feedback, 6-language tooltip, and click-to-reset to `100%`, plus `Ctrl++` / `Ctrl+-` / `Ctrl+0` chrome shortcuts.
- Firefox-style inline URL host autofill (`EM_SETSEL`) and debounced live OpenSearch suggestions dropdown in the omnibox.
- Circular Google profile avatar toolbar button next to Extensions with clickable account & Drive sync popup menu.

### Changed
- External Default Browser URL clicks now open a new tab inside an already-open KryonWeb window (`WM_COPYDATA`) instead of spawning a duplicate window, while launching with no URL or `--new-window` preserves Multi-Window Mode.
- Hardened Default Browser registration in both KryonWeb and `KryonWeb-Setup.exe` with `HKCU\Software\Classes\Applications\KryonWeb.exe`, `OpenWithProgids`, `StartMenuInternet\KryonWeb\InstallInfo`, dual `http` + `https` status checks, and opt-in startup auto-heal for stale portable paths (preserving Zero Registry when unregistered).
- Tidied More Bookmarks (`»`) and Bookmark Folder popups with crisp right-aligned chevrons, hover-to-open cascading side submenus (auto-flipping near screen edges), and `Open All in Tabs`.

### Fixed
- Fixed taskbar Web App (`--app=`) windows opening clicked `target="_blank"`, middle-click, and out-of-scope external URLs inside the tabless Web App window; links now forward cleanly to the parent KryonWeb browser while keeping same-site navigation and OAuth/SSO sign-in inside the Web App.
- Fixed 3-dots menu closing immediately on `−` / `%` / `+` zoom clicks and failing to reflect `Ctrl+Scroll` zoom; per-tab zoom now syncs live via WebView2 `ZoomFactorChanged` while keeping the menu open.
- Fixed a 28 px black bar briefly appearing beneath the URL bar on first navigation when *Only Show Bookmarks Bar on New Tab* is enabled.

## [1.0.0] - 2026-12-29
Initial release with Safari header, Welcome Tour, Hugeicons, and Drive Sync

### Added
- Native Rust + Win32 + GDI+ + Microsoft Edge WebView2 browser engine with self-contained portable and per-user installer (`KryonWeb-Setup.exe`) distributions.
- Safari-inspired unified header with Windows Minimize / Maximize / Close anchored on the far right, plus collapsible vertical tabs with color-coded groups.
- 4-step first-run **Welcome Tour** (Welcome, Appearance with `AMOLED` mode & live wallpaper preview, Preferences, and Account) with cached offscreen backdrop, 6-language pill switcher, and **Replay** trigger in *Settings > About*.
- Scenic Start Page with 92 px live clock, personalized greeting, date, independent hero search input, Ember tab pill, and 17 embedded WebP wallpapers.
- Custom themed right-click context menus across the address bar, Start Page search bar, tabs, bookmarks, and WebView2 pages, with full keyboard navigation (`Up`/`Down`/`Home`/`End`/`Enter`/`Esc`).
- Full-page `kryon://extensions` and `kryon://settings` (General, Appearance, Tabs, Downloads, Privacy, DNS, Performance, Shortcuts, Account and data, About) localized across 6 languages (`EN`, `ID`, `ES`, `ZH`, `VI`, `RU`).
- Embedded Hugeicons SVG icon set rendered natively via GDI+ (zero CDN).
- Built-in ad & tracker blocker with custom ABP-style filter support, cosmetic script, and 8 DoH presets.
- Local DPAPI-encrypted password vault with masked password prompt (`ES_PASSWORD`), strict origin-checked autofill, automatic 30-second clipboard cleanup, and corrupt-file `.bak` protection.
- Side panel for Bookmarks, History, Downloads (with custom security confirmation modal before executing downloaded executables/scripts), Passwords, Translate, Media controls, Notes, and Chrome Web Store / local `.crx` extensions (with ZIP bomb limits).
- Portable-by-default `data/` storage (plus validated `%LOCALAPPDATA%\KryonWeb` installer mode), multi-window support with per-PID isolated Ember/private folders and startup stale cleanup, and `data/window-state.json` persistence.
- Optional Google Sign-In (OAuth 2.0 PKCE loopback with 3-minute timeout and rate-limited Cloudflare Worker relay) and Google Drive `appDataFolder` sync, plus HTML/Chromium/Firefox bookmark import & export.
- `ForceSmoothAnimations` / `ReducedMotion` WebView2 CDP `Emulation.setEmulatedMedia` toggles.
- GitHub Releases auto/manual updater with SHA-256 verification, unique per-PID helper script in `data/updates/`, `DisplayVersion` registry sync for installed mode, and atomic self-replace without touching `data/`.
- Custom frameless in-app modals, semantic toast notifications, and icon-only button tooltips.
