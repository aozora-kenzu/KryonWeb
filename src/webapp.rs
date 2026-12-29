use crate::blocker::extract_host;
use crate::config::{atomic_write, Storage};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand,
    PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

const FALLBACK_APP_PNG: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAppLaunch {
    pub url: String,
    pub title: String,
    pub app_id: String,
    pub icon_path: String,
}

pub fn parse_webapp_args() -> Option<WebAppLaunch> {
    let mut url = None;
    let mut title = None;
    let mut app_id = None;
    let mut icon_path = None;

    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--app=") {
            url = Some(v.trim_matches('"').trim().to_string());
        } else if let Some(v) = arg.strip_prefix("--app-title=") {
            title = Some(v.trim_matches('"').trim().to_string());
        } else if let Some(v) = arg.strip_prefix("--app-id=") {
            app_id = Some(v.trim_matches('"').trim().to_string());
        } else if let Some(v) = arg.strip_prefix("--app-icon=") {
            icon_path = Some(v.trim_matches('"').trim().to_string());
        }
    }

    let u = url.filter(|s| s.starts_with("http://") || s.starts_with("https://"))?;
    let host = extract_host(&u).unwrap_or("KryonWeb App").to_string();
    let slug = sanitize_slug(&host);
    Some(WebAppLaunch {
        url: u,
        title: title.filter(|s| !s.is_empty()).unwrap_or(host),
        app_id: app_id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("KryonWeb.WebApp.{slug}")),
        icon_path: icon_path.unwrap_or_default(),
    })
}

pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == '.' || ch == ' ') && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "webapp".to_string()
    } else {
        trimmed
    }
}

/// Mengonversi byte PNG menjadi format `.ico` Windows (PNG-in-ICO Vista+).
pub fn png_to_ico_bytes(png: &[u8]) -> Result<Vec<u8>, String> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 24 || &png[0..8] != PNG_SIG {
        return Err("Invalid PNG data for favicon icon".to_string());
    }
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    let ico_w: u8 = if w == 0 || w >= 256 { 0 } else { w as u8 };
    let ico_h: u8 = if h == 0 || h >= 256 { 0 } else { h as u8 };

    let mut out = Vec::with_capacity(22 + png.len());
    // ICONDIR (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    // ICONDIRENTRY (16 bytes)
    out.push(ico_w);
    out.push(ico_h);
    out.push(0); // color count
    out.push(0); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bpp
    out.extend_from_slice(&(png.len() as u32).to_le_bytes()); // bytes in res
    out.extend_from_slice(&22u32.to_le_bytes()); // image offset
    out.extend_from_slice(png);
    Ok(out)
}

pub fn create_webapp_shortcut(
    name: &str,
    url: &str,
    favicon_png: Option<&[u8]>,
    storage: &Storage,
) -> Result<(WebAppLaunch, PathBuf), String> {
    let safe_name: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let final_name = if safe_name.is_empty() {
        extract_host(url).unwrap_or("KryonWeb App").to_string()
    } else {
        safe_name
    };
    let slug = sanitize_slug(&final_name);

    let apps_dir = storage.root.join("webapps");
    fs::create_dir_all(&apps_dir).map_err(|e| e.to_string())?;
    let ico_path = apps_dir.join(format!("{slug}.ico"));
    let ico_bytes = favicon_png
        .and_then(|b| png_to_ico_bytes(b).ok())
        .or_else(|| png_to_ico_bytes(FALLBACK_APP_PNG).ok())
        .ok_or_else(|| "Failed to encode Web App icon".to_string())?;
    atomic_write(&ico_path, &ico_bytes).map_err(|e| e.to_string())?;

    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let app_id = format!("KryonWeb.WebApp.{slug}");
    let icon_str = ico_path.to_string_lossy().to_string();
    let launch = WebAppLaunch {
        url: url.to_string(),
        title: final_name.clone(),
        app_id: app_id.clone(),
        icon_path: icon_str,
    };
    let args = build_webapp_args(&launch);

    let start_menu = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "APPDATA is not set".to_string())?
        .join("Microsoft\\Windows\\Start Menu\\Programs\\KryonWeb Apps");
    fs::create_dir_all(&start_menu).map_err(|e| e.to_string())?;
    let lnk_path = start_menu.join(format!("{final_name}.lnk"));

    write_shell_shortcut(&exe_path, &args, &final_name, &app_id, &ico_path, &lnk_path)?;

    Ok((launch, lnk_path))
}

fn sanitize_arg_value(val: &str) -> String {
    val.replace('"', "").trim().to_string()
}

pub fn build_webapp_args(launch: &WebAppLaunch) -> String {
    let url = sanitize_arg_value(&launch.url);
    let title = sanitize_arg_value(&launch.title);
    let app_id = sanitize_arg_value(&launch.app_id);
    let icon = sanitize_arg_value(&launch.icon_path);
    format!("--app=\"{url}\" --app-title=\"{title}\" --app-id=\"{app_id}\" --app-icon=\"{icon}\"")
}

pub fn build_webapp_relaunch_command(exe_path: &Path, launch: &WebAppLaunch) -> String {
    let exe = sanitize_arg_value(&exe_path.to_string_lossy());
    format!("\"{exe}\" {}", build_webapp_args(launch))
}

/// Menghasilkan AppUserModelID unik untuk jendela browser utama per folder `data/`,
/// sehingga tidak pernah tertukar/dibajak oleh shortcut Web App di Start Menu.
pub fn browser_app_id_for(storage_root: &Path) -> String {
    format!("AKZTeam.KryonWeb.Browser.{}", crate::instance::storage_root_id(storage_root))
}

/// Pasang properti AppUserModel pada `HWND` jendela browser utama sebelum `ShowWindow`
/// agar ikon Taskbar selalu memakai logo `KryonWeb.exe` dan pin Taskbar menunjuk ke browser utama.
pub fn apply_browser_window_properties(hwnd: HWND, app_id: &str) {
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let exe_str = sanitize_arg_value(&exe_path.to_string_lossy());
    let relaunch_cmd = format!("\"{exe_str}\"");
    let icon_resource = format!("{exe_str},0");

    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) else {
            return;
        };
        let _ = store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(app_id));
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchCommand,
            &PROPVARIANT::from(relaunch_cmd.as_str()),
        );
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchDisplayNameResource,
            &PROPVARIANT::from("KryonWeb"),
        );
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchIconResource,
            &PROPVARIANT::from(icon_resource.as_str()),
        );
        let _ = store.Commit();
    }
}

/// Pasang properti AppUserModel pada `HWND` jendela Web App sebelum `ShowWindow`
/// agar Windows Taskbar menyimpan ikon, judul, dan perintah relaunch Web App saat di-Pin to Taskbar.
pub fn apply_webapp_window_properties(hwnd: HWND, launch: &WebAppLaunch) {
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let relaunch_cmd = build_webapp_relaunch_command(&exe_path, launch);
    let icon_resource = if !launch.icon_path.is_empty() && Path::new(&launch.icon_path).is_file() {
        format!("{},0", launch.icon_path)
    } else {
        format!("{},0", exe_path.to_string_lossy())
    };

    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) else {
            return;
        };
        let _ = store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(launch.app_id.as_str()));
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchCommand,
            &PROPVARIANT::from(relaunch_cmd.as_str()),
        );
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchDisplayNameResource,
            &PROPVARIANT::from(launch.title.as_str()),
        );
        let _ = store.SetValue(
            &PKEY_AppUserModel_RelaunchIconResource,
            &PROPVARIANT::from(icon_resource.as_str()),
        );
        let _ = store.Commit();
    }
}

/// Bersihkan properti AppUserModel dari `HWND` pada `WM_DESTROY` sesuai pedoman Windows Shell.
pub fn clear_window_app_properties(hwnd: HWND) {
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) else {
            return;
        };
        let empty = PROPVARIANT::default();
        let _ = store.SetValue(&PKEY_AppUserModel_ID, &empty);
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchCommand, &empty);
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchDisplayNameResource, &empty);
        let _ = store.SetValue(&PKEY_AppUserModel_RelaunchIconResource, &empty);
        let _ = store.Commit();
    }
}

fn write_shell_shortcut(
    target_exe: &Path,
    arguments: &str,
    description: &str,
    app_id: &str,
    icon_path: &Path,
    shortcut_path: &Path,
) -> Result<(), String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Failed to create ShellLink: {e}"))?;
        link.SetPath(&HSTRING::from(target_exe.as_os_str()))
            .map_err(|e| format!("SetPath failed: {e}"))?;
        link.SetArguments(&HSTRING::from(arguments))
            .map_err(|e| format!("SetArguments failed: {e}"))?;
        link.SetDescription(&HSTRING::from(description))
            .map_err(|e| format!("SetDescription failed: {e}"))?;
        if let Some(parent) = target_exe.parent() {
            let _ = link.SetWorkingDirectory(&HSTRING::from(parent.as_os_str()));
        }
        let _ = link.SetIconLocation(&HSTRING::from(icon_path.as_os_str()), 0);
        if let Ok(store) = link.cast::<IPropertyStore>() {
            let _ = store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(app_id));
            let _ = store.Commit();
        }
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("QueryInterface IPersistFile failed: {e}"))?;
        persist
            .Save(&HSTRING::from(shortcut_path.as_os_str()), true)
            .map_err(|e| format!("Failed to save shortcut: {e}"))?;
    }
    Ok(())
}

pub fn spawn_webapp_process(launch: &WebAppLaunch) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(exe)
        .arg(format!("--app={}", launch.url))
        .arg(format!("--app-title={}", launch.title))
        .arg(format!("--app-id={}", launch.app_id))
        .arg(format!("--app-icon={}", launch.icon_path))
        .spawn()
        .map_err(|e| format!("Failed to launch Web App: {e}"))?;
    Ok(())
}

pub fn registrable_domain(host: &str) -> String {
    let cleaned = host
        .trim()
        .trim_matches('.')
        .to_ascii_lowercase();
    let stripped = cleaned.strip_prefix("www.").unwrap_or(&cleaned);
    if stripped.is_empty()
        || stripped.contains(':')
        || stripped.chars().all(|c| c.is_ascii_digit() || c == '.')
    {
        return stripped.to_string();
    }
    let labels: Vec<&str> = stripped.split('.').filter(|s| !s.is_empty()).collect();
    if labels.len() <= 2 {
        return labels.join(".");
    }
    let tail2 = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    const MULTI_PART_TLDS: &[&str] = &[
        "co.uk", "org.uk", "gov.uk", "co.id", "or.id", "ac.id", "go.id", "web.id", "my.id",
        "com.au", "net.au", "org.au", "co.jp", "ne.jp", "or.jp", "com.br", "com.sg", "com.my",
        "com.tw", "com.hk", "co.kr", "co.in", "co.nz", "com.tr", "com.mx",
    ];
    if MULTI_PART_TLDS.contains(&tail2.as_str()) {
        labels[labels.len() - 3..].join(".")
    } else {
        tail2
    }
}

pub fn is_auth_or_sso_host(host: &str) -> bool {
    let h = host.trim().trim_matches('.').to_ascii_lowercase();
    const EXACT_AUTH_HOSTS: &[&str] = &[
        "accounts.google.com",
        "accounts.youtube.com",
        "myaccount.google.com",
        "consent.google.com",
        "consent.youtube.com",
        "gds.google.com",
        "oauth2.googleapis.com",
        "login.microsoftonline.com",
        "login.live.com",
        "account.live.com",
        "login.windows.net",
        "appleid.apple.com",
        "idmsa.apple.com",
        "challenges.cloudflare.com",
    ];
    if EXACT_AUTH_HOSTS.contains(&h.as_str()) {
        return true;
    }
    const SUFFIX_AUTH_HOSTS: &[&str] = &[
        "auth0.com",
        "okta.com",
        "onelogin.com",
        "duosecurity.com",
        "hcaptcha.com",
        "recaptcha.net",
    ];
    SUFFIX_AUTH_HOSTS
        .iter()
        .any(|sfx| h == *sfx || h.ends_with(&format!(".{sfx}")))
}

/// Returns `true` if `url` belongs inside the Web App window (same registrable domain,
/// non-http(s) internal schemes, YouTube shortlinks for YouTube apps, or auth/SSO hosts).
/// Returns `false` for out-of-scope external websites that should open in the main browser.
pub fn is_url_in_webapp_scope(url: &str, app_url: &str) -> bool {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return true;
    }
    let Some(target_host) = extract_host(trimmed) else {
        return true;
    };
    let Some(scope_host) = extract_host(app_url) else {
        return true;
    };
    if is_auth_or_sso_host(target_host) {
        return true;
    }
    let target_dom = registrable_domain(target_host);
    let scope_dom = registrable_domain(scope_host);
    if target_dom == scope_dom {
        return true;
    }
    scope_dom == "youtube.com" && target_dom == "youtu.be"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_png_to_ico_header_and_rejects_invalid() {
        let mut fake_png = Vec::new();
        fake_png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        fake_png.extend_from_slice(&13u32.to_be_bytes());
        fake_png.extend_from_slice(b"IHDR");
        fake_png.extend_from_slice(&64u32.to_be_bytes());
        fake_png.extend_from_slice(&64u32.to_be_bytes());
        let ico = png_to_ico_bytes(&fake_png).expect("valid ico");
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 64);
        assert_eq!(ico[7], 64);
        assert!(png_to_ico_bytes(b"not a png").is_err());
    }

    #[test]
    fn sanitizes_webapp_slugs() {
        assert_eq!(sanitize_slug("YouTube Music!"), "youtube-music");
        assert_eq!(sanitize_slug("pm.botsec.dev"), "pm-botsec-dev");
        assert_eq!(sanitize_slug("///"), "webapp");
    }

    #[test]
    fn builds_quoted_relaunch_command_for_taskbar_pin() {
        let launch = WebAppLaunch {
            url: "https://www.youtube.com/".to_string(),
            title: "YouTube Music".to_string(),
            app_id: "KryonWeb.WebApp.youtube-music".to_string(),
            icon_path: r"D:\Aplikasi\KryonWeb\data\webapps\youtube-music.ico".to_string(),
        };
        let cmd = build_webapp_relaunch_command(
            Path::new(r"D:\Aplikasi\KryonWeb\KryonWeb.exe"),
            &launch,
        );
        assert_eq!(
            cmd,
            r#""D:\Aplikasi\KryonWeb\KryonWeb.exe" --app="https://www.youtube.com/" --app-title="YouTube Music" --app-id="KryonWeb.WebApp.youtube-music" --app-icon="D:\Aplikasi\KryonWeb\data\webapps\youtube-music.ico""#
        );
    }

    #[test]
    fn browser_app_id_is_distinct_from_webapp_ids_and_per_storage() {
        let a = browser_app_id_for(Path::new(r"D:\PortableA\data"));
        let b = browser_app_id_for(Path::new(r"D:\PortableB\data"));
        assert!(a.starts_with("AKZTeam.KryonWeb.Browser."));
        assert_ne!(a, b);
        assert_ne!(a, "KryonWeb.WebApp.youtube");
    }

    #[test]
    fn webapp_scope_keeps_same_site_and_sso_and_forwards_external_links() {
        let yt = "https://www.youtube.com/";
        assert!(is_url_in_webapp_scope("https://www.youtube.com/watch?v=123", yt));
        assert!(is_url_in_webapp_scope("https://m.youtube.com/", yt));
        assert!(is_url_in_webapp_scope("https://studio.youtube.com/", yt));
        assert!(is_url_in_webapp_scope("https://youtu.be/abc", yt));
        assert!(is_url_in_webapp_scope("https://accounts.google.com/ServiceLogin", yt));
        assert!(is_url_in_webapp_scope("about:blank", yt));
        assert!(is_url_in_webapp_scope("blob:https://www.youtube.com/1234", yt));

        assert!(!is_url_in_webapp_scope("https://github.com/aozora-kenzu/KryonWeb", yt));
        assert!(!is_url_in_webapp_scope("https://sociabuzz.com/akz_team/tribe", yt));
        assert!(!is_url_in_webapp_scope("https://www.google.com/search?q=test", yt));
        assert!(!is_url_in_webapp_scope("https://example.co.id/page", "https://other.co.id/"));
    }
}
