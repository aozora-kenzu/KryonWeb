use crate::config::{percent_encode, AppConfig};
use crate::crypto::{base64url_encode, dpapi_protect, dpapi_unprotect, sha256, try_random_bytes};
use crate::data::{Bookmark, HistoryEntry};
use crate::http::http_request;
use crate::tab::now_epoch;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::Duration;

const SYNC_FILE_NAME: &str = "kryonweb-sync.json";
const GOOGLE_SCOPES: &str = "openid email profile https://www.googleapis.com/auth/drive.appdata";

/// Kredensial publik Desktop OAuth KryonWeb + Cloudflare Worker `/token` relay.
/// `GOOGLE_CLIENT_SECRET` hanya disimpan di sisi server (Cloudflare Worker secret).
pub const BUILTIN_GOOGLE_CLIENT_ID: &str =
    "319761719954-11gn5jnuuo4dnqv3ca0ahoog0kebaeqb.apps.googleusercontent.com";
pub const BUILTIN_OAUTH_RELAY_URL: &str = "https://kryonweb-auth.botsec.workers.dev";

/// Override opsional saat compile: `KRYONWEB_GOOGLE_CLIENT_ID` & `KRYONWEB_OAUTH_RELAY_URL`.
pub const DEFAULT_GOOGLE_CLIENT_ID: Option<&str> = option_env!("KRYONWEB_GOOGLE_CLIENT_ID");
pub const DEFAULT_OAUTH_RELAY_URL: Option<&str> = option_env!("KRYONWEB_OAUTH_RELAY_URL");

fn token_endpoint() -> String {
    let relay = DEFAULT_OAUTH_RELAY_URL
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(BUILTIN_OAUTH_RELAY_URL);
    format!("{}/token", relay.trim_end_matches('/'))
}

pub fn effective_google_client_id(configured: &str) -> String {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    DEFAULT_GOOGLE_CLIENT_ID
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(BUILTIN_GOOGLE_CLIENT_ID)
        .to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AccountProfile {
    pub name: String,
    pub email: String,
    pub picture_url: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub last_sync_ts: u64,
}

impl AccountProfile {
    pub fn load(path: &Path) -> Option<Self> {
        let encrypted = fs::read(path).ok()?;
        if encrypted.is_empty() {
            return None;
        }
        let plain = dpapi_unprotect(&encrypted).ok()?;
        serde_json::from_slice(&plain).ok()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let plain = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        let encrypted = dpapi_protect(&plain)?;
        crate::config::atomic_write(path, &encrypted).map_err(|e| e.to_string())
    }

    pub fn clear(path: &Path) {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }

    pub fn display_name(&self) -> &str {
        if !self.name.trim().is_empty() {
            self.name.trim()
        } else if !self.email.trim().is_empty() {
            self.email.trim()
        } else {
            "Google Account"
        }
    }
}

/// Unduh foto profil Google (PNG/JPEG/WebP) ke cache lokal di `data/account-avatar.img`.
pub fn download_avatar(picture_url: &str, dest: &Path) -> Result<Vec<u8>, String> {
    let url = picture_url.trim();
    if !url.starts_with("https://") {
        return Err("Invalid avatar URL.".to_string());
    }
    let bytes = crate::http::http_get(url)?;
    if bytes.len() < 64 {
        return Err("Avatar response is too small.".to_string());
    }
    let _ = crate::config::atomic_write(dest, &bytes);
    Ok(bytes)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SyncPayload {
    pub updated_at: u64,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub theme_id: String,
    pub wallpaper_id: String,
    pub search_engine: String,
    pub language: String,
}

impl SyncPayload {
    pub fn from_local(bookmarks: &[Bookmark], history: &[HistoryEntry], cfg: &AppConfig) -> Self {
        Self {
            updated_at: now_epoch(),
            bookmarks: bookmarks.to_vec(),
            history: history.iter().take(300).cloned().collect(),
            theme_id: cfg.theme_id.clone(),
            wallpaper_id: cfg.wallpaper_id.clone(),
            search_engine: cfg.search_engine.clone(),
            language: cfg.language.clone(),
        }
    }

    pub fn merge_with(&mut self, remote: &SyncPayload) {
        for bm in &remote.bookmarks {
            if !self.bookmarks.iter().any(|b| b.url.eq_ignore_ascii_case(&bm.url)) {
                self.bookmarks.push(bm.clone());
            }
        }
        for h in &remote.history {
            if !self.history.iter().any(|x| x.url.eq_ignore_ascii_case(&h.url)) {
                self.history.push(h.clone());
            }
        }
        self.history.sort_by(|a, b| b.visited_at.cmp(&a.visited_at));
        self.history.truncate(500);

        if remote.updated_at > self.updated_at {
            if !remote.theme_id.is_empty() {
                self.theme_id = remote.theme_id.clone();
            }
            if !remote.wallpaper_id.is_empty() {
                self.wallpaper_id = remote.wallpaper_id.clone();
            }
            if !remote.search_engine.is_empty() {
                self.search_engine = remote.search_engine.clone();
            }
            if !remote.language.is_empty() {
                self.language = remote.language.clone();
            }
            self.updated_at = remote.updated_at;
        }
    }
}

pub fn build_google_auth_url(client_id: &str, redirect_uri: &str, state: &str, code_challenge: &str) -> String {
    format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
        percent_encode(client_id.trim()),
        percent_encode(redirect_uri),
        percent_encode(GOOGLE_SCOPES),
        percent_encode(state),
        percent_encode(code_challenge),
    )
}

/// Bind loopback HTTP listener untuk menangkap OAuth redirect PKCE dari browser.
pub fn prepare_google_oauth(client_id: &str) -> Result<(String, TcpListener, String, String, String), String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("Google OAuth Client ID is not configured yet.".to_string());
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to start local OAuth callback listener: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let verifier = base64url_encode(&try_random_bytes(32)?);
    let challenge = base64url_encode(&sha256(verifier.as_bytes()));
    let state = base64url_encode(&try_random_bytes(16)?);
    let auth_url = build_google_auth_url(cid, &redirect_uri, &state, &challenge);
    Ok((auth_url, listener, redirect_uri, verifier, state))
}

pub fn complete_google_oauth(
    client_id: String,
    listener: TcpListener,
    redirect_uri: String,
    code_verifier: String,
    expected_state: String,
) -> Result<AccountProfile, String> {
    listener.set_nonblocking(true).ok();
    let deadline = std::time::Instant::now() + Duration::from_secs(180);
    let mut stream = loop {
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() >= deadline {
                    return Err("Sign-in timed out after 3 minutes. Please try again.".to_string());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(format!("OAuth callback failed: {e}")),
        }
    };
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));

    let mut req_buf = [0u8; 4096];
    let n = stream.read(&mut req_buf).unwrap_or(0);
    let req_text = String::from_utf8_lossy(&req_buf[..n]);
    let first_line = req_text.lines().next().unwrap_or("");
    let path_query = first_line.split_whitespace().nth(1).unwrap_or("");
    let query = path_query.split_once('?').map(|x| x.1).unwrap_or("");

    let mut code = String::new();
    let mut state = String::new();
    let mut oauth_err = String::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "code" => code = percent_decode(v),
                "state" => state = percent_decode(v),
                "error" => oauth_err = percent_decode(v),
                _ => {}
            }
        }
    }

    let ok_html = "<!doctype html><html><body style=\"background:#0d1117;color:#e6edf3;font-family:'Segoe UI',sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2>Signed in to KryonWeb</h2><p style=\"color:#8b949e\">You can close this tab and return to KryonWeb Settings.</p></div></body></html>";
    let err_html = "<!doctype html><html><body style=\"background:#0d1117;color:#e6edf3;font-family:'Segoe UI',sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2 style=\"color:#f85149\">Sign-in cancelled</h2><p style=\"color:#8b949e\">Return to KryonWeb Settings to try again.</p></div></body></html>";
    let is_ok = oauth_err.is_empty() && !code.is_empty() && state == expected_state;
    let body = if is_ok { ok_html } else { err_html };
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();

    if !oauth_err.is_empty() {
        return Err(format!("Google sign-in error: {oauth_err}"));
    }
    if code.is_empty() || state != expected_state {
        return Err("Invalid OAuth callback response or state mismatch.".to_string());
    }

    let form = format!(
        "code={}&client_id={}&redirect_uri={}&grant_type=authorization_code&code_verifier={}",
        percent_encode(&code),
        percent_encode(&client_id),
        percent_encode(&redirect_uri),
        percent_encode(&code_verifier),
    );
    let tok_url = token_endpoint();
    let (status, bytes) = http_request(
        "POST",
        &tok_url,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(form.as_bytes()),
    )?;
    if status >= 400 {
        return Err(format!("Token exchange failed (HTTP {status})"));
    }
    let tok: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid token JSON: {e}"))?;
    let access_token = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let refresh_token = tok
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = tok.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
    if access_token.is_empty() {
        return Err("Google returned an empty access token.".to_string());
    }

    let auth_hdr = format!("Bearer {access_token}");
    let (u_status, u_bytes) = http_request(
        "GET",
        "https://www.googleapis.com/oauth2/v3/userinfo",
        &[("Authorization", &auth_hdr)],
        None,
    )?;
    let (name, email, picture_url) = if u_status < 400 {
        let info: serde_json::Value = serde_json::from_slice(&u_bytes).unwrap_or_default();
        (
            info.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            info.get("email").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            info.get("picture").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        )
    } else {
        (String::new(), String::new(), String::new())
    };

    Ok(AccountProfile {
        name,
        email,
        picture_url,
        access_token,
        refresh_token,
        expires_at: now_epoch() + expires_in.saturating_sub(60),
        last_sync_ts: 0,
    })
}

fn refresh_access_token(profile: &mut AccountProfile, client_id: &str) -> Result<(), String> {
    if now_epoch() < profile.expires_at && !profile.access_token.is_empty() {
        return Ok(());
    }
    if profile.refresh_token.is_empty() {
        return Err("Session expired. Please sign in with Google again.".to_string());
    }
    let form = format!(
        "client_id={}&refresh_token={}&grant_type=refresh_token",
        percent_encode(client_id),
        percent_encode(&profile.refresh_token),
    );
    let tok_url = token_endpoint();
    let (status, bytes) = http_request(
        "POST",
        &tok_url,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(form.as_bytes()),
    )?;
    if status >= 400 {
        return Err(format!("Token refresh failed (HTTP {status})"));
    }
    let tok: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let new_token = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if new_token.is_empty() {
        return Err("Empty refreshed access token.".to_string());
    }
    let expires_in = tok.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
    profile.access_token = new_token;
    profile.expires_at = now_epoch() + expires_in.saturating_sub(60);
    Ok(())
}

/// Sinkronisasi bookmark, riwayat, dan preferensi ke Google Drive `appDataFolder`.
pub fn sync_with_google_drive(
    profile: &mut AccountProfile,
    client_id: &str,
    mut local: SyncPayload,
) -> Result<SyncPayload, String> {
    refresh_access_token(profile, client_id)?;
    let auth_hdr = format!("Bearer {}", profile.access_token);

    let list_url = format!(
        "https://www.googleapis.com/drive/v3/files?spaces=appDataFolder&q=name%3D%27{}%27&fields=files(id,name)",
        SYNC_FILE_NAME
    );
    let (l_status, l_bytes) = http_request("GET", &list_url, &[("Authorization", &auth_hdr)], None)?;
    if l_status >= 400 {
        return Err(format!("Google Drive list failed (HTTP {l_status})"));
    }
    let list_json: serde_json::Value = serde_json::from_slice(&l_bytes).unwrap_or_default();
    let existing_id = list_json
        .get("files")
        .and_then(|f| f.as_array())
        .and_then(|a| a.first())
        .and_then(|obj| obj.get("id"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    if let Some(ref fid) = existing_id {
        let dl_url = format!("https://www.googleapis.com/drive/v3/files/{fid}?alt=media");
        if let Ok((d_status, d_bytes)) = http_request("GET", &dl_url, &[("Authorization", &auth_hdr)], None) {
            if d_status < 400 {
                if let Ok(remote) = serde_json::from_slice::<SyncPayload>(&d_bytes) {
                    local.merge_with(&remote);
                }
            }
        }
    }

    let json_body = serde_json::to_vec(&local).map_err(|e| e.to_string())?;
    if let Some(fid) = existing_id {
        let up_url = format!("https://www.googleapis.com/upload/drive/v3/files/{fid}?uploadType=media");
        let (u_status, _) = http_request(
            "PATCH",
            &up_url,
            &[("Authorization", &auth_hdr), ("Content-Type", "application/json")],
            Some(&json_body),
        )?;
        if u_status >= 400 {
            return Err(format!("Google Drive update failed (HTTP {u_status})"));
        }
    } else {
        let boundary = "kryonweb_sync_boundary";
        let meta = format!(r#"{{"name":"{SYNC_FILE_NAME}","parents":["appDataFolder"]}}"#);
        let mut mp = Vec::new();
        mp.extend_from_slice(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n").as_bytes());
        mp.extend_from_slice(format!("--{boundary}\r\nContent-Type: application/json\r\n\r\n").as_bytes());
        mp.extend_from_slice(&json_body);
        mp.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let ctype = format!("multipart/related; boundary={boundary}");
        let (c_status, _) = http_request(
            "POST",
            "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart",
            &[("Authorization", &auth_hdr), ("Content-Type", &ctype)],
            Some(&mp),
        )?;
        if c_status >= 400 {
            return Err(format!("Google Drive upload failed (HTTP {c_status})"));
        }
    }

    profile.last_sync_ts = now_epoch();
    Ok(local)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_google_pkce_auth_url() {
        let u = build_google_auth_url("cid.apps.googleusercontent.com", "http://127.0.0.1:9999/callback", "st", "ch");
        assert!(u.contains("client_id=cid.apps.googleusercontent.com"));
        assert!(u.contains("code_challenge=ch"));
        assert!(u.contains("code_challenge_method=S256"));
        assert!(u.contains("drive.appdata"));
    }

    #[test]
    fn uses_builtin_client_id_and_relay_endpoint() {
        assert_eq!(
            effective_google_client_id(""),
            "319761719954-11gn5jnuuo4dnqv3ca0ahoog0kebaeqb.apps.googleusercontent.com"
        );
        assert_eq!(
            token_endpoint(),
            "https://kryonweb-auth.botsec.workers.dev/token"
        );
    }

    #[test]
    fn merges_sync_payload_deduplicated() {
        let mut local = SyncPayload {
            updated_at: 10,
            bookmarks: vec![Bookmark { title: "A".into(), url: "https://a.test".into(), folder: String::new(), added_at: 1 }],
            history: vec![],
            theme_id: "kryon".into(),
            ..Default::default()
        };
        let remote = SyncPayload {
            updated_at: 20,
            bookmarks: vec![
                Bookmark { title: "A dup".into(), url: "https://A.TEST".into(), folder: String::new(), added_at: 2 },
                Bookmark { title: "B".into(), url: "https://b.test".into(), folder: String::new(), added_at: 3 },
            ],
            theme_id: "ocean".into(),
            ..Default::default()
        };
        local.merge_with(&remote);
        assert_eq!(local.bookmarks.len(), 2);
        assert_eq!(local.theme_id, "ocean");
    }
}
