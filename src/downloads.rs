use crate::tab::now_epoch;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DownloadState {
    InProgress,
    Paused,
    Completed,
    Interrupted,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: u64,
    pub filename: String,
    pub path: String,
    pub url: String,
    pub received_bytes: i64,
    pub total_bytes: i64,
    pub state: DownloadState,
    pub started_at: u64,
    #[serde(skip)]
    pub speed_bps: f64,
    #[serde(skip)]
    pub last_sample_bytes: i64,
    #[serde(skip)]
    pub last_sample_ms: u64,
    #[serde(skip)]
    pub segments: Vec<(u64, u64, u64)>,
    #[serde(skip)]
    pub show_details: bool,
}

impl DownloadItem {
    pub fn progress_fraction(&self) -> f32 {
        if self.state == DownloadState::Completed {
            return 1.0;
        }
        if self.total_bytes > 0 {
            (self.received_bytes.max(0) as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn eta_seconds(&self) -> Option<u64> {
        if self.state != DownloadState::InProgress || self.total_bytes <= self.received_bytes || self.speed_bps < 1.0 {
            return None;
        }
        let rem = (self.total_bytes - self.received_bytes).max(0) as f64;
        Some((rem / self.speed_bps).ceil() as u64)
    }

    pub fn status_label(&self) -> String {
        match self.state {
            DownloadState::InProgress => {
                let mut s = if self.total_bytes > 0 {
                    format!(
                        "{} / {} ({:.0}%)",
                        format_bytes(self.received_bytes),
                        format_bytes(self.total_bytes),
                        self.progress_fraction() * 100.0
                    )
                } else {
                    format!("{}...", format_bytes(self.received_bytes))
                };
                if self.speed_bps >= 1.0 {
                    s.push_str(" • ");
                    s.push_str(&format_speed(self.speed_bps));
                }
                if let Some(eta) = self.eta_seconds() {
                    s.push_str(" • ");
                    s.push_str(&format_eta(eta));
                    s.push_str(" left");
                }
                s
            }
            DownloadState::Paused => {
                if self.total_bytes > 0 {
                    format!(
                        "Paused • {} / {} ({:.0}%)",
                        format_bytes(self.received_bytes),
                        format_bytes(self.total_bytes),
                        self.progress_fraction() * 100.0
                    )
                } else {
                    format!("Paused • {}", format_bytes(self.received_bytes))
                }
            }
            DownloadState::Completed => format!("Done • {}", format_bytes(self.received_bytes.max(self.total_bytes))),
            DownloadState::Interrupted => "Interrupted".to_string(),
            DownloadState::Canceled => "Canceled".to_string(),
        }
    }
}

pub fn now_millis_epoch() -> u64 {
    now_millis()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ToolbarDownloadSummary {
    pub active_count: usize,
    pub paused_count: usize,
    pub progress: f32,
    pub has_total: bool,
    pub total_speed_bps: f64,
}

impl ToolbarDownloadSummary {
    pub fn total_count(&self) -> usize {
        self.active_count + self.paused_count
    }

    pub fn pill_text(&self) -> Option<String> {
        if self.total_count() == 0 {
            return None;
        }
        let pct = if self.has_total {
            Some(format!("{:.0}%", (self.progress.clamp(0.0, 1.0) * 100.0).round()))
        } else {
            None
        };
        let spd = if self.active_count > 0 && self.total_speed_bps >= 1.0 {
            Some(format_speed_compact(self.total_speed_bps))
        } else {
            None
        };
        match (pct, spd) {
            (Some(p), Some(s)) => Some(format!("{p} · {s}")),
            (Some(p), None) => Some(p),
            (None, Some(s)) => Some(s),
            (None, None) => None,
        }
    }

    /// 0 = icon-only, 1 = compact pill (% or speed), 2 = wide pill (% · speed)
    pub fn pill_mode(&self) -> u8 {
        if self.total_count() == 0 {
            return 0;
        }
        let has_spd = self.active_count > 0 && self.total_speed_bps >= 1.0;
        match (self.has_total, has_spd) {
            (true, true) => 2,
            (true, false) | (false, true) => 1,
            (false, false) => 0,
        }
    }
}

#[derive(Debug, Default)]
pub struct DownloadStore {
    pub items: Vec<DownloadItem>,
}

impl DownloadStore {
    pub fn load(path: &Path) -> Self {
        let mut items: Vec<DownloadItem> = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Any download that was in-progress when app exited is now interrupted
        for it in &mut items {
            if matches!(it.state, DownloadState::InProgress | DownloadState::Paused) {
                it.state = DownloadState::Interrupted;
            }
            it.speed_bps = 0.0;
        }
        Self { items }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(&self.items)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::config::atomic_write(path, json.as_bytes())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_or_update(
        &mut self,
        id: u64,
        filename: String,
        path: String,
        url: String,
        received_bytes: i64,
        total_bytes: i64,
        state: DownloadState,
    ) {
        let now_ms = now_millis();
        if let Some(existing) = self.items.iter_mut().find(|d| d.id == id) {
            if !filename.is_empty() {
                existing.filename = filename;
            }
            if !path.is_empty() {
                existing.path = path;
            }
            if !url.is_empty() {
                existing.url = url;
            }
            if state == DownloadState::InProgress {
                let dt_ms = now_ms.saturating_sub(existing.last_sample_ms);
                if existing.last_sample_ms > 0 && dt_ms >= 250 {
                    let delta = (received_bytes - existing.last_sample_bytes).max(0) as f64;
                    let instant_bps = delta * 1000.0 / dt_ms as f64;
                    existing.speed_bps = if existing.speed_bps < 1.0 {
                        instant_bps
                    } else {
                        existing.speed_bps * 0.65 + instant_bps * 0.35
                    };
                    existing.last_sample_bytes = received_bytes;
                    existing.last_sample_ms = now_ms;
                } else if existing.last_sample_ms == 0 {
                    existing.last_sample_bytes = received_bytes;
                    existing.last_sample_ms = now_ms;
                }
            } else {
                existing.speed_bps = 0.0;
                existing.last_sample_bytes = received_bytes;
                existing.last_sample_ms = now_ms;
            }
            existing.received_bytes = received_bytes;
            if total_bytes > 0 {
                existing.total_bytes = total_bytes;
            }
            existing.state = state;
        } else {
            self.items.insert(
                0,
                DownloadItem {
                    id,
                    filename,
                    path,
                    url,
                    received_bytes,
                    total_bytes,
                    state,
                    started_at: now_epoch(),
                    speed_bps: 0.0,
                    last_sample_bytes: received_bytes,
                    last_sample_ms: now_ms,
                    segments: Vec::new(),
                    show_details: false,
                },
            );
        }
    }

    pub fn remove(&mut self, id: u64) -> Option<DownloadItem> {
        let pos = self.items.iter().position(|d| d.id == id)?;
        Some(self.items.remove(pos))
    }

    /// Removes a previously failed/canceled download when a WebView2 retry starts a new item.
    /// Matches by URL first, then by non-empty filename (handles HTTP redirects).
    pub fn remove_retried_entry(
        &mut self,
        pending: &mut Vec<(u64, String, u64)>,
        new_id: u64,
        new_url: &str,
        new_filename: &str,
        now_ms: u64,
    ) -> Option<u64> {
        const RETRY_TTL_MS: u64 = 30_000;
        pending.retain(|(_, _, ts)| now_ms.saturating_sub(*ts) <= RETRY_TTL_MS);
        let url_norm = new_url.trim().to_ascii_lowercase();
        let fname_norm = new_filename.trim().to_ascii_lowercase();

        let match_idx = pending
            .iter()
            .position(|(old_id, old_url, _)| {
                *old_id != new_id
                    && !url_norm.is_empty()
                    && old_url.trim().to_ascii_lowercase() == url_norm
            })
            .or_else(|| {
                if fname_norm.is_empty() {
                    return None;
                }
                pending.iter().position(|(old_id, _, _)| {
                    if *old_id == new_id {
                        return false;
                    }
                    self.items
                        .iter()
                        .find(|d| d.id == *old_id)
                        .map(|d| {
                            matches!(d.state, DownloadState::Interrupted | DownloadState::Canceled)
                                && d.filename.trim().to_ascii_lowercase() == fname_norm
                        })
                        .unwrap_or(false)
                })
            })?;

        let (old_id, _, _) = pending.remove(match_idx);
        self.remove(old_id).map(|_| old_id)
    }

    /// Returns download summary for the toolbar button (counts, progress, total speed).
    pub fn toolbar_summary(&self) -> ToolbarDownloadSummary {
        let mut active = 0usize;
        let mut paused = 0usize;
        let mut sum_rx = 0i64;
        let mut sum_tot = 0i64;
        let mut total_speed_bps = 0.0f64;
        for d in &self.items {
            match d.state {
                DownloadState::InProgress => {
                    active += 1;
                    if d.speed_bps >= 1.0 {
                        total_speed_bps += d.speed_bps;
                    }
                    if d.total_bytes > 0 {
                        sum_rx += d.received_bytes.max(0).min(d.total_bytes);
                        sum_tot += d.total_bytes;
                    }
                }
                DownloadState::Paused => {
                    paused += 1;
                    if d.total_bytes > 0 {
                        sum_rx += d.received_bytes.max(0).min(d.total_bytes);
                        sum_tot += d.total_bytes;
                    }
                }
                _ => {}
            }
        }
        let has_total = sum_tot > 0;
        let progress = if has_total {
            (sum_rx as f32 / sum_tot as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        ToolbarDownloadSummary {
            active_count: active,
            paused_count: paused,
            progress,
            has_total,
            total_speed_bps,
        }
    }

    pub fn clear_finished(&mut self) {
        self.items
            .retain(|d| matches!(d.state, DownloadState::InProgress | DownloadState::Paused));
    }
}

pub const DOWNLOAD_CATEGORY_FOLDERS: [&str; 5] = [
    "Compressed",
    "Documents",
    "Music",
    "Programs",
    "Video",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadCategory {
    Compressed,
    Documents,
    Music,
    Programs,
    Video,
    General,
}

impl DownloadCategory {
    pub fn folder_name(self) -> Option<&'static str> {
        match self {
            DownloadCategory::Compressed => Some("Compressed"),
            DownloadCategory::Documents => Some("Documents"),
            DownloadCategory::Music => Some("Music"),
            DownloadCategory::Programs => Some("Programs"),
            DownloadCategory::Video => Some("Video"),
            DownloadCategory::General => None,
        }
    }
}

pub fn classify_download_category(filename: &str) -> DownloadCategory {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "cab" | "iso" | "tgz"
        | "tbz2" | "txz" | "br" | "lz4" => DownloadCategory::Compressed,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
        | "txt" | "rtf" | "csv" | "epub" | "md" | "json" | "xml" | "chm" | "djvu" => {
            DownloadCategory::Documents
        }
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "opus" | "m4a" | "wma" | "alac" | "aiff"
        | "mid" | "midi" => DownloadCategory::Music,
        "exe" | "msi" | "msix" | "appx" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "bat"
        | "cmd" | "ps1" | "sh" | "apk" | "bin" | "jar" => DownloadCategory::Programs,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" | "m4v" | "ts" | "m2ts" | "mpg"
        | "mpeg" | "3gp" | "ogv" => DownloadCategory::Video,
        _ => DownloadCategory::General,
    }
}

pub fn ensure_download_category_dirs(base_dir: &Path) {
    let _ = fs::create_dir_all(base_dir);
    for folder in DOWNLOAD_CATEGORY_FOLDERS {
        let _ = fs::create_dir_all(base_dir.join(folder));
    }
}

pub fn categorized_target_path(base_dir: &Path, filename: &str) -> std::path::PathBuf {
    ensure_download_category_dirs(base_dir);
    match classify_download_category(filename).folder_name() {
        Some(cat_dir) => base_dir.join(cat_dir).join(filename),
        None => base_dir.join(filename),
    }
}

pub fn is_executable_download(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "exe" | "msi" | "msp" | "bat" | "cmd" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf"
            | "wsh" | "scr" | "com" | "pif" | "hta" | "lnk" | "reg"
    )
}

pub fn format_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b < 1024.0 {
        format!("{:.0} B", b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_speed(bps: f64) -> String {
    let b = bps.max(0.0);
    if b < 1024.0 {
        format!("{:.0} B/s", b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB/s", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} MB/s", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB/s", b / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_speed_compact(bps: f64) -> String {
    let b = bps.max(0.0);
    if b < 1024.0 {
        format!("{:.0} B/s", b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} KB/s", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB/s", b / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB/s", b / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_eta(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        let m = secs / 60;
        let s = secs % 60;
        if s == 0 {
            format!("{m}m")
        } else {
            format!("{m}m {s}s")
        }
    } else {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        format!("{h}h {m}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn formats_speed_and_eta_cleanly() {
        assert_eq!(format_speed(500.0), "500 B/s");
        assert_eq!(format_speed(2048.0), "2.0 KB/s");
        assert_eq!(format_speed(2.5 * 1024.0 * 1024.0), "2.50 MB/s");
        assert_eq!(format_eta(42), "42s");
        assert_eq!(format_eta(120), "2m");
        assert_eq!(format_eta(135), "2m 15s");
        assert_eq!(format_eta(3720), "1h 2m");

        let item = DownloadItem {
            id: 7,
            filename: "iso.bin".into(),
            path: "C:\\iso.bin".into(),
            url: "https://example.com/iso.bin".into(),
            received_bytes: 5 * 1024 * 1024,
            total_bytes: 15 * 1024 * 1024,
            state: DownloadState::InProgress,
            started_at: 0,
            speed_bps: 1024.0 * 1024.0,
            last_sample_bytes: 0,
            last_sample_ms: 0,
            segments: Vec::new(),
            show_details: false,
        };
        let label = item.status_label();
        assert!(label.contains("1.00 MB/s"));
        assert!(label.contains("10s left"));
    }

    #[test]
    fn updates_and_clears_finished_downloads() {
        let mut store = DownloadStore::default();
        store.add_or_update(
            1,
            "file.zip".into(),
            "C:\\file.zip".into(),
            "https://example.com/file.zip".into(),
            500,
            1000,
            DownloadState::InProgress,
        );
        assert_eq!(store.items[0].progress_fraction(), 0.5);
        store.add_or_update(
            1,
            "file.zip".into(),
            "C:\\file.zip".into(),
            "https://example.com/file.zip".into(),
            1000,
            1000,
            DownloadState::Completed,
        );
        store.clear_finished();
        assert!(store.items.is_empty());
    }

    #[test]
    fn remove_and_toolbar_summary_work() {
        let mut store = DownloadStore::default();
        store.add_or_update(1, "a.zip".into(), "C:\\a.zip".into(), "https://e/a.zip".into(), 250, 1000, DownloadState::InProgress);
        store.add_or_update(2, "b.zip".into(), "C:\\b.zip".into(), "https://e/b.zip".into(), 500, 1000, DownloadState::Paused);
        store.add_or_update(3, "c.zip".into(), "C:\\c.zip".into(), "https://e/c.zip".into(), 1000, 1000, DownloadState::Completed);

        let sum = store.toolbar_summary();
        assert_eq!(sum.active_count, 1);
        assert_eq!(sum.paused_count, 1);
        assert!(sum.has_total);
        assert!((sum.progress - 0.375).abs() < 0.001);
        assert_eq!(sum.pill_mode(), 1);
        assert_eq!(sum.pill_text().as_deref(), Some("38%"));

        store.items.iter_mut().find(|d| d.id == 1).unwrap().speed_bps = 2.5 * 1024.0 * 1024.0;
        let sum2 = store.toolbar_summary();
        assert_eq!(sum2.pill_mode(), 2);
        assert_eq!(sum2.pill_text().as_deref(), Some("38% · 2.5 MB/s"));

        assert!(store.items.iter().find(|d| d.id == 2).unwrap().status_label().contains("50%"));

        let removed = store.remove(3);
        assert_eq!(removed.unwrap().id, 3);
        assert_eq!(store.items.len(), 2);
        assert!(store.remove(999).is_none());
    }

    #[test]
    fn remove_retried_entry_dedups_by_url_and_filename() {
        let mut store = DownloadStore::default();
        store.add_or_update(10, "app.exe".into(), String::new(), "https://example.com/app.exe".into(), 0, 100, DownloadState::Interrupted);
        store.add_or_update(11, "data.zip".into(), String::new(), "https://example.com/old".into(), 0, 100, DownloadState::Canceled);

        let mut pending = vec![
            (10u64, "https://example.com/app.exe".to_string(), 1000u64),
            (11u64, "https://example.com/old".to_string(), 1000u64),
        ];

        // Exact URL match (case-insensitive)
        assert_eq!(
            store.remove_retried_entry(&mut pending, 20, "HTTPS://EXAMPLE.COM/APP.EXE", "other.exe", 2000),
            Some(10)
        );
        assert!(!store.items.iter().any(|d| d.id == 10));

        // Fallback filename match after redirect
        assert_eq!(
            store.remove_retried_entry(&mut pending, 21, "https://cdn.example.com/data.zip", "data.zip", 2500),
            Some(11)
        );
        assert!(store.items.is_empty());
        assert!(pending.is_empty());

        // Expired pending entry should not remove anything
        store.add_or_update(12, "late.iso".into(), String::new(), "https://example.com/late.iso".into(), 0, 100, DownloadState::Interrupted);
        let mut expired = vec![(12u64, "https://example.com/late.iso".to_string(), 1000u64)];
        assert_eq!(
            store.remove_retried_entry(&mut expired, 22, "https://example.com/late.iso", "late.iso", 40_000),
            None
        );
        assert_eq!(store.items.len(), 1);
    }

    #[test]
    fn classifies_idm_style_download_categories() {
        assert_eq!(classify_download_category("archive.zip"), DownloadCategory::Compressed);
        assert_eq!(classify_download_category("backup.7Z"), DownloadCategory::Compressed);
        assert_eq!(classify_download_category("report.pdf"), DownloadCategory::Documents);
        assert_eq!(classify_download_category("slides.pptx"), DownloadCategory::Documents);
        assert_eq!(classify_download_category("song.mp3"), DownloadCategory::Music);
        assert_eq!(classify_download_category("track.flac"), DownloadCategory::Music);
        assert_eq!(classify_download_category("setup.exe"), DownloadCategory::Programs);
        assert_eq!(classify_download_category("installer.msi"), DownloadCategory::Programs);
        assert_eq!(classify_download_category("movie.mp4"), DownloadCategory::Video);
        assert_eq!(classify_download_category("clip.mkv"), DownloadCategory::Video);
        assert_eq!(classify_download_category("unknown.xyz"), DownloadCategory::General);
    }

    #[test]
    fn ensures_category_folders_and_builds_target_path() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_dlcat_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let p = categorized_target_path(&tmp, "KryonDesk.exe");
        assert_eq!(p, tmp.join("Programs").join("KryonDesk.exe"));
        for sub in DOWNLOAD_CATEGORY_FOLDERS {
            assert!(tmp.join(sub).is_dir(), "expected category dir {sub}");
        }
        let g = categorized_target_path(&tmp, "blob.dat");
        assert_eq!(g, tmp.join("blob.dat"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_executable_extensions() {
        assert!(is_executable_download("C:\\Downloads\\setup.exe"));
        assert!(is_executable_download("script.PS1"));
        assert!(!is_executable_download("report.pdf"));
    }
}
