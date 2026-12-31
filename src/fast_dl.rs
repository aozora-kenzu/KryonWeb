use crate::downloads::DownloadState;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NAMED_PROXY,
    WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_ACCEPT_RANGES, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_CONTENT_RANGE,
    WINHTTP_QUERY_ETAG, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LAST_MODIFIED,
    WINHTTP_QUERY_STATUS_CODE,
};

pub const DEFAULT_CONNECTIONS: usize = 6;
pub const MIN_SEGMENTED_BYTES: u64 = 2 * 1024 * 1024;
pub const MIN_SPLIT_CHUNK_BYTES: u64 = 512 * 1024;
pub const FAST_DL_ID_BASE: u64 = 2_000_000;
const CHUNK_BUF_SIZE: usize = 256 * 1024;
const WRITE_BUF_SIZE: usize = 512 * 1024;
const META_FLUSH_INTERVAL: Duration = Duration::from_secs(2);

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
}

impl Segment {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start).saturating_add(1)
    }

    pub fn remaining(&self) -> u64 {
        self.len().saturating_sub(self.downloaded)
    }

    pub fn current_offset(&self) -> u64 {
        self.start.saturating_add(self.downloaded)
    }

    pub fn is_done(&self) -> bool {
        self.downloaded >= self.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FastDlMeta {
    pub url: String,
    pub target_path: String,
    pub filename: String,
    pub total_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone)]
pub struct ProbeInfo {
    pub total_bytes: u64,
    pub supports_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

impl ProbeInfo {
    pub fn is_acceleratable(&self) -> bool {
        self.supports_ranges && self.total_bytes >= MIN_SEGMENTED_BYTES
    }
}

#[derive(Debug, Clone)]
pub struct FastDlRequest {
    pub url: String,
    pub target_path: PathBuf,
    pub filename: String,
    pub cookies: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub proxy_port: Option<u16>,
    pub num_connections: usize,
    pub speed_limit_kbps: u32,
    pub probe: ProbeInfo,
    pub existing_meta: Option<FastDlMeta>,
}

#[derive(Debug)]
pub enum FastDlOutcome {
    Completed {
        #[allow(dead_code)]
        path: PathBuf,
        total_bytes: u64,
    },
    Paused { received: u64, total_bytes: u64 },
    Canceled,
    Failed { error: String, received: u64, total_bytes: u64 },
}

/// Shared byte-rate limiter across all segment worker threads.
/// A limit of `0` disables throttling.
pub struct SpeedLimiter {
    bytes_per_sec: u64,
    state: Mutex<(Instant, u64)>,
}

impl SpeedLimiter {
    pub fn new(limit_kbps: u32) -> Self {
        Self {
            bytes_per_sec: (limit_kbps as u64).saturating_mul(1024),
            state: Mutex::new((Instant::now(), 0)),
        }
    }

    pub fn wait(&self, bytes: u64) {
        if self.bytes_per_sec == 0 || bytes == 0 {
            return;
        }
        let sleep_dur = {
            let Ok(mut g) = self.state.lock() else { return };
            let (window_start, used) = *g;
            let elapsed = window_start.elapsed();
            if elapsed >= Duration::from_secs(1) {
                *g = (Instant::now(), bytes);
                return;
            }
            let new_used = used.saturating_add(bytes);
            *g = (window_start, new_used);
            if new_used <= self.bytes_per_sec {
                return;
            }
            let expected = Duration::from_secs_f64(new_used as f64 / self.bytes_per_sec as f64);
            expected.saturating_sub(elapsed)
        };
        if !sleep_dur.is_zero() {
            thread::sleep(sleep_dur.min(Duration::from_millis(250)));
        }
    }
}

pub struct FastDlJob {
    paused: AtomicBool,
    canceled: AtomicBool,
    received: AtomicU64,
    total: AtomicU64,
    state: Mutex<DownloadState>,
    segments_snap: Mutex<Vec<(u64, u64, u64)>>,
}

impl FastDlJob {
    pub fn new(initial_received: u64, total_bytes: u64) -> Self {
        Self {
            paused: AtomicBool::new(false),
            canceled: AtomicBool::new(false),
            received: AtomicU64::new(initial_received),
            total: AtomicU64::new(total_bytes),
            state: Mutex::new(DownloadState::InProgress),
            segments_snap: Mutex::new(Vec::new()),
        }
    }

    pub fn update_segments_snapshot(&self, segments: &[Segment]) {
        if let Ok(mut g) = self.segments_snap.lock() {
            g.clear();
            g.reserve(segments.len());
            for seg in segments {
                g.push((seg.start, seg.end, seg.downloaded));
            }
        }
    }

    pub fn segments_snapshot(&self) -> Vec<(u64, u64, u64)> {
        self.segments_snap
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        if let Ok(mut st) = self.state.lock() {
            if *st == DownloadState::InProgress {
                *st = DownloadState::Paused;
            }
        }
    }

    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
        if let Ok(mut st) = self.state.lock() {
            *st = DownloadState::Canceled;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    pub fn set_state(&self, new_state: DownloadState) {
        if let Ok(mut st) = self.state.lock() {
            *st = new_state;
        }
    }

    pub fn snapshot(&self) -> (DownloadState, i64, i64) {
        let st = self
            .state
            .lock()
            .map(|g| *g)
            .unwrap_or(DownloadState::InProgress);
        let recv = self.received.load(Ordering::Relaxed).min(i64::MAX as u64) as i64;
        let tot = self.total.load(Ordering::Relaxed).min(i64::MAX as u64) as i64;
        (st, recv, tot)
    }
}

pub fn part_path_for(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

pub fn meta_path_for(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".part.json");
    PathBuf::from(os)
}

pub fn is_eligible_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return false;
    }
    if lower.contains("clients2.google.com/service/update2/crx")
        || lower.contains("clients2.googleusercontent.com/crx/")
        || lower.contains("edge.microsoft.com/extensionwebstorebase/")
    {
        return false;
    }
    true
}

pub fn build_initial_segments(total_bytes: u64, num_connections: usize) -> Vec<Segment> {
    if total_bytes == 0 {
        return Vec::new();
    }
    let count = num_connections
        .max(1)
        .min((total_bytes / MIN_SPLIT_CHUNK_BYTES.max(1)).max(1) as usize);
    let base = total_bytes / count as u64;
    let rem = total_bytes % count as u64;
    let mut segs = Vec::with_capacity(count);
    let mut offset = 0u64;
    for i in 0..count {
        let sz = base + if (i as u64) < rem { 1 } else { 0 };
        let end = offset + sz - 1;
        segs.push(Segment {
            start: offset,
            end,
            downloaded: 0,
        });
        offset = end + 1;
    }
    segs
}

/// Finds the largest unfinished segment with enough remaining bytes and splits
/// it in half so an idle worker can accelerate completion.
pub fn try_steal_segment(segments: &mut Vec<Segment>, active: &[bool]) -> Option<usize> {
    let mut best_idx: Option<usize> = None;
    let mut best_rem = MIN_SPLIT_CHUNK_BYTES * 2;
    for (i, seg) in segments.iter().enumerate() {
        let is_active = active.get(i).copied().unwrap_or(false);
        if is_active && seg.remaining() >= best_rem {
            best_rem = seg.remaining();
            best_idx = Some(i);
        }
    }
    let idx = best_idx?;
    let cur = segments[idx].current_offset();
    let rem = segments[idx].remaining();
    let half = rem / 2;
    if half < MIN_SPLIT_CHUNK_BYTES {
        return None;
    }
    let old_end = segments[idx].end;
    let new_first_end = cur + half - 1;
    let new_second_start = new_first_end + 1;
    segments[idx].end = new_first_end;
    let new_idx = segments.len();
    segments.push(Segment {
        start: new_second_start,
        end: old_end,
        downloaded: 0,
    });
    Some(new_idx)
}

pub fn parse_content_range_total(header: &str) -> Option<u64> {
    let trimmed = header.trim();
    let (_, total_part) = trimmed.rsplit_once('/')?;
    let total_str = total_part.trim();
    if total_str == "*" {
        return None;
    }
    total_str.parse::<u64>().ok()
}

pub fn save_meta(meta: &FastDlMeta, meta_path: &Path) -> std::io::Result<()> {
    let json = serde_json::to_string(meta)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::config::atomic_write(meta_path, json.as_bytes())
}

pub fn load_meta(target_path: &Path) -> Option<FastDlMeta> {
    let mp = meta_path_for(target_path);
    let raw = fs::read_to_string(mp).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn cleanup_temp_files(target_path: &Path) {
    let _ = fs::remove_file(part_path_for(target_path));
    let _ = fs::remove_file(meta_path_for(target_path));
}

fn parse_url_parts(url: &str) -> Result<(bool, String, u16, String), String> {
    let trimmed = url.trim();
    let without_fragment = trimmed.split('#').next().unwrap_or(trimmed);
    let (is_https, rest, default_port) = if let Some(r) = without_fragment.strip_prefix("https://") {
        (true, r, 443u16)
    } else if let Some(r) = without_fragment.strip_prefix("http://") {
        (false, r, 80u16)
    } else {
        return Err("Only http/https URLs are supported".to_string());
    };

    let split_idx = rest.find(['/', '?']);
    let (authority, path) = match split_idx {
        Some(idx) if rest.as_bytes()[idx] == b'?' => (&rest[..idx], format!("/{}", &rest[idx..])),
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    if authority.contains('@') {
        return Err("Userinfo in URL authority is not supported".to_string());
    }
    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err("Unclosed IPv6 host bracket".to_string());
        };
        let ipv6_host = &after_open[..close_idx];
        let rem = &after_open[close_idx + 1..];
        let port = if rem.is_empty() {
            default_port
        } else if let Some(port_s) = rem.strip_prefix(':') {
            port_s
                .parse::<u16>()
                .map_err(|_| "Invalid port in IPv6 URL".to_string())?
        } else {
            return Err("Invalid characters after IPv6 host".to_string());
        };
        (ipv6_host.to_string(), port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        let port_num = p
            .parse::<u16>()
            .map_err(|_| "Invalid port in URL".to_string())?;
        (h.to_string(), port_num)
    } else {
        (authority.to_string(), default_port)
    };
    if host.is_empty() {
        return Err("Empty host in URL".to_string());
    }
    Ok((is_https, host, port, path))
}

fn open_session(proxy_port: Option<u16>, user_agent: Option<&str>) -> Result<WinHttpHandle, String> {
    unsafe {
        let ua_h = HSTRING::from(user_agent.unwrap_or("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) KryonWeb/2.0 Edg/130.0.0.0"));
        let session_raw = if let Some(port) = proxy_port {
            let proxy_h = HSTRING::from(format!("http=127.0.0.1:{port};https=127.0.0.1:{port}"));
            let bypass = w!("<-loopback>");
            WinHttpOpen(
                &ua_h,
                WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                &proxy_h,
                bypass,
                0,
            )
        } else {
            WinHttpOpen(
                &ua_h,
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                None,
                None,
                0,
            )
        };
        if session_raw.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(session_raw);
        let _ = WinHttpSetTimeouts(session.0, 8_000, 10_000, 15_000, 30_000);
        Ok(session)
    }
}

fn open_request(
    session: &WinHttpHandle,
    method: &str,
    url: &str,
    cookies: Option<&str>,
    referer: Option<&str>,
    range_header: Option<&str>,
) -> Result<(WinHttpHandle, WinHttpHandle), String> {
    let (is_https, host, port, path_and_query) = parse_url_parts(url)?;
    unsafe {
        let host_w = HSTRING::from(&host);
        let conn_raw = WinHttpConnect(session.0, &host_w, port, 0);
        if conn_raw.is_null() {
            return Err(format!("WinHttpConnect failed for {host}:{port}"));
        }
        let conn = WinHttpHandle(conn_raw);

        let method_w = HSTRING::from(method);
        let path_w = HSTRING::from(path_and_query);
        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            Default::default()
        };
        let req_raw = WinHttpOpenRequest(
            conn.0,
            &method_w,
            &path_w,
            None,
            PCWSTR::null(),
            ptr::null(),
            flags,
        );
        if req_raw.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let req = WinHttpHandle(req_raw);

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_le_bytes();
        let _ = WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));

        if let Some(c) = cookies.filter(|s| !s.is_empty()) {
            add_header(&req, "Cookie", c);
        }
        if let Some(r) = referer.filter(|s| !s.is_empty()) {
            add_header(&req, "Referer", r);
        }
        if let Some(rng) = range_header {
            add_header(&req, "Range", rng);
        }
        Ok((conn, req))
    }
}

unsafe fn add_header(req: &WinHttpHandle, name: &str, value: &str) {
    let line: Vec<u16> = format!("{name}: {value}\r\n").encode_utf16().collect();
    let _ = WinHttpAddRequestHeaders(
        req.0,
        &line,
        WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
    );
}

unsafe fn query_status(req: &WinHttpHandle) -> u32 {
    let mut status: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    let _ = WinHttpQueryHeaders(
        req.0,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        None,
        Some(&mut status as *mut _ as *mut c_void),
        &mut len,
        ptr::null_mut(),
    );
    status
}

unsafe fn query_header_string(req: &WinHttpHandle, query: u32) -> Option<String> {
    let mut buf = vec![0u16; 512];
    let mut byte_len = (buf.len() * 2) as u32;
    WinHttpQueryHeaders(
        req.0,
        query,
        None,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut byte_len,
        ptr::null_mut(),
    )
    .ok()?;
    let chars = (byte_len as usize) / 2;
    let s = String::from_utf16_lossy(&buf[..chars.min(buf.len())]);
    let trimmed = s.trim_matches('\0').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn probe_url(
    url: &str,
    cookies: Option<&str>,
    referer: Option<&str>,
    user_agent: Option<&str>,
    proxy_port: Option<u16>,
) -> Result<ProbeInfo, String> {
    let session = open_session(proxy_port, user_agent)?;

    // Fast path: HEAD request
    if let Ok((_conn, req)) = open_request(&session, "HEAD", url, cookies, referer, None) {
        let sent = unsafe {
            WinHttpSendRequest(req.0, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(req.0, ptr::null_mut()).is_ok()
        };
        if sent {
            let status = unsafe { query_status(&req) };
            if (200..300).contains(&status) {
                let accept_ranges = unsafe { query_header_string(&req, WINHTTP_QUERY_ACCEPT_RANGES) };
                let supports_ranges = accept_ranges
                    .as_deref()
                    .map(|v| v.to_ascii_lowercase().contains("bytes"))
                    .unwrap_or(false);
                let total_bytes = unsafe { query_header_string(&req, WINHTTP_QUERY_CONTENT_LENGTH) }
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let etag = unsafe { query_header_string(&req, WINHTTP_QUERY_ETAG) };
                let last_modified = unsafe { query_header_string(&req, WINHTTP_QUERY_LAST_MODIFIED) };
                if supports_ranges && total_bytes > 0 {
                    return Ok(ProbeInfo {
                        total_bytes,
                        supports_ranges: true,
                        etag,
                        last_modified,
                    });
                }
            }
        }
    }

    // Fallback probe: GET with Range: bytes=0-0 (handles servers that block HEAD or omit Accept-Ranges)
    let (_conn, req) = open_request(&session, "GET", url, cookies, referer, Some("bytes=0-0"))?;
    unsafe {
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)
            .map_err(|e| format!("Probe send failed: {e}"))?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())
            .map_err(|e| format!("Probe receive failed: {e}"))?;
    }
    let status = unsafe { query_status(&req) };
    let etag = unsafe { query_header_string(&req, WINHTTP_QUERY_ETAG) };
    let last_modified = unsafe { query_header_string(&req, WINHTTP_QUERY_LAST_MODIFIED) };
    if status == 206 {
        let total_bytes = unsafe { query_header_string(&req, WINHTTP_QUERY_CONTENT_RANGE) }
            .and_then(|h| parse_content_range_total(&h))
            .unwrap_or(0);
        return Ok(ProbeInfo {
            total_bytes,
            supports_ranges: total_bytes > 0,
            etag,
            last_modified,
        });
    }
    let total_bytes = unsafe { query_header_string(&req, WINHTTP_QUERY_CONTENT_LENGTH) }
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    Ok(ProbeInfo {
        total_bytes,
        supports_ranges: false,
        etag,
        last_modified,
    })
}

struct SharedWork {
    segments: Vec<Segment>,
    active: Vec<bool>,
    last_meta_flush: Instant,
}

fn pick_next_segment(work: &Mutex<SharedWork>) -> Option<(usize, u64, u64)> {
    let mut g = work.lock().ok()?;
    // 1. First pick any unfinished inactive segment
    for i in 0..g.segments.len() {
        let is_active = g.active.get(i).copied().unwrap_or(false);
        if !is_active && !g.segments[i].is_done() {
            if i >= g.active.len() {
                g.active.resize(i + 1, false);
            }
            g.active[i] = true;
            let seg = &g.segments[i];
            return Some((i, seg.current_offset(), seg.end));
        }
    }
    // 2. Otherwise try dynamic work-stealing from the largest active segment
    let new_idx = {
        let SharedWork { segments, active, .. } = &mut *g;
        try_steal_segment(segments, active)?
    };
    if new_idx >= g.active.len() {
        g.active.resize(new_idx + 1, false);
    }
    g.active[new_idx] = true;
    let seg = &g.segments[new_idx];
    Some((new_idx, seg.current_offset(), seg.end))
}

fn take_meta_snapshot_if_due(
    work: &mut SharedWork,
    meta_template: &FastDlMeta,
    force: bool,
) -> Option<FastDlMeta> {
    if !force && work.last_meta_flush.elapsed() < META_FLUSH_INTERVAL {
        return None;
    }
    work.last_meta_flush = Instant::now();
    let mut meta = meta_template.clone();
    meta.segments = work.segments.clone();
    Some(meta)
}

fn flush_meta_if_due(
    work: &Mutex<SharedWork>,
    meta_template: &FastDlMeta,
    meta_path: &Path,
    force: bool,
) {
    let snap = work
        .lock()
        .ok()
        .and_then(|mut g| take_meta_snapshot_if_due(&mut g, meta_template, force));
    if let Some(meta) = snap {
        let _ = save_meta(&meta, meta_path);
    }
}

fn flush_write_buf(file: &File, write_buf: &mut Vec<u8>, write_offset: &mut u64) -> std::io::Result<()> {
    if write_buf.is_empty() {
        return Ok(());
    }
    file.seek_write(write_buf, *write_offset)?;
    *write_offset += write_buf.len() as u64;
    write_buf.clear();
    Ok(())
}

fn run_segment_worker(
    req_cfg: &FastDlRequest,
    part_path: &Path,
    meta_path: &Path,
    meta_template: &FastDlMeta,
    job: &FastDlJob,
    work: &Mutex<SharedWork>,
    limiter: &SpeedLimiter,
) -> Result<(), String> {
    let file = OpenOptions::new()
        .write(true)
        .open(part_path)
        .map_err(|e| format!("Failed to open part file: {e}"))?;
    let session = open_session(req_cfg.proxy_port, req_cfg.user_agent.as_deref())?;

    while !job.is_canceled() && !job.is_paused() {
        let Some((seg_idx, start_offset, initial_end)) = pick_next_segment(work) else {
            break;
        };

        let range_hdr = format!("bytes={start_offset}-{initial_end}");
        let open_res = open_request(
            &session,
            "GET",
            &req_cfg.url,
            req_cfg.cookies.as_deref(),
            req_cfg.referer.as_deref(),
            Some(&range_hdr),
        );
        let (_conn, req) = match open_res {
            Ok(pair) => pair,
            Err(err) => {
                if let Ok(mut g) = work.lock() {
                    if seg_idx < g.active.len() {
                        g.active[seg_idx] = false;
                    }
                }
                flush_meta_if_due(work, meta_template, meta_path, true);
                return Err(err);
            }
        };

        let sent = unsafe {
            WinHttpSendRequest(req.0, None, None, 0, 0, 0)
                .and_then(|_| WinHttpReceiveResponse(req.0, ptr::null_mut()))
        };
        if let Err(err) = sent {
            if let Ok(mut g) = work.lock() {
                if seg_idx < g.active.len() {
                    g.active[seg_idx] = false;
                }
            }
            flush_meta_if_due(work, meta_template, meta_path, true);
            return Err(format!("Range request failed: {err}"));
        }

        let status = unsafe { query_status(&req) };
        if status != 206 {
            if let Ok(mut g) = work.lock() {
                if seg_idx < g.active.len() {
                    g.active[seg_idx] = false;
                }
            }
            flush_meta_if_due(work, meta_template, meta_path, true);
            return Err(format!("Server returned HTTP {status} instead of 206 Partial Content"));
        }

        let mut cur_offset = start_offset;
        let mut write_offset = start_offset;
        let mut write_buf = Vec::with_capacity(WRITE_BUF_SIZE);
        let mut buf = vec![0u8; CHUNK_BUF_SIZE];
        loop {
            if job.is_canceled() || job.is_paused() {
                break;
            }
            let seg_end = {
                let Ok(g) = work.lock() else { break };
                g.segments[seg_idx].end
            };
            if cur_offset > seg_end {
                break;
            }
            let max_need = ((seg_end - cur_offset) + 1).min(CHUNK_BUF_SIZE as u64) as u32;
            let mut read: u32 = 0;
            let read_ok = unsafe {
                WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, max_need, &mut read)
            };
            if read_ok.is_err() {
                let _ = flush_write_buf(&file, &mut write_buf, &mut write_offset);
                if let Ok(mut g) = work.lock() {
                    if seg_idx < g.active.len() {
                        g.active[seg_idx] = false;
                    }
                }
                flush_meta_if_due(work, meta_template, meta_path, true);
                return Err("WinHttpReadData failed during segment download".to_string());
            }
            if read == 0 {
                break;
            }
            write_buf.extend_from_slice(&buf[..read as usize]);
            cur_offset += read as u64;
            job.received.fetch_add(read as u64, Ordering::Relaxed);
            limiter.wait(read as u64);

            let flushed = if write_buf.len() >= WRITE_BUF_SIZE || cur_offset > seg_end {
                flush_write_buf(&file, &mut write_buf, &mut write_offset)
            } else {
                Ok(())
            };
            if let Err(e) = flushed {
                if let Ok(mut g) = work.lock() {
                    if seg_idx < g.active.len() {
                        g.active[seg_idx] = false;
                    }
                }
                flush_meta_if_due(work, meta_template, meta_path, true);
                return Err(format!("Disk write failed: {e}"));
            }

            let snap = if let Ok(mut g) = work.lock() {
                g.segments[seg_idx].downloaded = write_offset.saturating_sub(g.segments[seg_idx].start);
                job.update_segments_snapshot(&g.segments);
                take_meta_snapshot_if_due(&mut g, meta_template, false)
            } else {
                None
            };
            if let Some(meta) = snap {
                let _ = save_meta(&meta, meta_path);
            }
        }

        if let Err(e) = flush_write_buf(&file, &mut write_buf, &mut write_offset) {
            if let Ok(mut g) = work.lock() {
                if seg_idx < g.active.len() {
                    g.active[seg_idx] = false;
                }
            }
            flush_meta_if_due(work, meta_template, meta_path, true);
            return Err(format!("Disk write failed: {e}"));
        }

        if let Ok(mut g) = work.lock() {
            g.segments[seg_idx].downloaded = write_offset.saturating_sub(g.segments[seg_idx].start);
            if seg_idx < g.active.len() {
                g.active[seg_idx] = false;
            }
            job.update_segments_snapshot(&g.segments);
        }
    }

    Ok(())
}

pub fn run_fast_download(req: FastDlRequest, job: Arc<FastDlJob>) -> FastDlOutcome {
    let total_bytes = req.probe.total_bytes;
    let part_path = part_path_for(&req.target_path);
    let meta_path = meta_path_for(&req.target_path);

    if let Some(parent) = req.target_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let initial_segments = if let Some(ref meta) = req.existing_meta {
        if meta.total_bytes == total_bytes && !meta.segments.is_empty() && part_path.is_file() {
            meta.segments.clone()
        } else {
            build_initial_segments(total_bytes, req.num_connections.max(1))
        }
    } else {
        build_initial_segments(total_bytes, req.num_connections.max(1))
    };

    let already_done: u64 = initial_segments.iter().map(|s| s.downloaded).sum();
    job.received.store(already_done, Ordering::Relaxed);
    job.total.store(total_bytes, Ordering::Relaxed);

    // Pre-allocate or open existing .part file
    let init_file_res: std::io::Result<File> = if req.existing_meta.is_some() && part_path.is_file() {
        OpenOptions::new().write(true).open(&part_path)
    } else {
        let f = File::create(&part_path);
        match f {
            Ok(file) => file.set_len(total_bytes).map(|_| file),
            Err(e) => Err(e),
        }
    };
    if let Err(e) = init_file_res {
        job.set_state(DownloadState::Interrupted);
        return FastDlOutcome::Failed {
            error: format!("Failed to create part file: {e}"),
            received: already_done,
            total_bytes,
        };
    }

    let meta_template = FastDlMeta {
        url: req.url.clone(),
        target_path: req.target_path.to_string_lossy().to_string(),
        filename: req.filename.clone(),
        total_bytes,
        etag: req.probe.etag.clone(),
        last_modified: req.probe.last_modified.clone(),
        segments: initial_segments.clone(),
    };
    let _ = save_meta(&meta_template, &meta_path);

    let active_len = initial_segments.len();
    job.update_segments_snapshot(&initial_segments);
    let work = Arc::new(Mutex::new(SharedWork {
        segments: initial_segments,
        active: vec![false; active_len],
        last_meta_flush: Instant::now(),
    }));
    let req_arc = Arc::new(req.clone());
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let limiter = Arc::new(SpeedLimiter::new(req.speed_limit_kbps));

    let worker_count = req.num_connections.clamp(1, 16).min(active_len.max(1));
    let mut handles = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let req_c = Arc::clone(&req_arc);
        let pp = part_path.clone();
        let mp = meta_path.clone();
        let mt = meta_template.clone();
        let j = Arc::clone(&job);
        let w = Arc::clone(&work);
        let lim = Arc::clone(&limiter);
        let err_slot = Arc::clone(&first_err);
        handles.push(thread::spawn(move || {
            if let Err(e) = run_segment_worker(&req_c, &pp, &mp, &mt, &j, &w, &lim) {
                if let Ok(mut g) = err_slot.lock() {
                    if g.is_none() {
                        *g = Some(e);
                    }
                }
            }
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    if job.is_canceled() {
        cleanup_temp_files(&req.target_path);
        job.set_state(DownloadState::Canceled);
        return FastDlOutcome::Canceled;
    }

    let (all_done, recv) = {
        flush_meta_if_due(&work, &meta_template, &meta_path, true);
        if let Ok(g) = work.lock() {
            let done = g.segments.iter().all(|s| s.is_done());
            let sum: u64 = g.segments.iter().map(|s| s.downloaded).sum();
            (done, sum)
        } else {
            (false, job.received.load(Ordering::Relaxed))
        }
    };
    job.received.store(recv, Ordering::Relaxed);

    if job.is_paused() {
        job.set_state(DownloadState::Paused);
        return FastDlOutcome::Paused {
            received: recv,
            total_bytes,
        };
    }

    if let Some(err) = first_err.lock().ok().and_then(|g| g.clone()) {
        job.set_state(DownloadState::Interrupted);
        return FastDlOutcome::Failed {
            error: err,
            received: recv,
            total_bytes,
        };
    }

    if !all_done || recv < total_bytes {
        job.set_state(DownloadState::Interrupted);
        return FastDlOutcome::Failed {
            error: "Download incomplete".to_string(),
            received: recv,
            total_bytes,
        };
    }

    // Finalize atomically: replace target if it already exists
    if req.target_path.exists() {
        let _ = fs::remove_file(&req.target_path);
    }
    if let Err(e) = fs::rename(&part_path, &req.target_path) {
        job.set_state(DownloadState::Interrupted);
        return FastDlOutcome::Failed {
            error: format!("Failed to finalize file: {e}"),
            received: recv,
            total_bytes,
        };
    }
    let _ = fs::remove_file(&meta_path);
    job.set_state(DownloadState::Completed);
    FastDlOutcome::Completed {
        path: req.target_path,
        total_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_even_and_remainder_segments() {
        let segs = build_initial_segments(10 * 1024 * 1024 + 3, 6);
        assert_eq!(segs.len(), 6);
        assert_eq!(segs[0].start, 0);
        assert_eq!(segs.last().unwrap().end, 10 * 1024 * 1024 + 2);
        let sum: u64 = segs.iter().map(|s| s.len()).sum();
        assert_eq!(sum, 10 * 1024 * 1024 + 3);
        for w in segs.windows(2) {
            assert_eq!(w[0].end + 1, w[1].start);
        }
    }

    #[test]
    fn parses_content_range_total_safely() {
        assert_eq!(parse_content_range_total("bytes 0-0/123456"), Some(123456));
        assert_eq!(parse_content_range_total("bytes 0-99/*"), None);
        assert_eq!(parse_content_range_total("invalid"), None);
    }

    #[test]
    fn steals_half_of_largest_active_segment() {
        let mut segs = vec![
            Segment {
                start: 0,
                end: 4 * 1024 * 1024 - 1,
                downloaded: 256 * 1024,
            },
            Segment {
                start: 4 * 1024 * 1024,
                end: 5 * 1024 * 1024 - 1,
                downloaded: 1024 * 1024,
            },
        ];
        let active = vec![true, false];
        let new_idx = try_steal_segment(&mut segs, &active).expect("should split");
        assert_eq!(new_idx, 2);
        assert_eq!(segs[0].end + 1, segs[2].start);
        assert_eq!(segs[2].end, 4 * 1024 * 1024 - 1);
        assert_eq!(
            segs[0].remaining() + segs[2].remaining(),
            4 * 1024 * 1024 - 256 * 1024
        );
    }

    #[test]
    fn eligibility_skips_non_http_and_crx() {
        assert!(is_eligible_url("https://example.com/file.zip"));
        assert!(is_eligible_url("http://example.com/installer.exe"));
        assert!(!is_eligible_url("blob:https://example.com/abc"));
        assert!(!is_eligible_url("data:text/plain;base64,abc"));
        assert!(!is_eligible_url(
            "https://clients2.google.com/service/update2/crx?id=abc"
        ));
    }

    #[test]
    fn speed_limiter_zero_is_instant() {
        let lim = SpeedLimiter::new(0);
        let t0 = Instant::now();
        lim.wait(10 * 1024 * 1024);
        assert!(t0.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn meta_save_and_load_round_trip() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_fastdl_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let target = tmp.join("big.bin");
        let meta = FastDlMeta {
            url: "https://example.com/big.bin".to_string(),
            target_path: target.to_string_lossy().to_string(),
            filename: "big.bin".to_string(),
            total_bytes: 4_000_000,
            etag: Some("\"abc\"".to_string()),
            last_modified: None,
            segments: vec![Segment {
                start: 0,
                end: 3_999_999,
                downloaded: 1_000_000,
            }],
        };
        save_meta(&meta, &meta_path_for(&target)).unwrap();
        let loaded = load_meta(&target).expect("load meta");
        assert_eq!(loaded.total_bytes, 4_000_000);
        assert_eq!(loaded.segments[0].downloaded, 1_000_000);
        let _ = fs::remove_dir_all(&tmp);
    }
}
