<p align="center">
  <img src="assets/logo.png" width="96" alt="KryonWeb Icon" />
</p>

<h1 align="center">KryonWeb v2 (v2.0.0)</h1>

<p align="center">
  Fast, lightweight, privacy-focused Windows desktop web browser built with Rust, Win32/GDI+, and Microsoft Edge WebView2.
</p>

<p align="center">
  <a href="https://github.com/aozora-kenzu/KryonWeb/actions/workflows/ci.yml"><img src="https://badges.botsec.dev/github/actions/workflow/status/aozora-kenzu/KryonWeb/ci.yml?logo=githubactions&amp;logoColor=white" alt="CI" /></a>
  <a href="https://github.com/aozora-kenzu/KryonWeb/actions/workflows/release.yml"><img src="https://badges.botsec.dev/github/actions/workflow/status/aozora-kenzu/KryonWeb/release.yml?logo=githubactions&amp;label=release&amp;logoColor=white" alt="Release build" /></a>
  <a href="https://github.com/aozora-kenzu/KryonWeb/releases"><img src="https://badges.botsec.dev/github/v/release/aozora-kenzu/KryonWeb?logo=github&amp;logoColor=white" alt="Release" /></a>
  <a href="https://github.com/aozora-kenzu/KryonWeb/commits/main"><img src="https://badges.botsec.dev/github/last-commit/aozora-kenzu/KryonWeb?logo=github&amp;logoColor=white" alt="Last commit" /></a>
</p>
<p align="center">
  <a href="LICENSE"><img src="https://badges.botsec.dev/github/license/aozora-kenzu/KryonWeb?logo=github&amp;logoColor=white" alt="License" /></a>
  <a href="https://github.com/aozora-kenzu/KryonWeb/releases"><img src="https://badges.botsec.dev/github/downloads/aozora-kenzu/KryonWeb/total?logo=github&amp;logoColor=white" alt="Total downloads" /></a>
  <img src="https://badges.botsec.dev/badge/Windows-10%2F11-0078D4" alt="Windows 10/11" />
  <img src="https://badges.botsec.dev/badge/Rust-Stable-CE422B?logo=rust&amp;logoColor=white" alt="Rust Stable" />
  <img src="https://badges.botsec.dev/badge/WebView2-Edge-3fb950?logo=microsoftedge&amp;logoColor=white" alt="Microsoft Edge WebView2" />
</p>
<p align="center">
  <a href="https://t.me/AozoraKZ"><img src="https://badges.botsec.dev/badge/Telegram-2CA5E0?logo=telegram&amp;logoColor=white" alt="Telegram" /></a>
  <a href="mailto:aozora@botsec.dev"><img src="https://badges.botsec.dev/badge/Email-D14836?logo=gmail&amp;logoColor=white" alt="Email" /></a>
  <a href="https://akzhub.dev"><img src="https://badges.botsec.dev/badge/Website-58a6ff?logo=googlechrome&amp;logoColor=white" alt="Website" /></a>
  <a href="https://sociabuzz.com/akz_team/tribe"><img src="https://badges.botsec.dev/badge/Donate-SociaBuzz-7ACA41?logo=githubsponsors&amp;logoColor=white" alt="Donate on SociaBuzz" /></a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" width="100%" alt="KryonWeb Start Page" />
</p>

## Overview

**KryonWeb** is an original clean-room Windows desktop web browser built with pure **Rust**, native **Win32/GDI+**, and **Microsoft Edge WebView2**. It pairs a refined Safari-inspired unified header with a 4-step first-run **Welcome Tour**, embedded **Hugeicons** SVGs, built-in ad & tracker blocking, DoH DNS presets, Chrome/CRX extensions, a Windows DPAPI-encrypted local password vault, optional Google Drive sync, and both **Portable** and zero-UAC per-user **Installer** (`KryonWeb-Setup.exe`) distribution modes.

> [!IMPORTANT]
> **Independent Browser Notice:** **KryonWeb** is an independent desktop browser developed by Aozora Kenzu / AKZ Team. It is **not affiliated with, endorsed, sponsored, or officially supported by** Microsoft, Google, Chrome Web Store, Cloudflare, or any integrated service provider. Web pages are rendered using Microsoft Edge WebView2 Runtime under Microsoft's own license terms.

## Screenshots

| First-Run Welcome Tour (12 Languages) | Extensions & Built-in Catalog |
| :---: | :---: |
| ![First-Run Welcome Tour](docs/screenshots/welcome-tour.png) | ![Extensions Manager](docs/screenshots/extensions.png) |
| **Appearance, 12 Themes & AMOLED Mode** | **Privacy Shield, HTTPS-First & Adblock** |
| ![Appearance Settings](docs/screenshots/settings-appearance.png) | ![Privacy Settings](docs/screenshots/settings-privacy.png) |
| **Performance & Carbon Footprint Meter** | **Customizable Keyboard Shortcuts** |
| ![Performance Monitor](docs/screenshots/settings-performance.png) | ![Keyboard Shortcuts](docs/screenshots/settings-shortcuts.png) |
| **Account, Profiles & Full Backup** | **About & Portable Auto-Updater** |
| ![Account and Data](docs/screenshots/settings-account.png) | ![About & Updates](docs/screenshots/settings-about.png) |

## Highlights

- **Safari-Inspired Unified Header & Flexible Tabs:** Clean integrated toolbar with Windows Minimize / Maximize / Close anchored on the far right, recessed tab strip, collapsible vertical tabs, and **Tab Groups with drag-and-drop** reordering.
- **4-Step First-Run Welcome Tour:** Frameless DPI-aware onboarding with cached aurora backdrop, 50-particle animation, instant **12-language pill switcher** (`EN`, `ID`, `ES`, `ZH`, `VI`, `RU`, `JA`, `KO`, `DE`, `FR`, `PT`, `AR`), live wallpaper/theme/`AMOLED` preview, search & memory limit preferences, and **Replay** trigger in *Settings → About*.
- **Lean Native Footprint (~4.6 MB Self-Contained):** Single native host binary powered by GDI+ double-buffered rendering, **16 compressed `1600×900` WebP wallpapers + Dynamic Sky + Blank**, built-in **BotSec Password Manager v2.0.0**, and embedded **Hugeicons** SVGs (zero CDN), running with `asInvoker` (zero UAC elevation) in both Portable and Installer modes.
- **MV3 Shield, HTTPS-First & Smart Auto-Dark:** Built-in **EasyList + EasyPrivacy MV3 `declarativeNetRequest` compiler** (`ads.json` + `hide.css`) with pre-load YouTube player response ad scrubbing, post-load Shield blocked counter, anti-adblock overlay dismisser, **HTTPS-First** auto-upgrade with fallback, and luminance-aware **Smart Auto-Dark** (`Emulation.setAutoDarkModeOverride` + `SetPreferredColorScheme`).
- **Built-in WireGuard VPN (Userspace):** Zero-UAC WireGuard tunnel powered by `boringtun` + `smoltcp` with an official WireGuard SVG toolbar icon, DPAPI-encrypted profile storage (`data/vpn.bin`), and live traffic indicators directly in the browser header.
- **Privacy, DoH & Hardened Password Vault:** 8 DNS-over-HTTPS presets, `Ember tab` auto-expiring private tabs with per-PID isolated folders, native Windows notifications, Windows DPAPI-encrypted password vault with masked password prompt (`ES_PASSWORD`), strict origin-checked autofill, automatic 30-second clipboard cleanup, corrupt-file `.bak` protection, and custom in-app security confirmation before launching downloaded executables.
- **Multi-Profile, Full Backup & Google Drive Sync:** Independent browser profiles (`--profile=<id>`), 1-file `.kryonbackup` full backup/restore, plus optional Google Sign-In (OAuth 2.0 PKCE loopback via rate-limited Cloudflare Worker `/token` relay) syncing bookmarks, history, and preferences to your own Google Drive `appDataFolder`.
- **Accurate RAM Meter, Carbon Meter & Auto-Updater:** **Private Working Set** RAM meter matching Windows Task Manager, WebView2 memory tuning (`--process-per-site`, `SetMemoryUsageTargetLevel`, post-load V8 GC), **SWD v4 Carbon Footprint Meter**, `Force smooth animations` / `Reduced motion` CDP toggles, and GitHub Releases updater with `.sha256` verification and atomic self-replace without touching `data/`.

## Supported Capabilities

- **Tab & Session Management:** Pinning, duplicate, close others, reopen closed (`Ctrl+Shift+T`), mute indicator, collapsible color-coded **Tab Groups with drag-and-drop**, idle tab sleeping, `Douse` memory relief, multi-window mode (isolated secondary windows without overwriting primary session/config), and `data/window-state.json` persistence validated against active monitor bounds.
- **Docked Side Panel & Media Sniffer:** Bookmarks (with folder tree & custom context menus), History, Downloads (live speed/ETA + Pause/Resume/Cancel + custom executable confirmation modal), Passwords (DPAPI vault + CSV import + origin-checked autofill), On-Demand Translate, **Media Sniffer & Stream Downloader** (Play/Pause, Mute, PiP, speed), Quick Notes, Extensions, and Quick Settings.
- **Extensions Support & Catalog:** Ships with built-in **BotSec Password Manager v2.0.0** (enabled and pinned in the toolbar by default, non-removable), **8-item Curated Extensions Catalog**, local `.crx` packages, unpacked extension folders, and Chrome Web Store downloads with path-traversal and ZIP-bomb protection.
- **Shortcuts, Zoom, DevTools & Web App Shortcuts:** **Customizable keyboard shortcuts** in *Settings → Shortcuts*, themed F12 DevTools, Firefox-style inline URL host autofill with live OpenSearch suggestions, per-tab zoom indicator pill in the address bar (click to reset), and standalone frameless taskbar Web Apps that cleanly forward external links to the parent KryonWeb browser.
- **Data Portability & Localization:** **1-file `.kryonbackup` backup & restore**, HTML bookmarks import/export, Chromium/Edge/Brave/Firefox bookmark import, Chrome/Bitwarden CSV password import, and **12 built-in UI languages** (`EN`, `ID`, `ES`, `ZH`, `VI`, `RU`, `JA`, `KO`, `DE`, `FR`, `PT`, `AR`).

## Portable & Installer Setup

- **Portable Mode (default):** Download `KryonWeb.exe` (or extract `KryonWeb-v2.0.0-win-x64-portable.zip`) into any writable folder and run it directly:

```text
KryonWeb/
|-- KryonWeb.exe
|-- LICENSE.txt
`-- data/
    |-- config.json
    |-- window-state.json
    |-- session.json
    |-- profiles.json
    |-- profiles/
    |-- bookmarks.json
    |-- history.json
    |-- downloads.json
    |-- carbon.json
    |-- notes.json
    |-- passwords.vault      (Windows DPAPI-encrypted password vault)
    |-- account.vault        (Windows DPAPI-encrypted Google OAuth tokens)
    |-- vpn.bin              (Windows DPAPI-encrypted WireGuard VPN profile)
    |-- shield/              (compiled EasyList/EasyPrivacy MV3 DNR package)
    |-- extensions.json
    |-- extensions/
    |-- favicons/
    |-- updates/
    |-- webapps/
    `-- webview2/
        |-- default/
        `-- private-<pid>/   (auto-cleaned on exit & stale-cleaned on startup)
```

- **Installer Mode (`KryonWeb-Setup.exe`):** Per-user zero-UAC installer that deploys `KryonWeb.exe` and `KryonWeb-Uninstall.exe` atomically to `%LOCALAPPDATA%\KryonWeb\`, creates Start Menu & Desktop shortcuts (OneDrive Known Folder aware), writes `installed.flag` (validated to activate only inside `%LOCALAPPDATA%\KryonWeb`), and preserves `data/` on uninstall.

## Build, Test & Publish from Source

Requirements: Windows 10/11 (`x86_64-pc-windows-msvc`), **Rust stable toolchain**, and **Microsoft Edge WebView2 Runtime**.

```bat
build.bat --no-pause
```

This runs the full workspace unit test suite (`cargo test --workspace`) and outputs:
- `dist\win-x64\KryonWeb.exe` + `KryonWeb.exe.sha256`
- `dist\win-x64\KryonWeb-Setup.exe` + `KryonWeb-Setup.exe.sha256`
- `dist\win-x64\KryonWeb-v2.0.0-win-x64-portable.zip` + `KryonWeb-v2.0.0-win-x64-portable.zip.sha256`

## Solution Architecture

```text
KryonWeb/
|-- src/
|   |-- app.rs               (Win32 window loop, tab/panel/page/tour routing, async queue, shortcuts)
|   |-- ui.rs, pages.rs, panel.rs, popup.rs, dialog.rs, welcome.rs
|   |                        (Unified header, Start Page, Settings/Extensions, side panel, popups, modals, Welcome Tour)
|   |-- gfx.rs, brand_ui.rs, svg_icon.rs, wallpaper.rs, theme.rs, i18n.rs, i18n_extra.rs
|   |                        (GDI+ renderer, shared branding UI, Hugeicons SVGs, 16 WebP wallpapers + Dynamic Sky, 12 themes, 12 languages)
|   |-- engine.rs, blocker.rs, filter_compiler.rs, extensions.rs, downloads.rs, media.rs, translate.rs, webapp.rs, devtools.rs, notify.rs, shortcuts.rs
|   |                        (WebView2 controller manager, MV3 Shield compiler, CRX/ZIP extractor, downloads, media sniffer, translator, Web Apps, DevTools, notifications, shortcuts)
|   `-- config.rs, data.rs, backup.rs, profiles.rs, carbon.rs, favicon.rs, passwords.rs, sync.rs, updater.rs, crypto.rs, http.rs, default_browser.rs, instance.rs
|                            (Atomic storage, .kryonbackup, multi-profile, SWD v4 carbon meter, favicons, DPAPI vault, Google PKCE/Drive sync, WinHttp client, GitHub updater)
|-- setup/                   (Native Rust per-user installer & uninstaller embedding KryonWeb.exe)
|-- worker/                  (Rate-limited Cloudflare Worker OAuth token relay keeping GOOGLE_CLIENT_SECRET server-side)
|-- assets/                  (App icons, asInvoker manifest, Hugeicons SVGs, 17 WebP wallpapers, helper scripts)
|-- docs/
|   |-- assets/              (README SVG banners)
|   `-- screenshots/         (README hero & feature screenshots)
|-- scripts/                 (publish.ps1)
|-- .github/workflows/       (ci.yml, release.yml)
`-- build.bat, build.ps1
```

## Privacy & Disclaimer

- **Local-First Storage & No Telemetry:** All browsing data (bookmarks, history, downloads, notes, sessions, settings, and DPAPI-encrypted passwords) stays locally inside your `data/` folder. KryonWeb collects zero developer telemetry or analytics.
- **On-Demand Translation:** When you explicitly invoke **Translate** (toolbar button, side panel, or right-click context menu), the selected text or page text segments are sent to Google's public translation endpoint (`translate.googleapis.com`). Nothing is sent automatically while browsing.
- **Optional Google Sign-In & Drive Sync:** Only active if you opt in to sign in with Google; uses OAuth 2.0 PKCE via the KryonWeb Cloudflare Worker relay (`worker/`) and syncs exclusively to your own Google Drive `appDataFolder`.
- **Update Checks:** When **Auto-check updates** is enabled (toggleable in **Settings → About**) or triggered manually, KryonWeb queries GitHub Releases metadata (`api.github.com`) and verifies `.sha256` checksums before staging updates.
- **Third-Party Runtime & Trademarks:** KryonWeb renders web content using Microsoft Edge WebView2 Runtime, provided by Microsoft under Microsoft's own license terms. All product names, logos, and trademarks belong to their respective owners. This software is provided "as is" under the MIT License without warranty.

## Support KryonWeb

If KryonWeb helps your daily browsing, consider supporting its development (including future Windows code-signing certificate costs):

<p align="center">
  <a href="https://sociabuzz.com/akz_team/tribe" target="_blank" rel="noopener noreferrer">
    <img src="docs/assets/donate-sociabuzz.svg" alt="Support KryonWeb on SociaBuzz" width="268" height="48" />
  </a>
</p>

## Support & Links

- **Developer:** Aozora Kenzu
- **Organization:** AKZ Team
- **Email:** [aozora@botsec.dev](mailto:aozora@botsec.dev)
- **Website:** [https://akzhub.dev](https://akzhub.dev)
- **Telegram:** [@AozoraKZ](https://t.me/AozoraKZ)
- **Repository:** [https://github.com/aozora-kenzu/KryonWeb](https://github.com/aozora-kenzu/KryonWeb)

## License

MIT License — Copyright (c) 2026 Aozora Kenzu / AKZ Team. See [LICENSE](LICENSE).
