use crate::config::{atomic_write, AppConfig, Storage, WindowState};
use crate::crypto::sha256;
use crate::data::{Bookmark, BookmarkStore, HistoryEntry, HistoryStore, NoteItem, NoteStore};
use crate::tab::now_epoch;
use crate::updater::APP_VERSION;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const BACKUP_MAGIC: &[u8; 8] = b"KRYONBK1";
pub const BACKUP_FORMAT_VERSION: u32 = 1;
const HEADER_LEN: usize = 8 + 32; // magic + sha256
const MAX_COMPRESSED_BYTES: usize = 32 * 1024 * 1024;
const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullBackupPayload {
    pub format_version: u32,
    pub app_version: String,
    pub created_epoch: u64,
    pub config: AppConfig,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub notes: Vec<NoteItem>,
    pub window_state: Option<WindowState>,
    pub custom_filters: String,
}

#[derive(Debug, Clone, Copy)]
pub struct BackupSummary {
    pub bookmarks: usize,
    pub history: usize,
    pub notes: usize,
    pub bytes: usize,
}

pub fn encode_backup_bytes(payload: &FullBackupPayload) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed to serialize backup payload: {e}"))?;
    let hash = sha256(&json);
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&json, 6);
    if HEADER_LEN + compressed.len() > MAX_COMPRESSED_BYTES {
        return Err("Backup exceeds maximum allowed archive size (32 MB).".to_string());
    }
    let mut out = Vec::with_capacity(HEADER_LEN + compressed.len());
    out.extend_from_slice(BACKUP_MAGIC);
    out.extend_from_slice(&hash);
    out.extend_from_slice(&compressed);
    Ok(out)
}

pub fn decode_backup_bytes(raw: &[u8]) -> Result<FullBackupPayload, String> {
    if raw.len() < HEADER_LEN {
        return Err("Backup file is too small or corrupted.".to_string());
    }
    if raw.len() > MAX_COMPRESSED_BYTES {
        return Err("Backup file exceeds maximum allowed size (32 MB).".to_string());
    }
    if &raw[0..8] != BACKUP_MAGIC {
        return Err("Invalid backup header (not a KryonWeb backup file).".to_string());
    }
    let expected_hash = &raw[8..40];
    let json = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
        &raw[HEADER_LEN..],
        MAX_DECOMPRESSED_BYTES,
    )
    .map_err(|e| format!("Failed to decompress backup: {e:?}"))?;
    let actual_hash = sha256(&json);
    if actual_hash.as_slice() != expected_hash {
        return Err("Backup integrity check failed (SHA-256 mismatch).".to_string());
    }
    let payload: FullBackupPayload = serde_json::from_slice(&json)
        .map_err(|e| format!("Failed to parse backup data: {e}"))?;
    if payload.format_version != BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format version: {}",
            payload.format_version
        ));
    }
    Ok(payload)
}

pub fn export_full_backup(
    path: &Path,
    storage: &Storage,
    config: &AppConfig,
    bookmarks: &BookmarkStore,
    history: &HistoryStore,
    notes: &NoteStore,
) -> Result<BackupSummary, String> {
    let window_state = if storage.window_state_path().is_file() {
        Some(WindowState::load(&storage.window_state_path()))
    } else {
        None
    };
    let custom_filters = fs::read_to_string(storage.custom_filters_path()).unwrap_or_default();
    let payload = FullBackupPayload {
        format_version: BACKUP_FORMAT_VERSION,
        app_version: APP_VERSION.to_string(),
        created_epoch: now_epoch(),
        config: config.clone(),
        bookmarks: bookmarks.items.clone(),
        history: history.items.clone(),
        notes: notes.items.clone(),
        window_state,
        custom_filters,
    };
    let bytes = encode_backup_bytes(&payload)?;
    atomic_write(path, &bytes).map_err(|e| format!("Failed to write backup file: {e}"))?;
    Ok(BackupSummary {
        bookmarks: payload.bookmarks.len(),
        history: payload.history.len(),
        notes: payload.notes.len(),
        bytes: bytes.len(),
    })
}

pub fn import_full_backup(path: &Path) -> Result<FullBackupPayload, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read backup file: {e}"))?;
    if meta.len() as usize > MAX_COMPRESSED_BYTES {
        return Err("Backup file exceeds maximum allowed size (32 MB).".to_string());
    }
    let raw = fs::read(path).map_err(|e| format!("Failed to read backup file: {e}"))?;
    decode_backup_bytes(&raw)
}

pub fn apply_backup_files(storage: &Storage, payload: &FullBackupPayload) -> Result<(), String> {
    storage
        .ensure_root()
        .map_err(|e| format!("Failed to prepare data folder: {e}"))?;

    payload
        .config
        .save(storage)
        .map_err(|e| format!("Failed to save config: {e}"))?;

    let bm_store = BookmarkStore {
        items: payload.bookmarks.clone(),
    };
    bm_store
        .save(&storage.bookmarks_path())
        .map_err(|e| format!("Failed to save bookmarks: {e}"))?;

    let hist_store = HistoryStore {
        items: payload.history.clone(),
    };
    hist_store
        .save(&storage.history_path())
        .map_err(|e| format!("Failed to save history: {e}"))?;

    let note_store = NoteStore {
        items: payload.notes.clone(),
    };
    note_store
        .save(&storage.notes_path())
        .map_err(|e| format!("Failed to save notes: {e}"))?;

    if let Some(ref ws) = payload.window_state {
        ws.save(&storage.window_state_path())
            .map_err(|e| format!("Failed to save window state: {e}"))?;
    }

    atomic_write(&storage.custom_filters_path(), payload.custom_filters.as_bytes())
        .map_err(|e| format!("Failed to save custom filters: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_round_trip_preserves_data_and_rejects_corrupt_checksum() {
        let mut cfg = AppConfig::default();
        cfg.theme_id = "ember".to_string();
        cfg.https_first = false;
        cfg.anti_adblock_dismiss = true;

        let payload = FullBackupPayload {
            format_version: BACKUP_FORMAT_VERSION,
            app_version: APP_VERSION.to_string(),
            created_epoch: 1_700_000_000,
            config: cfg,
            bookmarks: vec![Bookmark {
                title: "KryonWeb".into(),
                url: "https://botsec.dev".into(),
                folder: "Dev".into(),
                added_at: 1_700_000_000,
            }],
            history: vec![HistoryEntry {
                title: "Example".into(),
                url: "https://example.com".into(),
                visited_at: 1_700_000_001,
            }],
            notes: vec![NoteItem {
                id: 1,
                text: "Remember Tahap 2".into(),
                created_at: 1_700_000_002,
            }],
            window_state: Some(WindowState {
                x: 40,
                y: 50,
                width: 1200,
                height: 780,
                maximized: false,
            }),
            custom_filters: "||ads.example.com^\n".into(),
        };

        let encoded = encode_backup_bytes(&payload).expect("encode backup");
        assert_eq!(&encoded[0..8], BACKUP_MAGIC);

        let decoded = decode_backup_bytes(&encoded).expect("decode backup");
        assert_eq!(decoded.config.theme_id, "ember");
        assert!(!decoded.config.https_first);
        assert_eq!(decoded.bookmarks.len(), 1);
        assert_eq!(decoded.bookmarks[0].folder, "Dev");
        assert_eq!(decoded.history.len(), 1);
        assert_eq!(decoded.notes.len(), 1);
        assert_eq!(decoded.custom_filters, "||ads.example.com^\n");

        // Flip a byte in the SHA-256 hash — must fail integrity check
        let mut bad_hash = encoded.clone();
        bad_hash[12] ^= 0xFF;
        assert!(decode_backup_bytes(&bad_hash).is_err());

        // Corrupt magic header — must fail
        let mut bad_magic = encoded;
        bad_magic[0] = b'X';
        assert!(decode_backup_bytes(&bad_magic).is_err());
    }
}
