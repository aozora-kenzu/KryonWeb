use crate::config::atomic_write;
use crate::http::http_get_text;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
pub const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";
pub const SHIELD_REFRESH_SECS: u64 = 7 * 24 * 3600;
const MAX_DNR_RULES: usize = 29_000;
const CSS_CHUNK_SIZE: usize = 80;

const BASELINE_COSMETIC_SELECTORS: &[&str] = &[
    ".adsbygoogle",
    "ins.adsbygoogle",
    "[id^='google_ads_']",
    "[id^='div-gpt-ad']",
    "[class*='sponsored-ad']",
    "[data-ad-slot]",
    "[data-ad-unit]",
    "iframe[src*='doubleclick.net']",
    "iframe[src*='googlesyndication.com']",
    "ytd-ad-slot-renderer",
    "ytd-promoted-sparkles-web-renderer",
    "ytd-display-ad-renderer",
    "ytd-banner-promo-renderer",
    "#player-ads",
    ".ytp-ad-overlay-container",
    ".ytp-ad-text-overlay",
    "tp-yt-paper-dialog ytd-enforcement-message-view-model",
];

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ShieldMeta {
    pub updated_epoch: u64,
    pub dnr_rules: usize,
    pub host_count: usize,
    pub cosmetic_generic: usize,
    pub cosmetic_sites: usize,
    pub has_easylist: bool,
    pub has_easyprivacy: bool,
}

pub struct CompiledShield {
    pub manifest_json: String,
    pub ads_json: String,
    pub hide_css: String,
    pub sites_txt: String,
    pub hosts_txt: String,
    pub license_txt: String,
    pub meta: ShieldMeta,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey {
    action_type: &'static str,
    priority: u32,
    domain_type: Option<&'static str>,
    case_sensitive: bool,
    initiator_domains: Vec<String>,
    excluded_initiator_domains: Vec<String>,
    res_types: Vec<&'static str>,
    excl_res_types: Vec<&'static str>,
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_valid_hostname(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() < 3 || s.len() > 253 || !s.contains('.') {
        return false;
    }
    if s.starts_with('.') || s.ends_with('.') || s.contains("..") {
        return false;
    }
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

fn parse_domain_list(text: &str, sep: char) -> Option<(Vec<String>, Vec<String>)> {
    let mut yes = BTreeSet::new();
    let mut no = BTreeSet::new();
    let mut saw_positive = false;

    for raw in text.split(sep) {
        let trimmed = raw.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            continue;
        }
        let (neg, dom) = if let Some(r) = trimmed.strip_prefix('~') {
            (true, r.trim())
        } else {
            saw_positive = true;
            (false, trimmed.as_str())
        };
        if is_valid_hostname(dom) {
            if neg {
                no.insert(dom.to_string());
            } else {
                yes.insert(dom.to_string());
            }
        }
    }

    if saw_positive && yes.is_empty() {
        return None;
    }
    Some((yes.into_iter().collect(), no.into_iter().collect()))
}

fn map_resource_type(name: &str) -> Option<&'static str> {
    match name {
        "script" => Some("script"),
        "image" => Some("image"),
        "stylesheet" => Some("stylesheet"),
        "object" => Some("object"),
        "xmlhttprequest" => Some("xmlhttprequest"),
        "subdocument" => Some("sub_frame"),
        "ping" => Some("ping"),
        "websocket" => Some("websocket"),
        "font" => Some("font"),
        "media" => Some("media"),
        "other" => Some("other"),
        _ => None,
    }
}

fn is_valid_css_selector(sel: &str) -> bool {
    let s = sel.trim();
    if s.is_empty() || s.len() > 256 {
        return false;
    }
    if s.contains('\x1f') || s.contains('\t') || s.contains('\r') || s.contains('\n') {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    for bad in [
        ":-abp-",
        ":has-text(",
        ":contains(",
        ":matches-",
        ":upward(",
        ":xpath(",
        ":remove(",
        ":style(",
        "{",
        "}",
        "</style>",
    ] {
        if lower.contains(bad) {
            return false;
        }
    }
    true
}

fn split_cosmetic_rule(line: &str) -> Option<(&str, bool, &str)> {
    // Reject extended/scriptlet rules so we never emit invalid CSS
    for extended in ["#?#", "#$#", "#%#", "#@?#", "#@$#", "#@%#"] {
        if line.contains(extended) {
            return Some(("", false, ""));
        }
    }
    if let Some(pos) = line.find("#@#") {
        return Some((&line[..pos], true, line[pos + 3..].trim()));
    }
    if let Some(pos) = line.find("##") {
        return Some((&line[..pos], false, line[pos + 2..].trim()));
    }
    None
}

fn looks_like_abp_options(opts: &str) -> bool {
    !opts.is_empty()
        && opts.len() <= 512
        && opts.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b',' | b'~' | b'=' | b'_' | b'|' | b'-' | b'.')
        })
}

fn pure_abp_domain(pat: &str) -> Option<String> {
    let rest = pat.strip_prefix("||")?;
    let trimmed = rest.strip_suffix('^').unwrap_or(rest);
    if trimmed.contains(['/', '*', '|', ':', '?']) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if is_valid_hostname(&lower) {
        Some(lower)
    } else {
        None
    }
}

fn is_safe_url_filter(pat: &str) -> bool {
    if pat.len() < 4 || pat.len() > 200 {
        return false;
    }
    if pat.starts_with('/') && pat.ends_with('/') {
        // Skip regex filters to stay safely under Chromium's 1,000 regex cap
        return false;
    }
    pat.bytes().all(|b| b.is_ascii() && b > 0x20 && b != 0x7F)
}

fn build_condition_value(
    domain_type: Option<&'static str>,
    case_sensitive: bool,
    initiator_domains: &[String],
    excluded_initiator_domains: &[String],
    res_types: &[&'static str],
    excl_res_types: &[&'static str],
) -> Value {
    let mut cond = serde_json::Map::new();
    if let Some(dt) = domain_type {
        cond.insert("domainType".to_string(), json!(dt));
    }
    if case_sensitive {
        cond.insert("isUrlFilterCaseSensitive".to_string(), json!(true));
    }
    if !initiator_domains.is_empty() {
        cond.insert("initiatorDomains".to_string(), json!(initiator_domains));
    }
    if !excluded_initiator_domains.is_empty() {
        cond.insert(
            "excludedInitiatorDomains".to_string(),
            json!(excluded_initiator_domains),
        );
    }
    if !res_types.is_empty() {
        cond.insert("resourceTypes".to_string(), json!(res_types));
    }
    if !excl_res_types.is_empty() {
        cond.insert("excludedResourceTypes".to_string(), json!(excl_res_types));
    }
    Value::Object(cond)
}

/// Clean-room ABP (`easylist.txt`, `easyprivacy.txt`, `filters.txt`) compiler producing
/// a scriptless Manifest V3 `declarativeNetRequest` extension package (`ads.json` + `hide.css`)
/// plus `hosts.txt` (private tabs) and `sites.txt` (per-site cosmetic CSS).
pub fn compile_abp_lists(
    sources: &[&str],
    builtin_domains: &[&str],
    builtin_patterns: &[&str],
    has_easylist: bool,
    has_easyprivacy: bool,
) -> CompiledShield {
    let mut grouped_domains: BTreeMap<GroupKey, BTreeSet<String>> = BTreeMap::new();
    let mut pure_blocked_hosts: BTreeSet<String> = BTreeSet::new();
    let mut allow_url_rules: Vec<(u32, &'static str, Value)> = Vec::new();
    let mut block_url_rules: Vec<(u32, Value)> = Vec::new();
    let mut seen_url_filters: HashSet<(bool, String)> = HashSet::new();

    let mut generic_seen: HashSet<String> = HashSet::new();
    let mut generic_selectors: Vec<String> = Vec::new();
    for &base_sel in BASELINE_COSMETIC_SELECTORS {
        if generic_seen.insert(base_sel.to_string()) {
            generic_selectors.push(base_sel.to_string());
        }
    }

    let mut site_hide: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut site_show: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut global_cosmetic_exceptions: HashSet<String> = HashSet::new();

    for &src in sources {
        for raw_line in src.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                continue;
            }

            if let Some((where_part, is_exception, sel)) = split_cosmetic_rule(line) {
                if !is_valid_css_selector(sel) {
                    continue;
                }
                if where_part.is_empty() {
                    if is_exception {
                        global_cosmetic_exceptions.insert(sel.to_string());
                    } else if generic_seen.insert(sel.to_string()) {
                        generic_selectors.push(sel.to_string());
                    }
                } else if let Some((yes, no)) = parse_domain_list(where_part, ',') {
                    for d in yes {
                        if is_exception {
                            site_show.entry(d).or_default().insert(sel.to_string());
                        } else {
                            site_hide.entry(d).or_default().insert(sel.to_string());
                        }
                    }
                    if !is_exception {
                        for d in no {
                            site_show.entry(d).or_default().insert(sel.to_string());
                        }
                    }
                }
                continue;
            }

            // Network filter rule
            let (allow, rest) = if let Some(r) = line.strip_prefix("@@") {
                (true, r)
            } else {
                (false, line)
            };

            let (pat, opts) = match rest.rfind('$') {
                Some(idx) if looks_like_abp_options(&rest[idx + 1..]) => {
                    (&rest[..idx], &rest[idx + 1..])
                }
                _ => (rest, ""),
            };
            if pat.is_empty() {
                continue;
            }

            let mut domain_type: Option<&'static str> = None;
            let mut case_sensitive = false;
            let mut initiator_domains: Vec<String> = Vec::new();
            let mut excluded_initiator_domains: Vec<String> = Vec::new();
            let mut yes_types: BTreeSet<&'static str> = BTreeSet::new();
            let mut no_types: BTreeSet<&'static str> = BTreeSet::new();
            let mut allow_all_requests = false;
            let mut important = false;
            let mut skip_rule = false;

            if !opts.is_empty() {
                for raw_opt in opts.split(',') {
                    let opt = raw_opt.trim();
                    if opt.is_empty() {
                        continue;
                    }
                    let (name_raw, val) = match opt.split_once('=') {
                        Some((n, v)) => (n.trim(), v.trim()),
                        None => (opt, ""),
                    };
                    let (neg, name) = if let Some(r) = name_raw.strip_prefix('~') {
                        (true, r.to_ascii_lowercase())
                    } else {
                        (false, name_raw.to_ascii_lowercase())
                    };
                    match name.as_str() {
                        "third-party" | "3p" => {
                            domain_type = Some(if neg { "firstParty" } else { "thirdParty" });
                        }
                        "first-party" | "1p" => {
                            domain_type = Some(if neg { "thirdParty" } else { "firstParty" });
                        }
                        "match-case" => {
                            case_sensitive = !neg;
                        }
                        "domain" => {
                            if let Some((y, n)) = parse_domain_list(val, '|') {
                                initiator_domains = y;
                                excluded_initiator_domains = n;
                            } else {
                                skip_rule = true;
                                break;
                            }
                        }
                        "document" | "doc" => {
                            if allow && !neg {
                                allow_all_requests = true;
                            } else {
                                skip_rule = true;
                                break;
                            }
                        }
                        "generichide" | "elemhide" => {
                            if allow {
                                // Handled safely by skipping network rule generation
                                skip_rule = true;
                                break;
                            }
                            skip_rule = true;
                            break;
                        }
                        "important" if !allow && !neg => {
                            important = true;
                        }
                        other => {
                            if let Some(rt) = map_resource_type(other) {
                                if neg {
                                    no_types.insert(rt);
                                } else {
                                    yes_types.insert(rt);
                                }
                            } else {
                                // Unrecognized modifier (e.g. redirect, csp, popup, badfilter):
                                // skip to prevent dropping constraints and causing false positives.
                                skip_rule = true;
                                break;
                            }
                        }
                    }
                }
            }
            if skip_rule {
                continue;
            }

            let (action_type, priority) = if allow_all_requests {
                ("allowAllRequests", 2)
            } else if allow {
                ("allow", 2)
            } else if important {
                ("block", 3)
            } else {
                ("block", 1)
            };

            let mut res_types: Vec<&'static str> = if allow_all_requests {
                vec!["main_frame", "sub_frame"]
            } else {
                yes_types.into_iter().collect()
            };
            res_types.sort_unstable();

            let mut excl_res_types: Vec<&'static str> = if res_types.is_empty() && !no_types.is_empty() {
                if !allow {
                    no_types.insert("main_frame");
                }
                no_types.into_iter().collect()
            } else {
                Vec::new()
            };
            excl_res_types.sort_unstable();

            if let Some(dom) = pure_abp_domain(pat) {
                if !allow
                    && initiator_domains.is_empty()
                    && res_types.is_empty()
                    && excl_res_types.is_empty()
                {
                    pure_blocked_hosts.insert(dom.clone());
                }
                let key = GroupKey {
                    action_type,
                    priority,
                    domain_type,
                    case_sensitive,
                    initiator_domains,
                    excluded_initiator_domains,
                    res_types,
                    excl_res_types,
                };
                grouped_domains.entry(key).or_default().insert(dom);
                continue;
            }

            if !is_safe_url_filter(pat) {
                continue;
            }
            let dedup_key = (allow, pat.to_string());
            if !seen_url_filters.insert(dedup_key) {
                continue;
            }

            if !allow && res_types.is_empty() && !excl_res_types.contains(&"main_frame") {
                excl_res_types.push("main_frame");
                excl_res_types.sort_unstable();
            }

            let mut cond = build_condition_value(
                domain_type,
                case_sensitive,
                &initiator_domains,
                &excluded_initiator_domains,
                &res_types,
                &excl_res_types,
            );
            if let Value::Object(ref mut map) = cond {
                map.insert("urlFilter".to_string(), json!(pat));
            }
            if allow || allow_all_requests {
                allow_url_rules.push((priority, action_type, cond));
            } else {
                block_url_rules.push((priority, cond));
            }
        }
    }

    // Always merge KryonWeb built-in baseline rules
    let base_key = GroupKey {
        action_type: "block",
        priority: 1,
        domain_type: None,
        case_sensitive: false,
        initiator_domains: Vec::new(),
        excluded_initiator_domains: Vec::new(),
        res_types: Vec::new(),
        excl_res_types: Vec::new(),
    };
    let base_set = grouped_domains.entry(base_key).or_default();
    for &dom in builtin_domains {
        let lower = dom.trim().to_ascii_lowercase();
        if is_valid_hostname(&lower) {
            base_set.insert(lower.clone());
            pure_blocked_hosts.insert(lower);
        }
    }
    for &pat in builtin_patterns {
        let clean = pat.trim();
        if is_safe_url_filter(clean) && seen_url_filters.insert((false, clean.to_string())) {
            let cond = json!({
                "urlFilter": clean,
                "excludedResourceTypes": ["main_frame"]
            });
            block_url_rules.push((1, cond));
        }
    }

    // Build ads.json with sequential IDs 1..=N capped at MAX_DNR_RULES
    let mut dnr_rules: Vec<Value> = Vec::new();
    let mut next_id: u32 = 1;

    // 1. Compact grouped requestDomains rules first (highest coverage per rule ID)
    for (key, domains) in grouped_domains {
        if dnr_rules.len() >= MAX_DNR_RULES {
            break;
        }
        let dom_list: Vec<String> = domains.into_iter().collect();
        if dom_list.is_empty() {
            continue;
        }
        let mut cond = build_condition_value(
            key.domain_type,
            key.case_sensitive,
            &key.initiator_domains,
            &key.excluded_initiator_domains,
            &key.res_types,
            &key.excl_res_types,
        );
        if let Value::Object(ref mut map) = cond {
            map.insert("requestDomains".to_string(), json!(dom_list));
        }
        dnr_rules.push(json!({
            "id": next_id,
            "priority": key.priority,
            "action": { "type": key.action_type },
            "condition": cond
        }));
        next_id += 1;
    }

    // 2. Exception/allow urlFilter rules next (prevents false positives)
    for (priority, action_type, cond) in allow_url_rules {
        if dnr_rules.len() >= MAX_DNR_RULES {
            break;
        }
        dnr_rules.push(json!({
            "id": next_id,
            "priority": priority,
            "action": { "type": action_type },
            "condition": cond
        }));
        next_id += 1;
    }

    // 3. Remaining block urlFilter rules
    for (priority, cond) in block_url_rules {
        if dnr_rules.len() >= MAX_DNR_RULES {
            break;
        }
        dnr_rules.push(json!({
            "id": next_id,
            "priority": priority,
            "action": { "type": "block" },
            "condition": cond
        }));
        next_id += 1;
    }

    let dnr_count = dnr_rules.len();
    let ads_json = serde_json::to_string(&dnr_rules).unwrap_or_else(|_| "[]".to_string());

    // Remove globally excepted cosmetic selectors (#@#.sel)
    if !global_cosmetic_exceptions.is_empty() {
        generic_selectors.retain(|s| !global_cosmetic_exceptions.contains(s));
    }

    // Build chunked generic cosmetic CSS
    let mut hide_css = String::new();
    for chunk in generic_selectors.chunks(CSS_CHUNK_SIZE) {
        hide_css.push_str(&chunk.join(","));
        hide_css.push_str("{display:none!important;visibility:hidden!important;height:0!important;min-height:0!important}\n");
    }

    // Build per-site cosmetic rules file (domain<TAB>hide<TAB>show, Unit Separator \x1f between selectors)
    let mut all_sites: BTreeSet<String> = BTreeSet::new();
    all_sites.extend(site_hide.keys().cloned());
    all_sites.extend(site_show.keys().cloned());
    let mut sites_txt = String::new();
    let mut cosmetic_sites = 0usize;
    for domain in all_sites {
        let hide_list: Vec<&str> = site_hide
            .get(&domain)
            .map(|s| s.iter().map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let show_list: Vec<&str> = site_show
            .get(&domain)
            .map(|s| s.iter().map(|x| x.as_str()).collect())
            .unwrap_or_default();
        if hide_list.is_empty() && show_list.is_empty() {
            continue;
        }
        sites_txt.push_str(&domain);
        sites_txt.push('\t');
        sites_txt.push_str(&hide_list.join("\x1f"));
        sites_txt.push('\t');
        sites_txt.push_str(&show_list.join("\x1f"));
        sites_txt.push('\n');
        cosmetic_sites += 1;
    }

    let hosts_txt = pure_blocked_hosts
        .iter()
        .map(|h| h.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let manifest_json = serde_json::to_string_pretty(&json!({
        "manifest_version": 3,
        "name": "KryonWeb Shield",
        "version": "1.0.0",
        "description": "Built-in EasyList & EasyPrivacy declarativeNetRequest shield for KryonWeb.",
        "permissions": ["declarativeNetRequest"],
        "host_permissions": ["<all_urls>"],
        "declarative_net_request": {
            "rule_resources": [
                {
                    "id": "kryon_shield",
                    "enabled": true,
                    "path": "ads.json"
                }
            ]
        },
        "content_scripts": [
            {
                "matches": ["http://*/*", "https://*/*"],
                "css": ["hide.css"],
                "all_frames": true,
                "run_at": "document_start"
            }
        ]
    }))
    .unwrap_or_default();

    let license_txt = "Filter lists derived from EasyList and EasyPrivacy by The EasyList authors (https://easylist.to/).\nLicensed under Creative Commons Attribution-ShareAlike 3.0 Unported (CC BY-SA 3.0).\nCompiled locally by KryonWeb.\n".to_string();

    let meta = ShieldMeta {
        updated_epoch: now_epoch(),
        dnr_rules: dnr_count,
        host_count: pure_blocked_hosts.len(),
        cosmetic_generic: generic_selectors.len(),
        cosmetic_sites,
        has_easylist,
        has_easyprivacy,
    };

    CompiledShield {
        manifest_json,
        ads_json,
        hide_css,
        sites_txt,
        hosts_txt,
        license_txt,
        meta,
    }
}

pub fn load_shield_meta(shield_dir: &Path) -> Option<ShieldMeta> {
    let raw = fs::read_to_string(shield_dir.join("meta.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_compiled_shield(shield_dir: &Path, compiled: &CompiledShield) -> Result<ShieldMeta, String> {
    fs::create_dir_all(shield_dir).map_err(|e| format!("Failed to create shield folder: {e}"))?;
    atomic_write(&shield_dir.join("manifest.json"), compiled.manifest_json.as_bytes())
        .map_err(|e| format!("Failed to write shield manifest.json: {e}"))?;
    atomic_write(&shield_dir.join("ads.json"), compiled.ads_json.as_bytes())
        .map_err(|e| format!("Failed to write shield ads.json: {e}"))?;
    atomic_write(&shield_dir.join("hide.css"), compiled.hide_css.as_bytes())
        .map_err(|e| format!("Failed to write shield hide.css: {e}"))?;
    atomic_write(&shield_dir.join("sites.txt"), compiled.sites_txt.as_bytes())
        .map_err(|e| format!("Failed to write shield sites.txt: {e}"))?;
    atomic_write(&shield_dir.join("hosts.txt"), compiled.hosts_txt.as_bytes())
        .map_err(|e| format!("Failed to write shield hosts.txt: {e}"))?;
    atomic_write(&shield_dir.join("LICENSE.txt"), compiled.license_txt.as_bytes())
        .map_err(|e| format!("Failed to write shield LICENSE.txt: {e}"))?;
    let meta_json = serde_json::to_string_pretty(&compiled.meta)
        .map_err(|e| format!("Failed to serialize shield meta.json: {e}"))?;
    atomic_write(&shield_dir.join("meta.json"), meta_json.as_bytes())
        .map_err(|e| format!("Failed to write shield meta.json: {e}"))?;
    Ok(compiled.meta.clone())
}

pub fn compile_from_cached_lists(
    shield_dir: &Path,
    raw_dir: &Path,
    custom_filters: &Path,
    use_easylist: bool,
    use_easyprivacy: bool,
) -> Result<ShieldMeta, String> {
    let mut buffers: Vec<String> = Vec::new();
    let mut has_easylist = false;
    let mut has_easyprivacy = false;

    if use_easylist {
        if let Ok(txt) = fs::read_to_string(raw_dir.join("easylist.txt")) {
            if !txt.trim().is_empty() {
                has_easylist = true;
                buffers.push(txt);
            }
        }
    }
    if use_easyprivacy {
        if let Ok(txt) = fs::read_to_string(raw_dir.join("easyprivacy.txt")) {
            if !txt.trim().is_empty() {
                has_easyprivacy = true;
                buffers.push(txt);
            }
        }
    }
    if let Ok(custom) = fs::read_to_string(custom_filters) {
        if !custom.trim().is_empty() {
            buffers.push(custom);
        }
    }

    let refs: Vec<&str> = buffers.iter().map(|s| s.as_str()).collect();
    let compiled = compile_abp_lists(
        &refs,
        crate::blocker::DEFAULT_BLOCKED_DOMAINS,
        crate::blocker::DEFAULT_BLOCKED_PATTERNS,
        has_easylist,
        has_easyprivacy,
    );
    write_compiled_shield(shield_dir, &compiled)
}

fn validate_abp_download(txt: &str, label: &str) -> Result<(), String> {
    let line_count = txt.lines().count();
    let looks_valid = txt.contains("[Adblock") || txt.contains("||") || txt.contains('!');
    if line_count < 100 || !looks_valid {
        return Err(format!("{label} response looks invalid ({line_count} lines)"));
    }
    Ok(())
}

pub fn download_and_compile_shield(
    shield_dir: &Path,
    raw_dir: &Path,
    custom_filters: &Path,
    use_easylist: bool,
    use_easyprivacy: bool,
) -> Result<ShieldMeta, String> {
    fs::create_dir_all(raw_dir).map_err(|e| format!("Failed to create shield/raw folder: {e}"))?;

    if use_easylist {
        let txt = http_get_text(EASYLIST_URL).map_err(|e| format!("EasyList download failed: {e}"))?;
        validate_abp_download(&txt, "EasyList")?;
        atomic_write(&raw_dir.join("easylist.txt"), txt.as_bytes())
            .map_err(|e| format!("Failed to save easylist.txt: {e}"))?;
    }
    if use_easyprivacy {
        let txt = http_get_text(EASYPRIVACY_URL)
            .map_err(|e| format!("EasyPrivacy download failed: {e}"))?;
        validate_abp_download(&txt, "EasyPrivacy")?;
        atomic_write(&raw_dir.join("easyprivacy.txt"), txt.as_bytes())
            .map_err(|e| format!("Failed to save easyprivacy.txt: {e}"))?;
    }

    compile_from_cached_lists(shield_dir, raw_dir, custom_filters, use_easylist, use_easyprivacy)
}

pub fn format_shield_status(
    meta: Option<&ShieldMeta>,
    easylist_enabled: bool,
    easyprivacy_enabled: bool,
) -> String {
    let Some(m) = meta else {
        return "Built-in rules • Click Update to fetch EasyList & EasyPrivacy".to_string();
    };
    let mut active = Vec::new();
    if easylist_enabled && m.has_easylist {
        active.push("EasyList");
    }
    if easyprivacy_enabled && m.has_easyprivacy {
        active.push("EasyPrivacy");
    }
    let label = if active.is_empty() {
        "Built-in rules".to_string()
    } else {
        active.join(" + ")
    };
    let cosmetic = m.cosmetic_generic + m.cosmetic_sites;
    format!("{label} • {} DNR rules • {} cosmetic", m.dnr_rules, cosmetic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_domain_groups_modifiers_exceptions_and_cosmetics() {
        let sample = "\
[Adblock Plus 2.0]
! Comment line
||ads.example.com^
||tracker.example.org^$third-party,script
@@||safe.example.com^$domain=news.example.net|~skip.news.example.net
/banner_ad_unit.js$image
##.global-ad-box
##.global-excepted
#@#.global-excepted
news.example.net##.sponsored-card
news.example.net##:is(.promo-a, .promo-b)
news.example.net#@#.keep-this
sub.news.example.net#@#.sponsored-card
";
        let compiled = compile_abp_lists(&[sample], &["doubleclick.net"], &["/pagead/"], true, true);
        let rules: Vec<Value> = serde_json::from_str(&compiled.ads_json).expect("valid ads.json");
        assert!(!rules.is_empty());
        // Verify unique sequential IDs >= 1
        for (idx, r) in rules.iter().enumerate() {
            assert_eq!(r["id"].as_u64(), Some((idx + 1) as u64));
        }
        assert!(compiled.hosts_txt.contains("ads.example.com"));
        assert!(compiled.hosts_txt.contains("doubleclick.net"));
        assert!(!compiled.hosts_txt.contains("tracker.example.org")); // conditional ($third-party,script)
        assert!(compiled.hide_css.contains(".global-ad-box"));
        assert!(!compiled.hide_css.contains(".global-excepted"));
        assert!(compiled.hide_css.contains("display:none!important"));
        assert!(compiled.sites_txt.contains("news.example.net\t.sponsored-card\x1f:is(.promo-a, .promo-b)\t.keep-this"));
        assert!(compiled.sites_txt.contains("sub.news.example.net\t\t.sponsored-card"));
        assert!(compiled.manifest_json.contains("\"declarativeNetRequest\""));
        assert!(compiled.manifest_json.contains("hide.css"));
    }

    #[test]
    fn skips_unsupported_modifiers_to_avoid_false_positives() {
        let sample = "\
||mustskip.example.com^$redirect=noopjs
||popup.example.com^$popup
||regex.example.com/ad/
/^[a-z]+ads/
||valid.example.com^
";
        let compiled = compile_abp_lists(&[sample], &[], &[], false, false);
        assert!(!compiled.ads_json.contains("mustskip.example.com"));
        assert!(!compiled.ads_json.contains("popup.example.com"));
        assert!(!compiled.ads_json.contains("[a-z]+ads"));
        assert!(compiled.ads_json.contains("valid.example.com"));
    }

    #[test]
    fn writes_and_reloads_valid_mv3_shield_package() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_shield_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let raw = tmp.join("raw");
        let custom = tmp.join("filters.txt");
        fs::create_dir_all(&raw).unwrap();
        fs::write(raw.join("easylist.txt"), "||adlist.test^\n##.el-hide\n").unwrap();
        fs::write(raw.join("easyprivacy.txt"), "||privtrack.test^\n").unwrap();
        fs::write(&custom, "||mycustom.test^\n").unwrap();

        let meta = compile_from_cached_lists(&tmp, &raw, &custom, true, true).expect("compile ok");
        assert!(meta.has_easylist);
        assert!(meta.has_easyprivacy);
        assert!(tmp.join("manifest.json").is_file());
        assert!(tmp.join("ads.json").is_file());
        assert!(tmp.join("hide.css").is_file());
        assert!(tmp.join("sites.txt").is_file());
        assert!(tmp.join("hosts.txt").is_file());
        assert!(tmp.join("LICENSE.txt").is_file());

        let reloaded = load_shield_meta(&tmp).expect("meta reload ok");
        assert_eq!(reloaded.dnr_rules, meta.dnr_rules);
        let hosts = fs::read_to_string(tmp.join("hosts.txt")).unwrap();
        assert!(hosts.contains("adlist.test"));
        assert!(hosts.contains("privtrack.test"));
        assert!(hosts.contains("mycustom.test"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
