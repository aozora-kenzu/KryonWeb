use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellExecuteW, ShellLink,
    KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const APP_BYTES: &[u8] = include_bytes!("../../dist/win-x64/KryonWeb.exe");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KryonWeb";
const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
const CLIENT_ROOT_KEY: &str = r"Software\Clients\StartMenuInternet\KryonWeb";
const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\KryonWeb\Capabilities";
const CLASSES_HTML_KEY: &str = r"Software\Classes\KryonWebHTML";
const CLASSES_URL_KEY: &str = r"Software\Classes\KryonWebURL";
const CLASSES_APP_KEY: &str = r"Software\Classes\Applications\KryonWeb.exe";
const FILE_ASSOCIATIONS: &[&str] = &[".htm", ".html", ".shtml", ".xht", ".xhtml", ".svg", ".webp"];
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkStep {
    PreparingFolder,
    WritingBinary,
    CreatingShortcuts,
    RegisteringSystem,
    RemovingFiles,
    RemovingShortcuts,
    CleaningRegistry,
    Finished,
}

#[derive(Debug, Clone)]
pub struct InstallOutcome {
    pub exe_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct UninstallOutcome {
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub data_preserved: bool,
    pub needs_deferred_cleanup: bool,
}

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        let ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        Self(ok)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("KryonWeb")
}

pub fn data_dir() -> PathBuf {
    install_dir().join("data")
}

pub fn start_menu_shortcut() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join(r"Microsoft\Windows\Start Menu\Programs")
            .join("KryonWeb.lnk"),
    )
}

pub fn start_menu_webapps_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join(r"Microsoft\Windows\Start Menu\Programs")
            .join("KryonWeb Apps"),
    )
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    if let Some(known) = known_desktop_dir() {
        return Some(known.join("KryonWeb.lnk"));
    }
    let profile = std::env::var_os("USERPROFILE")?;
    Some(PathBuf::from(profile).join("Desktop").join("KryonWeb.lnk"))
}

fn known_desktop_dir() -> Option<PathBuf> {
    unsafe {
        let pwstr = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let s = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        s.filter(|p| !p.trim().is_empty()).map(PathBuf::from)
    }
}

fn atomic_write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(data)?;
        f.flush()?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    let src_w = HSTRING::from(tmp.as_os_str());
    let dst_w = HSTRING::from(path.as_os_str());
    let res = unsafe {
        MoveFileExW(
            &src_w,
            &dst_w,
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if let Err(win_err) = res {
        let _ = fs::remove_file(&tmp);
        return Err(std::io::Error::from_raw_os_error(win_err.code().0));
    }
    Ok(())
}

/// Read-only check apakah KryonWeb sudah terpasang di `%LOCALAPPDATA%\KryonWeb`.
#[allow(dead_code)]
pub fn installed_version() -> Option<String> {
    let exe = install_dir().join("KryonWeb.exe");
    if !exe.exists() {
        return None;
    }
    reg_read_sz(UNINSTALL_KEY, "DisplayVersion").or_else(|| Some(APP_VERSION.to_string()))
}

pub fn install(
    create_desktop: bool,
    create_start_menu: bool,
    mut on_progress: impl FnMut(f32, WorkStep),
) -> Result<InstallOutcome, String> {
    let _com = ComGuard::init();
    let dir = install_dir();

    on_progress(0.15, WorkStep::PreparingFolder);
    fs::create_dir_all(&dir).map_err(|err| format!("Failed to create install folder:\n{err}"))?;

    on_progress(0.45, WorkStep::WritingBinary);
    let exe_path = dir.join("KryonWeb.exe");
    atomic_write_file(&exe_path, APP_BYTES).map_err(|err| {
        format!("Failed to write KryonWeb.exe (is KryonWeb currently running?):\n{err}")
    })?;
    atomic_write_file(&dir.join("installed.flag"), b"installed")
        .map_err(|err| format!("Failed to write installed.flag:\n{err}"))?;

    let uninstall_path = dir.join("KryonWeb-Uninstall.exe");
    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstall_path {
            if let Ok(self_bytes) = fs::read(&self_exe) {
                let _ = atomic_write_file(&uninstall_path, &self_bytes);
            }
        }
    }

    on_progress(0.75, WorkStep::CreatingShortcuts);
    if create_start_menu {
        if let Some(sm) = start_menu_shortcut() {
            create_shortcut(&sm, &exe_path, &dir)
                .map_err(|err| format!("Failed to create Start Menu shortcut:\n{err}"))?;
        }
    }
    if create_desktop {
        if let Some(dt) = desktop_shortcut() {
            create_shortcut(&dt, &exe_path, &dir)
                .map_err(|err| format!("Failed to create Desktop shortcut:\n{err}"))?;
        }
    }

    on_progress(0.92, WorkStep::RegisteringSystem);
    write_uninstall_registry(&dir, &exe_path, &uninstall_path);
    register_default_browser_registry(&exe_path);

    on_progress(1.0, WorkStep::Finished);
    Ok(InstallOutcome { exe_path })
}

pub fn uninstall(mut on_progress: impl FnMut(f32, WorkStep)) -> Result<UninstallOutcome, String> {
    let dir = install_dir();

    on_progress(0.25, WorkStep::RemovingFiles);
    let needs_deferred_cleanup = remove_installed_files_in(&dir)?;

    on_progress(0.60, WorkStep::RemovingShortcuts);
    if let Some(sm) = start_menu_shortcut() {
        let _ = fs::remove_file(sm);
    }
    if let Some(dt) = desktop_shortcut() {
        let _ = fs::remove_file(dt);
    }
    if let Some(webapps_dir) = start_menu_webapps_dir() {
        if webapps_dir.exists() {
            let _ = fs::remove_dir_all(webapps_dir);
        }
    }

    on_progress(0.88, WorkStep::CleaningRegistry);
    unsafe {
        let key_w = HSTRING::from(UNINSTALL_KEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()));
    }
    unregister_default_browser_registry();

    let ddir = dir.join("data");
    let data_preserved = ddir.exists();
    on_progress(1.0, WorkStep::Finished);
    Ok(UninstallOutcome {
        install_dir: dir,
        data_dir: ddir,
        data_preserved,
        needs_deferred_cleanup,
    })
}

pub fn launch_installed_app(exe_path: &Path) {
    let wide = HSTRING::from(exe_path.as_os_str());
    unsafe {
        ShellExecuteW(None, w!("open"), &wide, None, None, SW_SHOW);
    }
}

/// Menghapus file instalasi di `dir`.
/// Mengembalikan `Ok(true)` jika `KryonWeb-Uninstall.exe` masih terkunci (perlu self-delete tertunda),
/// atau `Ok(false)` jika semua file biner sudah terhapus dan direktori kosong telah dibersihkan.
pub fn remove_installed_files_in(dir: &Path) -> Result<bool, String> {
    let exe_path = dir.join("KryonWeb.exe");
    if exe_path.exists() {
        fs::remove_file(&exe_path).map_err(|err| {
            format!(
                "Failed to remove KryonWeb.exe (please close KryonWeb and try again):\n{err}"
            )
        })?;
    }

    let flag_path = dir.join("installed.flag");
    if flag_path.exists() {
        fs::remove_file(&flag_path)
            .map_err(|err| format!("Failed to remove installed.flag:\n{err}"))?;
    }

    let uninstaller_path = dir.join("KryonWeb-Uninstall.exe");
    if uninstaller_path.exists() && fs::remove_file(&uninstaller_path).is_err() {
        return Ok(true);
    }

    // Hapus direktori instalasi secara non-rekursif (hanya berhasil jika benar-benar kosong; folder `data/` tetap aman).
    let _ = fs::remove_dir(dir);
    Ok(false)
}

pub fn build_self_cleanup_script(uninstaller: &Path, dir: &Path, current_pid: u32) -> String {
    let u = uninstaller.to_string_lossy().replace('\'', "''");
    let d = dir.to_string_lossy().replace('\'', "''");
    format!(
        "$p={current_pid}; \
         for($i=0;$i -lt 40;$i++){{ if(-not (Get-Process -Id $p -ErrorAction SilentlyContinue)){{ break }}; Start-Sleep -Milliseconds 250 }}; \
         $u='{u}'; $d='{d}'; \
         for($i=0;$i -lt 20;$i++){{ if(-not (Test-Path -LiteralPath $u)){{ break }}; Remove-Item -LiteralPath $u -Force -ErrorAction SilentlyContinue; if(-not (Test-Path -LiteralPath $u)){{ break }}; Start-Sleep -Milliseconds 250 }}; \
         if(Test-Path -LiteralPath $d){{ try {{ [System.IO.Directory]::Delete($d, $false) }} catch {{}} }}"
    )
}

pub fn schedule_self_cleanup(uninstaller: &Path, dir: &Path, current_pid: u32) -> Result<(), String> {
    let script = build_self_cleanup_script(uninstaller, dir, current_pid);
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn create_shortcut(lnk_path: &Path, target: &Path, work_dir: &Path) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(work_dir.as_os_str()))?;
        link.SetDescription(w!("KryonWeb — Fast & Secure Web Browser"))?;
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
        let persist: IPersistFile = link.cast()?;
        persist.Save(&HSTRING::from(lnk_path.as_os_str()), true)?;
        Ok(())
    }
}

fn write_uninstall_registry(dir: &Path, exe: &Path, uninstaller: &Path) {
    unsafe {
        let mut hkey = HKEY::default();
        let sub = HSTRING::from(UNINSTALL_KEY);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return;
        }

        let set_sz = |name: PCWSTR, val: &str| {
            let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let _ = RegSetValueExW(hkey, name, Some(0), REG_SZ, Some(bytes));
        };

        set_sz(w!("DisplayName"), "KryonWeb");
        set_sz(w!("DisplayVersion"), APP_VERSION);
        set_sz(w!("Publisher"), "Aozora Kenzu / AKZ Team");
        set_sz(w!("URLInfoAbout"), env!("CARGO_PKG_REPOSITORY"));
        set_sz(
            w!("URLUpdateInfo"),
            &format!("{}/releases", env!("CARGO_PKG_REPOSITORY")),
        );
        set_sz(w!("HelpLink"), env!("CARGO_PKG_HOMEPAGE"));
        set_sz(w!("DisplayIcon"), &exe.to_string_lossy());
        set_sz(w!("InstallLocation"), &dir.to_string_lossy());
        set_sz(
            w!("UninstallString"),
            &format!("\"{}\" --uninstall", uninstaller.to_string_lossy()),
        );

        let no_modify: u32 = 1;
        let _ = RegSetValueExW(
            hkey,
            w!("NoModify"),
            Some(0),
            REG_DWORD,
            Some(&no_modify.to_le_bytes()),
        );
        let _ = RegSetValueExW(
            hkey,
            w!("NoRepair"),
            Some(0),
            REG_DWORD,
            Some(&no_modify.to_le_bytes()),
        );
        let _ = RegCloseKey(hkey);
    }
}

fn reg_set_sz(subkey: &str, name: Option<&str>, value: &str) {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub_w,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return;
        }
        let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
        let name_h = name.map(HSTRING::from);
        let name_ptr = match name_h {
            Some(ref h) => PCWSTR(h.as_ptr()),
            None => PCWSTR::null(),
        };
        let _ = RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn reg_set_dword(subkey: &str, name: &str, value: u32) {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &sub_w,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return;
        }
        let name_h = HSTRING::from(name);
        let bytes = value.to_le_bytes();
        let _ = RegSetValueExW(hkey, &name_h, Some(0), REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn reg_read_sz(subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let mut hkey = HKEY::default();
        let sub_w = HSTRING::from(subkey);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub_w, Some(0), KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let name_w = HSTRING::from(name);
        let mut ty = REG_VALUE_TYPE::default();
        let mut size: u32 = 0;
        let q1 = RegQueryValueExW(hkey, &name_w, None, Some(&mut ty), None, Some(&mut size));
        if q1.is_err() || size < 2 || ty != REG_SZ {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let q2 = RegQueryValueExW(
            hkey,
            &name_w,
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

fn register_default_browser_registry(exe: &Path) {
    let exe_str = exe.to_string_lossy();
    let open_cmd = format!("\"{exe_str}\" \"%1\"");
    let launch_cmd = format!("\"{exe_str}\"");
    let icon_loc = format!("\"{exe_str}\",0");

    reg_set_sz(CLASSES_HTML_KEY, None, "KryonWeb HTML Document");
    reg_set_sz(&format!(r"{CLASSES_HTML_KEY}\DefaultIcon"), None, &icon_loc);
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationName"),
        "KryonWeb",
    );
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    );
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\Application"),
        Some("ApplicationIcon"),
        &icon_loc,
    );
    reg_set_sz(
        &format!(r"{CLASSES_HTML_KEY}\shell\open\command"),
        None,
        &open_cmd,
    );

    reg_set_sz(CLASSES_URL_KEY, None, "KryonWeb URL");
    reg_set_sz(CLASSES_URL_KEY, Some("URL Protocol"), "");
    reg_set_sz(&format!(r"{CLASSES_URL_KEY}\DefaultIcon"), None, &icon_loc);
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationName"),
        "KryonWeb",
    );
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    );
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\Application"),
        Some("ApplicationIcon"),
        &icon_loc,
    );
    reg_set_sz(
        &format!(r"{CLASSES_URL_KEY}\shell\open\command"),
        None,
        &open_cmd,
    );

    reg_set_sz(CLIENT_ROOT_KEY, None, "KryonWeb");
    reg_set_sz(&format!(r"{CLIENT_ROOT_KEY}\DefaultIcon"), None, &icon_loc);
    reg_set_sz(
        &format!(r"{CLIENT_ROOT_KEY}\shell\open\command"),
        None,
        &launch_cmd,
    );

    let install_info_key = format!(r"{CLIENT_ROOT_KEY}\InstallInfo");
    reg_set_sz(&install_info_key, Some("ReinstallCommand"), &launch_cmd);
    reg_set_sz(&install_info_key, Some("ShowIconsCommand"), &launch_cmd);
    reg_set_sz(&install_info_key, Some("HideIconsCommand"), &launch_cmd);
    reg_set_dword(&install_info_key, "IconsVisible", 1);

    reg_set_sz(CAPABILITIES_KEY, Some("ApplicationName"), "KryonWeb");
    reg_set_sz(
        CAPABILITIES_KEY,
        Some("ApplicationDescription"),
        "KryonWeb — Fast & Secure Web Browser",
    );
    reg_set_sz(CAPABILITIES_KEY, Some("ApplicationIcon"), &icon_loc);
    reg_set_sz(
        &format!(r"{CAPABILITIES_KEY}\StartMenu"),
        Some("StartMenuInternet"),
        "KryonWeb",
    );

    let url_key = format!(r"{CAPABILITIES_KEY}\URLAssociations");
    for proto in ["http", "https"] {
        reg_set_sz(&url_key, Some(proto), "KryonWebURL");
    }
    let file_key = format!(r"{CAPABILITIES_KEY}\FileAssociations");
    for ext in FILE_ASSOCIATIONS {
        reg_set_sz(&file_key, Some(ext), "KryonWebHTML");
    }

    reg_set_sz(CLASSES_APP_KEY, Some("FriendlyAppName"), "KryonWeb");
    reg_set_sz(&format!(r"{CLASSES_APP_KEY}\DefaultIcon"), None, &icon_loc);
    reg_set_sz(
        &format!(r"{CLASSES_APP_KEY}\shell\open\command"),
        None,
        &open_cmd,
    );
    let supported_types_key = format!(r"{CLASSES_APP_KEY}\SupportedTypes");
    for ext in FILE_ASSOCIATIONS {
        reg_set_sz(&supported_types_key, Some(ext), "");
        let open_with_key = format!(r"Software\Classes\{ext}\OpenWithProgids");
        reg_set_sz(&open_with_key, Some("KryonWebHTML"), "");
    }

    reg_set_sz(REGISTERED_APPS_KEY, Some("KryonWeb"), CAPABILITIES_KEY);

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

fn unregister_default_browser_registry() {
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
            let _ = RegDeleteValueW(hkey, w!("KryonWeb"));
            let _ = RegCloseKey(hkey);
        }
        for tree in [
            CLIENT_ROOT_KEY,
            CLASSES_HTML_KEY,
            CLASSES_URL_KEY,
            CLASSES_APP_KEY,
        ] {
            let tree_w = HSTRING::from(tree);
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(tree_w.as_ptr()));
        }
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
                let _ = RegDeleteValueW(ow_hkey, w!("KryonWebHTML"));
                let _ = RegCloseKey(ow_hkey);
            }
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_all_install_files_and_empty_dir() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_uninstall_empty_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("KryonWeb.exe"), b"exe").unwrap();
        fs::write(dir.join("installed.flag"), b"installed").unwrap();
        fs::write(dir.join("KryonWeb-Uninstall.exe"), b"uninst").unwrap();

        let deferred = remove_installed_files_in(&dir).expect("uninstall should succeed");
        assert!(!deferred);
        assert!(!dir.exists());
    }

    #[test]
    fn removes_binaries_but_preserves_user_data_folder() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_uninstall_keep_data_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(dir.join("KryonWeb.exe"), b"exe").unwrap();
        fs::write(dir.join("installed.flag"), b"installed").unwrap();
        fs::write(dir.join("KryonWeb-Uninstall.exe"), b"uninst").unwrap();
        fs::write(dir.join("data").join("bookmarks.json"), b"[]").unwrap();

        let deferred = remove_installed_files_in(&dir).expect("uninstall should succeed");
        assert!(!deferred);
        assert!(!dir.join("KryonWeb.exe").exists());
        assert!(!dir.join("installed.flag").exists());
        assert!(!dir.join("KryonWeb-Uninstall.exe").exists());
        assert!(dir.join("data").join("bookmarks.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn self_cleanup_script_escapes_quotes_and_uses_non_recursive_delete() {
        let uninst = Path::new(r"C:\Users\O'Connor\AppData\Local\KryonWeb\KryonWeb-Uninstall.exe");
        let dir = Path::new(r"C:\Users\O'Connor\AppData\Local\KryonWeb");
        let script = build_self_cleanup_script(uninst, dir, 4242);
        assert!(script.contains("$p=4242;"));
        assert!(script.contains("O''Connor"));
        assert!(script.contains("[System.IO.Directory]::Delete($d, $false)"));
    }
}
