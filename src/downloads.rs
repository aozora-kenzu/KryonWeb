use crate::tab::now_epoch;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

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

    pub fn status_label(&self) -> String {
        match self.state {
            DownloadState::InProgress => {
                if self.total_bytes > 0 {
                    format!(
                        "{} / {} ({:.0}%)",
                        format_bytes(self.received_bytes),
                        format_bytes(self.total_bytes),
                        self.progress_fraction() * 100.0
                    )
                } else {
                    format!("{}...", format_bytes(self.received_bytes))
                }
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
