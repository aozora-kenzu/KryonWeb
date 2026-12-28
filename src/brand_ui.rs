//! Komponen visual bersama untuk KryonWeb-Setup dan Welcome Tour (onboarding)
//! agar keduanya berbagi palet, animasi, tipografi, dan primitif GDI+ yang sama tanpa duplikasi.

use crate::gfx::{draw_text_centered, draw_text_ellipsis, Canvas, GfxAssets};
use crate::theme::{Rgb, Theme};
use std::f32::consts::{PI, TAU};
use windows::Win32::Foundation::{RECT, SIZE};
use windows::Win32::Graphics::Gdi::{GetTextExtentPoint32W, SelectObject, HDC, HFONT, HGDIOBJ};

pub const CYAN: Rgb = Rgb::new(0x38, 0xBD, 0xF8);
pub const VIOLET: Rgb = Rgb::new(0xA8, 0x55, 0xF7);
pub const ORANGE: Rgb = Rgb::new(0xF5, 0x9E, 0x0B);
#[allow(dead_code)]
pub const SUCCESS: Rgb = Rgb::new(0x10, 0xB9, 0x81);
#[allow(dead_code)]
pub const DANGER: Rgb = Rgb::new(0xEF, 0x44, 0x44);
#[allow(dead_code)]
pub const DANGER_WARM: Rgb = Rgb::new(0xF9, 0x73, 0x16);

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuroraStyle {
    Brand,
    Uninstall,
    Error,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Danger,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum HeroRingMode {
    IdleOrbit {
        elapsed: f32,
        uninstall: bool,
    },
    Progress {
        pct: f32,
        uninstall: bool,
        done_wave: Option<f32>,
    },
    Error,
    /// Cincin melingkar dengan dua riak cahaya tipis yang mengembang saat logo mendarat.
    LandingRipples {
        elapsed: f32,
        land_at: f32,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum LangPillAlign {
    Left { x: i32, y: i32 },
    Center { cx: i32, y: i32 },
}

pub fn scale_dpi(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    1.0 - (1.0 - c).powi(3)
}

/// Bounce overshoot halus: tumbuh sedikit melewati 1.0 lalu kembali mendarat ke 1.0.
pub fn ease_out_back(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.5 * c * c * c + 1.5 * c * c
}

pub fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let k = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * k).round() as u8 };
    Rgb::new(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

pub fn rect_xywh(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub fn rect_contains(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn measure_text_width(hdc: HDC, font: HFONT, text: &str) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return 0;
    }
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        let mut sz = SIZE::default();
        let ok = GetTextExtentPoint32W(hdc, &wide, &mut sz).as_bool();
        let _ = SelectObject(hdc, old);
        if ok { sz.cx } else { (wide.len() as i32) * 8 }
    }
}

/// Menggambar latar gelap obsidian KryonWeb dengan aurora glow cyan-violet-orange.
/// `brightness` (`0.0..=1.0`) mengatur transisi dari gelap pekat ke cerah halus.
#[allow(clippy::too_many_arguments)]
pub fn draw_aurora_backdrop(
    canvas: &Canvas,
    rc: RECT,
    dpi: u32,
    theme: &Theme,
    style: AuroraStyle,
    elapsed: f32,
    energy: f32,
    brightness: f32,
) {
    let x = rc.left as f32;
    let y = rc.top as f32;
    let wf = (rc.right - rc.left) as f32;
    let hf = (rc.bottom - rc.top) as f32;
    if wf <= 1.0 || hf <= 1.0 {
        return;
    }
    let sf = |v: i32| scale_dpi(v, dpi) as f32;
    let bright = brightness.clamp(0.0, 1.0);
    let en = energy.clamp(0.0, 1.0);

    let deep_dark = Rgb::new(0x06, 0x05, 0x0B);
    let top_bg = lerp_rgb(deep_dark, theme.window_bg, bright);
    let bot_bg = lerp_rgb(deep_dark, theme.tabbar_bg, bright);
    canvas.fill_linear_gradient_rect(x, y, wf, hf, top_bg, 255, bot_bg, 255, 1);

    let cxf = x + wf * 0.5;
    let drift_x = (elapsed * 0.45).sin() * sf(26);
    let drift_y = (elapsed * 0.35).cos() * sf(16);

    match style {
        AuroraStyle::Error => {
            canvas.fill_radial_glow(cxf, y + sf(150), wf * 0.48, hf * 0.42, DANGER, (58.0 * bright) as u8);
            canvas.fill_radial_glow(x + wf * 0.2, y + hf * 0.85, wf * 0.40, hf * 0.36, VIOLET, (26.0 * bright) as u8);
        }
        AuroraStyle::Uninstall => {
            let a_danger = ((16.0 + en * 48.0) * bright) as u8;
            let a_violet = ((18.0 + en * 40.0) * bright) as u8;
            canvas.fill_radial_glow(
                cxf + drift_x,
                y + sf(138) + drift_y * 0.5,
                wf * 0.46,
                hf * 0.44,
                DANGER,
                a_danger,
            );
            canvas.fill_radial_glow(
                x + wf * 0.24 - drift_x * 0.6,
                y + hf * 0.82,
                wf * 0.42,
                hf * 0.36,
                VIOLET,
                a_violet,
            );
        }
        AuroraStyle::Brand => {
            let a_cyan = ((26.0 + en * 52.0) * bright) as u8;
            let a_violet = ((24.0 + en * 48.0) * bright) as u8;
            let a_orange = ((10.0 + en * 40.0) * bright) as u8;
            canvas.fill_radial_glow(
                x + wf * 0.22 + drift_x,
                y + hf * 0.24 + drift_y,
                wf * 0.48,
                hf * 0.46,
                CYAN,
                a_cyan,
            );
            canvas.fill_radial_glow(
                x + wf * 0.54 - drift_x * 0.5,
                y + sf(150) - drift_y * 0.4,
                wf * 0.44,
                hf * 0.40,
                VIOLET,
                a_violet,
            );
            canvas.fill_radial_glow(
                x + wf * 0.80 - drift_x * 0.7,
                y + hf * 0.84 - drift_y * 0.6,
                wf * 0.42,
                hf * 0.38,
                ORANGE,
                a_orange,
            );
        }
    }
}

/// Menggambar partikel cahaya halus gradasi cyan-violet-orange yang melayang naik,
/// bergoyang sinus halus, dan memudar masuk-keluar.
#[allow(clippy::too_many_arguments)]
pub fn draw_floating_particles(
    canvas: &Canvas,
    rc: RECT,
    dpi: u32,
    elapsed: f32,
    energy: f32,
    count: u32,
    brightness: f32,
    uninstall_palette: bool,
) {
    let x0 = rc.left as f32;
    let y0 = rc.top as f32;
    let wf = (rc.right - rc.left) as f32;
    let hf = (rc.bottom - rc.top) as f32;
    if wf <= 1.0 || hf <= 1.0 || count == 0 || brightness <= 0.01 {
        return;
    }
    let sf = |v: i32| scale_dpi(v, dpi) as f32;
    let en = energy.clamp(0.0, 1.0);
    let bright = brightness.clamp(0.0, 1.0);

    for n in 0..count {
        let hval = |k: u32| -> f32 {
            let v = n
                .wrapping_mul(2654435761)
                .wrapping_add(k.wrapping_mul(2246822519));
            ((v >> 16) % 1000) as f32 / 1000.0
        };
        let speed = 0.042 + hval(1) * 0.078;
        let phase = (elapsed * speed + hval(2)).fract();
        let sway = (elapsed * (0.48 + hval(4) * 0.85) + hval(5) * TAU).sin() * sf(20);
        let px = x0 + wf * (0.04 + hval(3) * 0.92) + sway;
        let py = y0 + hf * (1.04 - phase * 1.08);
        let radius = (sf(1) * 0.9 + hval(6) * sf(2) * 1.15).max(1.0);
        let fade = (phase * PI).sin().max(0.0);
        let alpha = (fade * (72.0 + en * 120.0) * bright).clamp(0.0, 220.0) as u8;
        if alpha < 3 {
            continue;
        }
        let col = if uninstall_palette {
            lerp_rgb(VIOLET, DANGER_WARM, hval(7))
        } else {
            // Gradasi halus antara cyan -> violet -> orange
            let g = hval(7);
            if g < 0.5 {
                lerp_rgb(CYAN, VIOLET, g * 2.0)
            } else {
                lerp_rgb(VIOLET, ORANGE, (g - 0.5) * 2.0)
            }
        };
        canvas.fill_circle(px, py, radius, col, alpha);
    }
}

/// Menggambar logo bola pita KryonWeb dengan halo glow, ring melingkar, serta
/// animasi bounce masuk / riak cahaya atau cincin progress.
#[allow(clippy::too_many_arguments)]
pub fn draw_hero_logo_with_ring(
    canvas: &Canvas,
    assets: &GfxAssets,
    theme: &Theme,
    dpi: u32,
    cx: f32,
    cy: f32,
    logo_base_px: i32,
    ring_radius_px: i32,
    intro_progress: f32,
    energy: f32,
    elapsed: f32,
    ring_mode: HeroRingMode,
    show_done_badge: bool,
) {
    let sf = |v: i32| scale_dpi(v, dpi) as f32;
    let intro = ease_out_back(intro_progress);
    let breathe = 1.0 + (elapsed * 2.0).sin() * 0.02;
    let ring_r = sf(ring_radius_px);
    let ring_stroke = (4.2 * dpi as f32 / 96.0).max(2.8);

    let halo_col = match ring_mode {
        HeroRingMode::Error => DANGER,
        HeroRingMode::IdleOrbit { uninstall: true, .. } => DANGER_WARM,
        HeroRingMode::Progress { uninstall: true, pct, .. } => {
            if pct >= 0.999 { theme.text_muted } else { DANGER_WARM }
        }
        _ => lerp_rgb(CYAN, VIOLET, 0.45 + 0.35 * (elapsed * 0.9).sin()),
    };
    canvas.fill_radial_glow(
        cx,
        cy,
        sf(ring_radius_px + 30) * breathe,
        sf(ring_radius_px + 30) * breathe,
        halo_col,
        (32.0 + energy.clamp(0.0, 1.0) * 48.0) as u8,
    );

    // Base subtle ring
    canvas.stroke_circle(cx, cy, ring_r, ring_stroke, theme.border, 190);

    match ring_mode {
        HeroRingMode::IdleOrbit { elapsed: t, uninstall } => {
            let rot = (t * 32.0) % 360.0;
            let arc_col = if uninstall { DANGER_WARM } else { CYAN };
            let thin = (2.2 * dpi as f32 / 96.0).max(1.5);
            canvas.stroke_arc(cx, cy, ring_r, rot, 68.0, thin, arc_col, 150);
            canvas.stroke_arc(cx, cy, ring_r, rot + 180.0, 52.0, thin, VIOLET, 135);
        }
        HeroRingMode::Progress { pct, uninstall, done_wave } => {
            let sweep = 360.0 * pct.clamp(0.0, 1.0);
            if uninstall {
                if sweep > 0.5 {
                    canvas.stroke_arc(cx, cy, ring_r, -90.0, sweep.min(180.0), ring_stroke, VIOLET, 245);
                }
                if sweep > 180.0 {
                    canvas.stroke_arc(cx, cy, ring_r, 90.0, sweep - 180.0, ring_stroke, DANGER_WARM, 245);
                }
            } else {
                if sweep > 0.5 {
                    canvas.stroke_arc(cx, cy, ring_r, -90.0, sweep.min(144.0), ring_stroke, CYAN, 250);
                }
                if sweep > 144.0 {
                    canvas.stroke_arc(cx, cy, ring_r, 54.0, (sweep - 144.0).min(136.0), ring_stroke, VIOLET, 250);
                }
                if sweep > 280.0 {
                    canvas.stroke_arc(cx, cy, ring_r, 190.0, sweep - 280.0, ring_stroke, ORANGE, 250);
                }
            }
            if let Some(wave) = done_wave {
                if (0.0..1.0).contains(&wave) {
                    let wr = ring_r + sf(135) * ease_out_cubic(wave);
                    let wa = ((1.0 - wave) * 165.0) as u8;
                    let wc = if uninstall { VIOLET } else { CYAN };
                    canvas.stroke_circle(cx, cy, wr, (2.4 * dpi as f32 / 96.0).max(1.5), wc, wa);
                }
            }
        }
        HeroRingMode::Error => {
            canvas.stroke_circle(cx, cy, ring_r, ring_stroke, DANGER, 210);
        }
        HeroRingMode::LandingRipples { elapsed: t, land_at } => {
            // Cincin aksen 3 warna tipis melingkari logo
            let thin = (2.4 * dpi as f32 / 96.0).max(1.6);
            let rot = (t * 24.0) % 360.0;
            canvas.stroke_arc(cx, cy, ring_r, rot, 110.0, thin, CYAN, 185);
            canvas.stroke_arc(cx, cy, ring_r, rot + 125.0, 105.0, thin, VIOLET, 175);
            canvas.stroke_arc(cx, cy, ring_r, rot + 245.0, 80.0, thin, ORANGE, 160);

            // Dua cincin riak cahaya tipis saat logo mendarat:
            // Riak 1 lebih cepat dan dekat; Riak 2 menyusul lebih lambat dan lebih jauh.
            if t >= land_at {
                let dt1 = t - land_at;
                let dur1 = 0.95;
                if dt1 < dur1 {
                    let p1 = ease_out_cubic(dt1 / dur1);
                    let r1 = ring_r + sf(105) * p1;
                    let a1 = ((1.0 - dt1 / dur1).powf(1.3) * 165.0).clamp(0.0, 180.0) as u8;
                    canvas.stroke_circle(cx, cy, r1, (1.8 * dpi as f32 / 96.0).max(1.2), CYAN, a1);
                }

                let dt2 = t - (land_at + 0.16);
                let dur2 = 1.45;
                if dt2 > 0.0 && dt2 < dur2 {
                    let p2 = ease_out_cubic(dt2 / dur2);
                    let r2 = ring_r + sf(175) * p2;
                    let a2 = ((1.0 - dt2 / dur2).powf(1.3) * 135.0).clamp(0.0, 150.0) as u8;
                    let col2 = lerp_rgb(VIOLET, ORANGE, p2 * 0.55);
                    canvas.stroke_circle(cx, cy, r2, (1.4 * dpi as f32 / 96.0).max(1.0), col2, a2);
                }
            }
        }
    }

    // Logo bola pita
    let logo_d = (sf(logo_base_px) * intro).max(4.0);
    if let Some(logo) = assets.logo_large.as_ref().or(assets.icon_small.as_ref()) {
        canvas.draw_image(logo, cx - logo_d * 0.5, cy - logo_d * 0.5, logo_d, logo_d);
    }

    if show_done_badge {
        let bx = cx + ring_r * 0.72;
        let by = cy + ring_r * 0.72;
        let br = sf(14);
        canvas.fill_circle(bx, by, br, SUCCESS, 255);
        canvas.stroke_circle(bx, by, br, 2.0, theme.window_bg, 255);
        canvas.icon_check(
            bx,
            by,
            sf(13),
            (1.9 * dpi as f32 / 96.0).max(1.4),
            Rgb::new(0xFF, 0xFF, 0xFF),
            255,
        );
    }
}

/// Menggambar baris pill pemilih bahasa (EN / ID / ES / ZH / VI / RU) gaya setup.
/// Mengembalikan pasangan `(RECT, index)` untuk hit-testing.
#[allow(clippy::too_many_arguments)]
pub fn draw_lang_pills(
    canvas: &Canvas,
    hdc: HDC,
    assets: &GfxAssets,
    theme: &Theme,
    dpi: u32,
    labels: &[&str],
    active_idx: usize,
    hovered_idx: Option<usize>,
    hover_blend: f32,
    align: LangPillAlign,
    alpha_scale: f32,
) -> Vec<(RECT, usize)> {
    let s = |v: i32| scale_dpi(v, dpi);
    let a = alpha_scale.clamp(0.0, 1.0);
    if a <= 0.02 || labels.is_empty() {
        return Vec::new();
    }

    let lh = s(28);
    let gap = s(6);
    let widths: Vec<i32> = labels
        .iter()
        .map(|lbl| (measure_text_width(hdc, assets.font_badge, lbl) + s(20)).max(s(38)))
        .collect();
    let total_w: i32 = widths.iter().sum::<i32>() + gap * (labels.len() as i32 - 1);

    let (mut lx, ly) = match align {
        LangPillAlign::Left { x, y } => (x, y),
        LangPillAlign::Center { cx, y } => (cx - total_w / 2, y),
    };

    let mut hits = Vec::with_capacity(labels.len());
    for (i, &lbl) in labels.iter().enumerate() {
        let lw = widths[i];
        let rc = rect_xywh(lx, ly, lw, lh);
        let active = i == active_idx;
        let g = if hovered_idx == Some(i) {
            hover_blend.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if active {
            canvas.fill_linear_gradient_round_rect(
                rc.left as f32,
                rc.top as f32,
                lw as f32,
                lh as f32,
                (lh as f32) * 0.5,
                CYAN,
                (238.0 * a) as u8,
                VIOLET,
                (238.0 * a) as u8,
                false,
            );
        } else {
            let bg = lerp_rgb(theme.card_bg, theme.card_hover_bg, g);
            let border = lerp_rgb(theme.border, CYAN, g * 0.55);
            canvas.fill_round_rect(
                rc.left as f32,
                rc.top as f32,
                lw as f32,
                lh as f32,
                (lh as f32) * 0.5,
                bg,
                ((148.0 + g * 82.0) * a) as u8,
            );
            canvas.stroke_round_rect(
                rc.left as f32 + 0.5,
                rc.top as f32 + 0.5,
                lw as f32 - 1.0,
                lh as f32 - 1.0,
                (lh as f32) * 0.5,
                1.0,
                border,
                ((135.0 + g * 85.0) * a) as u8,
            );
        }
        let text_col = if active {
            lerp_rgb(theme.window_bg, Rgb::new(0xFF, 0xFF, 0xFF), a)
        } else {
            lerp_rgb(theme.window_bg, lerp_rgb(theme.text_muted, theme.text_primary, g), a)
        };
        draw_text_centered(hdc, assets.font_badge, lbl, rc, text_col);
        hits.push((rc, i));
        lx += lw + gap;
    }
    hits
}

/// Tombol pill utama (gradasi cyan→violet atau danger) dan sekunder (gelap).
#[allow(clippy::too_many_arguments)]
pub fn draw_pill_button(
    canvas: &Canvas,
    hdc: HDC,
    assets: &GfxAssets,
    theme: &Theme,
    dpi: u32,
    rc: RECT,
    label: &str,
    style: ButtonStyle,
    hover_blend: f32,
    alpha_scale: f32,
) {
    let a = alpha_scale.clamp(0.0, 1.0);
    if a <= 0.02 {
        return;
    }
    let sf = |v: i32| scale_dpi(v, dpi) as f32;
    let g = hover_blend.clamp(0.0, 1.0);
    let x = rc.left as f32;
    let y = rc.top as f32;
    let w = (rc.right - rc.left) as f32;
    let h = (rc.bottom - rc.top) as f32;
    let r = h * 0.5;

    match style {
        ButtonStyle::Primary | ButtonStyle::Danger => {
            let (c1, c2) = if style == ButtonStyle::Danger {
                (DANGER, DANGER_WARM)
            } else {
                (CYAN, VIOLET)
            };
            let glow_alpha = ((36.0 + g * 62.0) * a) as u8;
            let pad = sf(4);
            canvas.fill_linear_gradient_round_rect(
                x - pad,
                y - pad,
                w + pad * 2.0,
                h + pad * 2.0,
                r + pad,
                c1,
                glow_alpha,
                c2,
                glow_alpha,
                false,
            );
            let lift = g * sf(1);
            let fill_a = (255.0 * a) as u8;
            canvas.fill_linear_gradient_round_rect(
                x - lift,
                y - lift,
                w + lift * 2.0,
                h + lift * 2.0,
                r + lift,
                c1,
                fill_a,
                c2,
                fill_a,
                false,
            );
            let txt = lerp_rgb(theme.window_bg, Rgb::new(0xFF, 0xFF, 0xFF), a);
            draw_text_centered(hdc, assets.font_ui_bold, label, rc, txt);
        }
        ButtonStyle::Secondary => {
            let bg = lerp_rgb(theme.card_bg, theme.card_hover_bg, g);
            let border = lerp_rgb(theme.border, CYAN, g * 0.65);
            canvas.fill_round_rect(x, y, w, h, r, bg, (238.0 * a) as u8);
            canvas.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, r, 1.1, border, (230.0 * a) as u8);
            let txt = lerp_rgb(theme.window_bg, theme.text_primary, a);
            draw_text_centered(hdc, assets.font_ui_bold, label, rc, txt);
        }
    }
}

/// Tombol tautan teks (mis. "Lewati") yang menyala halus saat di-hover tanpa perubahan kasar.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_link(
    canvas: &Canvas,
    hdc: HDC,
    assets: &GfxAssets,
    theme: &Theme,
    rc: RECT,
    label: &str,
    hover_blend: f32,
    alpha_scale: f32,
) {
    let a = alpha_scale.clamp(0.0, 1.0);
    if a <= 0.02 {
        return;
    }
    let g = hover_blend.clamp(0.0, 1.0);
    let h = (rc.bottom - rc.top) as f32;
    if g > 0.02 {
        canvas.fill_round_rect(
            rc.left as f32,
            rc.top as f32,
            (rc.right - rc.left) as f32,
            h,
            h * 0.5,
            CYAN,
            (g * 32.0 * a) as u8,
        );
    }
    let col = lerp_rgb(
        theme.window_bg,
        lerp_rgb(theme.text_muted, lerp_rgb(theme.text_primary, CYAN, 0.35), g),
        a,
    );
    draw_text_centered(hdc, assets.font_ui_sm, label, rc, col);
}

/// Toggle pill gaya setup dengan kotak centang gradasi cyan→violet + Hugeicon centang.
#[allow(clippy::too_many_arguments)]
pub fn draw_toggle_pill(
    canvas: &Canvas,
    hdc: HDC,
    assets: &GfxAssets,
    theme: &Theme,
    dpi: u32,
    rc: RECT,
    label: &str,
    sublabel: Option<&str>,
    checked: bool,
    hover_blend: f32,
    alpha_scale: f32,
) {
    let a = alpha_scale.clamp(0.0, 1.0);
    if a <= 0.02 {
        return;
    }
    let s = |v: i32| scale_dpi(v, dpi);
    let sf = |v: i32| s(v) as f32;
    let g = hover_blend.clamp(0.0, 1.0);
    let w = (rc.right - rc.left) as f32;
    let h = (rc.bottom - rc.top) as f32;
    let radius = if sublabel.is_some() { sf(14) } else { h * 0.5 };

    let bg = lerp_rgb(theme.card_bg, theme.card_hover_bg, g);
    let border = if checked {
        lerp_rgb(CYAN, VIOLET, 0.35)
    } else {
        lerp_rgb(theme.border, theme.text_muted, g * 0.55)
    };
    canvas.fill_round_rect(rc.left as f32, rc.top as f32, w, h, radius, bg, (220.0 * a) as u8);
    canvas.stroke_round_rect(
        rc.left as f32 + 0.5,
        rc.top as f32 + 0.5,
        w - 1.0,
        h - 1.0,
        radius,
        if checked { 1.25 } else { 1.0 },
        border,
        ((if checked { 198.0 } else { 155.0 }) * a) as u8,
    );

    let box_sz = s(18);
    let bx = rc.left + s(12);
    let by = rc.top + ((rc.bottom - rc.top) - box_sz) / 2;
    if checked {
        canvas.fill_linear_gradient_round_rect(
            bx as f32,
            by as f32,
            box_sz as f32,
            box_sz as f32,
            sf(6),
            CYAN,
            (255.0 * a) as u8,
            VIOLET,
            (255.0 * a) as u8,
            false,
        );
        canvas.icon_check(
            (bx + box_sz / 2) as f32,
            (by + box_sz / 2) as f32,
            sf(11),
            (1.7 * dpi as f32 / 96.0).max(1.3),
            Rgb::new(0xFF, 0xFF, 0xFF),
            (255.0 * a) as u8,
        );
    } else {
        canvas.fill_round_rect(
            bx as f32,
            by as f32,
            box_sz as f32,
            box_sz as f32,
            sf(6),
            theme.window_bg,
            (240.0 * a) as u8,
        );
        canvas.stroke_round_rect(
            bx as f32 + 0.5,
            by as f32 + 0.5,
            box_sz as f32 - 1.0,
            box_sz as f32 - 1.0,
            sf(6),
            1.2,
            theme.text_muted,
            (165.0 * a) as u8,
        );
    }

    let text_l = bx + box_sz + s(11);
    let text_r = rc.right - s(12);
    let prim_col = lerp_rgb(theme.window_bg, theme.text_primary, a);
    if let Some(sub) = sublabel {
        let mid = rc.top + (rc.bottom - rc.top) / 2;
        draw_text_ellipsis(
            hdc,
            assets.font_ui_bold,
            label,
            RECT { left: text_l, top: rc.top + s(6), right: text_r, bottom: mid + s(2) },
            prim_col,
        );
        draw_text_ellipsis(
            hdc,
            assets.font_badge,
            sub,
            RECT { left: text_l, top: mid, right: text_r, bottom: rc.bottom - s(5) },
            lerp_rgb(theme.window_bg, theme.text_muted, a),
        );
    } else {
        draw_text_ellipsis(
            hdc,
            assets.font_ui_sm,
            label,
            RECT { left: text_l, top: rc.top, right: text_r, bottom: rc.bottom },
            prim_col,
        );
    }
}

/// Indikator titik langkah di bawah kartu; titik aktif memanjang seperti kapsul.
#[allow(clippy::too_many_arguments)]
pub fn draw_step_dots(
    canvas: &Canvas,
    theme: &Theme,
    dpi: u32,
    cx: i32,
    cy: i32,
    total_steps: usize,
    active_step: usize,
    alpha_scale: f32,
) {
    let a = alpha_scale.clamp(0.0, 1.0);
    if total_steps == 0 || a <= 0.02 {
        return;
    }
    let sf = |v: i32| scale_dpi(v, dpi) as f32;
    let dot_d = sf(7);
    let active_w = sf(24);
    let gap = sf(8);
    let total_w = (total_steps.saturating_sub(1) as f32) * (dot_d + gap) + active_w;
    let mut x = cx as f32 - total_w * 0.5;
    let y = cy as f32 - dot_d * 0.5;

    for i in 0..total_steps {
        if i == active_step {
            canvas.fill_linear_gradient_round_rect(
                x,
                y,
                active_w,
                dot_d,
                dot_d * 0.5,
                CYAN,
                (250.0 * a) as u8,
                VIOLET,
                (250.0 * a) as u8,
                false,
            );
            x += active_w + gap;
        } else {
            canvas.fill_round_rect(
                x,
                y,
                dot_d,
                dot_d,
                dot_d * 0.5,
                theme.text_muted,
                (110.0 * a) as u8,
            );
            x += dot_d + gap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_and_color_lerp_behave_as_expected() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.5);

        assert!((ease_out_back(0.0) - 0.0).abs() < 1e-4);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-4);
        // Overshoot sedikit di atas 1.0 sebelum mendarat
        assert!(ease_out_back(0.65) > 1.0);

        assert_eq!(lerp_rgb(CYAN, VIOLET, 0.0), CYAN);
        assert_eq!(lerp_rgb(CYAN, VIOLET, 1.0), VIOLET);
        let mid = lerp_rgb(Rgb::new(0, 0, 0), Rgb::new(100, 200, 50), 0.5);
        assert_eq!(mid, Rgb::new(50, 100, 25));
    }
}
