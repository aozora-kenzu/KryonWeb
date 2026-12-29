use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub(crate) const DEFAULT_BLOCKED_DOMAINS: &[&str] = &[
    // Google Ads & Analytics
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "tpc.googlesyndication.com",
    "google-analytics.com",
    "analytics.google.com",
    "googletagmanager.com",
    "googletagservices.com",
    "2mdn.net",
    "adsensecustomsearchads.com",
    "afd.l.google.com",
    "fundingchoicesmessages.google.com",
    // Meta / Social Trackers
    "connect.facebook.net",
    "an.facebook.com",
    "pixel.facebook.com",
    "analytics.tiktok.com",
    "ads-api.tiktok.com",
    "ads-sg.tiktok.com",
    "ads-api.twitter.com",
    "ads-twitter.com",
    "static.ads-twitter.com",
    "analytics.twitter.com",
    "px.ads.linkedin.com",
    "snap.licdn.com",
    "tr.snapchat.com",
    "sc-static.net",
    "ct.pinterest.com",
    "events.reddit.com",
    "alb.reddit.com",
    // Major Ad Networks & SSPs
    "adnxs.com",
    "ads.yahoo.com",
    "gemini.yahoo.com",
    "advertising.com",
    "amazon-adsystem.com",
    "aax.amazon-adsystem.com",
    "taboola.com",
    "cdn.taboola.com",
    "trc.taboola.com",
    "outbrain.com",
    "widgets.outbrain.com",
    "criteo.com",
    "criteo.net",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "moatads.com",
    "adsrvr.org",
    "adform.net",
    "bidswitch.net",
    "zedo.com",
    "media.net",
    "adroll.com",
    "adcolony.com",
    "applovin.com",
    "unityads.unity3d.com",
    "chartboost.com",
    "inmobi.com",
    "vungle.com",
    "tapjoy.com",
    "flurry.com",
    "mopub.com",
    "smartadserver.com",
    "serving-sys.com",
    "sizmek.com",
    "turn.com",
    "rlcdn.com",
    "demdex.net",
    "bluekai.com",
    "krxd.net",
    "exelator.com",
    "mathtag.com",
    "rfihub.com",
    "agkn.com",
    "adsymptotic.com",
    "tapad.com",
    "liadm.com",
    "id5-sync.com",
    "indexww.com",
    "lijit.com",
    "sovrn.com",
    "sharethrough.com",
    "triplelift.com",
    "teads.tv",
    "spotxchange.com",
    "springserve.com",
    "innovid.com",
    "doubleverify.com",
    "adsafeprotected.com",
    "iasds01.com",
    "revcontent.com",
    "mgid.com",
    "contentad.net",
    "nativeads.com",
    "zemanta.com",
    "yieldmo.com",
    "33across.com",
    "gumgum.com",
    "undertone.com",
    "kargo.com",
    "connatix.com",
    "ezoic.net",
    "ezojs.com",
    "mediavine.com",
    "adthrive.com",
    "raptive.com",
    "carbonads.com",
    "buysellads.com",
    // Pop-ups & Aggressive Ads
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    "adsterra.com",
    "highperformanceformat.com",
    "profitablegatecpm.com",
    "onclickads.net",
    "hilltopads.net",
    "clickadu.com",
    "adcash.com",
    "galaksion.com",
    "monetag.com",
    "pushground.com",
    // Telemetry, Session Replay & Analytics
    "scorecardresearch.com",
    "quantserve.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "amplitude.com",
    "heap.io",
    "heapanalytics.com",
    "fullstory.com",
    "logrocket.com",
    "mouseflow.com",
    "crazyegg.com",
    "luckyorange.com",
    "clarity.ms",
    "newrelic.com",
    "nr-data.net",
    "bugsnag.com",
    "omtrdc.net",
    "adobedtm.com",
    "2o7.net",
    "everesttech.net",
    "chartbeat.com",
    "chartbeat.net",
    "parsely.com",
    "comscore.com",
    "optimizely.com",
    "branch.io",
    "app.link",
    "adjust.com",
    "appsflyer.com",
    "kochava.com",
    "braze.com",
    "onesignal.com",
    "bat.bing.com",
    "clarity.bing.com",
    "mc.yandex.ru",
    "an.yandex.ru",
    "metrika.yandex.ru",
    "hm.baidu.com",
    "pos.baidu.com",
    "cpro.baidu.com",
    // Video & Audio Ad Endpoints
    "adeventtracker.spotify.com",
    "audio-ak-spotify-com.akamaized.net",
    "ads-fa.spotify.com",
    "analytics.spotify.com",
    "log.spotify.com",
    "spclient.wg.spotify.com.ads",
    "ad.youtube.com",
    "ads.youtube.com",
    "s.youtube.com",
];

pub(crate) const DEFAULT_BLOCKED_PATTERNS: &[&str] = &[
    "/pagead/",
    "/api/stats/ads",
    "/ptracking?",
    "/get_midroll_info",
    "/youtubei/v1/log_event",
    "/pcs/activeview",
    "/doubleclick/",
    "/adserver/",
    "/banner_ad",
    "/popunder",
    "adeventtracker.spotify",
    "adservice.google.",
    "googlesyndication.com/pagead",
];

#[derive(Debug, Clone)]
pub struct Blocker {
    pub enabled: bool,
    blocked_domain_hashes: Vec<u64>,
    exception_domains: HashSet<String>,
    blocked_patterns: Vec<String>,
    sites_file: Option<PathBuf>,
    dnr_rule_count: usize,
    cosmetic_count: usize,
}

impl Blocker {
    pub fn new(enabled: bool) -> Self {
        let mut blocked_domain_hashes: Vec<u64> = DEFAULT_BLOCKED_DOMAINS
            .iter()
            .map(|d| fnv1a_64_lower(d))
            .collect();
        blocked_domain_hashes.sort_unstable();
        blocked_domain_hashes.dedup();
        blocked_domain_hashes.shrink_to_fit();
        let blocked_patterns = DEFAULT_BLOCKED_PATTERNS
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();
        Self {
            enabled,
            blocked_domain_hashes,
            exception_domains: HashSet::new(),
            blocked_patterns,
            sites_file: None,
            dnr_rule_count: 0,
            cosmetic_count: 0,
        }
    }

    pub fn reload_from_shield(&mut self, shield_dir: &Path, custom_filters_path: &Path) {
        self.blocked_domain_hashes.clear();
        self.blocked_domain_hashes.extend(
            DEFAULT_BLOCKED_DOMAINS
                .iter()
                .map(|d| fnv1a_64_lower(d)),
        );
        self.blocked_patterns = DEFAULT_BLOCKED_PATTERNS
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();
        self.exception_domains.clear();
        self.sites_file = {
            let p = shield_dir.join("sites.txt");
            p.is_file().then_some(p)
        };
        self.dnr_rule_count = 0;
        self.cosmetic_count = 0;

        if let Ok(file) = fs::File::open(shield_dir.join("hosts.txt")) {
            let reader = BufReader::new(file);
            for line in reader.lines().map_while(Result::ok) {
                let h = line.trim();
                if !h.is_empty() && h.contains('.') {
                    self.blocked_domain_hashes.push(fnv1a_64_lower(h));
                }
            }
        }

        if let Some(meta) = crate::filter_compiler::load_shield_meta(shield_dir) {
            self.dnr_rule_count = meta.dnr_rules;
            self.cosmetic_count = meta.cosmetic_generic + meta.cosmetic_sites;
        }

        let _ = self.load_custom_rules_from_file(custom_filters_path);
        self.blocked_domain_hashes.sort_unstable();
        self.blocked_domain_hashes.dedup();
        self.blocked_domain_hashes.shrink_to_fit();
    }

    pub fn site_cosmetic_css(&self, url: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let path = self.sites_file.as_ref()?;
        let host = extract_host(url)?.to_ascii_lowercase();
        let mut chain: Vec<&str> = Vec::with_capacity(4);
        let mut slice = host.as_str();
        loop {
            chain.push(slice);
            match slice.find('.') {
                Some(dot_idx) => slice = &slice[dot_idx + 1..],
                None => break,
            }
        }

        let file = fs::File::open(path).ok()?;
        let reader = BufReader::new(file);
        let mut hide_set: Vec<String> = Vec::new();
        let mut seen_hide: HashSet<String> = HashSet::new();
        let mut show_set: HashSet<String> = HashSet::new();

        for line in reader.lines().map_while(Result::ok) {
            let mut parts = line.splitn(3, '\t');
            let Some(dom_raw) = parts.next() else { continue };
            let dom = dom_raw.trim();
            if dom.is_empty() || !chain.iter().any(|c| c.eq_ignore_ascii_case(dom)) {
                continue;
            }
            let hide_raw = parts.next().unwrap_or("");
            let show_raw = parts.next().unwrap_or("");
            let hide_sep = if hide_raw.contains('\x1f') { '\x1f' } else { ',' };
            for s in hide_raw.split(hide_sep).map(str::trim).filter(|s| !s.is_empty()) {
                if seen_hide.insert(s.to_string()) {
                    hide_set.push(s.to_string());
                }
            }
            let show_sep = if show_raw.contains('\x1f') { '\x1f' } else { ',' };
            for s in show_raw.split(show_sep).map(str::trim).filter(|s| !s.is_empty()) {
                show_set.insert(s.to_string());
            }
        }

        hide_set.retain(|sel| !show_set.contains(sel));
        if hide_set.is_empty() {
            None
        } else {
            Some(format!("{} {{ display: none !important; }}", hide_set.join(", ")))
        }
    }

    pub fn load_custom_rules_from_file(&mut self, path: &Path) -> usize {
        let Ok(content) = fs::read_to_string(path) else {
            return 0;
        };
        self.apply_filter_text(&content)
    }

    pub fn apply_filter_text(&mut self, content: &str) -> usize {
        let mut added = 0usize;
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("@@||") {
                let dom = clean_abp_domain(rest);
                if !dom.is_empty() {
                    self.exception_domains.insert(dom);
                    added += 1;
                }
            } else if let Some(rest) = line.strip_prefix("||") {
                let dom = clean_abp_domain(rest);
                if !dom.is_empty() {
                    self.blocked_domain_hashes.push(fnv1a_64_lower(&dom));
                    added += 1;
                }
            } else if line.starts_with('/') && line.len() >= 3 {
                self.blocked_patterns.push(line.to_ascii_lowercase());
                added += 1;
            } else if !line.contains(' ') && line.contains('.') {
                let dom = clean_abp_domain(line);
                if !dom.is_empty() {
                    self.blocked_domain_hashes.push(fnv1a_64_lower(&dom));
                    added += 1;
                }
            }
        }
        if added > 0 {
            self.blocked_domain_hashes.sort_unstable();
            self.blocked_domain_hashes.dedup();
        }
        added
    }

    pub fn should_block(&self, url: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let Some(host) = extract_host(url) else {
            return false;
        };
        let host_lower = host.to_ascii_lowercase();

        if domain_matches_set(&host_lower, &self.exception_domains) {
            return false;
        }
        if domain_matches_hashes(&host_lower, &self.blocked_domain_hashes) {
            return true;
        }

        let url_lower = url.to_ascii_lowercase();
        self.blocked_patterns
            .iter()
            .any(|pat| url_lower.contains(pat.as_str()))
    }

    pub fn count_blocked_urls(&self, urls: &[&str], page_url: &str) -> u32 {
        if !self.enabled {
            return 0;
        }
        let page_base = page_url.split('#').next().unwrap_or(page_url);
        let mut count = 0u32;
        for &u in urls {
            let base = u.split('#').next().unwrap_or(u);
            if base == page_base {
                continue;
            }
            if self.should_block(u) {
                count = count.saturating_add(1);
            }
        }
        count
    }

    pub fn rule_count(&self) -> usize {
        if self.dnr_rule_count > 0 {
            self.dnr_rule_count + self.cosmetic_count
        } else {
            self.blocked_domain_hashes.len() + self.blocked_patterns.len()
        }
    }
}

fn clean_abp_domain(raw: &str) -> String {
    let stripped = raw
        .split(['^', '/', '$', '*', '?'])
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('.')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if stripped.contains('.')
        && stripped
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        stripped
    } else {
        String::new()
    }
}

fn fnv1a_64_lower(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        hash ^= b.to_ascii_lowercase() as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn domain_matches_hashes(host_lower: &str, sorted_hashes: &[u64]) -> bool {
    let mut slice = host_lower;
    loop {
        let h = fnv1a_64_lower(slice);
        if sorted_hashes.binary_search(&h).is_ok() {
            return true;
        }
        match slice.find('.') {
            Some(dot_idx) => slice = &slice[dot_idx + 1..],
            None => return false,
        }
    }
}

fn domain_matches_set(host_lower: &str, set: &HashSet<String>) -> bool {
    let mut slice = host_lower;
    loop {
        if set.contains(slice) {
            return true;
        }
        match slice.find('.') {
            Some(dot_idx) => slice = &slice[dot_idx + 1..],
            None => return false,
        }
    }
}

pub fn extract_host(url: &str) -> Option<&str> {
    let trimmed = url.trim();
    let after_scheme = if let Some(pos) = trimmed.find("://") {
        let scheme = &trimmed[..pos];
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return None;
        }
        &trimmed[pos + 3..]
    } else {
        return None;
    };

    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() {
        return None;
    }

    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);

    if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        return Some(&host_port[..=end]);
    }

    let host = host_port.split(':').next()?;
    let host = host.trim_end_matches('.');
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hosts() {
        assert_eq!(extract_host("https://www.example.com/path"), Some("www.example.com"));
        assert_eq!(extract_host("http://sub.doubleclick.net:8080/ad?id=1"), Some("sub.doubleclick.net"));
        assert_eq!(extract_host("kryon://newtab"), None);
    }

    #[test]
    fn blocks_domains_and_url_patterns() {
        let blocker = Blocker::new(true);
        assert!(blocker.should_block("https://stats.g.doubleclick.net/collect"));
        assert!(blocker.should_block("https://www.youtube.com/pagead/viewthroughconversion"));
        assert!(blocker.should_block("https://www.youtube.com/api/stats/ads?ns=yt"));
        assert!(blocker.should_block("https://www.example.com/popunder.js"));
        assert!(!blocker.should_block("https://github.com/"));
    }

    #[test]
    fn applies_custom_abp_rules_and_exceptions() {
        let mut blocker = Blocker::new(true);
        let added = blocker.apply_filter_text(
            "! comment\n# another\n||ads.custom-site.test^\n@@||doubleclick.net^\n/custom-tracker/\n",
        );
        assert_eq!(added, 3);
        assert!(blocker.should_block("https://x.ads.custom-site.test/script.js"));
        assert!(blocker.should_block("https://good.example/custom-tracker/pixel"));
        assert!(!blocker.should_block("https://stats.doubleclick.net/ok"));
    }

    #[test]
    fn respects_disabled_state() {
        let blocker = Blocker::new(false);
        assert!(!blocker.should_block("https://doubleclick.net/pixel"));
    }

    #[test]
    fn loads_hosts_and_site_cosmetic_css_from_shield_dir() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_blocker_shield_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("hosts.txt"), "shield-blocked.test\n").unwrap();
        fs::write(
            tmp.join("sites.txt"),
            "example.com\t.ad-banner,.keep-me\t.keep-me\n",
        )
        .unwrap();
        fs::write(
            tmp.join("meta.json"),
            r#"{"updated_epoch":1,"dnr_rules":12,"host_count":1,"cosmetic_generic":10,"cosmetic_sites":1,"has_easylist":true,"has_easyprivacy":true}"#,
        )
        .unwrap();

        let mut blocker = Blocker::new(true);
        blocker.reload_from_shield(&tmp, &tmp.join("filters.txt"));
        assert!(blocker.should_block("https://sub.shield-blocked.test/ad.js"));
        assert_eq!(blocker.rule_count(), 23);
        let css = blocker
            .site_cosmetic_css("https://www.example.com/article")
            .expect("site css");
        assert!(css.contains(".ad-banner"));
        assert!(!css.contains(".keep-me"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn counts_blocked_urls_ignoring_page_and_normal_assets() {
        let blocker = Blocker::new(true);
        let urls = [
            "https://www.youtube.com/watch?v=abc",
            "https://www.youtube.com/s/desktop/app.js",
            "https://googleads.g.doubleclick.net/pagead/id",
            "https://www.youtube.com/pagead/adview?ai=1",
            "https://www.google-analytics.com/g/collect",
            "https://i.ytimg.com/vi/abc/hqdefault.jpg",
        ];
        let count = blocker.count_blocked_urls(&urls, "https://www.youtube.com/watch?v=abc#top");
        assert_eq!(count, 3);

        let disabled = Blocker::new(false);
        assert_eq!(
            disabled.count_blocked_urls(&urls, "https://www.youtube.com/watch?v=abc"),
            0
        );
    }
}
