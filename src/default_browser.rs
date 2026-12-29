use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HWND};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, SHChangeNotify, ShellExecuteW, ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID,
    SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

pub const APP_REG_NAME: &str = "KryonWeb";
pub const PROG_ID_HTML: &str = "KryonWebHTML";
pub const PROG_ID_URL: &str = "KryonWebURL";

const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
const CLIENT_ROOT_KEY: &str = r"Software\Clients\StartMenuInternet\KryonWeb";
const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\KryonWeb\Capabilities";
const CLASSES_HTML_KEY: &str = r"Software\Classes\KryonWebHTML";
const CLASSES_URL_KEY: &str = r"Software\Classes\KryonWebURL";
const CLASSES_APP_KEY: &str = r"Software\Classes\Applications\KryonWeb.exe";
const HTTP_USER_CHOICE_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice";
const HTTP_USER_CHOICE_LATEST_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoiceLatest\ProgId";
const HTTPS_USER_CHOICE_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";
const HTTPS_USER_CHOICE_LATEST_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoiceLatest\ProgId";

const FILE_ASSOCIATIONS: &[&str] = &[".htm", ".html", ".shtml", ".xht", ".xhtml", ".svg", ".webp"];
const URL_ASSOCIATIONS: &[&str] = &["http", "https"];

pub fn build_open_command(exe_path: &Path) -> String {
    format!("\"{}\" \"%1\"", exe_path.to_string_lossy())
}

pub fn build_launch_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.to_string_lossy())
}

pub fn build_icon_location(exe_path: &Path) -> String {
    format!("\"{}\",0", exe_path.to_string_lossy())
}

/// Konversi path file lokal Windows (`C:\...` atau `\\server\...`) ke `file:///...`
/// agar double-click file `.html`/`.svg`/`.webp` saat KryonWeb menjadi default browser terbuka benar.
pub fn local_path_to_file_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    let bytes = trimmed.as_bytes();
    let is_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let is_unc = trimmed.starts_with(r"\\") && trimmed.len() > 2;
    if !is_drive && !is_unc {
        return None;
    }
    let normalized = trimmed.replace('\\', "/");
    let encoded = encode_file_url_path(&normalized);
    if is_unc {
        let unc_body = encoded.trim_start_matches('/');
        Some(format!("file://{unc_body}"))
    } else {
        Some(format!("file:///{encoded}"))
    }
}

fn encode_file_url_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 16);
    for byte in path.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'/' | b':' | b'-' | b'_' | b'.' | b'~');
        if keep {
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

fn reg_set_sz(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub_w,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status.is_err() {
            return Err(format!("Failed to create/open HKCU\\{subkey}: {status:?}"));
        }
        let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
        let name_h = name.map(HSTRING::from);
        let name_ptr = match name_h {
            Some(ref h) => PCWSTR(h.as_ptr()),
            None => PCWSTR::null(),
        };
        let res = RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
        if res.is_err() {
            return Err(format!("Failed to set HKCU\\{subkey}: {res:?}"));
        }
        Ok(())
    }
}

fn reg_set_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub_w,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status.is_err() {
            return Err(format!("Failed to create/open HKCU\\{subkey}: {status:?}"));
        }
        let name_h = HSTRING::from(name);
        let bytes = value.to_le_bytes();
        let res = RegSetValueExW(hkey, &name_h, Some(0), REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(hkey);
        if res.is_err() {
            return Err(format!("Failed to set DWORD HKCU\\{subkey}\\{name}: {res:?}"));
        }
        Ok(())
    }
}

fn reg_read_sz(subkey: &str, name: Option<&str>) -> Option<String> {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub_w, Some(0), KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let name_h = name.map(HSTRING::from);
        let name_ptr = match name_h {
            Some(ref h) => PCWSTR(h.as_ptr()),
            None => PCWSTR::null(),
        };
        let mut ty = REG_VALUE_TYPE::default();
        let mut size: u32 = 0;
        let q1 = RegQueryValueExW(hkey, name_ptr, None, Some(&mut ty), None, Some(&mut size));
        if q1.is_err() || size < 2 || ty != REG_SZ {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let q2 = RegQueryValueExW(
            hkey,
            name_ptr,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if q2.is_err() {
            return None;
        }
        let u16_len = (size as usize) / 2;
        let mut words = Vec::with_capacity(u16_len);
        for chunk in buf[..u16_len * 2].chunks_exact(2) {
            words.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        while words.last() == Some(&0) {
            words.pop();
        }
        Some(String::from_utf16_lossy(&words))
    }
}

/// Mendaftarkan `exe_path` sebagai kandidat Default Browser di `HKCU` (tanpa UAC/Admin).
/// Hanya dipanggil secara opt-in saat user menekan "Make default".
pub fn register_exe(exe_path: &Path) -> Result<(), String> {
    let open_cmd = build_open_command(exe_path);
    let launch_cmd = build_launch_command(exe_path);
    let icon_loc = build_icon_location(exe_path);

    // 1. ProgID untuk dokumen HTML/web lokal
    reg_set_sz(CLASSES_HTML_KEY, None, "KryonWeb HTML Document")?;
    reg_set_sz(&format!(r"{CLASSES_HTML_KEY}\DefaultIcon"), None, &icon_loc)?;
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationName"),
        APP_REG_NAME,
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationIcon"),
        &icon_loc,
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\shell\open\command"),
        None,
        &open_cmd,
    )?;

    // 2. ProgID untuk protokol http / https
    reg_set_sz(CLASSES_URL_KEY, None, "KryonWeb URL")?;
    reg_set_sz(CLASSES_URL_KEY, Some("URL Protocol"), "")?;
    reg_set_sz(&format!(r"{CLASSES_URL_KEY}\DefaultIcon"), None, &icon_loc)?;
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationName"),
        APP_REG_NAME,
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationIcon"),
        &icon_loc,
    )?;
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\shell\open\command"),
        None,
        &open_cmd,
    )?;

    // 3. StartMenuInternet, InstallInfo & Capabilities
    reg_set_sz(CLIENT_ROOT_KEY, None, APP_REG_NAME)?;
    reg_set_sz(&format!(r"{CLIENT_ROOT_KEY}\DefaultIcon"), None, &icon_loc)?;
    reg_set_sz(
        &format!(r"{CLIENT_ROOT_KEY}\shell\open\command"),
        None,
        &launch_cmd,
    )?;

    let install_info_key = format!(r"{CLIENT_ROOT_KEY}\InstallInfo");
    reg_set_sz(&install_info_key, Some("ReinstallCommand"), &launch_cmd)?;
    reg_set_sz(&install_info_key, Some("ShowIconsCommand"), &launch_cmd)?;
    reg_set_sz(&install_info_key, Some("HideIconsCommand"), &launch_cmd)?;
    reg_set_dword(&install_info_key, "IconsVisible", 1)?;

    reg_set_sz(CAPABILITIES_KEY, Some("ApplicationName"), APP_REG_NAME)?;
    reg_set_sz(
        CAPABILITIES_KEY,
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    )?;
    reg_set_sz(CAPABILITIES_KEY, Some("ApplicationIcon"), &icon_loc)?;
    reg_set_sz(
        &format!(r"{CAPABILITIES_KEY}\StartMenu"),
        Some("StartMenuInternet"),
        APP_REG_NAME,
    )?;

    let url_assoc_key = format!(r"{CAPABILITIES_KEY}\URLAssociations");
    for proto in URL_ASSOCIATIONS {
        reg_set_sz(&url_assoc_key, Some(proto), PROG_ID_URL)?;
    }

    let file_assoc_key = format!(r"{CAPABILITIES_KEY}\FileAssociations");
    for ext in FILE_ASSOCIATIONS {
        reg_set_sz(&file_assoc_key, Some(ext), PROG_ID_HTML)?;
    }

    // 4. Applications\KryonWeb.exe & OpenWithProgids for Shell association stability
    reg_set_sz(CLASSES_APP_KEY, Some("FriendlyAppName"), APP_REG_NAME)?;
    reg_set_sz(&format!(r"{CLASSES_APP_KEY}\DefaultIcon"), None, &icon_loc)?;
    reg_set_sz(
        &format!(r"{CLASSES_APP_KEY}\shell\open\command"),
        None,
        &open_cmd,
    )?;
    let supported_types_key = format!(r"{CLASSES_APP_KEY}\SupportedTypes");
    for ext in FILE_ASSOCIATIONS {
        reg_set_sz(&supported_types_key, Some(ext), "")?;
        let open_with_key = format!(r"Software\Classes\{ext}\OpenWithProgids");
        reg_set_sz(&open_with_key, Some(PROG_ID_HTML), "")?;
    }

    // 5. RegisteredApplications (pintu masuk agar tampil di Windows Default Apps)
    reg_set_sz(REGISTERED_APPS_KEY, Some(APP_REG_NAME), CAPABILITIES_KEY)?;

    notify_shell_assoc_changed();
    Ok(())
}

pub fn register_current_exe() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    register_exe(&exe)
}

fn reg_key_exists(subkey: &str) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub_w, Some(0), KEY_READ, &mut hkey).is_ok() {
            let _ = RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

fn is_kryon_prog_id(prog_id: &str) -> bool {
    prog_id.eq_ignore_ascii_case(PROG_ID_URL) || prog_id.eq_ignore_ascii_case(PROG_ID_HTML)
}

fn effective_default_browser(
    registered: bool,
    http_prog_id: Option<&str>,
    https_prog_id: Option<&str>,
) -> bool {
    registered
        && http_prog_id.map(is_kryon_prog_id).unwrap_or(false)
        && https_prog_id.map(is_kryon_prog_id).unwrap_or(false)
}

fn query_protocol_prog_id(proto: &str) -> Option<String> {
    unsafe {
        let proto_h = HSTRING::from(proto);
        let mut len: u32 = 0;
        let _ = AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_PROGID,
            &proto_h,
            None,
            None,
            &mut len,
        );
        if len > 1 && len < 1024 {
            let mut buf = vec![0u16; len as usize];
            if AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                ASSOCSTR_PROGID,
                &proto_h,
                None,
                Some(windows::core::PWSTR(buf.as_mut_ptr())),
                &mut len,
            )
            .is_ok()
            {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let prog_id = String::from_utf16_lossy(&buf[..end]).trim().to_string();
                if !prog_id.is_empty() {
                    return Some(prog_id);
                }
            }
        }
    }
    let (latest_key, choice_key) = if proto.eq_ignore_ascii_case("http") {
        (HTTP_USER_CHOICE_LATEST_KEY, HTTP_USER_CHOICE_KEY)
    } else {
        (HTTPS_USER_CHOICE_LATEST_KEY, HTTPS_USER_CHOICE_KEY)
    };
    reg_read_sz(latest_key, Some("ProgId"))
        .filter(|s| !s.trim().is_empty())
        .or_else(|| reg_read_sz(choice_key, Some("ProgId")).filter(|s| !s.trim().is_empty()))
}

pub fn parse_exe_from_open_command(cmd: &str) -> Option<String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let path = rest[..end].trim();
        return if path.is_empty() {
            None
        } else {
            Some(path.to_string())
        };
    }
    let first = trimmed.split_whitespace().next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}

fn normalize_path_cmp(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.trim_end_matches('\\').to_ascii_lowercase()
}

fn should_heal_registration(
    registered_exe: Option<&Path>,
    current_exe: &Path,
    registered_exists: bool,
    has_app_key: bool,
    current_is_installed: bool,
) -> bool {
    if !has_app_key {
        return true;
    }
    let Some(reg_exe) = registered_exe else {
        return true;
    };
    if normalize_path_cmp(reg_exe) != normalize_path_cmp(current_exe) {
        return !registered_exists || current_is_installed;
    }
    false
}

/// Repairs an existing opt-in HKCU registration if its path is stale or missing
/// supplemental `Applications\KryonWeb.exe` keys. Preserves Zero Registry when unregistered.
pub fn heal_registration_if_stale(current_is_installed: bool) -> bool {
    if !is_registered() {
        return false;
    }
    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };
    let open_cmd = reg_read_sz(&format!(r"{CLASSES_URL_KEY}\shell\open\command"), None);
    let parsed_exe = open_cmd
        .as_deref()
        .and_then(parse_exe_from_open_command)
        .map(std::path::PathBuf::from);
    let registered_exists = parsed_exe.as_deref().map(|p| p.is_file()).unwrap_or(false);
    let has_app_key = reg_key_exists(CLASSES_APP_KEY);

    if should_heal_registration(
        parsed_exe.as_deref(),
        &current_exe,
        registered_exists,
        has_app_key,
        current_is_installed,
    ) {
        register_exe(&current_exe).is_ok()
    } else {
        false
    }
}

/// Menghapus seluruh entri registrasi browser KryonWeb di `HKCU` (kembali ke Zero Registry).
pub fn unregister() -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        let reg_apps_w = HSTRING::from(REGISTERED_APPS_KEY);
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &reg_apps_w,
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            let name_w = HSTRING::from(APP_REG_NAME);
            let del = RegDeleteValueW(hkey, &name_w);
            let _ = RegCloseKey(hkey);
            if del.is_err() && del != ERROR_FILE_NOT_FOUND && del != ERROR_PATH_NOT_FOUND {
                return Err(format!("Failed to delete RegisteredApplications entry: {del:?}"));
            }
        }

        for tree in [
            CLIENT_ROOT_KEY,
            CLASSES_HTML_KEY,
            CLASSES_URL_KEY,
            CLASSES_APP_KEY,
        ] {
            let tree_w = HSTRING::from(tree);
            let res = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(tree_w.as_ptr()));
            if res.is_err() && res != ERROR_FILE_NOT_FOUND && res != ERROR_PATH_NOT_FOUND {
                return Err(format!("Failed to delete HKCU\\{tree}: {res:?}"));
            }
        }

        let prog_id_w = HSTRING::from(PROG_ID_HTML);
        for ext in FILE_ASSOCIATIONS {
            let open_with_key = format!(r"Software\Classes\{ext}\OpenWithProgids");
            let sub_w = HSTRING::from(open_with_key.as_str());
            let mut ow_hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &sub_w,
                Some(0),
                KEY_SET_VALUE,
                &mut ow_hkey,
            )
            .is_ok()
            {
                let del = RegDeleteValueW(ow_hkey, &prog_id_w);
                let _ = RegCloseKey(ow_hkey);
                if del.is_err() && del != ERROR_FILE_NOT_FOUND && del != ERROR_PATH_NOT_FOUND {
                    return Err(format!(
                        "Failed to delete {PROG_ID_HTML} from HKCU\\{open_with_key}: {del:?}"
                    ));
                }
            }
        }
    }
    notify_shell_assoc_changed();
    Ok(())
}

/// Read-only check (tidak pernah menulis ke Registry).
pub fn is_registered() -> bool {
    reg_read_sz(REGISTERED_APPS_KEY, Some(APP_REG_NAME))
        .map(|v| {
            let trimmed = v.trim();
            !trimmed.is_empty() && reg_key_exists(trimmed)
        })
        .unwrap_or(false)
}

/// Read-only check apakah `http` dan `https` saat ini diarahkan ke KryonWeb (dan masih terdaftar).
#[allow(dead_code)]
pub fn is_default_browser() -> bool {
    effective_default_browser(
        is_registered(),
        query_protocol_prog_id("http").as_deref(),
        query_protocol_prog_id("https").as_deref(),
    )
}

/// Mengembalikan `(is_registered, is_default_browser)` secara read-only.
pub fn status() -> (bool, bool) {
    let registered = is_registered();
    let is_default = effective_default_browser(
        registered,
        query_protocol_prog_id("http").as_deref(),
        query_protocol_prog_id("https").as_deref(),
    );
    (registered, is_default)
}

pub fn open_windows_default_apps(hwnd: HWND) {
    unsafe {
        // Windows 11 langsung melompat ke halaman Default Apps milik KryonWeb; Windows 10 membuka Default Apps.
        let deep = w!("ms-settings:defaultapps?registeredAppUser=KryonWeb");
        let h = ShellExecuteW(Some(hwnd), w!("open"), deep, None, None, SW_SHOW);
        if (h.0 as isize) <= 32 {
            ShellExecuteW(
                Some(hwnd),
                w!("open"),
                w!("ms-settings:defaultapps"),
                None,
                None,
                SW_SHOW,
            );
        }
    }
}

fn notify_shell_assoc_changed() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_quoted_registry_commands_and_icon() {
        let exe = Path::new(r"C:\Apps\KryonWeb Portable\KryonWeb.exe");
        assert_eq!(
            build_open_command(exe),
            r#""C:\Apps\KryonWeb Portable\KryonWeb.exe" "%1""#
        );
        assert_eq!(
            build_launch_command(exe),
            r#""C:\Apps\KryonWeb Portable\KryonWeb.exe""#
        );
        assert_eq!(
            build_icon_location(exe),
            r#""C:\Apps\KryonWeb Portable\KryonWeb.exe",0"#
        );
    }

    #[test]
    fn converts_windows_local_and_unc_paths_to_file_urls() {
        assert_eq!(
            local_path_to_file_url(r"C:\Users\User\My Docs\index.html"),
            Some("file:///C:/Users/User/My%20Docs/index.html".to_string())
        );
        assert_eq!(
            local_path_to_file_url(r#"  "D:\test\page#1.htm"  "#),
            Some("file:///D:/test/page%231.htm".to_string())
        );
        assert_eq!(
            local_path_to_file_url(r"\\fileserver\share\report.html"),
            Some("file://fileserver/share/report.html".to_string())
        );
        assert_eq!(local_path_to_file_url("https://example.com"), None);
        assert_eq!(local_path_to_file_url("rust lang"), None);
    }

    #[test]
    fn effective_default_requires_registration_and_matching_http_and_https() {
        assert!(effective_default_browser(
            true,
            Some("KryonWebURL"),
            Some("KryonWebURL")
        ));
        assert!(effective_default_browser(
            true,
            Some("kryonweburl"),
            Some("kryonwebhtml")
        ));
        assert!(!effective_default_browser(
            true,
            Some("MSEdgeHTM"),
            Some("KryonWebURL")
        ));
        assert!(!effective_default_browser(
            true,
            Some("KryonWebURL"),
            Some("MSEdgeHTM")
        ));
        assert!(!effective_default_browser(
            false,
            Some("KryonWebURL"),
            Some("KryonWebURL")
        ));
        assert!(!effective_default_browser(
            true,
            Some("FirefoxURL-308046B0AF4A39CB"),
            Some("FirefoxURL-308046B0AF4A39CB")
        ));
        assert!(!effective_default_browser(true, Some("KryonWebURL"), None));
        assert!(!effective_default_browser(true, None, Some("KryonWebURL")));
        assert!(!effective_default_browser(false, None, None));
    }

    #[test]
    fn parses_exe_path_from_quoted_and_unquoted_open_command() {
        assert_eq!(
            parse_exe_from_open_command(r#""C:\Apps\KryonWeb Portable\KryonWeb.exe" "%1""#),
            Some(r"C:\Apps\KryonWeb Portable\KryonWeb.exe".to_string())
        );
        assert_eq!(
            parse_exe_from_open_command(r#"C:\KryonWeb\KryonWeb.exe "%1""#),
            Some(r"C:\KryonWeb\KryonWeb.exe".to_string())
        );
        assert_eq!(parse_exe_from_open_command(""), None);
        assert_eq!(parse_exe_from_open_command(r#""""#), None);
    }

    #[test]
    fn should_heal_registration_handles_stale_portable_and_preserves_valid_installed() {
        let old = Path::new(r"D:\OldPortable\KryonWeb.exe");
        let cur = Path::new(r"C:\Users\Me\AppData\Local\KryonWeb\KryonWeb.exe");
        let port = Path::new(r"E:\TempPortable\KryonWeb.exe");

        // Already matching and has app key -> no rewrite needed
        assert!(!should_heal_registration(Some(cur), cur, true, true, true));
        // Missing Applications\KryonWeb.exe key -> heal
        assert!(should_heal_registration(Some(cur), cur, true, false, true));
        // Missing or unparseable open command -> heal
        assert!(should_heal_registration(None, cur, false, true, false));
        // Registered exe no longer exists -> heal to current exe
        assert!(should_heal_registration(Some(old), port, false, true, false));
        // Valid installed copy exists, running temporary portable -> preserve installed!
        assert!(!should_heal_registration(Some(cur), port, true, true, false));
        // Running installed copy when registry points to another existing portable -> heal to installed
        assert!(should_heal_registration(Some(old), cur, true, true, true));
    }

    #[test]
    fn shell_assoc_query_reads_current_https_handler() {
        let prog_id = query_protocol_prog_id("https");
        println!("detected https prog_id = {prog_id:?}");
        assert!(prog_id.is_some());
    }
}
