# Changelog

All notable changes to **KryonWeb** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
