use crate::config::atomic_write;
use crate::http::http_get;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedMedia {
    pub url: String,
    pub kind: String,
    pub filename: String,
}

/// Scans `<video>`, `<audio>`, and `<source>` elements inside the active page.
pub const SCAN_MEDIA_JS: &str = r#"(() => {
  const seen = new Set();
  const out = [];
  const els = document.querySelectorAll('video, audio, source');
  for (const el of els) {
    const raw = (el.currentSrc || el.src || el.getAttribute('src') || '').trim();
    if (!raw || (!raw.startsWith('http://') && !raw.startsWith('https://'))) continue;
    if (seen.has(raw)) continue;
    seen.add(raw);
    const tag = (el.tagName || '').toLowerCase();
    out.push({ url: raw, tag: tag === 'audio' ? 'audio' : 'video' });
    if (out.length >= 24) break;
  }
  return JSON.stringify(out);
})()"#;

fn sanitize_filename(raw: &str, fallback_ext: &str) -> String {
    let decoded = raw.replace("%20", " ");
    let cleaned: String = decoded
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1F'))
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        format!("media.{fallback_ext}")
    } else if trimmed.len() > 96 {
        let mut s = trimmed.chars().take(80).collect::<String>();
        s.push('.');
        s.push_str(fallback_ext);
        s
    } else {
        trimmed.to_string()
    }
}

fn kind_and_ext_from_url(url: &str) -> Option<(&'static str, &'static str)> {
    let lower = url.to_ascii_lowercase();
    let path_only = lower
        .split('?')
        .next()
        .unwrap_or(&lower)
        .split('#')
        .next()
        .unwrap_or(&lower);

    // Ignore HLS/DASH segment chunks and tiny tracker assets
    if path_only.ends_with(".ts") || path_only.ends_with(".m4s") {
        return None;
    }

    if path_only.ends_with(".mp4") || path_only.ends_with(".m4v") {
        return Some(("MP4", "mp4"));
    }
    if path_only.ends_with(".webm") {
        return Some(("WEBM", "webm"));
    }
    if path_only.ends_with(".m4a") || path_only.ends_with(".aac") {
        return Some(("M4A", "m4a"));
    }
    if path_only.ends_with(".mp3") {
        return Some(("MP3", "mp3"));
    }
    if path_only.ends_with(".ogg") || path_only.ends_with(".oga") {
        return Some(("OGG", "ogg"));
    }
    if path_only.ends_with(".opus") {
        return Some(("OPUS", "opus"));
    }
    if path_only.ends_with(".wav") {
        return Some(("WAV", "wav"));
    }
    if path_only.ends_with(".m3u8") {
        return Some(("HLS", "m3u8"));
    }
    if path_only.ends_with(".mpd") {
        return Some(("DASH", "mpd"));
    }

    // Query parameter MIME hints
    if lower.contains("mime=video%2fmp4") || lower.contains("mime=video/mp4") {
        return Some(("MP4", "mp4"));
    }
    if lower.contains("mime=video%2fwebm") || lower.contains("mime=video/webm") {
        return Some(("WEBM", "webm"));
    }
    if lower.contains("mime=audio%2fmp4") || lower.contains("mime=audio/mp4") {
        return Some(("M4A", "m4a"));
    }
    if lower.contains("mime=audio%2fmpeg") || lower.contains("mime=audio/mpeg") {
        return Some(("MP3", "mp3"));
    }

    None
}

fn filename_from_url(url: &str, fallback_ext: &str) -> String {
    let no_query = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url);
    let last = no_query.rsplit('/').next().unwrap_or("");
    if last.is_empty() || !last.contains('.') {
        format!("media.{fallback_ext}")
    } else {
        sanitize_filename(last, fallback_ext)
    }
}

pub fn classify_media_url(url: &str) -> Option<DetectedMedia> {
    let trimmed = url.trim();
    if trimmed.len() < 10 {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return None;
    }
    let (kind, ext) = kind_and_ext_from_url(trimmed)?;
    let filename = filename_from_url(trimmed, ext);
    Some(DetectedMedia {
        url: trimmed.to_string(),
        kind: kind.to_string(),
        filename,
    })
}

pub fn parse_dom_media_json(json_str: &str) -> Vec<DetectedMedia> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Vec::new();
    }

    // WebView2 ExecuteScript double-encodes string return values as JSON strings.
    let inner_json: String = if trimmed.starts_with('"') {
        serde_json::from_str::<String>(trimmed).unwrap_or_else(|_| trimmed.to_string())
    } else {
        trimmed.to_string()
    };

    let Ok(val) = serde_json::from_str::<serde_json::Value>(&inner_json) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in arr {
        let Some(url) = entry.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            continue;
        }
        if let Some(item) = classify_media_url(url) {
            out.push(item);
        } else {
            let tag = entry.get("tag").and_then(|v| v.as_str()).unwrap_or("video");
            let (kind, ext) = if tag.eq_ignore_ascii_case("audio") {
                ("AUDIO", "m4a")
            } else {
                ("VIDEO", "mp4")
            };
            out.push(DetectedMedia {
                url: url.to_string(),
                kind: kind.to_string(),
                filename: filename_from_url(url, ext),
            });
        }
    }
    out
}

fn unique_dest_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(filename);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("media");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("bin");
    for i in 1..1000u32 {
        let next = dir.join(format!("{stem} ({i}).{ext}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}-{}.{ext}", crate::tab::now_epoch()))
}

pub fn download_media_to_dir(url: &str, filename: &str, dest_dir: &Path) -> Result<(PathBuf, usize), String> {
    let bytes = http_get(url)?;
    if bytes.is_empty() {
        return Err("Empty media response.".to_string());
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("Cannot create download folder: {e}"))?;
    let safe_name = sanitize_filename(filename, "mp4");
    let path = unique_dest_path(dest_dir, &safe_name);
    atomic_write(&path, &bytes).map_err(|e| format!("Failed to save media: {e}"))?;
    Ok((path, bytes.len()))
}

pub fn download_media_to_path(url: &str, dest_path: &Path) -> Result<(PathBuf, usize), String> {
    let bytes = http_get(url)?;
    if bytes.is_empty() {
        return Err("Empty media response.".to_string());
    }
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
        }
    }
    atomic_write(dest_path, &bytes).map_err(|e| format!("Failed to save media: {e}"))?;
    Ok((dest_path.to_path_buf(), bytes.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_media_urls_and_skips_segments_and_blobs() {
        let mp4 = classify_media_url("https://cdn.example.com/videos/demo%20clip.mp4?token=abc")
            .expect("should classify mp4");
        assert_eq!(mp4.kind, "MP4");
        assert_eq!(mp4.filename, "demo clip.mp4");

        let hls = classify_media_url("https://cdn.example.com/live/master.m3u8").expect("hls");
        assert_eq!(hls.kind, "HLS");

        let mime = classify_media_url("https://cdn.example.com/stream?mime=audio%2Fmp4").expect("mime");
        assert_eq!(mime.kind, "M4A");

        assert!(classify_media_url("https://cdn.example.com/live/chunk_001.ts").is_none());
        assert!(classify_media_url("https://cdn.example.com/live/seg_02.m4s").is_none());
        assert!(classify_media_url("blob:https://example.com/1234").is_none());
        assert!(classify_media_url("data:video/mp4;base64,AAAA").is_none());

        let dom = parse_dom_media_json(r#""[{\"url\":\"https://example.com/raw/video-stream\",\"tag\":\"video\"}]""#);
        assert_eq!(dom.len(), 1);
        assert_eq!(dom[0].kind, "VIDEO");
    }
}
