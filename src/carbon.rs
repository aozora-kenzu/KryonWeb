use crate::config::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Sustainable Web Design Model v4 (SWD v4) energy & carbon intensity constants.
pub const SWD_V4_OPERATIONAL_KWH_PER_GB: f64 = 0.055 + 0.059 + 0.080; // 0.194 kWh/GB
pub const SWD_V4_EMBODIED_KWH_PER_GB: f64 = 0.012 + 0.013 + 0.081; // 0.106 kWh/GB
pub const SWD_V4_KWH_PER_GB: f64 = SWD_V4_OPERATIONAL_KWH_PER_GB + SWD_V4_EMBODIED_KWH_PER_GB; // 0.300 kWh/GB
pub const SWD_V4_GLOBAL_GRID_G_PER_KWH: f64 = 494.0;
pub const AVG_BLOCKED_REQ_BYTES: u64 = 66_560; // ~65 KB average ad/tracker payload saved per blocked request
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarbonStats {
    pub total_bytes_transferred: u64,
    pub pages_measured: u64,
    pub blocked_requests: u64,
}

impl CarbonStats {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write(path, json.as_bytes())
    }

    pub fn record_page_transfer(&mut self, bytes: u64) {
        if bytes == 0 || bytes > MAX_SINGLE_PAGE_BYTES {
            return;
        }
        self.total_bytes_transferred = self.total_bytes_transferred.saturating_add(bytes);
        self.pages_measured = self.pages_measured.saturating_add(1);
    }

    pub fn record_blocked_request(&mut self) {
        self.blocked_requests = self.blocked_requests.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.total_bytes_transferred = 0;
        self.pages_measured = 0;
        self.blocked_requests = 0;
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
}
