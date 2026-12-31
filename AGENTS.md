# KryonWeb_v2 — Project Rules & Overrides

Subdirectory specification for **KryonWeb v2** (`aozora-kenzu/KryonWeb`). Overrides global `C:\EnvStackUI\www\apps_build\AGENTS.md` where noted below.

## Project Identity
- **App / Repo:** KryonWeb (`https://github.com/aozora-kenzu/KryonWeb`)
- **Workspace:** `C:\EnvStackUI\www\apps_build\KryonWeb_v2`
- **Domain:** Lightweight privacy-focused Windows-only desktop web browser (KryonWeb brand & layout wrapper + clean-room rewritten feature parity of Gennium)
- **Developer / Org:** Aozora Kenzu / AKZ Team (`aozora@botsec.dev`)
- **Donate:** `https://sociabuzz.com/akz_team/tribe`
- **License:** MIT License (`Copyright (c) 2026 Aozora Kenzu / AKZ Team`)
- **Clean-Room Rule:** All added/upgraded features inspired by Gennium are rewritten from scratch in Rust without copying Apache-2.0 source code or assets directly.

## Overrides from Global `AGENTS.md`
1. **Stack Override:** Uses **Rust + Win32 + GDI+ + Microsoft Edge WebView2** (Windows-only, x64) instead of .NET 10 / Avalonia UI 12.
2. **Dual Distribution (Portable + Installer):**
   - **Portable (default):** Stores all settings, session, bookmarks, history, encrypted vault/account, extensions, window state, and WebView2 profile inside `data/` next to `KryonWeb.exe`.
   - **Installer (`KryonWeb-Setup.exe`):** Per-user zero-UAC installer (`asInvoker`) deploying to `%LOCALAPPDATA%\KryonWeb` with `installed.flag`.
3. **Multi-Window Mode:** Supports multiple concurrent browser windows sharing the default WebView2 profile, with per-PID isolated Ember/private folders (auto-cleaned on exit and stale-cleaned on startup) and explicit per-storage `AppUserModelID`.
4. **Release Assets (6 Assets):** `KryonWeb.exe`, `KryonWeb-Setup.exe`, and `KryonWeb-vX.Y.Z-win-x64-portable.zip` plus their `.sha256` checksums in `dist\win-x64\`.
5. **Theme & Font Override:** Keeps KryonWeb's **12 gradient themes + `Segoe UI`** (`Automatic / Dark / Light / AMOLED`), 4-step first-run **Welcome Tour**, and **Safari-inspired Unified Header** (Windows Min/Max/Close anchored right).
6. **Icons:** Embeds **Hugeicons SVGs** in `assets/icons/` rendered via GDI+ in `src/svg_icon.rs` (zero CDN).
7. **Account & Sync:** Optional Google Sign-In (OAuth 2.0 PKCE loopback) + Google Drive `appDataFolder` sync (`src/sync.rs`), DPAPI-encrypted locally.

## Key Standards Retained
- `asInvoker` manifest (`assets/kryonweb.manifest`) — zero UAC prompts for both Portable and Installer.
- Window geometry saved to `data/window-state.json` validated against active monitor work area.
- In-app semantic toast banners, custom frameless confirmation/prompt modals (no OS `MessageBox` in active UI), and icon-only button tooltips.
- `ForceSmoothAnimations` (default `true`, mutually exclusive with `ReducedMotion`) applied instantly via WebView2 CDP `Emulation.setEmulatedMedia`.
- Portable & installed auto/manual updater via GitHub Releases API + `.sha256` verification + atomic self-replace (`src/updater.rs`).
- Build via `build.bat` / `build.ps1` (ASCII + CRLF, `--no-pause`) calling `scripts/publish.ps1` -> `cargo test --workspace` + release artifacts in `dist\win-x64\`.
