use crate::gfx::GdiImage;
use crate::http::http_get;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const MIN_FAVICON_BYTES: usize = 16;
const MAX_FAVICON_BYTES: usize = 512_000;
const MAX_CACHED_FAVICONS: usize = 96;

/// Checks common raster/icon magic bytes so HTML error pages are never cached as favicons.
pub fn is_valid_image_bytes(bytes: &[u8]) -> bool {
    if bytes.len() < MIN_FAVICON_BYTES || bytes.len() > MAX_FAVICON_BYTES {
        return false;
    }
    // PNG
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return true;
    }
    // ICO (00 00 01 00) or CUR (00 00 02 00)
    if bytes.len() >= 4 && bytes[0] == 0x00 && bytes[1] == 0x00 && (bytes[2] == 0x01 || bytes[2] == 0x02) && bytes[3] == 0x00 {
        return true;
    }
    // JPEG
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    // GIF
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return true;
    }
    // WebP
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return true;
    }
    // BMP
    if bytes.starts_with(b"BM") {
        return true;
    }
    false
}

fn sanitize_host(host: &str) -> Option<String> {
    let lower = host.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.len() > 253 {
        return None;
    }
    let clean: String = lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    if clean.is_empty() || clean == "." || clean.starts_with('.') || clean.contains("..") {
        return None;
    }
    Some(clean)
}

pub fn host_to_cache_path(dir: &Path, host: &str) -> Option<PathBuf> {
    let clean = sanitize_host(host)?;
    Some(dir.join(format!("{clean}.fav")))
}

pub fn load_cached_favicons(dir: &Path) -> HashMap<String, GdiImage> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return map;
    };
    for entry in entries.flatten() {
        if map.len() >= MAX_CACHED_FAVICONS {
            break;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("fav") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let host = stem.to_ascii_lowercase();
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if !is_valid_image_bytes(&bytes) {
            continue;
        }
        if let Some(img) = GdiImage::from_image_bytes(&bytes) {
            map.insert(host, img);
        }
    }
    map
}

pub fn save_host_favicon(dir: &Path, host: &str, bytes: &[u8]) {
    if !is_valid_image_bytes(bytes) {
        return;
    }
    let Some(path) = host_to_cache_path(dir, host) else {
        return;
    };
    let _ = crate::config::atomic_write(&path, bytes);
}

/// Fetches a favicon directly from the site's HTTPS origin (no third-party proxy).
pub fn fetch_direct_favicon_for_host(host: &str) -> Option<Vec<u8>> {
    let clean = sanitize_host(host)?;
    if !clean.contains('.') || clean == "localhost" {
        return None;
    }
    let candidates = [
        format!("https://{clean}/favicon.ico"),
        format!("https://{clean}/favicon.png"),
        format!("https://{clean}/apple-touch-icon.png"),
    ];
    for url in candidates {
        if let Ok(bytes) = http_get(&url) {
            if is_valid_image_bytes(&bytes) {
                return Some(bytes);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_image_magic_bytes_and_cache_paths() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        assert!(is_valid_image_bytes(&png));
        let ico = [0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 16, 16, 0, 0, 1, 0, 32, 0, 0, 0];
        assert!(is_valid_image_bytes(&ico));
        assert!(!is_valid_image_bytes(b"<!DOCTYPE html><html>not an icon</html>"));
        assert!(!is_valid_image_bytes(&png[..8]));

        let base = Path::new("C:\\data\\favicons");
        let p = host_to_cache_path(base, "GitHub.COM").unwrap();
        assert_eq!(p, base.join("github.com.fav"));
        assert!(host_to_cache_path(base, "..").is_none());
        assert!(host_to_cache_path(base, "").is_none());
    }
}
