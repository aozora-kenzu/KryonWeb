# Changelog

All notable changes to **KryonWeb** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
