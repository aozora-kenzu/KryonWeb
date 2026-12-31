#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backup;
mod blocker;
mod brand_ui;
mod capture;
mod carbon;
mod config;
mod crypto;
mod data;
mod default_browser;
mod devtools;
mod dialog;
mod doh;
mod downloads;
mod engine;
mod extensions;
mod fast_dl;
mod favicon;
mod filter_compiler;
mod gfx;
mod http;
mod i18n;
mod i18n_extra;
mod instance;
mod media;
mod notify;
mod pages;
mod panel;
mod passwords;
mod popup;
mod profiles;
mod shortcuts;
mod svg_icon;
mod sync;
mod tab;
mod theme;
mod translate;
mod ui;
mod updater;
mod vpn;
mod wallpaper;
mod webapp;
mod welcome;

use windows::core::HSTRING;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

fn show_fatal_error(title: &str, err: &dyn std::fmt::Display) {
    let msg = format!("{title}:\n\n{err}");
    eprintln!("{msg}");
    let title_w = HSTRING::from(title);
    let msg_w = HSTRING::from(msg);
    unsafe {
        let _ = MessageBoxW(None, &msg_w, &title_w, MB_OK | MB_ICONERROR);
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    if let Some(wa) = webapp::parse_webapp_args() {
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&wa.app_id));
        }
        let _gdiplus = gfx::GdiPlusGuard::init();
        if let Err(err) = app::App::run(Some(wa.url.clone()), None, Some(wa), false, false) {
            show_fatal_error("KryonWeb Web App Error", &err);
        }
        wallpaper::clear_caches();
        drop(_gdiplus);
        unsafe { CoUninitialize(); }
        return;
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let private_mode = args.iter().any(|a| a.eq_ignore_ascii_case("--private"));
    let force_new_window = private_mode || args.iter().any(|a| a.eq_ignore_ascii_case("--new-window"));
    let initial_url = args.iter().find_map(|arg| {
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.starts_with("--") {
            None
        } else if let Some(file_url) = default_browser::local_path_to_file_url(trimmed) {
            Some(file_url)
        } else {
            Some(config::resolve_address_input(
                trimmed,
                config::DEFAULT_SEARCH_TEMPLATE,
            ))
        }
    });

    let storage = config::Storage::detect();
    if !force_new_window {
        if let Some(ref url) = initial_url {
            if instance::try_forward_url_to_existing(&storage.root, url) {
                unsafe { CoUninitialize(); }
                return;
            }
        }
    }
    let browser_app_id = webapp::browser_app_id_for(&storage.root);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&browser_app_id));
    }

    let _gdiplus = gfx::GdiPlusGuard::init();

    if let Err(err) = app::App::run(initial_url, None, None, force_new_window, private_mode) {
        show_fatal_error("KryonWeb Fatal Error", &err);
    }

    wallpaper::clear_caches();
    drop(_gdiplus);
    unsafe {
        CoUninitialize();
    }
}
