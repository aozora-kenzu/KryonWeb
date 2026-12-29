use crate::gfx::{Canvas, GdiImage};
use crate::theme::{Rgb, Theme};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::SystemInformation::GetLocalTime;

pub struct WallpaperDef {
    pub id: &'static str,
    pub label: &'static str,
}

pub const WALLPAPERS: &[WallpaperDef] = &[
    WallpaperDef { id: "kryon-current", label: "Kryon Current" },
    WallpaperDef { id: "kryon-orbit", label: "Kryon Orbit" },
    WallpaperDef { id: "kryon-sphere", label: "Kryon Sphere" },
    WallpaperDef { id: "kryon-vortex", label: "Kryon Vortex" },
    WallpaperDef { id: "kryon-ribbon", label: "Kryon Ribbon" },
    WallpaperDef { id: "prism-flow", label: "Prism Flow" },
    WallpaperDef { id: "mesh-dusk", label: "Mesh Dusk" },
    WallpaperDef { id: "volcano-night", label: "Volcano Night" },
    WallpaperDef { id: "emberglow", label: "Emberglow" },
    WallpaperDef { id: "northern-lights", label: "Northern Lights" },
    WallpaperDef { id: "moonsea", label: "Moonsea" },
    WallpaperDef { id: "deep-nebula", label: "Deep Nebula" },
    WallpaperDef { id: "big-suro", label: "Big Suro" },
    WallpaperDef { id: "monte-ray", label: "Monte-Ray" },
    WallpaperDef { id: "so-noma", label: "So-Noma" },
    WallpaperDef { id: "se-koya", label: "Se-Koya" },
    WallpaperDef { id: "dynamic-sky", label: "Dynamic Sky" },
    WallpaperDef { id: "blank", label: "Blank" },
];

thread_local! {
    /// Hanya menyimpan 1 wallpaper penuh yang sedang aktif agar pemakaian RAM tetap hemat.
    static ACTIVE_WP_CACHE: RefCell<Option<(&'static str, GdiImage)>> = const { RefCell::new(None) };
    /// Cache thumbnail kecil (320x180) khusus kartu Settings -> Appearance.
    static THUMB_WP_CACHE: RefCell<HashMap<&'static str, GdiImage>> = RefCell::new(HashMap::new());
}

/// Releases cached GDI+ wallpaper images before `GdiplusShutdown`.
pub fn clear_caches() {
    trim_caches(false, false);
}

/// Drops wallpaper caches that are not currently visible to keep host RAM low.
pub fn trim_caches(keep_active_wp: bool, keep_thumbs: bool) {
    if !keep_active_wp {
        ACTIVE_WP_CACHE.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
    if !keep_thumbs {
        THUMB_WP_CACHE.with(|cell| {
            cell.borrow_mut().clear();
        });
    }
}

pub fn resolve_wallpaper_id(id: &str) -> &'static str {
    let normalized = id.trim().to_ascii_lowercase();
    let key = match normalized.as_str() {
        "cosmic_horizon" => "kryon-current",
        "aurora" => "northern-lights",
        "nebula" => "deep-nebula",
        "ocean" => "moonsea",
        "prism_mesh" => "prism-flow",
        "solar_dusk" => "mesh-dusk",
        other => other,
    };
    WALLPAPERS
        .iter()
        .find(|w| w.id.eq_ignore_ascii_case(key))
        .map(|w| w.id)
        .unwrap_or("kryon-current")
}

#[allow(dead_code)]
pub fn wallpaper_label(id: &str) -> &'static str {
    if id.eq_ignore_ascii_case("custom") {
        return "Custom Image";
    }
    let resolved = resolve_wallpaper_id(id);
    WALLPAPERS
        .iter()
        .find(|w| w.id == resolved)
        .map(|w| w.label)
        .unwrap_or("Kryon Current")
}

pub fn embedded_webp_bytes(id: &str) -> Option<&'static [u8]> {
    match id {
        "kryon-current" => Some(include_bytes!("../assets/wallpapers/kryon-current.webp")),
        "kryon-orbit" => Some(include_bytes!("../assets/wallpapers/kryon-orbit.webp")),
        "kryon-sphere" => Some(include_bytes!("../assets/wallpapers/kryon-sphere.webp")),
        "kryon-vortex" => Some(include_bytes!("../assets/wallpapers/kryon-vortex.webp")),
        "kryon-ribbon" => Some(include_bytes!("../assets/wallpapers/kryon-ribbon.webp")),
        "prism-flow" => Some(include_bytes!("../assets/wallpapers/prism-flow.webp")),
        "mesh-dusk" => Some(include_bytes!("../assets/wallpapers/mesh-dusk.webp")),
        "volcano-night" => Some(include_bytes!("../assets/wallpapers/volcano-night.webp")),
        "emberglow" => Some(include_bytes!("../assets/wallpapers/emberglow.webp")),
        "northern-lights" => Some(include_bytes!("../assets/wallpapers/northern-lights.webp")),
        "moonsea" => Some(include_bytes!("../assets/wallpapers/moonsea.webp")),
        "deep-nebula" => Some(include_bytes!("../assets/wallpapers/deep-nebula.webp")),
        "big-suro" => Some(include_bytes!("../assets/wallpapers/big-suro.webp")),
        "monte-ray" => Some(include_bytes!("../assets/wallpapers/monte-ray.webp")),
        "so-noma" => Some(include_bytes!("../assets/wallpapers/so-noma.webp")),
        "se-koya" => Some(include_bytes!("../assets/wallpapers/se-koya.webp")),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_wallpaper(
    canvas: &Canvas,
    rc: RECT,
    wallpaper_id: &str,
    custom_img: Option<&GdiImage>,
    theme: &Theme,
    living: bool,
    memory_ratio: f32,
) {
    let x = rc.left as f32;
    let y = rc.top as f32;
    let w = (rc.right - rc.left) as f32;
    let h = (rc.bottom - rc.top) as f32;
    if w <= 2.0 || h <= 2.0 {
        return;
    }

    if wallpaper_id.eq_ignore_ascii_case("custom") {
        if let Some(img) = custom_img {
            canvas.draw_image_cover(img, x, y, w, h);
            if w > 360.0 {
                canvas.fill_rect(x, y, w, h, Rgb::new(0x06, 0x05, 0x0E), 68);
            }
            return;
        }
    }

    let resolved = resolve_wallpaper_id(wallpaper_id);
    if resolved == "blank" {
        canvas.fill_rect(x, y, w, h, theme.window_bg, 255);
        return;
    }
    if resolved == "dynamic-sky" {
        paint_dynamic_sky(canvas, x, y, w, h, theme, living, memory_ratio);
        return;
    }

    let is_thumb = w <= 360.0;
    let mut drawn = false;

    if is_thumb {
        THUMB_WP_CACHE.with(|cell| {
            let mut map = cell.borrow_mut();
            if !map.contains_key(resolved) {
                if let Some(bytes) = embedded_webp_bytes(resolved) {
                    if let Some(img) = GdiImage::from_webp_bytes_thumb(bytes, 320, 180) {
                        map.insert(resolved, img);
                    }
                }
            }
            if let Some(img) = map.get(resolved) {
                canvas.draw_image_cover(img, x, y, w, h);
                drawn = true;
            }
        });
    } else {
        ACTIVE_WP_CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            let needs_load = match slot.as_ref() {
                Some((id, _)) => *id != resolved,
                None => true,
            };
            if needs_load {
                if let Some(bytes) = embedded_webp_bytes(resolved) {
                    let max_w = (w.ceil() as u32).clamp(960, 1600);
                    let max_h = (h.ceil() as u32).clamp(540, 900);
                    if let Some(img) = GdiImage::from_webp_bytes_thumb(bytes, max_w, max_h) {
                        *slot = Some((resolved, img));
                    }
                }
            }
            if let Some((_, ref img)) = *slot {
                canvas.draw_image_cover(img, x, y, w, h);
                drawn = true;
            }
        });
    }

    if !drawn {
        canvas.fill_rect(x, y, w, h, theme.window_bg, 255);
        return;
    }

    // Scrim tipis dan ambient glow halus saat mode Living Wallpaper aktif
    if !is_thumb {
        canvas.fill_rect(x, y, w, h, Rgb::new(0x06, 0x05, 0x0E), 52);
        if living {
            let boost = memory_ratio.clamp(0.0, 1.0);
            let alpha = (20.0 + boost * 48.0).min(80.0) as u8;
            canvas.fill_radial_glow(x + w * 0.5, y + h * 0.45, w * 0.42, h * 0.36, theme.accent, alpha);
        }
    }
}

fn paint_dynamic_sky(
    canvas: &Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    theme: &Theme,
    living: bool,
    memory_ratio: f32,
) {
    let st = unsafe { GetLocalTime() };
    let hour = st.wHour as f32 + st.wMinute as f32 / 60.0;
    let is_thumb = w <= 360.0;

    // 5 time-of-day sky palettes: Night, Dawn, Morning, Afternoon, Sunset
    let (top, bot, orb_col, orb_pos_x, orb_pos_y, show_stars) = if hour < 5.0 || hour >= 20.5 {
        // Night
        (
            Rgb::new(0x06, 0x09, 0x18),
            Rgb::new(0x16, 0x1B, 0x38),
            Rgb::new(0xDC, 0xE7, 0xFF),
            0.76,
            0.24,
            true,
        )
    } else if hour < 7.5 {
        // Dawn
        (
            Rgb::new(0x1F, 0x22, 0x4A),
            Rgb::new(0xF5, 0x9E, 0x7A),
            Rgb::new(0xFF, 0xDF, 0x9E),
            0.28,
            0.62,
            hour < 6.3,
        )
    } else if hour < 12.0 {
        // Morning
        (
            Rgb::new(0x1E, 0x4E, 0x8C),
            Rgb::new(0x66, 0xB2, 0xE8),
            Rgb::new(0xFF, 0xF1, 0xBD),
            0.38,
            0.28,
            false,
        )
    } else if hour < 17.0 {
        // Afternoon
        (
            Rgb::new(0x18, 0x3D, 0x7A),
            Rgb::new(0x4E, 0x8E, 0xD2),
            Rgb::new(0xFF, 0xEA, 0xAD),
            0.64,
            0.24,
            false,
        )
    } else {
        // Sunset / Dusk
        (
            Rgb::new(0x28, 0x16, 0x46),
            Rgb::new(0xE8, 0x6F, 0x51),
            Rgb::new(0xFF, 0xBE, 0x76),
            0.72,
            0.60,
            hour >= 18.8,
        )
    };

    canvas.fill_linear_gradient_rect(x, y, w, h, top, 255, bot, 255, 1);

    // Sun or Moon radial halo + disc
    let ox = x + w * orb_pos_x;
    let oy = y + h * orb_pos_y;
    let orb_r = if is_thumb { (w.min(h) * 0.14).max(6.0) } else { (w.min(h) * 0.065).max(26.0) };
    canvas.fill_radial_glow(ox, oy, orb_r * 4.5, orb_r * 3.8, orb_col, if is_thumb { 95 } else { 110 });
    canvas.fill_circle(ox, oy, orb_r, orb_col, if show_stars { 220 } else { 195 });

    // Subtle procedural stars during dusk & night
    if show_stars {
        const STARS: &[(f32, f32, f32, u8)] = &[
            (0.06, 0.09, 1.3, 180), (0.12, 0.18, 1.0, 140), (0.17, 0.06, 1.6, 210),
            (0.24, 0.14, 1.1, 150), (0.29, 0.25, 0.9, 120), (0.34, 0.08, 1.5, 200),
            (0.41, 0.16, 1.0, 145), (0.46, 0.05, 1.2, 165), (0.52, 0.21, 1.4, 190),
            (0.57, 0.11, 0.9, 130), (0.63, 0.07, 1.6, 215), (0.68, 0.19, 1.1, 155),
            (0.75, 0.10, 1.0, 140), (0.81, 0.15, 1.4, 195), (0.87, 0.06, 1.2, 175),
            (0.92, 0.18, 1.5, 205), (0.09, 0.31, 1.0, 130), (0.19, 0.38, 1.3, 170),
            (0.27, 0.44, 0.9, 115), (0.38, 0.34, 1.1, 145), (0.49, 0.39, 1.2, 160),
            (0.59, 0.32, 0.9, 125), (0.69, 0.38, 1.3, 165), (0.78, 0.35, 1.0, 135),
            (0.84, 0.42, 1.2, 155), (0.94, 0.33, 1.0, 140), (0.14, 0.50, 0.9, 105),
            (0.89, 0.49, 1.1, 110),
        ];
        for &(sx, sy, sr, sa) in STARS {
            let r = if is_thumb { (sr * 0.65).max(0.7) } else { sr };
            canvas.fill_circle(x + w * sx, y + h * sy, r, Rgb::new(0xFF, 0xFF, 0xFF), sa);
        }
    }

    // Soft horizon mist bands
    canvas.fill_radial_glow(x + w * 0.25, y + h * 0.88, w * 0.55, h * 0.26, bot, 90);
    canvas.fill_radial_glow(x + w * 0.78, y + h * 0.92, w * 0.48, h * 0.22, theme.accent, if is_thumb { 35 } else { 42 });

    // Light scrim for text readability + memory-aware ambient glow when Living Wallpaper is enabled
    if !is_thumb {
        canvas.fill_rect(x, y, w, h, Rgb::new(0x06, 0x05, 0x0E), 44);
        if living {
            let boost = memory_ratio.clamp(0.0, 1.0);
            let alpha = (18.0 + boost * 46.0).min(78.0) as u8;
            let glow_col = if boost >= 0.85 {
                Rgb::new(0xF4, 0x3F, 0x5E)
            } else if boost >= 0.65 {
                Rgb::new(0xF5, 0x9E, 0x0B)
            } else {
                theme.accent
            };
            canvas.fill_radial_glow(x + w * 0.5, y + h * 0.45, w * 0.42, h * 0.36, glow_col, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_eighteen_wallpapers_with_kryon_current_default() {
        assert_eq!(WALLPAPERS.len(), 18);
        assert_eq!(WALLPAPERS[0].id, "kryon-current");
        assert_eq!(WALLPAPERS.last().unwrap().id, "blank");
        assert_eq!(resolve_wallpaper_id("cosmic_horizon"), "kryon-current");
        assert_eq!(resolve_wallpaper_id("aurora"), "northern-lights");
        assert_eq!(resolve_wallpaper_id("dynamic-sky"), "dynamic-sky");
        assert_eq!(resolve_wallpaper_id("unknown-id"), "kryon-current");
        for wp in WALLPAPERS {
            assert!(!wp.label.is_empty());
            if wp.id != "blank" && wp.id != "dynamic-sky" {
                let bytes = embedded_webp_bytes(wp.id).expect("embedded bytes");
                assert!(bytes.len() > 1000 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
            }
        }
    }

    #[test]
    fn decodes_default_webp_wallpaper() {
        let bytes = embedded_webp_bytes("kryon-current").unwrap();
        let (w, h, rgba) = crate::gfx::decode_webp_rgba(bytes).expect("decode kryon-current.webp");
        assert_eq!(w, 1600);
        assert_eq!(h, 900);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
    }

    #[test]
    fn decodes_all_embedded_webp_wallpapers() {
        for wp in WALLPAPERS {
            if let Some(bytes) = embedded_webp_bytes(wp.id) {
                let (w, h, rgba) = crate::gfx::decode_webp_rgba(bytes)
                    .unwrap_or_else(|| panic!("failed to decode {}.webp", wp.id));
                assert!(w > 0 && w <= 1600, "{} bad width {w}", wp.id);
                assert!(h > 0 && h <= 900, "{} bad height {h}", wp.id);
                assert_eq!(rgba.len(), (w * h * 4) as usize);
            }
        }
    }
}
