use std::collections::HashSet;
use std::fs;
use std::path::Path;

const DEFAULT_BLOCKED_DOMAINS: &[&str] = &[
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

const DEFAULT_BLOCKED_PATTERNS: &[&str] = &[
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
    blocked_domains: HashSet<String>,
    exception_domains: HashSet<String>,
    blocked_patterns: Vec<String>,
}

impl Blocker {
    pub fn new(enabled: bool) -> Self {
        let blocked_domains = DEFAULT_BLOCKED_DOMAINS
            .iter()
            .map(|d| d.to_ascii_lowercase())
            .collect();
        let blocked_patterns = DEFAULT_BLOCKED_PATTERNS
            .iter()
            .map(|p| p.to_ascii_lowercase())
            .collect();
        Self {
            enabled,
            blocked_domains,
            exception_domains: HashSet::new(),
            blocked_patterns,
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
                    self.blocked_domains.insert(dom);
                    added += 1;
                }
            } else if line.starts_with('/') && line.len() >= 3 {
                self.blocked_patterns.push(line.to_ascii_lowercase());
                added += 1;
            } else if !line.contains(' ') && line.contains('.') {
                let dom = clean_abp_domain(line);
                if !dom.is_empty() {
                    self.blocked_domains.insert(dom);
                    added += 1;
                }
            }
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
        if domain_matches_set(&host_lower, &self.blocked_domains) {
            return true;
        }

        let url_lower = url.to_ascii_lowercase();
        self.blocked_patterns
            .iter()
            .any(|pat| url_lower.contains(pat.as_str()))
    }

    pub fn rule_count(&self) -> usize {
        self.blocked_domains.len() + self.blocked_patterns.len()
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
}
