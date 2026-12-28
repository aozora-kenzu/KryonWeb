# KryonWeb — Project Rules & Overrides

Subdirectory specification for **KryonWeb** (`aozora-kenzu/KryonWeb`). Overrides global `C:\EnvStackUI\www\apps_build\AGENTS.md` where noted below.

## Project Identity
- **App / Repo:** KryonWeb (`https://github.com/aozora-kenzu/KryonWeb`)
- **Domain:** Lightweight privacy-focused Windows desktop web browser
- **Developer / Org:** Aozora Kenzu / AKZ Team (`aozora@botsec.dev`)
- **Donate:** `https://sociabuzz.com/akz_team/tribe`
- **License:** MIT License (`Copyright (c) 2026 Aozora Kenzu / AKZ Team`)

## Overrides from Global `AGENTS.md`
1. **Stack Override:** Uses **Rust + Win32 + GDI+ + Microsoft Edge WebView2** (instead of .NET 10 / Avalonia UI 12) for lean native footprint (~8.7 MB self-contained host binary including 17 embedded WebP wallpapers) and fast startup.
2. **Dual Distribution (Portable + Installer):**
   - **Portable (default):** Stores all settings, session, bookmarks, history, encrypted vault/account, extensions, window state, and WebView2 profile inside `data/` next to `KryonWeb.exe`.
   - **Installer (`KryonWeb-Setup.exe`):** Installs per-user to `%LOCALAPPDATA%\KryonWeb` with `installed.flag` (validated to activate only inside `%LOCALAPPDATA%\KryonWeb`) so user data lives under `%LOCALAPPDATA%\KryonWeb\data`.
3. **Multi-Window Mode (Override of Single-Instance Mutex):** Supports multiple concurrent browser windows sharing the default WebView2 profile, with per-PID isolated Ember/private folders (auto-cleaned on exit and stale-cleaned on startup) and explicit per-storage `AppUserModelID`.
4. **Release Assets (6 Assets):** `.github/workflows/release.yml` publishes `KryonWeb.exe`, `KryonWeb-Setup.exe`, and `KryonWeb-vX.Y.Z-win-x64-portable.zip` plus their `.sha256` checksums (6 assets total) to support both Portable and Installer distributions.
5. **Theme & Font Override:** Keeps KryonWeb's **12 gradient themes + `Segoe UI`** (with `Automatic / Dark / Light / AMOLED` color modes), 4-step first-run **Welcome Tour**, and **Safari-inspired Unified Header** (Windows Min/Max/Close anchored right).
6. **Icons:** Embeds **Hugeicons SVGs** in `assets/icons/` (parsed and rendered directly via GDI+ in `src/svg_icon.rs`, zero CDN). Brand logo lives in `assets/icon.png`, `assets/logo.png`, `assets/kryonweb.ico`.
5. **Account & Sync:** Optional Google Sign-In (OAuth 2.0 PKCE loopback flow in system browser) + Google Drive `appDataFolder` sync (`src/sync.rs`). Uses the built-in public Desktop OAuth Client ID + Cloudflare Worker `/token` relay (`worker/`, `https://kryonweb-auth.botsec.workers.dev`) so `GOOGLE_CLIENT_SECRET` stays strictly server-side. Tokens are encrypted locally with Windows DPAPI (`CurrentUser`).

## Key Standards Retained
- `asInvoker` manifest (`assets/kryonweb.manifest`) with `<trustInfo>` — zero UAC prompts for both Portable and Installer.
- Window geometry saved to `data/window-state.json` validated against active monitor work area.
- In-app semantic toast banners (`ToastKind`), custom frameless confirmation/prompt modals (no OS `MessageBox` in active UI), and icon-only button tooltips.
- `ForceSmoothAnimations` (default `true`, mutually exclusive with `ReducedMotion`) applied instantly via WebView2 CDP `Emulation.setEmulatedMedia`.
- Portable & installed auto/manual updater via GitHub Releases API + `.sha256` verification + atomic self-replace helper (`src/updater.rs`).
- Build via `build.bat` / `build.ps1` (ASCII + CRLF, `--no-pause`) calling `scripts/publish.ps1` → `cargo test --workspace` + release artifacts in `dist\win-x64\`.
