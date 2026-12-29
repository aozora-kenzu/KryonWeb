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
            DownloadState::Paused => format!("Paused • {}", format_bytes(self.received_bytes)),
            DownloadState::Completed => format!("Done • {}", format_bytes(self.received_bytes.max(self.total_bytes))),
            DownloadState::Interrupted => "Interrupted".to_string(),
            DownloadState::Canceled => "Canceled".to_string(),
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
                },
            );
        }
    }

    pub fn clear_finished(&mut self) {
        self.items
            .retain(|d| matches!(d.state, DownloadState::InProgress | DownloadState::Paused));
    }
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
}
