use crate::http::http_request;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const BUILTIN_BOTSEC_ID: &str = "botsec-password-manager";
pub const BUILTIN_BOTSEC_VERSION: &str = "2.0.0";
const BUILTIN_BOTSEC_ZIP: &[u8] =
    include_bytes!("../assets/extensions/botsec-password-manager.zip");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub enabled: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub icon_path: String,
    #[serde(default)]
    pub popup_page: String,
    #[serde(default)]
    pub options_page: String,
    #[serde(default)]
    pub runtime_id: String,
    #[serde(default)]
    pub is_unpacked: bool,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionManifestMeta {
    pub name: String,
    pub version: String,
    pub description: String,
    pub icon_path: String,
    pub popup_page: String,
    pub options_page: String,
}

#[derive(Debug, Default)]
pub struct ExtensionStore {
    pub items: Vec<InstalledExtension>,
}

impl ExtensionStore {
    pub fn load(path: &Path) -> Self {
        let mut items: Vec<InstalledExtension> = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Lengkapi metadata ikon/popup/options/i18n untuk ekstensi lama yang sudah terpasang
        for ext in &mut items {
            refresh_item_metadata(ext);
        }
        Self { items }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(&self.items)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::config::atomic_write(path, json.as_bytes())
    }

    pub fn add_or_replace(&mut self, mut ext: InstalledExtension) {
        if let Some(existing) = self.items.iter_mut().find(|e| e.id == ext.id) {
            if !ext.pinned {
                ext.pinned = existing.pinned;
            }
            if ext.runtime_id.is_empty() && !existing.runtime_id.is_empty() {
                ext.runtime_id = existing.runtime_id.clone();
            }
            if existing.builtin {
                ext.builtin = true;
            }
            *existing = ext;
        } else {
            self.items.push(ext);
        }
    }

    pub fn toggle(&mut self, index: usize) -> Option<bool> {
        let ext = self.items.get_mut(index)?;
        ext.enabled = !ext.enabled;
        Some(ext.enabled)
    }

    pub fn toggle_pin(&mut self, index: usize) -> Option<bool> {
        let ext = self.items.get_mut(index)?;
        ext.pinned = !ext.pinned;
        Some(ext.pinned)
    }

    pub fn reload_metadata(&mut self, index: usize) -> bool {
        let Some(ext) = self.items.get_mut(index) else {
            return false;
        };
        refresh_item_metadata(ext);
        true
    }

    pub fn set_runtime_id_for_path(&mut self, path: &str, runtime_id: &str) -> bool {
        let norm_in = normalize_path_key(path);
        for ext in &mut self.items {
            if normalize_path_key(&ext.path) == norm_in {
                if ext.runtime_id != runtime_id {
                    ext.runtime_id = runtime_id.to_string();
                    return true;
                }
                return false;
            }
        }
        false
    }

    pub fn remove(&mut self, index: usize) -> Option<InstalledExtension> {
        if index < self.items.len() && !self.items[index].builtin {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// Ensures embedded built-in extensions (e.g. BotSec Password Manager) are extracted
    /// under `extensions_dir` and registered as non-removable entries (pinned & enabled by default).
    /// Returns `true` if `extensions.json` should be saved.
    pub fn ensure_builtin_extensions(&mut self, extensions_dir: &Path) -> bool {
        let dest_dir = extensions_dir.join(BUILTIN_BOTSEC_ID);
        let dest_str = dest_dir.to_string_lossy().to_string();
        let dest_norm = normalize_path_key(&dest_str);

        let existing_idx = self.items.iter().position(|e| {
            e.id.eq_ignore_ascii_case(BUILTIN_BOTSEC_ID)
                || e.name.eq_ignore_ascii_case("BotSec Password Manager")
        });

        let needs_extract = match existing_idx {
            None => !dest_dir.join("manifest.json").is_file(),
            Some(idx) => {
                let existing = &self.items[idx];
                !dest_dir.join("manifest.json").is_file()
                    || existing.version != BUILTIN_BOTSEC_VERSION
                    || normalize_path_key(&existing.path) != dest_norm
            }
        };

        let mut extracted = false;
        if needs_extract {
            if dest_dir.exists() {
                let _ = fs::remove_dir_all(&dest_dir);
            }
            if extract_zip_to_dir(BUILTIN_BOTSEC_ZIP, &dest_dir).is_err() {
                return false;
            }
            extracted = true;
        }

        let meta = read_extension_manifest_full(&dest_dir, BUILTIN_BOTSEC_ID);
        if let Some(idx) = existing_idx {
            let ext = &mut self.items[idx];
            let same_path = normalize_path_key(&ext.path) == dest_norm;
            let mut changed = extracted;
            if ext.id != BUILTIN_BOTSEC_ID {
                ext.id = BUILTIN_BOTSEC_ID.to_string();
                changed = true;
            }
            if ext.name != meta.name {
                ext.name = meta.name;
                changed = true;
            }
            if ext.version != meta.version {
                ext.version = meta.version;
                changed = true;
            }
            if ext.description != meta.description {
                ext.description = meta.description;
                changed = true;
            }
            if ext.icon_path != meta.icon_path {
                ext.icon_path = meta.icon_path;
                changed = true;
            }
            if ext.popup_page != meta.popup_page {
                ext.popup_page = meta.popup_page;
                changed = true;
            }
            if ext.options_page != meta.options_page {
                ext.options_page = meta.options_page;
                changed = true;
            }
            if !same_path {
                ext.path = dest_str;
                ext.runtime_id.clear();
                changed = true;
            }
            if ext.is_unpacked {
                ext.is_unpacked = false;
                changed = true;
            }
            if !ext.builtin {
                ext.builtin = true;
                changed = true;
            }
            changed
        } else {
            self.items.insert(
                0,
                InstalledExtension {
                    id: BUILTIN_BOTSEC_ID.to_string(),
                    name: meta.name,
                    version: meta.version,
                    description: meta.description,
                    path: dest_str,
                    enabled: true,
                    pinned: true,
                    icon_path: meta.icon_path,
                    popup_page: meta.popup_page,
                    options_page: meta.options_page,
                    runtime_id: String::new(),
                    is_unpacked: false,
                    builtin: true,
                },
            );
            true
        }
    }
}

pub fn normalize_path_key(path: &str) -> String {
    path.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn refresh_item_metadata(ext: &mut InstalledExtension) {
    let dir = Path::new(&ext.path);
    if !dir.exists() {
        return;
    }
    let meta = read_extension_manifest_full(dir, &ext.id);
    ext.name = meta.name;
    ext.version = meta.version;
    ext.description = meta.description;
    ext.icon_path = meta.icon_path;
    ext.popup_page = meta.popup_page;
    ext.options_page = meta.options_page;
    if ext.runtime_id.is_empty() && is_valid_ext_id(&ext.id) {
        ext.runtime_id = ext.id.to_ascii_lowercase();
    }
}

pub fn extract_extension_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if is_valid_ext_id(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }
    // Chrome Web Store URL: https://chromewebstore.google.com/detail/<slug>/<32-char-id>
    for seg in trimmed.split(['/', '?', '&', '#']) {
        let clean = seg.trim();
        if is_valid_ext_id(clean) {
            return Some(clean.to_ascii_lowercase());
        }
    }
    None
}

fn is_valid_ext_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b.to_ascii_lowercase()))
}

pub fn strip_crx3_header(data: &[u8]) -> Result<&[u8], String> {
    if data.len() < 12 {
        return Err("File is too small to be a valid CRX archive".to_string());
    }
    if &data[0..4] == b"PK\x03\x04" {
        return Ok(data);
    }
    if &data[0..4] != b"Cr24" {
        return Err("Invalid CRX magic bytes (expected Cr24)".to_string());
    }
    let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let zip_start = match version {
        2 => {
            if data.len() < 16 {
                return Err("File is too small to be a valid CRX2 archive".to_string());
            }
            let pubkey_len = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
            let sig_len = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
            16usize
                .checked_add(pubkey_len)
                .and_then(|v| v.checked_add(sig_len))
                .ok_or_else(|| "CRX2 header length overflow".to_string())?
        }
        3 => {
            let header_len = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
            12usize
                .checked_add(header_len)
                .ok_or_else(|| "CRX3 header length overflow".to_string())?
        }
        _ => return Err(format!("Unsupported CRX version {version} (expected CRX2/CRX3)")),
    };
    if zip_start >= data.len() {
        return Err("CRX header extends past end of file".to_string());
    }
    Ok(&data[zip_start..])
}

const MAX_ZIP_ENTRIES: usize = 10_000;
const MAX_ZIP_FILE_BYTES: usize = 64 * 1024 * 1024;
const MAX_ZIP_TOTAL_BYTES: usize = 256 * 1024 * 1024;
const MAX_ZIP_RATIO: usize = 250;
const ZIP_RATIO_CHECK_THRESHOLD: usize = 1024 * 1024;

fn win_long_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if s.len() >= 240 && !s.starts_with(r"\\?\") {
        let normalized = s.replace('/', "\\");
        if normalized.starts_with(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{}", normalized.trim_start_matches('\\')));
        }
        if normalized.as_bytes().get(1) == Some(&b':') {
            return PathBuf::from(format!(r"\\?\{normalized}"));
        }
    }
    path.to_path_buf()
}

/// Pure-Rust ZIP extractor supporting Store (0) and Deflate (8), blocking path traversal and zip bombs.
pub fn extract_zip_to_dir(zip_bytes: &[u8], dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;

    // Locate End of Central Directory (EOCD) record
    let eocd_sig = [0x50u8, 0x4B, 0x05, 0x06];
    let search_start = zip_bytes.len().saturating_sub(65557);
    let eocd_pos = zip_bytes[search_start..]
        .windows(4)
        .rposition(|w| w == eocd_sig)
        .map(|rel| search_start + rel)
        .ok_or_else(|| "ZIP End-of-Central-Directory not found".to_string())?;

    if eocd_pos + 22 > zip_bytes.len() {
        return Err("Truncated ZIP EOCD".to_string());
    }

    let entry_count = u16::from_le_bytes([zip_bytes[eocd_pos + 10], zip_bytes[eocd_pos + 11]]) as usize;
    if entry_count > MAX_ZIP_ENTRIES {
        return Err(format!(
            "ZIP contains too many entries ({entry_count} > {MAX_ZIP_ENTRIES})"
        ));
    }
    let cd_offset = u32::from_le_bytes([
        zip_bytes[eocd_pos + 16],
        zip_bytes[eocd_pos + 17],
        zip_bytes[eocd_pos + 18],
        zip_bytes[eocd_pos + 19],
    ]) as usize;

    let mut total_written: usize = 0;
    let mut pos = cd_offset;
    for _ in 0..entry_count {
        if pos + 46 > zip_bytes.len() || &zip_bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err("Invalid ZIP central directory entry".to_string());
        }
        let method = u16::from_le_bytes([zip_bytes[pos + 10], zip_bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes([
            zip_bytes[pos + 20],
            zip_bytes[pos + 21],
            zip_bytes[pos + 22],
            zip_bytes[pos + 23],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            zip_bytes[pos + 24],
            zip_bytes[pos + 25],
            zip_bytes[pos + 26],
            zip_bytes[pos + 27],
        ]) as usize;
        if uncomp_size > MAX_ZIP_FILE_BYTES {
            return Err(format!(
                "ZIP entry exceeds max file size ({uncomp_size} > {MAX_ZIP_FILE_BYTES})"
            ));
        }
        let name_len = u16::from_le_bytes([zip_bytes[pos + 28], zip_bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([zip_bytes[pos + 30], zip_bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([zip_bytes[pos + 32], zip_bytes[pos + 33]]) as usize;
        let local_off = u32::from_le_bytes([
            zip_bytes[pos + 42],
            zip_bytes[pos + 43],
            zip_bytes[pos + 44],
            zip_bytes[pos + 45],
        ]) as usize;

        if pos + 46 + name_len > zip_bytes.len() {
            return Err("Truncated ZIP entry filename".to_string());
        }
        let raw_name = String::from_utf8_lossy(&zip_bytes[pos + 46..pos + 46 + name_len]).to_string();
        pos += 46 + name_len + extra_len + comment_len;

        // Validate safe relative path (block traversal)
        let normalized = raw_name.replace('\\', "/");
        if normalized.starts_with('/') || normalized.contains(':') {
            return Err(format!("Blocked unsafe ZIP path: {raw_name}"));
        }
        let rel = Path::new(&normalized);
        for comp in rel.components() {
            if matches!(comp, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
                return Err(format!("Blocked path traversal in ZIP: {raw_name}"));
            }
        }

        // Skip Chromium CRX verification metadata folder (_metadata/) because WebView2
        // rejects unpacked extensions containing reserved underscore-prefixed folders.
        let first_seg = normalized.split('/').next().unwrap_or("");
        if first_seg.eq_ignore_ascii_case("_metadata") {
            continue;
        }

        if normalized.ends_with('/') {
            let dir_path = win_long_path(&dest.join(rel));
            fs::create_dir_all(&dir_path).map_err(|e| e.to_string())?;
            continue;
        }

        if local_off + 30 > zip_bytes.len() || &zip_bytes[local_off..local_off + 4] != b"PK\x03\x04" {
            return Err("Invalid ZIP local file header".to_string());
        }
        let l_name_len =
            u16::from_le_bytes([zip_bytes[local_off + 26], zip_bytes[local_off + 27]]) as usize;
        let l_extra_len =
            u16::from_le_bytes([zip_bytes[local_off + 28], zip_bytes[local_off + 29]]) as usize;
        let data_start = local_off + 30 + l_name_len + l_extra_len;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or_else(|| "ZIP entry size overflow".to_string())?;
        if data_end > zip_bytes.len() {
            return Err("Truncated ZIP entry data".to_string());
        }
        let compressed = &zip_bytes[data_start..data_end];
        let remaining = MAX_ZIP_TOTAL_BYTES.saturating_sub(total_written);
        let max_entry_out = MAX_ZIP_FILE_BYTES.min(remaining);
        let payload = match method {
            0 => {
                if compressed.len() > max_entry_out {
                    return Err(format!("ZIP entry {raw_name} exceeds extraction size limit"));
                }
                compressed.to_vec()
            }
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(compressed, max_entry_out)
                .map_err(|e| {
                    format!(
                        "Deflate error or size limit exceeded in {raw_name}: {:?}",
                        e.status
                    )
                })?,
            other => return Err(format!("Unsupported ZIP compression method {other}")),
        };

        if payload.len() > ZIP_RATIO_CHECK_THRESHOLD {
            let denom = comp_size.max(1);
            if payload.len() / denom > MAX_ZIP_RATIO {
                return Err(format!(
                    "Blocked suspicious ZIP compression ratio in {raw_name}"
                ));
            }
        }

        total_written = total_written
            .checked_add(payload.len())
            .ok_or_else(|| "ZIP total extracted size overflow".to_string())?;
        if total_written > MAX_ZIP_TOTAL_BYTES {
            return Err(format!(
                "ZIP total extracted size exceeds limit ({MAX_ZIP_TOTAL_BYTES} bytes)"
            ));
        }

        let out_path = win_long_path(&dest.join(rel));
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&out_path, payload).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[allow(dead_code)]
pub fn download_and_install_crx(
    ext_id: &str,
    extensions_root: &Path,
) -> Result<InstalledExtension, String> {
    let ver = crate::engine::webview2_runtime_version();
    download_and_install_crx_with_ver(ext_id, extensions_root, &ver)
}

pub fn download_and_install_crx_with_ver(
    ext_id: &str,
    extensions_root: &Path,
    browser_ver: &str,
) -> Result<InstalledExtension, String> {
    let ver = if browser_ver.as_bytes().first().is_some_and(|b| b.is_ascii_digit()) {
        browser_ver.trim()
    } else {
        "136.0.0.0"
    };
    let urls = [
        format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x64&os_arch=x86_64&nacl_arch=x86-64&prod=chromecrx&prodchannel=unknown&prodversion={ver}&acceptformat=crx2,crx3&x=id%3D{ext_id}%26installsource%3Dondemand%26uc"
        ),
        format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={ver}&acceptformat=crx2,crx3&x=id%3D{ext_id}%26uc"
        ),
        format!(
            "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&x=id%3D{ext_id}%26installsource%3Dondemand%26uc"
        ),
    ];
    let ua = format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{ver} Safari/537.36"
    );
    let mut last_err = String::from("No CRX download URL responded with a valid package");
    for url in &urls {
        match http_request("GET", url, &[("User-Agent", ua.as_str())], None) {
            Ok((status, data)) if (200..300).contains(&status) && status != 204 => {
                if data.len() >= 12 && (&data[0..4] == b"Cr24" || &data[0..4] == b"PK\x03\x04") {
                    return install_crx_bytes(ext_id, &data, extensions_root);
                }
                last_err = format!("Unexpected response payload ({} bytes, status {status})", data.len());
            }
            Ok((status, _)) => {
                last_err = if status == 204 {
                    "Extension unavailable for this Chromium version (HTTP 204)".to_string()
                } else {
                    format!("HTTP error status {status}")
                };
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(last_err)
}

pub fn install_local_crx(
    crx_path: &Path,
    extensions_root: &Path,
) -> Result<InstalledExtension, String> {
    let data = fs::read(crx_path).map_err(|e| format!("Failed to read CRX file: {e}"))?;
    let stem = crx_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("local-extension")
        .to_ascii_lowercase();
    install_crx_bytes(&stem, &data, extensions_root)
}

fn install_crx_bytes(
    ext_id: &str,
    crx_bytes: &[u8],
    extensions_root: &Path,
) -> Result<InstalledExtension, String> {
    let zip_bytes = strip_crx3_header(crx_bytes)?;
    let target_dir: PathBuf = extensions_root.join(ext_id);
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    extract_zip_to_dir(zip_bytes, &target_dir)?;

    let meta = read_extension_manifest_full(&target_dir, ext_id);
    Ok(InstalledExtension {
        id: ext_id.to_string(),
        name: meta.name,
        version: meta.version,
        description: meta.description,
        path: target_dir.to_string_lossy().to_string(),
        enabled: true,
        pinned: false,
        icon_path: meta.icon_path,
        popup_page: meta.popup_page,
        options_page: meta.options_page,
        runtime_id: if is_valid_ext_id(ext_id) {
            ext_id.to_ascii_lowercase()
        } else {
            String::new()
        },
        is_unpacked: false,
        builtin: false,
    })
}

pub fn read_extension_manifest_full(dir: &Path, fallback_id: &str) -> ExtensionManifestMeta {
    let manifest_path = dir.join("manifest.json");
    let Ok(bytes) = fs::read(manifest_path) else {
        return ExtensionManifestMeta {
            name: fallback_id.to_string(),
            version: "1.0".to_string(),
            description: String::new(),
            icon_path: String::new(),
            popup_page: String::new(),
            options_page: String::new(),
        };
    };
    let text = String::from_utf8_lossy(&bytes);
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return ExtensionManifestMeta {
            name: fallback_id.to_string(),
            version: "1.0".to_string(),
            description: String::new(),
            icon_path: String::new(),
            popup_page: String::new(),
            options_page: String::new(),
        };
    };

    let default_locale = val.get("default_locale").and_then(|v| v.as_str());
    let resolve_i18n = |raw: Option<&str>, fallback: &str| -> String {
        let Some(s) = raw else {
            return fallback.to_string();
        };
        if let Some(key) = s.strip_prefix("__MSG_").and_then(|r| r.strip_suffix("__")) {
            if let Some(localized) = lookup_extension_locale(dir, default_locale, key) {
                return localized;
            }
            return fallback.to_string();
        }
        s.to_string()
    };

    let name = resolve_i18n(val.get("name").and_then(|v| v.as_str()), fallback_id);
    let version = val
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0")
        .to_string();
    let description = resolve_i18n(val.get("description").and_then(|v| v.as_str()), "");

    let icon_rel = pick_manifest_icon_rel(&val);
    let icon_path = icon_rel
        .and_then(|rel| {
            let clean = rel.replace('/', "\\");
            let trimmed = clean.trim_start_matches('\\');
            if trimmed.is_empty() || trimmed.contains("..") {
                return None;
            }
            let full = dir.join(trimmed);
            full.exists().then(|| full.to_string_lossy().to_string())
        })
        .unwrap_or_default();

    let clean_page = |s: &str| -> String { s.trim().trim_start_matches(['/', '\\']).to_string() };

    let popup_page = val
        .get("action")
        .and_then(|a| a.get("default_popup"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            val.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|v| v.as_str())
        })
        .map(clean_page)
        .unwrap_or_default();

    let options_page = val
        .get("options_ui")
        .and_then(|o| o.get("page"))
        .and_then(|v| v.as_str())
        .or_else(|| val.get("options_page").and_then(|v| v.as_str()))
        .map(clean_page)
        .unwrap_or_default();

    ExtensionManifestMeta {
        name,
        version,
        description,
        icon_path,
        popup_page,
        options_page,
    }
}

fn pick_manifest_icon_rel(val: &serde_json::Value) -> Option<String> {
    if let Some(rel) = pick_icon_from_value(val.get("icons")) {
        return Some(rel);
    }
    for key in ["action", "browser_action", "page_action"] {
        if let Some(rel) = pick_icon_from_value(val.get(key).and_then(|o| o.get("default_icon"))) {
            return Some(rel);
        }
    }
    None
}

fn pick_icon_from_value(v: Option<&serde_json::Value>) -> Option<String> {
    let v = v?;
    if let Some(s) = v.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    let map = v.as_object()?;
    for pref in ["128", "96", "64", "48", "32"] {
        if let Some(s) = map.get(pref).and_then(|x| x.as_str()) {
            let t = s.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    let mut best: Option<(u32, String)> = None;
    for (k, val) in map {
        if let Some(s) = val.as_str() {
            let sz = k.parse::<u32>().unwrap_or(0);
            if best.as_ref().map(|(b, _)| sz >= *b).unwrap_or(true) && !s.trim().is_empty() {
                best = Some((sz, s.trim().to_string()));
            }
        }
    }
    best.map(|(_, s)| s)
}

fn lookup_extension_locale(dir: &Path, default_locale: Option<&str>, key: &str) -> Option<String> {
    let mut candidates = Vec::new();
    if let Some(loc) = default_locale {
        if !loc.trim().is_empty() {
            candidates.push(loc.trim().to_string());
        }
    }
    for fb in ["en", "en_US", "en-US"] {
        if !candidates.iter().any(|c| c.eq_ignore_ascii_case(fb)) {
            candidates.push(fb.to_string());
        }
    }
    let key_lower = key.to_ascii_lowercase();
    for loc in candidates {
        let msg_path = dir.join("_locales").join(&loc).join("messages.json");
        let Ok(bytes) = fs::read(&msg_path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&String::from_utf8_lossy(&bytes)) else {
            continue;
        };
        let Some(obj) = val.as_object() else {
            continue;
        };
        if let Some(msg) = obj
            .get(key)
            .or_else(|| obj.iter().find(|(k, _)| k.to_ascii_lowercase() == key_lower).map(|(_, v)| v))
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            if !msg.trim().is_empty() {
                return Some(msg.to_string());
            }
        }
    }
    None
}

#[allow(dead_code)]
pub fn read_extension_manifest(dir: &Path, fallback_id: &str) -> (String, String, String) {
    let meta = read_extension_manifest_full(dir, fallback_id);
    (meta.name, meta.version, meta.description)
}

pub struct CuratedExtension {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

pub const CURATED_EXTENSIONS: &[CuratedExtension] = &[
    CuratedExtension {
        id: "ddkjiahejlhfcafbddmgiahcphecmpfh",
        name: "uBlock Origin Lite",
        category: "Privacy",
        description: "Fast MV3 content blocker for ads, trackers, and annoyances.",
    },
    CuratedExtension {
        id: "nngceckbapebfimnlniiiahkandclblb",
        name: "Bitwarden",
        category: "Security",
        description: "Open-source encrypted password manager and autofill vault.",
    },
    CuratedExtension {
        id: "eimadpbcbfnmbkopoojfekhnkhdbieeh",
        name: "Dark Reader",
        category: "Appearance",
        description: "Automatic dark mode for every website with contrast controls.",
    },
    CuratedExtension {
        id: "mnjggcdmjocbbbhaepdhchncahnbgone",
        name: "SponsorBlock",
        category: "Video",
        description: "Skip sponsored segments, intros, and outros on YouTube.",
    },
    CuratedExtension {
        id: "gebbhagfogifgggkldgodflihgfeippi",
        name: "Return YouTube Dislike",
        category: "Video",
        description: "Restore dislike counts on YouTube video pages.",
    },
    CuratedExtension {
        id: "pkehgijcmpdhfbdbbnkijodmdjhbjlgp",
        name: "Privacy Badger",
        category: "Privacy",
        description: "Automatically blocks invisible third-party trackers.",
    },
    CuratedExtension {
        id: "ldpochfccmkkmhdbclfhpagapcfdljkj",
        name: "Decentraleyes",
        category: "Privacy",
        description: "Serves common CDN libraries locally to limit tracking.",
    },
    CuratedExtension {
        id: "lckanjgmijmafbedllaakclkaicjfmnk",
        name: "ClearURLs",
        category: "Privacy",
        description: "Removes tracking parameters from links automatically.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_extension_ids_from_urls_and_raw() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        assert_eq!(extract_extension_id(id).as_deref(), Some(id));
        let url = "https://chromewebstore.google.com/detail/ublock-origin/cjpalhdlnbpafiamejdnhcphjbkeiagm?hl=en";
        assert_eq!(extract_extension_id(url).as_deref(), Some(id));
        assert_eq!(extract_extension_id("not-an-id"), None);
    }

    #[test]
    fn strips_crx3_header_and_rejects_bad_magic() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"Cr24");
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(b"HDR!");
        buf.extend_from_slice(b"PK\x03\x04ZIPDATA");
        let zip = strip_crx3_header(&buf).expect("valid crx3");
        assert!(zip.starts_with(b"PK\x03\x04"));
        assert!(strip_crx3_header(b"BAD!1234567890").is_err());
    }

    #[test]
    fn strips_crx2_header() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"Cr24");
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(b"KEY");
        buf.extend_from_slice(b"SG");
        buf.extend_from_slice(b"PK\x03\x04CRX2ZIP");
        let zip = strip_crx3_header(&buf).expect("valid crx2");
        assert_eq!(zip, b"PK\x03\x04CRX2ZIP");
    }

    #[test]
    fn reads_full_manifest_with_icons_popup_options_and_i18n() {
        let tmp = std::env::temp_dir().join("kryonweb_ext_meta_test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("icons")).expect("icons dir");
        fs::create_dir_all(tmp.join("_locales").join("en")).expect("locales dir");
        fs::write(tmp.join("icons").join("icon128.png"), b"PNG").expect("icon file");
        fs::write(
            tmp.join("_locales").join("en").join("messages.json"),
            r#"{"extName":{"message":"Vault Shield"},"extDesc":{"message":"Secure manager"}}"#,
        )
        .expect("messages");
        fs::write(
            tmp.join("manifest.json"),
            r#"{
                "manifest_version": 3,
                "default_locale": "en",
                "name": "__MSG_extName__",
                "description": "__MSG_extDesc__",
                "version": "2.1.0",
                "icons": { "48": "icons/missing.png", "128": "/icons/icon128.png" },
                "action": { "default_popup": "/popup.html" },
                "options_ui": { "page": "options.html" }
            }"#,
        )
        .expect("manifest");

        let meta = read_extension_manifest_full(&tmp, "fallback");
        assert_eq!(meta.name, "Vault Shield");
        assert_eq!(meta.description, "Secure manager");
        assert_eq!(meta.version, "2.1.0");
        assert!(meta.icon_path.ends_with("icon128.png"));
        assert_eq!(meta.popup_page, "popup.html");
        assert_eq!(meta.options_page, "options.html");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn extract_zip_rejects_excessive_entries_and_oversized_entry() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_zip_limit_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        // Build minimal EOCD claiming 12000 entries (> MAX_ZIP_ENTRIES)
        let mut bad_count = vec![0u8; 22];
        bad_count[0..4].copy_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
        bad_count[10..12].copy_from_slice(&(12_000u16).to_le_bytes());
        let err = extract_zip_to_dir(&bad_count, &tmp).unwrap_err();
        assert!(err.contains("too many entries"), "unexpected err: {err}");

        // Build ZIP with 1 central directory entry claiming uncomp_size > MAX_ZIP_FILE_BYTES
        let mut bad_size = Vec::new();
        // Central directory header (46 bytes) + 1 byte name "a"
        let mut cd = vec![0u8; 46];
        cd[0..4].copy_from_slice(b"PK\x01\x02");
        cd[24..28].copy_from_slice(&((MAX_ZIP_FILE_BYTES as u32) + 1).to_le_bytes());
        cd[28..30].copy_from_slice(&1u16.to_le_bytes());
        bad_size.extend_from_slice(&cd);
        bad_size.push(b'a');
        let mut eocd = vec![0u8; 22];
        eocd[0..4].copy_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
        eocd[10..12].copy_from_slice(&1u16.to_le_bytes());
        eocd[16..20].copy_from_slice(&0u32.to_le_bytes());
        bad_size.extend_from_slice(&eocd);

        let err2 = extract_zip_to_dir(&bad_size, &tmp).unwrap_err();
        assert!(err2.contains("exceeds max file size"), "unexpected err2: {err2}");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn seeds_builtin_botsec_extension_pinned_and_blocks_removal() {
        let tmp = std::env::temp_dir().join(format!(
            "kryonweb_builtin_ext_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let mut store = ExtensionStore::default();
        assert!(store.ensure_builtin_extensions(&tmp));
        assert_eq!(store.items.len(), 1);
        let ext = &store.items[0];
        assert_eq!(ext.id, BUILTIN_BOTSEC_ID);
        assert_eq!(ext.version, BUILTIN_BOTSEC_VERSION);
        assert!(ext.enabled);
        assert!(ext.pinned);
        assert!(ext.builtin);
        assert!(!ext.is_unpacked);
        assert_eq!(ext.popup_page, "popup.html");
        assert_eq!(ext.options_page, "settings.html");
        assert!(!ext.icon_path.is_empty());
        assert!(tmp.join(BUILTIN_BOTSEC_ID).join("manifest.json").is_file());
        assert!(tmp.join(BUILTIN_BOTSEC_ID).join("icons").join("icon128.png").is_file());

        // Built-in extension cannot be removed
        assert!(store.remove(0).is_none());
        assert_eq!(store.items.len(), 1);

        // User toggles (enable/disable, pin/unpin) persist across re-seeding
        assert_eq!(store.toggle(0), Some(false));
        assert_eq!(store.toggle_pin(0), Some(false));
        assert!(!store.ensure_builtin_extensions(&tmp));
        assert!(!store.items[0].enabled);
        assert!(!store.items[0].pinned);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn curated_extensions_have_valid_cws_ids() {
        assert_eq!(CURATED_EXTENSIONS.len(), 8);
        for item in CURATED_EXTENSIONS {
            assert!(is_valid_ext_id(item.id), "invalid CWS ID: {}", item.id);
            assert!(!item.name.is_empty());
            assert!(!item.category.is_empty());
            assert!(!item.description.is_empty());
        }
    }
}
