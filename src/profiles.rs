use crate::config::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const DEFAULT_PROFILE_ID: &str = "default";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub color_idx: usize,
}

fn is_reserved_windows_name(s: &str) -> bool {
    matches!(
        s,
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

pub fn sanitize_profile_id(input: &str) -> Option<String> {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in input.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if matches!(ch, '-' | '_' | ' ') {
            if ch == '_' {
                slug.push('_');
                prev_dash = false;
            } else if !prev_dash && !slug.is_empty() {
                slug.push('-');
                prev_dash = true;
            }
        }
        if slug.len() >= 32 {
            break;
        }
    }
    let clean = slug.trim_matches(|c| c == '-' || c == '_').to_string();
    if clean.is_empty()
        || clean == DEFAULT_PROFILE_ID
        || clean == "."
        || clean == ".."
        || is_reserved_windows_name(&clean)
    {
        return None;
    }
    Some(clean)
}

pub fn parse_profile_arg() -> Option<String> {
    for arg in std::env::args().skip(1) {
        if let Some(val) = arg.strip_prefix("--profile=") {
            return sanitize_profile_id(val);
        }
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct ProfileStore {
    pub profiles: Vec<BrowserProfile>,
}

impl ProfileStore {
    pub fn load(base_data_dir: &Path) -> Self {
        let path = base_data_dir.join("profiles.json");
        let mut profiles: Vec<BrowserProfile> = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        // Keep default profile strictly at index 0
        profiles.retain(|p| p.id == DEFAULT_PROFILE_ID || sanitize_profile_id(&p.id).is_some());
        if let Some(pos) = profiles.iter().position(|p| p.id == DEFAULT_PROFILE_ID) {
            if pos != 0 {
                let def = profiles.remove(pos);
                profiles.insert(0, def);
            }
        } else {
            profiles.insert(
                0,
                BrowserProfile {
                    id: DEFAULT_PROFILE_ID.to_string(),
                    name: "Default".to_string(),
                    color_idx: 0,
                },
            );
        }

        Self { profiles }
    }

    pub fn save(&self, base_data_dir: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(&self.profiles)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write(&base_data_dir.join("profiles.json"), json.as_bytes())
    }

    pub fn display_name(&self, id: &str) -> String {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                if id == DEFAULT_PROFILE_ID {
                    "Default".to_string()
                } else {
                    id.to_string()
                }
            })
    }

    pub fn create_profile(&mut self, name: &str) -> Result<BrowserProfile, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Profile name cannot be empty.".to_string());
        }
        let base_slug = sanitize_profile_id(trimmed).unwrap_or_else(|| "profile".to_string());
        let mut slug = base_slug.clone();
        let mut suffix = 2u32;
        while self.profiles.iter().any(|p| p.id == slug) {
            let suffix_str = format!("-{suffix}");
            let max_base = 32usize.saturating_sub(suffix_str.len());
            let prefix: String = base_slug.chars().take(max_base).collect();
            slug = format!("{prefix}{suffix_str}");
            suffix += 1;
        }
        let profile = BrowserProfile {
            id: slug,
            name: trimmed.to_string(),
            color_idx: self.profiles.len() % 8,
        };
        self.profiles.push(profile.clone());
        Ok(profile)
    }

    pub fn profile_dir(base_data_dir: &Path, id: &str) -> std::path::PathBuf {
        if id == DEFAULT_PROFILE_ID {
            base_data_dir.to_path_buf()
        } else if let Some(clean) = sanitize_profile_id(id) {
            base_data_dir.join("profiles").join(clean)
        } else {
            base_data_dir.to_path_buf()
        }
    }

    pub fn delete_profile(&mut self, id: &str, base_data_dir: &Path) -> Result<(), String> {
        if id == DEFAULT_PROFILE_ID {
            return Err("The Default profile cannot be deleted.".to_string());
        }
        let Some(clean) = sanitize_profile_id(id) else {
            return Err("Invalid profile ID.".to_string());
        };
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != clean);
        if self.profiles.len() == before {
            return Err("Profile not found.".to_string());
        }
        let dir = base_data_dir.join("profiles").join(&clean);
        if dir.is_dir() {
            let _ = fs::remove_dir_all(&dir);
        }
        Ok(())
    }

    pub fn spawn_profile_window(profile_id: &str) -> std::io::Result<()> {
        let exe = std::env::current_exe()?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--new-window");
        if profile_id != DEFAULT_PROFILE_ID {
            if let Some(clean) = sanitize_profile_id(profile_id) {
                cmd.arg(format!("--profile={clean}"));
            }
        }
        cmd.spawn().map(|_| ())
    }

    pub fn spawn_private_window(profile_id: &str, url: Option<&str>) -> std::io::Result<()> {
        let exe = std::env::current_exe()?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--private");
        if profile_id != DEFAULT_PROFILE_ID {
            if let Some(clean) = sanitize_profile_id(profile_id) {
                cmd.arg(format!("--profile={clean}"));
            }
        }
        if let Some(u) = url {
            let trimmed = u.trim();
            if !trimmed.is_empty() && !crate::config::is_internal_url(trimmed) {
                cmd.arg(trimmed);
            }
        }
        cmd.spawn().map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_store_creates_sanitizes_and_protects_default() {
        assert_eq!(sanitize_profile_id("Work Account!"), Some("work-account".into()));
        assert_eq!(sanitize_profile_id("default"), None);
        assert_eq!(sanitize_profile_id("CON"), None);
        assert_eq!(sanitize_profile_id(".."), None);

        let tmp = std::env::temp_dir().join(format!("kryon-profiles-test-{}", std::process::id()));
        let mut store = ProfileStore::load(&tmp);
        assert_eq!(store.profiles[0].id, DEFAULT_PROFILE_ID);

        let p1 = store.create_profile("Work").expect("create Work");
        assert_eq!(p1.id, "work");
        let p2 = store.create_profile("Work").expect("create duplicate Work");
        assert_eq!(p2.id, "work-2");

        assert!(store.delete_profile(DEFAULT_PROFILE_ID, &tmp).is_err());
        store.delete_profile("work", &tmp).expect("delete work");
        assert_eq!(store.display_name("work-2"), "Work");
        let _ = fs::remove_dir_all(&tmp);
    }
}
