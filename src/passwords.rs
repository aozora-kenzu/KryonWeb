use crate::blocker::extract_host;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasswordEntry {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Default)]
pub struct PasswordVault {
    pub entries: Vec<PasswordEntry>,
    pub load_error: Option<String>,
}

impl PasswordVault {
    pub fn load(path: &Path) -> Self {
        let encrypted = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(err) => {
                let bak = crate::config::backup_corrupted_file(path);
                let detail = match bak {
                    Some(b) => format!("Failed to read vault ({err}); backup at {}", b.display()),
                    None => format!("Failed to read vault ({err})"),
                };
                return Self {
                    entries: Vec::new(),
                    load_error: Some(detail),
                };
            }
        };
        if encrypted.is_empty() {
            return Self::default();
        }
        match dpapi_decrypt(&encrypted) {
            Ok(plain) => match serde_json::from_slice(&plain) {
                Ok(entries) => Self {
                    entries,
                    load_error: None,
                },
                Err(err) => {
                    let bak = crate::config::backup_corrupted_file(path);
                    let detail = match bak {
                        Some(b) => format!(
                            "Corrupted password vault ({err}); backup saved to {}",
                            b.file_name().and_then(|n| n.to_str()).unwrap_or("passwords.vault.bak")
                        ),
                        None => format!("Corrupted password vault ({err})"),
                    };
                    Self {
                        entries: Vec::new(),
                        load_error: Some(detail),
                    }
                }
            },
            Err(err) => {
                let bak = crate::config::backup_corrupted_file(path);
                let detail = match bak {
                    Some(b) => format!(
                        "Cannot decrypt password vault on this Windows account ({err}); backup saved to {}",
                        b.file_name().and_then(|n| n.to_str()).unwrap_or("passwords.vault.bak")
                    ),
                    None => format!("Cannot decrypt password vault ({err})"),
                };
                Self {
                    entries: Vec::new(),
                    load_error: Some(detail),
                }
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(ref err) = self.load_error {
            return Err(format!(
                "Refusing to overwrite locked password vault: {err}"
            ));
        }
        let plain = serde_json::to_vec(&self.entries).map_err(|e| e.to_string())?;
        let encrypted = dpapi_encrypt(&plain)?;
        crate::config::atomic_write(path, &encrypted).map_err(|e| e.to_string())
    }

    pub fn add(&mut self, name: String, url: String, username: String, password: String) {
        let next_id = self.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        self.entries.insert(
            0,
            PasswordEntry {
                id: next_id,
                name: if name.trim().is_empty() {
                    url.clone()
                } else {
                    name
                },
                url,
                username,
                password,
            },
        );
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.entries.len() {
            self.entries.remove(index);
        }
    }

    pub fn import_csv(&mut self, csv_text: &str) -> usize {
        let parsed = parse_csv_passwords(csv_text);
        let mut added = 0usize;
        for entry in parsed {
            let exists = self.entries.iter().any(|e| {
                e.url.eq_ignore_ascii_case(&entry.url)
                    && e.username.eq_ignore_ascii_case(&entry.username)
            });
            if !exists {
                self.add(entry.name, entry.url, entry.username, entry.password);
                added += 1;
            }
        }
        added
    }

    #[allow(dead_code)]
    pub fn matching_for_url(&self, url: &str) -> Vec<&PasswordEntry> {
        self.entries
            .iter()
            .filter(|e| entry_matches_url(e, url))
            .collect()
    }
}

fn url_scheme_and_host(url: &str) -> Option<(&'static str, String)> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let scheme = if lower.starts_with("https://") {
        "https"
    } else if lower.starts_with("http://") {
        "http"
    } else {
        return None;
    };
    let host = extract_host(trimmed)?.to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    Some((scheme, host))
}

/// Memverifikasi kecocokan origin secara ketat sebelum autofill:
/// - Tab tujuan wajib berskema `http://` atau `https://`.
/// - Entri `https://` tidak boleh di-autofill ke halaman `http://` (cegah downgrade).
/// - Host tab harus persis sama atau subdomain sah dari host entri (mengabaikan `www.`).
pub fn entry_matches_url(entry: &PasswordEntry, target_url: &str) -> bool {
    let Some((target_scheme, target_host)) = url_scheme_and_host(target_url) else {
        return false;
    };
    let entry_raw = entry.url.trim();
    let (entry_scheme, entry_host) = if let Some((s, h)) = url_scheme_and_host(entry_raw) {
        (Some(s), h)
    } else if !entry_raw.contains("://") {
        let normalized = format!("https://{entry_raw}");
        match url_scheme_and_host(&normalized) {
            Some((_, h)) => (None, h),
            None => return false,
        }
    } else {
        return false;
    };

    if entry_scheme == Some("https") && target_scheme == "http" {
        return false;
    }

    let th_bare = target_host.strip_prefix("www.").unwrap_or(&target_host);
    let eh_bare = entry_host.strip_prefix("www.").unwrap_or(&entry_host);
    if th_bare.is_empty() || eh_bare.is_empty() {
        return false;
    }
    eh_bare == th_bare || th_bare.ends_with(&format!(".{eh_bare}"))
}

pub fn dpapi_encrypt(plain: &[u8]) -> Result<Vec<u8>, String> {
    crate::crypto::dpapi_protect(plain)
}

pub fn dpapi_decrypt(cipher: &[u8]) -> Result<Vec<u8>, String> {
    crate::crypto::dpapi_unprotect(cipher)
}

/// RFC 4180 CSV parser supporting Chrome, Edge, Firefox, and Bitwarden exports.
pub fn parse_csv_passwords(csv: &str) -> Vec<PasswordEntry> {
    let rows = parse_csv_rows(csv.trim_start_matches('\u{FEFF}'));
    if rows.is_empty() {
        return Vec::new();
    }

    let headers: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let find_col = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| names.contains(&h.as_str()))
    };

    let idx_name = find_col(&["name", "title", "label"]);
    let idx_url = find_col(&["url", "login_uri", "website", "uri"]);
    let idx_user = find_col(&["username", "login_username", "user", "email"]);
    let idx_pass = find_col(&["password", "login_password", "pass"]);

    let (Some(u_col), Some(p_col)) = (idx_user, idx_pass) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut id = 1u64;
    for row in rows.iter().skip(1) {
        let username = row.get(u_col).map(|s| s.trim()).unwrap_or("");
        let password = row.get(p_col).map(|s| s.as_str()).unwrap_or("");
        let url = idx_url
            .and_then(|i| row.get(i))
            .map(|s| s.trim())
            .unwrap_or("");
        let name = idx_name
            .and_then(|i| row.get(i))
            .map(|s| s.trim())
            .unwrap_or(url);
        if username.is_empty() && password.is_empty() {
            continue;
        }
        out.push(PasswordEntry {
            id,
            name: if name.is_empty() { url.to_string() } else { name.to_string() },
            url: url.to_string(),
            username: username.to_string(),
            password: password.to_string(),
        });
        id += 1;
    }
    out
}

fn parse_csv_rows(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if !row.iter().all(|c| c.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if !row.iter().all(|c| c.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                other => field.push(other),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

pub fn build_autofill_script(username: &str, password: &str) -> String {
    let u_json = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".to_string());
    let p_json = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(() => {{
  const setVal = (el, val) => {{
    if (!el) return;
    const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
    if (setter) setter.call(el, val); else el.value = val;
    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
  }};
  const pw = document.querySelector('input[type="password"]');
  const user = document.querySelector('input[type="email"], input[name*="user" i], input[name*="email" i], input[autocomplete="username"], input[type="text"]');
  if (user) setVal(user, {u_json});
  if (pw) setVal(pw, {p_json});
  return Boolean(user || pw);
}})()"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chrome_style_csv_with_quotes() {
        let csv = "\u{FEFF}name,url,username,password\n\"My, Site\",https://example.com/login,alice@example.com,\"p@ss\"\"word\"\n";
        let entries = parse_csv_passwords(csv);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "My, Site");
        assert_eq!(entries[0].password, "p@ss\"word");
    }

    #[test]
    fn matches_host_ignoring_www() {
        let mut vault = PasswordVault::default();
        vault.add("GH".into(), "https://www.github.com/login".into(), "u".into(), "p".into());
        assert_eq!(vault.matching_for_url("https://github.com/session").len(), 1);
        assert_eq!(vault.matching_for_url("https://gist.github.com/").len(), 1);
        assert_eq!(vault.matching_for_url("https://evilgithub.com/").len(), 0);
        assert_eq!(vault.matching_for_url("http://github.com/").len(), 0);
        assert_eq!(vault.matching_for_url("file:///C:/github.com").len(), 0);
        assert_eq!(vault.matching_for_url("https://other.com").len(), 0);
    }

    #[test]
    fn corrupt_vault_backs_up_and_refuses_overwrite() {
        let dir = std::env::temp_dir().join(format!(
            "kryonweb_corrupt_vault_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let vault_path = dir.join("passwords.vault");
        fs::write(&vault_path, b"not-valid-dpapi-ciphertext").unwrap();

        let vault = PasswordVault::load(&vault_path);
        assert!(vault.entries.is_empty());
        assert!(vault.load_error.is_some());
        assert!(vault.save(&vault_path).is_err());
        assert_eq!(fs::read(&vault_path).unwrap(), b"not-valid-dpapi-ciphertext");

        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().ends_with(".bak"));
        assert!(has_bak, "expected corrupted vault backup file");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dpapi_round_trip() {
        let secret = b"kryonweb-dpapi-test-secret";
        let enc = dpapi_encrypt(secret).expect("encrypt");
        assert_ne!(enc.as_slice(), secret);
        let dec = dpapi_decrypt(&enc).expect("decrypt");
        assert_eq!(dec.as_slice(), secret);
    }
}
