use crate::config::atomic_write;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// Sustainable Web Design Model v4 (SWD v4) energy & carbon intensity constants.
pub const SWD_V4_OPERATIONAL_KWH_PER_GB: f64 = 0.055 + 0.059 + 0.080; // 0.194 kWh/GB
pub const SWD_V4_EMBODIED_KWH_PER_GB: f64 = 0.012 + 0.013 + 0.081; // 0.106 kWh/GB
pub const SWD_V4_KWH_PER_GB: f64 = SWD_V4_OPERATIONAL_KWH_PER_GB + SWD_V4_EMBODIED_KWH_PER_GB; // 0.300 kWh/GB
pub const SWD_V4_GLOBAL_GRID_G_PER_KWH: f64 = 494.0;
pub const AVG_BLOCKED_REQ_BYTES: u64 = 66_560; // ~65 KB average ad/tracker payload saved per blocked request
pub const MAX_HISTORY_DAYS: usize = 30;
const BYTES_PER_GIB: f64 = 1_073_741_824.0;
const MAX_SINGLE_PAGE_BYTES: u64 = 2 * 1_073_741_824;

/// Measures total transferred bytes for the loaded page using PerformanceResourceTiming.
pub const MEASURE_TRANSFER_JS: &str = r#"(() => {
  try {
    let total = 0;
    const nav = performance.getEntriesByType('navigation') || [];
    for (const e of nav) total += (e.transferSize || e.encodedBodySize || 0);
    const res = performance.getEntriesByType('resource') || [];
    for (const e of res) total += (e.transferSize || e.encodedBodySize || 0);
    return Math.round(total);
  } catch (_) {
    return 0;
  }
})()"#;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyCarbonEntry {
    /// Local calendar date formatted as `YYYY-MM-DD`.
    pub date: String,
    #[serde(default)]
    pub bytes_transferred: u64,
    #[serde(default)]
    pub pages_measured: u64,
    #[serde(default)]
    pub blocked_requests: u64,
}

impl DailyCarbonEntry {
    pub fn emitted_grams(&self) -> f64 {
        CarbonStats::co2_grams_for_bytes(self.bytes_transferred)
    }

    pub fn avg_grams_per_page(&self) -> f64 {
        if self.pages_measured == 0 {
            0.0
        } else {
            self.emitted_grams() / self.pages_measured as f64
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarbonStats {
    pub total_bytes_transferred: u64,
    pub pages_measured: u64,
    pub blocked_requests: u64,
    #[serde(default)]
    pub daily_history: Vec<DailyCarbonEntry>,
}

/// Returns today's local date as `YYYY-MM-DD`.
pub fn today_date_string() -> String {
    let lt = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", lt.wYear, lt.wMonth, lt.wDay)
}

/// Converts a civil Gregorian date to days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m as u64 - 3 } else { m as u64 + 9 };
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Converts days since 1970-01-01 back to `(year, month, day)`.
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

fn parse_ymd(date: &str) -> Option<(i32, u32, u32)> {
    let mut parts = date.split('-');
    let y = parts.next()?.parse::<i32>().ok()?;
    let m = parts.next()?.parse::<u32>().ok()?;
    let d = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

/// Generates `count` consecutive `YYYY-MM-DD` date strings ending on `end_date` (inclusive).
pub fn recent_date_keys(end_date: &str, count: usize) -> Vec<String> {
    if count == 0 {
        return Vec::new();
    }
    let Some((y, m, d)) = parse_ymd(end_date) else {
        return vec![end_date.to_string()];
    };
    let end_days = days_from_civil(y, m, d);
    let start_days = end_days - (count as i64 - 1);
    (start_days..=end_days)
        .map(|day| {
            let (yy, mm, dd) = civil_from_days(day);
            format!("{yy:04}-{mm:02}-{dd:02}")
        })
        .collect()
}

impl CarbonStats {
    pub fn load(path: &Path) -> Self {
        let mut stats: Self = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        stats.prune_history();
        stats
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write(path, json.as_bytes())
    }

    fn ensure_day_mut(&mut self, date: &str) -> &mut DailyCarbonEntry {
        if let Some(pos) = self.daily_history.iter().position(|e| e.date == date) {
            return &mut self.daily_history[pos];
        }
        self.daily_history.push(DailyCarbonEntry {
            date: date.to_string(),
            bytes_transferred: 0,
            pages_measured: 0,
            blocked_requests: 0,
        });
        self.prune_history();
        if let Some(pos) = self.daily_history.iter().position(|e| e.date == date) {
            &mut self.daily_history[pos]
        } else {
            // Only reached if `date` is older than MAX_HISTORY_DAYS entries already present.
            self.daily_history.last_mut().expect("history non-empty")
        }
    }

    /// Keeps entries sorted ascending by date and capped to `MAX_HISTORY_DAYS` most recent days.
    pub fn prune_history(&mut self) {
        self.daily_history.retain(|e| parse_ymd(&e.date).is_some());
        self.daily_history.sort_by(|a, b| a.date.cmp(&b.date));
        if self.daily_history.len() > MAX_HISTORY_DAYS {
            let excess = self.daily_history.len() - MAX_HISTORY_DAYS;
            self.daily_history.drain(0..excess);
        }
    }

    pub fn record_page_transfer(&mut self, bytes: u64) {
        let today = today_date_string();
        self.record_page_transfer_on(&today, bytes);
    }

    pub fn record_page_transfer_on(&mut self, date: &str, bytes: u64) {
        if bytes == 0 || bytes > MAX_SINGLE_PAGE_BYTES {
            return;
        }
        self.total_bytes_transferred = self.total_bytes_transferred.saturating_add(bytes);
        self.pages_measured = self.pages_measured.saturating_add(1);
        let entry = self.ensure_day_mut(date);
        entry.bytes_transferred = entry.bytes_transferred.saturating_add(bytes);
        entry.pages_measured = entry.pages_measured.saturating_add(1);
    }

    pub fn record_blocked_request(&mut self) {
        let today = today_date_string();
        self.record_blocked_request_on(&today);
    }

    pub fn record_blocked_request_on(&mut self, date: &str) {
        self.blocked_requests = self.blocked_requests.saturating_add(1);
        let entry = self.ensure_day_mut(date);
        entry.blocked_requests = entry.blocked_requests.saturating_add(1);
    }

    /// Returns a contiguous 30-day window ending on `end_date` (oldest first), filling missing days with zero entries.
    pub fn window_days_ending_on(&self, end_date: &str, days: usize) -> Vec<DailyCarbonEntry> {
        let by_date: HashMap<&str, &DailyCarbonEntry> = self
            .daily_history
            .iter()
            .map(|e| (e.date.as_str(), e))
            .collect();
        recent_date_keys(end_date, days)
            .into_iter()
            .map(|date| match by_date.get(date.as_str()) {
                Some(entry) => (*entry).clone(),
                None => DailyCarbonEntry {
                    date,
                    bytes_transferred: 0,
                    pages_measured: 0,
                    blocked_requests: 0,
                },
            })
            .collect()
    }

    /// Returns a contiguous 30-day window ending today (oldest first).
    pub fn last_30_days(&self) -> Vec<DailyCarbonEntry> {
        let today = today_date_string();
        self.window_days_ending_on(&today, MAX_HISTORY_DAYS)
    }

    pub fn reset(&mut self) {
        self.total_bytes_transferred = 0;
        self.pages_measured = 0;
        self.blocked_requests = 0;
        self.daily_history.clear();
    }

    pub fn co2_grams_for_bytes(bytes: u64) -> f64 {
        (bytes as f64 / BYTES_PER_GIB) * SWD_V4_KWH_PER_GB * SWD_V4_GLOBAL_GRID_G_PER_KWH
    }

    pub fn emitted_grams(&self) -> f64 {
        Self::co2_grams_for_bytes(self.total_bytes_transferred)
    }

    pub fn saved_bytes(&self) -> u64 {
        self.blocked_requests.saturating_mul(AVG_BLOCKED_REQ_BYTES)
    }

    pub fn saved_grams(&self) -> f64 {
        Self::co2_grams_for_bytes(self.saved_bytes())
    }

    pub fn avg_grams_per_page(&self) -> f64 {
        if self.pages_measured == 0 {
            0.0
        } else {
            self.emitted_grams() / self.pages_measured as f64
        }
    }

    pub fn eco_grade(&self) -> &'static str {
        if self.pages_measured == 0 {
            return "A+";
        }
        let avg = self.avg_grams_per_page();
        if avg <= 0.15 {
            "A+"
        } else if avg <= 0.30 {
            "A"
        } else if avg <= 0.55 {
            "B"
        } else if avg <= 0.90 {
            "C"
        } else {
            "D"
        }
    }

    pub fn format_grams(grams: f64) -> String {
        let g = grams.max(0.0);
        if g < 0.01 && g > 0.0 {
            "< 0.01 g".to_string()
        } else if g < 10.0 {
            format!("{g:.2} g")
        } else if g < 1000.0 {
            format!("{g:.1} g")
        } else {
            format!("{:.2} kg", g / 1000.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swd_v4_calculates_emissions_savings_and_grades() {
        let one_gib_g = CarbonStats::co2_grams_for_bytes(1_073_741_824);
        assert!((one_gib_g - 148.2).abs() < 0.05, "expected ~148.2 g/GiB, got {one_gib_g}");

        let mut stats = CarbonStats::default();
        assert_eq!(stats.eco_grade(), "A+");

        // Light page (~500 KB) -> A+
        stats.record_page_transfer(512 * 1024);
        assert_eq!(stats.pages_measured, 1);
        assert_eq!(stats.eco_grade(), "A+");

        // Reject zero and absurd >2 GiB spike
        stats.record_page_transfer(0);
        stats.record_page_transfer(MAX_SINGLE_PAGE_BYTES + 1);
        assert_eq!(stats.pages_measured, 1);

        // Shield savings
        for _ in 0..100 {
            stats.record_blocked_request();
        }
        assert_eq!(stats.saved_bytes(), 100 * AVG_BLOCKED_REQ_BYTES);
        assert!(stats.saved_grams() > 0.5);

        // Heavy page (~8 MB) -> pushes average into D
        stats.reset();
        stats.record_page_transfer(8 * 1024 * 1024);
        assert_eq!(stats.eco_grade(), "D");

        assert_eq!(CarbonStats::format_grams(0.002), "< 0.01 g");
        assert_eq!(CarbonStats::format_grams(0.42), "0.42 g");
        assert_eq!(CarbonStats::format_grams(12.44), "12.4 g");
        assert_eq!(CarbonStats::format_grams(1250.0), "1.25 kg");
    }

    #[test]
    fn daily_history_tracks_prunes_and_fills_30_day_window() {
        let mut stats = CarbonStats::default();
        // Record across a leap year boundary
        stats.record_page_transfer_on("2024-02-28", 1024 * 1024);
        stats.record_page_transfer_on("2024-02-29", 2 * 1024 * 1024);
        stats.record_blocked_request_on("2024-02-29");
        stats.record_blocked_request_on("2024-03-01");

        let window = stats.window_days_ending_on("2024-03-01", MAX_HISTORY_DAYS);
        assert_eq!(window.len(), 30);
        assert_eq!(window.last().unwrap().date, "2024-03-01");
        assert_eq!(window.last().unwrap().blocked_requests, 1);
        assert_eq!(window[28].date, "2024-02-29");
        assert_eq!(window[28].bytes_transferred, 2 * 1024 * 1024);
        assert_eq!(window[28].blocked_requests, 1);
        assert_eq!(window[27].date, "2024-02-28");
        assert_eq!(window[0].date, "2024-02-01");
        assert_eq!(window[0].bytes_transferred, 0);

        // Exceed 30 days -> oldest entries are pruned
        let dates = recent_date_keys("2026-05-10", 35);
        for d in &dates {
            stats.record_page_transfer_on(d, 512 * 1024);
        }
        assert_eq!(stats.daily_history.len(), MAX_HISTORY_DAYS);
        assert_eq!(stats.daily_history.first().unwrap().date, dates[5]);
        assert_eq!(stats.daily_history.last().unwrap().date, dates[34]);

        // Legacy JSON without daily_history deserializes cleanly
        let legacy: CarbonStats = serde_json::from_str(
            r#"{"total_bytes_transferred":1000,"pages_measured":2,"blocked_requests":5}"#,
        )
        .unwrap();
        assert!(legacy.daily_history.is_empty());
        assert_eq!(legacy.pages_measured, 2);

        // Reset clears history as well
        stats.reset();
        assert!(stats.daily_history.is_empty());
        assert_eq!(stats.pages_measured, 0);
        assert_eq!(stats.blocked_requests, 0);
    }
}
