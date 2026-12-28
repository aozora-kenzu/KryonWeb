use windows::core::w;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b)
    }

    pub const fn colorref(self) -> u32 {
        (self.0 as u32) | ((self.1 as u32) << 8) | ((self.2 as u32) << 16)
    }

    pub const fn argb(self, alpha: u8) -> u32 {
        ((alpha as u32) << 24) | ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | (self.2 as u32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub is_dark: bool,
    pub window_bg: Rgb,
    pub tabbar_bg: Rgb,
    pub toolbar_bg: Rgb,
    pub tab_active_bg: Rgb,
    pub tab_hover_bg: Rgb,
    pub omnibox_bg: Rgb,
    pub omnibox_border: Rgb,
    #[allow(dead_code)]
    pub omnibox_focus_border: Rgb,
    pub text_primary: Rgb,
    pub text_muted: Rgb,
    pub accent: Rgb,
    pub accent_secondary: Rgb,
    pub accent_warm: Rgb,
    pub border: Rgb,
    pub danger: Rgb,
    pub card_bg: Rgb,
    pub card_hover_bg: Rgb,
}

macro_rules! make_theme {
    ($id:expr, $name:expr, $a1:expr, $a2:expr, $warm:expr) => {
        Theme {
            id: $id,
            name: $name,
            is_dark: true,
            window_bg: Rgb::new(0x0F, 0x0C, 0x16),
            tabbar_bg: Rgb::new(0x13, 0x0F, 0x1C),
            toolbar_bg: Rgb::new(0x18, 0x14, 0x23),
            tab_active_bg: Rgb::new(0x26, 0x20, 0x36),
            tab_hover_bg: Rgb::new(0x20, 0x1B, 0x2E),
            omnibox_bg: Rgb::new(0x1F, 0x1A, 0x2C),
            omnibox_border: Rgb::new(0x31, 0x2B, 0x44),
            omnibox_focus_border: $a1,
            text_primary: Rgb::new(0xF3, 0xF1, 0xF8),
            text_muted: Rgb::new(0x9C, 0x95, 0xAE),
            accent: $a1,
            accent_secondary: $a2,
            accent_warm: $warm,
            border: Rgb::new(0x2A, 0x24, 0x3B),
            danger: Rgb::new(0xEF, 0x44, 0x44),
            card_bg: Rgb::new(0x1D, 0x18, 0x29),
            card_hover_bg: Rgb::new(0x27, 0x21, 0x38),
        }
    };
}

pub const THEMES: &[Theme] = &[
    make_theme!("kryon", "Kryon", Rgb::new(0x38, 0xBD, 0xF8), Rgb::new(0xA8, 0x55, 0xF7), Rgb::new(0xF5, 0x9E, 0x0B)),
    make_theme!("purple", "Purple", Rgb::new(0x8B, 0x5C, 0xF6), Rgb::new(0xEC, 0x48, 0x99), Rgb::new(0xC0, 0x84, 0xFC)),
    make_theme!("ocean", "Ocean", Rgb::new(0x25, 0x63, 0xEB), Rgb::new(0x06, 0xB6, 0xD4), Rgb::new(0x38, 0xBD, 0xF8)),
    make_theme!("forest", "Forest", Rgb::new(0x10, 0xB9, 0x81), Rgb::new(0x84, 0xCC, 0x16), Rgb::new(0x34, 0xD3, 0x99)),
    make_theme!("gold", "Gold", Rgb::new(0xD9, 0x77, 0x06), Rgb::new(0xFB, 0xBF, 0x24), Rgb::new(0xFD, 0xE0, 0x47)),
    make_theme!("rose", "Rose", Rgb::new(0xF4, 0x3F, 0x5E), Rgb::new(0xFB, 0x71, 0x85), Rgb::new(0xFD, 0xA4, 0xAF)),
    make_theme!("ice", "Ice", Rgb::new(0x02, 0x84, 0xC7), Rgb::new(0x7D, 0xD3, 0xFC), Rgb::new(0xBA, 0xE6, 0xFD)),
    make_theme!("neon", "Neon", Rgb::new(0xE8, 0x3A, 0xB9), Rgb::new(0x22, 0xD3, 0xEE), Rgb::new(0xFE, 0xE4, 0x40)),
    make_theme!("sunset", "Sunset", Rgb::new(0xEA, 0x58, 0x0C), Rgb::new(0x93, 0x33, 0xEA), Rgb::new(0xFB, 0x92, 0x3C)),
    make_theme!("matcha", "Matcha", Rgb::new(0x65, 0xA3, 0x0D), Rgb::new(0xBE, 0xF2, 0x64), Rgb::new(0xA3, 0xE6, 0x35)),
    make_theme!("coffee", "Coffee", Rgb::new(0x9A, 0x6B, 0x45), Rgb::new(0xD4, 0xA5, 0x74), Rgb::new(0xE6, 0xC2, 0x9B)),
    make_theme!("graphite", "Graphite", Rgb::new(0x64, 0x74, 0x8B), Rgb::new(0x94, 0xA3, 0xB8), Rgb::new(0xCB, 0xD5, 0xE1)),
];

pub fn by_id(id: &str) -> &'static Theme {
    let key = match id.trim().to_ascii_lowercase().as_str() {
        "kryon_obsidian" | "kryon_daylight" => "kryon",
        "midnight_indigo" => "purple",
        "emerald_carbon" => "forest",
        "solar_amber" => "gold",
        "crimson_velvet" => "rose",
        "deep_ocean" => "ocean",
        "nordic_frost" => "ice",
        "sakura_dusk" => "rose",
        "cyber_neon" => "neon",
        "warm_parchment" => "coffee",
        "arctic_mist" => "ice",
        other => return THEMES.iter().find(|t| t.id.eq_ignore_ascii_case(other)).unwrap_or(&THEMES[0]),
    };
    THEMES.iter().find(|t| t.id == key).unwrap_or(&THEMES[0])
}

pub fn system_prefers_dark() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return true;
        }
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let res = RegQueryValueExW(
            hkey,
            w!("AppsUseLightTheme"),
            None,
            None,
            Some(&mut data as *mut _ as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if res.is_ok() { data == 0 } else { true }
    }
}

pub fn resolved_theme(theme_id: &str, color_mode: &str) -> Theme {
    let base = *by_id(theme_id);
    let mode = color_mode.trim().to_ascii_lowercase();
    let effective = if mode == "automatic" {
        if system_prefers_dark() { "dark" } else { "light" }
    } else {
        mode.as_str()
    };

    match effective {
        "light" => Theme {
            is_dark: false,
            window_bg: Rgb::new(0xF5, 0xF6, 0xFA),
            tabbar_bg: Rgb::new(0xE8, 0xEC, 0xF4),
            toolbar_bg: Rgb::new(0xFF, 0xFF, 0xFF),
            tab_active_bg: Rgb::new(0xFF, 0xFF, 0xFF),
            tab_hover_bg: Rgb::new(0xEE, 0xF2, 0xF8),
            omnibox_bg: Rgb::new(0xF1, 0xF4, 0xF9),
            omnibox_border: Rgb::new(0xD3, 0xDC, 0xEA),
            text_primary: Rgb::new(0x11, 0x18, 0x27),
            text_muted: Rgb::new(0x64, 0x74, 0x8B),
            border: Rgb::new(0xD9, 0xE2, 0xEE),
            card_bg: Rgb::new(0xFF, 0xFF, 0xFF),
            card_hover_bg: Rgb::new(0xEC, 0xF1, 0xF9),
            ..base
        },
        "amoled" => Theme {
            is_dark: true,
            window_bg: Rgb::new(0x00, 0x00, 0x00),
            tabbar_bg: Rgb::new(0x04, 0x04, 0x06),
            toolbar_bg: Rgb::new(0x08, 0x08, 0x0C),
            tab_active_bg: Rgb::new(0x14, 0x14, 0x1C),
            tab_hover_bg: Rgb::new(0x10, 0x10, 0x16),
            omnibox_bg: Rgb::new(0x0F, 0x0F, 0x15),
            omnibox_border: Rgb::new(0x22, 0x22, 0x30),
            text_primary: Rgb::new(0xF8, 0xFA, 0xFC),
            text_muted: Rgb::new(0x8E, 0x95, 0xA5),
            border: Rgb::new(0x1C, 0x1C, 0x27),
            card_bg: Rgb::new(0x0C, 0x0C, 0x12),
            card_hover_bg: Rgb::new(0x16, 0x16, 0x20),
            ..base
        },
        _ => base,
    }
}

#[allow(dead_code)]
pub fn next_theme_id(current_id: &str) -> &'static str {
    let cur = by_id(current_id).id;
    let idx = THEMES.iter().position(|t| t.id == cur).unwrap_or(0);
    THEMES[(idx + 1) % THEMES.len()].id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_twelve_unique_themes() {
        assert_eq!(THEMES.len(), 12);
        let mut ids: Vec<&str> = THEMES.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 12);
    }

    #[test]
    fn color_modes_override_surfaces() {
        let light = resolved_theme("kryon", "light");
        assert!(!light.is_dark);
        let amoled = resolved_theme("kryon", "amoled");
        assert_eq!(amoled.window_bg, Rgb::new(0, 0, 0));
        assert_eq!(amoled.accent, light.accent);
    }

    #[test]
    fn cycles_and_maps_legacy_ids() {
        assert_eq!(by_id("kryon_obsidian").id, "kryon");
        let mut id = THEMES[0].id;
        for i in 1..THEMES.len() {
            id = next_theme_id(id);
            assert_eq!(id, THEMES[i].id);
        }
        assert_eq!(next_theme_id(id), THEMES[0].id);
    }
}
