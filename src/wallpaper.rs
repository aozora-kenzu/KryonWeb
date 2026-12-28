use crate::gfx::{Canvas, GdiImage};
use crate::theme::{Rgb, Theme};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;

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
    WallpaperDef { id: "blank", label: "Blank" },
];

thread_local! {
    /// Hanya menyimpan 1 wallpaper penuh yang sedang aktif agar pemakaian RAM tetap hemat.
    static ACTIVE_WP_CACHE: RefCell<Option<(&'static str, GdiImage)>> = const { RefCell::new(None) };
    /// Cache thumbnail kecil (320x180) khusus kartu Settings -> Appearance.
    static THUMB_WP_CACHE: RefCell<HashMap<&'static str, GdiImage>> = RefCell::new(HashMap::new());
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
                    if let Some(img) = GdiImage::from_webp_bytes(bytes) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_seventeen_wallpapers_with_kryon_current_default() {
        assert_eq!(WALLPAPERS.len(), 17);
        assert_eq!(WALLPAPERS[0].id, "kryon-current");
        assert_eq!(WALLPAPERS.last().unwrap().id, "blank");
        assert_eq!(resolve_wallpaper_id("cosmic_horizon"), "kryon-current");
        assert_eq!(resolve_wallpaper_id("aurora"), "northern-lights");
        assert_eq!(resolve_wallpaper_id("unknown-id"), "kryon-current");
        for wp in WALLPAPERS {
            assert!(!wp.label.is_empty());
            if wp.id != "blank" {
                let bytes = embedded_webp_bytes(wp.id).expect("embedded bytes");
                assert!(bytes.len() > 1000 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
            }
        }
    }

    #[test]
    fn decodes_default_webp_wallpaper() {
        let bytes = embedded_webp_bytes("kryon-current").unwrap();
        let (w, h, rgba) = crate::gfx::decode_webp_rgba(bytes).expect("decode kryon-current.webp");
        assert_eq!(w, 2048);
        assert_eq!(h, 1152);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
    }
}
