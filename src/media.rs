use crate::config::atomic_write;
use crate::http::http_get;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

pub const MEDIA_JOB_RUN: u8 = 0;
pub const MEDIA_JOB_PAUSED: u8 = 1;
pub const MEDIA_JOB_DONE: u8 = 2;
pub const MEDIA_JOB_STOPPED: u8 = 3;

/// Atomic progress and pause/resume/cancel handle for background media downloads.
pub struct MediaJob {
    pub state: AtomicU8,
    pub received_bytes: AtomicI64,
    pub total_bytes: AtomicI64,
    pub canceled: AtomicBool,
}

impl MediaJob {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: AtomicU8::new(MEDIA_JOB_RUN),
            received_bytes: AtomicI64::new(0),
            total_bytes: AtomicI64::new(0),
            canceled: AtomicBool::new(false),
        })
    }

    pub fn pause(&self) {
        if self.state.load(Relaxed) == MEDIA_JOB_RUN {
            self.state.store(MEDIA_JOB_PAUSED, Relaxed);
        }
    }

    pub fn resume(&self) {
        if self.state.load(Relaxed) == MEDIA_JOB_PAUSED {
            self.state.store(MEDIA_JOB_RUN, Relaxed);
        }
    }

    pub fn cancel(&self) {
        self.canceled.store(true, Relaxed);
        self.state.store(MEDIA_JOB_STOPPED, Relaxed);
    }

    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Relaxed)
    }

    pub fn snapshot(&self) -> (u8, i64, i64) {
        (
            self.state.load(Relaxed),
            self.received_bytes.load(Relaxed),
            self.total_bytes.load(Relaxed),
        )
    }

    fn wait_if_paused(&self) -> bool {
        while self.state.load(Relaxed) == MEDIA_JOB_PAUSED {
            if self.canceled.load(Relaxed) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        !self.canceled.load(Relaxed)
    }
}

/// Parsed representation of an HLS (`.m3u8`) playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HlsPlaylist {
    Master(Vec<(u64, String)>),
    Segments(Vec<String>),
    Encrypted,
}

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

pub fn is_download_refused_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let Some(after_scheme) = lower.split_once("://").map(|(_, r)| r) else {
        return false;
    };
    let host = after_scheme
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("");
    let blocked = [
        "youtube.com",
        "youtu.be",
        "googlevideo.com",
        "ytimg.com",
        "netflix.com",
        "disneyplus.com",
        "primevideo.com",
        "spotify.com",
    ];
    blocked
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

pub fn resolve_relative_url(base_url: &str, reference: &str) -> String {
    let r = reference.trim();
    if r.starts_with("http://") || r.starts_with("https://") {
        return r.to_string();
    }
    let Some((scheme, rest)) = base_url.split_once("://") else {
        return r.to_string();
    };
    let origin_end = rest.find('/').unwrap_or(rest.len());
    let origin = format!("{scheme}://{}", &rest[..origin_end]);
    if r.starts_with("//") {
        return format!("{scheme}:{r}");
    }
    if r.starts_with('/') {
        return format!("{origin}{r}");
    }
    let no_query = base_url
        .split('#')
        .next()
        .unwrap_or(base_url)
        .split('?')
        .next()
        .unwrap_or(base_url);
    let dir_end = no_query.rfind('/').unwrap_or(origin.len());
    let dir = &no_query[..dir_end];
    format!("{dir}/{r}")
}

/// Parses an HLS `.m3u8` playlist into either master variants (sorted highest bandwidth first),
/// ordered segment URLs, or `HlsPlaylist::Encrypted` when `#EXT-X-KEY` specifies encryption.
pub fn parse_hls_playlist(text: &str, base_url: &str) -> HlsPlaylist {
    let mut variants: Vec<(u64, String)> = Vec::new();
    let mut segments: Vec<String> = Vec::new();
    let mut pending_bandwidth: Option<u64> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("#EXT-X-KEY:") {
            let upper = line.to_ascii_uppercase();
            if !upper.contains("METHOD=NONE") {
                return HlsPlaylist::Encrypted;
            }
            continue;
        }
        if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let bw = attrs
                .split(',')
                .find_map(|kv| {
                    let (k, v) = kv.trim().split_once('=')?;
                    if k.eq_ignore_ascii_case("BANDWIDTH") {
                        v.trim().parse::<u64>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            pending_bandwidth = Some(bw);
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let abs = resolve_relative_url(base_url, line);
        if let Some(bw) = pending_bandwidth.take() {
            variants.push((bw, abs));
        } else {
            segments.push(abs);
        }
    }

    if !variants.is_empty() {
        variants.sort_by(|a, b| b.0.cmp(&a.0));
        HlsPlaylist::Master(variants)
    } else {
        HlsPlaylist::Segments(segments)
    }
}

/// Downloads an unencrypted HLS playlist sequentially to `dest_path`, honoring `MediaJob` pause/cancel.
pub fn download_hls_to_path(url: &str, dest_path: &Path, job: &MediaJob) -> Result<(PathBuf, usize), String> {
    if is_download_refused_url(url) {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("Downloads from this DRM-protected or restricted site are not supported.".to_string());
    }
    let body = http_get(url)?;
    let text = String::from_utf8(body).map_err(|_| "Invalid UTF-8 in HLS playlist.".to_string())?;
    let segments = match parse_hls_playlist(&text, url) {
        HlsPlaylist::Encrypted => {
            job.state.store(MEDIA_JOB_STOPPED, Relaxed);
            return Err("Encrypted/DRM HLS streams are not supported.".to_string());
        }
        HlsPlaylist::Master(variants) => {
            let Some((_, best_url)) = variants.first() else {
                job.state.store(MEDIA_JOB_STOPPED, Relaxed);
                return Err("HLS master playlist contains no variants.".to_string());
            };
            let var_body = http_get(best_url)?;
            let var_text = String::from_utf8(var_body)
                .map_err(|_| "Invalid UTF-8 in HLS variant playlist.".to_string())?;
            match parse_hls_playlist(&var_text, best_url) {
                HlsPlaylist::Segments(s) => s,
                HlsPlaylist::Encrypted => {
                    job.state.store(MEDIA_JOB_STOPPED, Relaxed);
                    return Err("Encrypted/DRM HLS streams are not supported.".to_string());
                }
                HlsPlaylist::Master(_) => {
                    job.state.store(MEDIA_JOB_STOPPED, Relaxed);
                    return Err("Nested HLS master playlists are not supported.".to_string());
                }
            }
        }
        HlsPlaylist::Segments(s) => s,
    };

    if segments.is_empty() {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("HLS playlist contains no media segments.".to_string());
    }

    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
        }
    }
    let tmp_path = dest_path.with_extension("part");
    let mut file = File::create(&tmp_path).map_err(|e| format!("Cannot create temp file: {e}"))?;
    let mut written: usize = 0;

    for seg_url in &segments {
        if !job.wait_if_paused() {
            drop(file);
            let _ = fs::remove_file(&tmp_path);
            return Err("Download canceled.".to_string());
        }
        let chunk = http_get(seg_url)?;
        file.write_all(&chunk)
            .map_err(|e| format!("Failed writing media segment: {e}"))?;
        written += chunk.len();
        job.received_bytes.store(written as i64, Relaxed);
    }

    file.flush().map_err(|e| format!("Failed flushing media file: {e}"))?;
    drop(file);
    fs::rename(&tmp_path, dest_path).map_err(|e| format!("Failed finalizing media file: {e}"))?;
    job.total_bytes.store(written as i64, Relaxed);
    job.state.store(MEDIA_JOB_DONE, Relaxed);
    Ok((dest_path.to_path_buf(), written))
}

/// Returns true when the URL appears to reference an HLS (`.m3u8`) playlist.
pub fn is_hls_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let path_only = lower
        .split('?')
        .next()
        .unwrap_or(&lower)
        .split('#')
        .next()
        .unwrap_or(&lower);
    path_only.ends_with(".m3u8")
}

#[allow(dead_code)]
pub fn download_media_to_dir(url: &str, filename: &str, dest_dir: &Path) -> Result<(PathBuf, usize), String> {
    let job = MediaJob::new();
    download_media_to_dir_with_job(url, filename, dest_dir, &job)
}

pub fn download_media_to_dir_with_job(
    url: &str,
    filename: &str,
    dest_dir: &Path,
    job: &MediaJob,
) -> Result<(PathBuf, usize), String> {
    if is_download_refused_url(url) {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("Downloads from this DRM-protected or restricted site are not supported.".to_string());
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("Cannot create download folder: {e}"))?;
    if is_hls_url(url) {
        let mut safe_name = sanitize_filename(filename, "ts");
        if safe_name.to_ascii_lowercase().ends_with(".m3u8") {
            let stem_len = safe_name.len().saturating_sub(5);
            safe_name.truncate(stem_len);
            safe_name.push_str(".ts");
        }
        let path = unique_dest_path(dest_dir, &safe_name);
        return download_hls_to_path(url, &path, job);
    }
    if !job.wait_if_paused() {
        return Err("Download canceled.".to_string());
    }
    let bytes = http_get(url)?;
    if !job.wait_if_paused() {
        return Err("Download canceled.".to_string());
    }
    if bytes.is_empty() {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("Empty media response.".to_string());
    }
    job.received_bytes.store(bytes.len() as i64, Relaxed);
    job.total_bytes.store(bytes.len() as i64, Relaxed);
    let safe_name = sanitize_filename(filename, "mp4");
    let path = unique_dest_path(dest_dir, &safe_name);
    atomic_write(&path, &bytes).map_err(|e| format!("Failed to save media: {e}"))?;
    job.state.store(MEDIA_JOB_DONE, Relaxed);
    Ok((path, bytes.len()))
}

#[allow(dead_code)]
pub fn download_media_to_path(url: &str, dest_path: &Path) -> Result<(PathBuf, usize), String> {
    let job = MediaJob::new();
    download_media_to_path_with_job(url, dest_path, &job)
}

pub fn download_media_to_path_with_job(
    url: &str,
    dest_path: &Path,
    job: &MediaJob,
) -> Result<(PathBuf, usize), String> {
    if is_download_refused_url(url) {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("Downloads from this DRM-protected or restricted site are not supported.".to_string());
    }
    if is_hls_url(url) {
        return download_hls_to_path(url, dest_path, job);
    }
    if !job.wait_if_paused() {
        return Err("Download canceled.".to_string());
    }
    let bytes = http_get(url)?;
    if !job.wait_if_paused() {
        return Err("Download canceled.".to_string());
    }
    if bytes.is_empty() {
        job.state.store(MEDIA_JOB_STOPPED, Relaxed);
        return Err("Empty media response.".to_string());
    }
    job.received_bytes.store(bytes.len() as i64, Relaxed);
    job.total_bytes.store(bytes.len() as i64, Relaxed);
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
        }
    }
    atomic_write(dest_path, &bytes).map_err(|e| format!("Failed to save media: {e}"))?;
    job.state.store(MEDIA_JOB_DONE, Relaxed);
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

    #[test]
    fn parses_hls_master_segments_and_refuses_encrypted_or_youtube() {
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000\nlow/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=2400000\nhigh/index.m3u8\n";
        match parse_hls_playlist(master, "https://cdn.example.com/live/master.m3u8") {
            HlsPlaylist::Master(v) => {
                assert_eq!(v.len(), 2);
                assert_eq!(v[0], (2_400_000, "https://cdn.example.com/live/high/index.m3u8".into()));
            }
            other => panic!("expected master, got {other:?}"),
        }

        let segs = "#EXTM3U\n#EXTINF:6.0,\nseg0.ts\n#EXTINF:6.0,\n/abs/seg1.ts\n";
        match parse_hls_playlist(segs, "https://cdn.example.com/live/high/index.m3u8") {
            HlsPlaylist::Segments(s) => {
                assert_eq!(
                    s,
                    vec![
                        "https://cdn.example.com/live/high/seg0.ts",
                        "https://cdn.example.com/abs/seg1.ts",
                    ]
                );
            }
            other => panic!("expected segments, got {other:?}"),
        }

        let enc = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\nseg0.ts\n";
        assert_eq!(
            parse_hls_playlist(enc, "https://cdn.example.com/enc/index.m3u8"),
            HlsPlaylist::Encrypted
        );

        assert!(is_download_refused_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_download_refused_url("https://rr1.googlevideo.com/videoplayback"));
        assert!(!is_download_refused_url("https://cdn.example.com/video.mp4"));
    }
}
