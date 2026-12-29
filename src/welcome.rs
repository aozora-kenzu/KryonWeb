//! Welcome Tour (first-run onboarding) 4 langkah untuk KryonWeb.
//! Memakai ulang seluruh komponen visual bersama dari `crate::brand_ui`
//! dengan offscreen backdrop caching agar animasi 30 FPS berjalan sangat ringan tanpa lag.

use crate::brand_ui::{
    draw_aurora_backdrop, draw_floating_particles, draw_hero_logo_with_ring, draw_lang_pills,
    draw_pill_button, draw_step_dots, draw_text_link, draw_toggle_pill, ease_out_cubic, lerp_rgb,
    measure_text_width, rect_contains, rect_xywh, scale_dpi, AuroraStyle, ButtonStyle,
    HeroRingMode, LangPillAlign, CYAN, DANGER, ORANGE, VIOLET,
};
use crate::config::{AppConfig, SEARCH_ENGINES};
use crate::gfx::{
    draw_text_centered, draw_text_ellipsis, draw_text_wrapped, Canvas, GdiImage, GfxAssets,
};
use crate::i18n::{tr, Lang, ALL_LANGS};
use crate::sync::AccountProfile;
use crate::theme::{Rgb, Theme, THEMES};
use crate::wallpaper::{paint_wallpaper, resolve_wallpaper_id, WALLPAPERS};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject,
    HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};

pub const TOUR_TOTAL_STEPS: usize = 4;
pub const TOUR_FPS_INTERVAL_MS: u32 = 33; // ~30 FPS
const PARTICLE_COUNT: u32 = 50;
const IDLE_STOP_SECS: f32 = 4.5;
const INTRO_BACKDROP_SECS: f32 = 1.6;
const INTRO_LOGO_DELAY_SECS: f32 = 0.06;
const INTRO_LOGO_DUR_SECS: f32 = 0.75;
const INTRO_LAND_AT_SECS: f32 = 0.74;
const INTRO_RIPPLES_END_SECS: f32 = 2.45;
const STEP_SLIDE_DUR_SECS: f32 = 0.45;
const WP_PER_PAGE: usize = 6; // 3x2 grid seperti referensi, dengan paging untuk 17 wallpaper

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TourAction {
    WinMin,
    WinMax,
    WinClose,
    SetLanguage(String),
    SetWallpaper(String),
    WallpaperPagePrev,
    WallpaperPageNext,
    SetTheme(String),
    SetColorMode(String),
    SetSearchEngine(String),
    SetMemoryLimit(u32),
    ToggleAdBlock,
    ToggleRestoreSession,
    ToggleBookmarksBar,
    GoogleSignIn,
    GoogleSignOut,
    NextStep,
    PrevStep,
    GoToStep(usize),
    Finish,
    Skip,
}

#[derive(Debug, Clone)]
struct TourHit {
    rect: RECT,
    action: TourAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackdropKey {
    w: i32,
    h: i32,
    dpi: u32,
    is_wallpaper: bool,
    wallpaper_id: String,
    theme_id: String,
    color_mode: String,
    living: bool,
}

/// Cache bitmap offscreen untuk latar belakang (aurora / wallpaper) sehingga tick 30 FPS
/// cukup `BitBlt` dalam <0.3ms tanpa menghitung ulang radial gradient / skala WebP setiap frame.
struct CachedBackdrop {
    key: BackdropKey,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
}

impl CachedBackdrop {
    fn create(
        target_hdc: HDC,
        key: BackdropKey,
        draw_fn: impl FnOnce(&Canvas, RECT),
    ) -> Option<Self> {
        if key.w <= 0 || key.h <= 0 {
            return None;
        }
        unsafe {
            let mem_dc = CreateCompatibleDC(Some(target_hdc));
            if mem_dc.is_invalid() {
                return None;
            }
            let bitmap = CreateCompatibleBitmap(target_hdc, key.w, key.h);
            if bitmap.is_invalid() {
                let _ = DeleteDC(mem_dc);
                return None;
            }
            let old_bitmap = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
            if let Some(canvas) = Canvas::from_hdc(mem_dc) {
                draw_fn(&canvas, rect_xywh(0, 0, key.w, key.h));
            }
            Some(Self {
                key,
                mem_dc,
                bitmap,
                old_bitmap,
            })
        }
    }

    fn blit_to(&self, dst_hdc: HDC, x: i32, y: i32) {
        unsafe {
            let _ = BitBlt(
                dst_hdc,
                x,
                y,
                self.key.w,
                self.key.h,
                Some(self.mem_dc),
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

impl Drop for CachedBackdrop {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old_bitmap);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.mem_dc);
        }
    }
}

pub struct TourPaintCtx<'a> {
    pub viewport: RECT,
    pub dpi: u32,
    pub is_maximized: bool,
    pub theme: &'a Theme,
    pub lang: Lang,
    pub config: &'a AppConfig,
    pub custom_wp_img: Option<&'a GdiImage>,
    pub account: Option<&'a AccountProfile>,
    pub account_avatar: Option<&'a GdiImage>,
    pub oauth_busy: bool,
    pub mem_ratio: f32,
}

pub struct WelcomeTour {
    step: usize,
    is_replay: bool,
    started_at: Instant,
    step_started_at: Instant,
    last_activity: Instant,
    anim_clock: f32,
    wp_page: usize,
    hits: Vec<TourHit>,
    hover_idx: Option<usize>,
    last_hover_idx: Option<usize>,
    hover_blend: f32,
    reduced_motion: bool,
    backdrop_cache: Option<CachedBackdrop>,
}

impl WelcomeTour {
    pub fn new(is_replay: bool, reduced_motion: bool) -> Self {
        let now = Instant::now();
        Self {
            step: 0,
            is_replay,
            started_at: now,
            step_started_at: now,
            last_activity: now,
            anim_clock: 0.0,
            wp_page: 0,
            hits: Vec::new(),
            hover_idx: None,
            last_hover_idx: None,
            hover_blend: 0.0,
            reduced_motion,
            backdrop_cache: None,
        }
    }

    pub fn is_replay(&self) -> bool {
        self.is_replay
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn is_hovering(&self) -> bool {
        self.hover_idx.is_some()
    }

    /// Area paling atas di luar tombol caption `— □ ×` bisa di-drag sebagai `HTCAPTION`.
    pub fn is_caption_drag_at(&self, x: i32, y: i32, win_w: i32, dpi: u32) -> bool {
        let cap_h = scale_dpi(40, dpi);
        let btns_w = scale_dpi(138, dpi);
        y >= 0 && y < cap_h && x >= 0 && x < (win_w - btns_w)
    }

    pub fn next_step(&mut self) -> bool {
        if self.step + 1 < TOUR_TOTAL_STEPS {
            self.set_step(self.step + 1);
            true
        } else {
            false
        }
    }

    pub fn prev_step(&mut self) -> bool {
        if self.step > 0 {
            self.set_step(self.step - 1);
            true
        } else {
            false
        }
    }

    pub fn set_step(&mut self, next: usize) {
        let clamped = next.min(TOUR_TOTAL_STEPS - 1);
        if clamped != self.step {
            self.step = clamped;
            let now = Instant::now();
            self.step_started_at = now;
            self.last_activity = now;
            self.hover_idx = None;
            self.last_hover_idx = None;
            self.hover_blend = 0.0;
        }
    }

    pub fn prev_wp_page(&mut self) {
        let pages = wallpaper_page_count();
        self.wp_page = if self.wp_page == 0 {
            pages.saturating_sub(1)
        } else {
            self.wp_page - 1
        };
        self.wake();
    }

    pub fn next_wp_page(&mut self) {
        let pages = wallpaper_page_count();
        self.wp_page = (self.wp_page + 1) % pages.max(1);
        self.wake();
    }

    pub fn wake(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) -> bool {
        let new_hov = self.hits.iter().position(|h| rect_contains(&h.rect, x, y));
        let changed = new_hov != self.hover_idx;
        if changed {
            if new_hov.is_some() {
                self.last_hover_idx = new_hov;
                self.hover_blend = if self.reduced_motion { 1.0 } else { 0.0 };
            } else if self.reduced_motion {
                self.hover_blend = 0.0;
                self.last_hover_idx = None;
            }
            self.hover_idx = new_hov;
        }
        self.last_activity = Instant::now();
        changed
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        let had = self.hover_idx.is_some() || self.hover_blend > 0.01;
        self.hover_idx = None;
        if self.reduced_motion {
            self.hover_blend = 0.0;
            self.last_hover_idx = None;
        }
        if had {
            self.last_activity = Instant::now();
        }
        had
    }

    pub fn hit_test(&self, x: i32, y: i32) -> Option<TourAction> {
        self.hits
            .iter()
            .rev()
            .find(|h| rect_contains(&h.rect, x, y))
            .map(|h| h.action.clone())
    }

    /// Menentukan apakah timer 30 FPS masih diperlukan.
    /// Berhenti total saat animasi selesai dan tour diam agar CPU 0%.
    pub fn needs_animation(&self) -> bool {
        if self.reduced_motion {
            return false;
        }
        let hover_target = if self.hover_idx.is_some() { 1.0 } else { 0.0 };
        if (self.hover_blend - hover_target).abs() > 0.015 {
            return true;
        }
        let intro_elapsed = self.started_at.elapsed().as_secs_f32();
        if self.step == 0 && intro_elapsed < INTRO_RIPPLES_END_SECS + 0.15 {
            return true;
        }
        let step_elapsed = self.step_started_at.elapsed().as_secs_f32();
        if self.step > 0 && step_elapsed < STEP_SLIDE_DUR_SECS + 0.08 {
            return true;
        }
        self.last_activity.elapsed() < Duration::from_secs_f32(IDLE_STOP_SECS)
    }

    /// Dipanggil setiap tick 30 FPS (`~33ms`).
    pub fn tick(&mut self) -> bool {
        if self.reduced_motion {
            self.hover_blend = if self.hover_idx.is_some() { 1.0 } else { 0.0 };
            return false;
        }
        self.anim_clock += TOUR_FPS_INTERVAL_MS as f32 / 1000.0;

        let target = if self.hover_idx.is_some() { 1.0 } else { 0.0 };
        let step = 0.24;
        if self.hover_blend < target {
            self.hover_blend = (self.hover_blend + step).min(target);
        } else if self.hover_blend > target {
            self.hover_blend = (self.hover_blend - step).max(target);
            if self.hover_blend <= 0.01 {
                self.last_hover_idx = None;
            }
        }
        self.needs_animation()
    }

    fn hover_for_idx(&self, idx: usize) -> f32 {
        if self.hover_idx == Some(idx) {
            self.hover_blend
        } else if self.hover_idx.is_none() && self.last_hover_idx == Some(idx) {
            self.hover_blend
        } else {
            0.0
        }
    }

    fn ensure_backdrop_cache(&mut self, hdc: HDC, ctx: &TourPaintCtx<'_>) {
        let w = (ctx.viewport.right - ctx.viewport.left).max(1);
        let h = (ctx.viewport.bottom - ctx.viewport.top).max(1);
        // Mulai langkah 2 dst, tampilkan wallpaper aktif di latar belakang agar perubahan langsung terasa
        let is_wallpaper = self.step >= 1;
        let key = BackdropKey {
            w,
            h,
            dpi: ctx.dpi,
            is_wallpaper,
            wallpaper_id: ctx.config.wallpaper_id.clone(),
            theme_id: ctx.theme.id.to_string(),
            color_mode: ctx.config.color_mode.clone(),
            living: ctx.config.living_wallpaper,
        };
        let needs_rebuild = match &self.backdrop_cache {
            Some(c) => c.key != key,
            None => true,
        };
        if !needs_rebuild {
            return;
        }

        let dark_brand = THEMES[0];
        let wp_id = ctx.config.wallpaper_id.clone();
        let theme_copy = *ctx.theme;
        let living = ctx.config.living_wallpaper;
        let mem_ratio = ctx.mem_ratio;
        let dpi = ctx.dpi;
        let custom_wp = ctx.custom_wp_img;

        self.backdrop_cache = CachedBackdrop::create(hdc, key, |c, rc| {
            if is_wallpaper {
                paint_wallpaper(c, rc, &wp_id, custom_wp, &theme_copy, living, mem_ratio);
                let scrim = if theme_copy.is_dark {
                    Rgb::new(0x08, 0x06, 0x10)
                } else {
                    Rgb::new(0x10, 0x0E, 0x1A)
                };
                c.fill_rect(0.0, 0.0, rc.right as f32, rc.bottom as f32, scrim, 88);
            } else {
                draw_aurora_backdrop(c, rc, dpi, &dark_brand, AuroraStyle::Brand, 0.0, 0.65, 1.0);
            }
        });
    }

    pub fn paint(&mut self, hdc: HDC, canvas: &Canvas, assets: &GfxAssets, ctx: &TourPaintCtx<'_>) {
        self.hits.clear();
        self.ensure_backdrop_cache(hdc, ctx);

        let vp = ctx.viewport;
        let w = (vp.right - vp.left).max(1);
        let h = (vp.bottom - vp.top).max(1);
        let dpi = ctx.dpi;
        let s = |v: i32| scale_dpi(v, dpi);
        let sf = |v: i32| s(v) as f32;

        let intro_t = if self.reduced_motion {
            10.0
        } else {
            self.started_at.elapsed().as_secs_f32()
        };
        let step_t = if self.reduced_motion {
            10.0
        } else {
            self.step_started_at.elapsed().as_secs_f32()
        };
        let particle_t = if self.reduced_motion {
            1.2
        } else {
            self.anim_clock
        };

        // 1. Blit latar belakang dari cache (instan, nol lag)
        if let Some(ref cache) = self.backdrop_cache {
            cache.blit_to(hdc, vp.left, vp.top);
        } else {
            canvas.fill_rect(vp.left as f32, vp.top as f32, w as f32, h as f32, THEMES[0].window_bg, 255);
        }

        // Latar langkah 1 mulai gelap pekat lalu mencerahkan ~1,6 detik dengan easing keluar
        let backdrop_bright = ease_out_cubic(intro_t / INTRO_BACKDROP_SECS);
        if self.step == 0 && backdrop_bright < 0.995 {
            let dark_alpha = ((1.0 - backdrop_bright) * 238.0).clamp(0.0, 245.0) as u8;
            canvas.fill_rect(
                vp.left as f32,
                vp.top as f32,
                w as f32,
                h as f32,
                Rgb::new(0x05, 0x04, 0x0A),
                dark_alpha,
            );
        }

        // 2. ~50 partikel cahaya halus cyan-violet-orange melayang naik (30 FPS, stop saat diam)
        draw_floating_particles(
            canvas,
            vp,
            dpi,
            particle_t,
            if self.step == 0 { 0.68 } else { 0.48 },
            PARTICLE_COUNT,
            if self.step == 0 { backdrop_bright } else { 0.85 },
            false,
        );

        // 3. Tombol kontrol jendela minimal (— □ ×) mengambang di pojok kanan atas
        self.paint_floating_caption_buttons(canvas, ctx, &s, &sf);

        // 4. Konten langkah aktif
        let dark_brand_theme = &THEMES[0];
        if self.step == 0 {
            self.paint_step_welcome(hdc, canvas, assets, ctx, intro_t, particle_t, dark_brand_theme);
        } else {
            self.paint_step_card(hdc, canvas, assets, ctx, step_t, &s, &sf);
        }
    }

    fn paint_floating_caption_buttons<S, SF>(
        &mut self,
        canvas: &Canvas,
        ctx: &TourPaintCtx<'_>,
        s: &S,
        sf: &SF,
    ) where
        S: Fn(i32) -> i32,
        SF: Fn(i32) -> f32,
    {
        let vp = ctx.viewport;
        let btn_w = s(44);
        let btn_h = s(34);
        let top = vp.top;
        let stroke = (1.25 * ctx.dpi as f32 / 96.0).max(1.0);
        let ic_col = Rgb::new(0xE8, 0xE6, 0xF2);

        let close_rc = rect_xywh(vp.right - btn_w, top, btn_w, btn_h);
        let max_rc = rect_xywh(close_rc.left - btn_w, top, btn_w, btn_h);
        let min_rc = rect_xywh(max_rc.left - btn_w, top, btn_w, btn_h);

        let items = [
            (min_rc, 0u8, TourAction::WinMin),
            (max_rc, 1u8, TourAction::WinMax),
            (close_rc, 2u8, TourAction::WinClose),
        ];

        for (rc, kind, act) in items {
            let idx = self.hits.len();
            let g = self.hover_for_idx(idx);
            if g > 0.02 {
                let bg = if kind == 2 { DANGER } else { Rgb::new(0xFF, 0xFF, 0xFF) };
                let alpha = if kind == 2 { (g * 220.0) as u8 } else { (g * 38.0) as u8 };
                canvas.fill_rect(
                    rc.left as f32,
                    rc.top as f32,
                    (rc.right - rc.left) as f32,
                    (rc.bottom - rc.top) as f32,
                    bg,
                    alpha,
                );
            }
            let cx = (rc.left + rc.right) as f32 * 0.5;
            let cy = (rc.top + rc.bottom) as f32 * 0.5;
            let col = if kind == 2 && g > 0.2 { Rgb::new(0xFF, 0xFF, 0xFF) } else { ic_col };
            match kind {
                0 => {
                    let hw = sf(5);
                    canvas.draw_line(cx - hw, cy, cx + hw, cy, stroke, col, 235);
                }
                1 => {
                    let sz = sf(9);
                    if ctx.is_maximized {
                        canvas.stroke_round_rect(cx - sz * 0.35, cy - sz * 0.65, sz * 0.85, sz * 0.85, 1.0, stroke, col, 215);
                        canvas.stroke_round_rect(cx - sz * 0.6, cy - sz * 0.35, sz * 0.85, sz * 0.85, 1.0, stroke, col, 235);
                    } else {
                        canvas.stroke_round_rect(cx - sz * 0.5, cy - sz * 0.5, sz, sz, 1.0, stroke, col, 235);
                    }
                }
                _ => {
                    let d = sf(4);
                    canvas.draw_line(cx - d, cy - d, cx + d, cy + d, stroke, col, 240);
                    canvas.draw_line(cx + d, cy - d, cx - d, cy + d, stroke, col, 240);
                }
            }
            self.hits.push(TourHit { rect: rc, action: act });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_step_welcome(
        &mut self,
        hdc: HDC,
        canvas: &Canvas,
        assets: &GfxAssets,
        ctx: &TourPaintCtx<'_>,
        intro_t: f32,
        particle_t: f32,
        brand_theme: &Theme,
    ) {
        let c = ctx.viewport;
        let w = (c.right - c.left).max(1);
        let h = (c.bottom - c.top).max(1);
        let dpi = ctx.dpi;
        let s = |v: i32| scale_dpi(v, dpi);
        let sf = |v: i32| s(v) as f32;
        let cx = c.left + w / 2;
        let cxf = cx as f32;

        let block_h = s(442);
        let top_y = (c.top + (h - block_h) / 2).max(c.top + s(40));

        // Logo bola pita + bounce 0,75s + 2 cincin riak cahaya saat mendarat
        let logo_cy = (top_y + s(86)) as f32;
        let logo_prog = ((intro_t - INTRO_LOGO_DELAY_SECS) / INTRO_LOGO_DUR_SECS).clamp(0.0, 1.0);
        if intro_t >= INTRO_LOGO_DELAY_SECS {
            draw_hero_logo_with_ring(
                canvas,
                assets,
                brand_theme,
                dpi,
                cxf,
                logo_cy,
                100,
                70,
                logo_prog,
                0.72,
                particle_t,
                HeroRingMode::LandingRipples {
                    elapsed: intro_t,
                    land_at: INTRO_LAND_AT_SECS,
                },
                false,
            );
        }

        let stagger = |delay: f32, dur: f32| -> (f32, i32) {
            let p = ease_out_cubic((intro_t - delay) / dur);
            let dy = ((1.0 - p) * sf(18)).round() as i32;
            (p, dy)
        };

        // Judul sambutan
        let (a_title, dy_title) = stagger(0.26, 0.44);
        if a_title > 0.02 {
            let col = lerp_rgb(brand_theme.window_bg, brand_theme.text_primary, a_title);
            draw_text_centered(
                hdc,
                assets.font_title,
                tr(ctx.lang, "tour_welcome_title"),
                rect_xywh(c.left + s(32), top_y + s(182) + dy_title, w - s(64), s(44)),
                col,
            );
        }

        // Subjudul
        let (a_sub, dy_sub) = stagger(0.40, 0.44);
        if a_sub > 0.02 {
            let col = lerp_rgb(brand_theme.window_bg, brand_theme.text_muted, a_sub);
            draw_text_centered(
                hdc,
                assets.font_subtitle,
                tr(ctx.lang, "tour_welcome_sub"),
                rect_xywh(c.left + s(48), top_y + s(230) + dy_sub, w - s(96), s(28)),
                col,
            );
        }

        // Pill pilihan bahasa 12 bahasa (2 baris x 6) di dalam wadah kapsul gelap
        let (a_lang, dy_lang) = stagger(0.54, 0.44);
        if a_lang > 0.02 {
            let labels: Vec<&str> = ALL_LANGS.iter().map(|l| l.label()).collect();
            let active_idx = ALL_LANGS.iter().position(|&l| l == ctx.lang).unwrap_or(0);

            let pill_y = top_y + s(276) + dy_lang;
            let bar_w = s(296);
            let bar_h = s(74);
            canvas.fill_round_rect(
                (cx - bar_w / 2) as f32,
                (pill_y - s(6)) as f32,
                bar_w as f32,
                bar_h as f32,
                sf(14),
                Rgb::new(0x0D, 0x0A, 0x14),
                (195.0 * a_lang) as u8,
            );
            canvas.stroke_round_rect(
                (cx - bar_w / 2) as f32 + 0.5,
                (pill_y - s(6)) as f32 + 0.5,
                bar_w as f32 - 1.0,
                bar_h as f32 - 1.0,
                sf(14),
                1.0,
                brand_theme.border,
                (170.0 * a_lang) as u8,
            );

            let row1 = &labels[..6.min(labels.len())];
            let base_hit1 = self.hits.len();
            let hovered1 = self
                .hover_idx
                .or(self.last_hover_idx)
                .and_then(|idx| {
                    if idx >= base_hit1 && idx < base_hit1 + row1.len() {
                        Some(idx - base_hit1)
                    } else {
                        None
                    }
                });
            let active1 = if active_idx < 6 { active_idx } else { usize::MAX };
            let hits1 = draw_lang_pills(
                canvas,
                hdc,
                assets,
                brand_theme,
                dpi,
                row1,
                active1,
                hovered1,
                self.hover_blend,
                LangPillAlign::Center { cx, y: pill_y },
                a_lang,
            );
            for (rc, i) in hits1 {
                self.hits.push(TourHit {
                    rect: rc,
                    action: TourAction::SetLanguage(ALL_LANGS[i].code().to_string()),
                });
            }

            if labels.len() > 6 {
                let row2 = &labels[6..];
                let base_hit2 = self.hits.len();
                let hovered2 = self
                    .hover_idx
                    .or(self.last_hover_idx)
                    .and_then(|idx| {
                        if idx >= base_hit2 && idx < base_hit2 + row2.len() {
                            Some(idx - base_hit2)
                        } else {
                            None
                        }
                    });
                let active2 = if active_idx >= 6 { active_idx - 6 } else { usize::MAX };
                let hits2 = draw_lang_pills(
                    canvas,
                    hdc,
                    assets,
                    brand_theme,
                    dpi,
                    row2,
                    active2,
                    hovered2,
                    self.hover_blend,
                    LangPillAlign::Center { cx, y: pill_y + s(34) },
                    a_lang,
                );
                for (rc, i) in hits2 {
                    self.hits.push(TourHit {
                        rect: rc,
                        action: TourAction::SetLanguage(ALL_LANGS[i + 6].code().to_string()),
                    });
                }
            }
        }

        // Tombol Mulai (gradasi cyan->violet) & teks Lewati
        let (a_btn, dy_btn) = stagger(0.70, 0.44);
        if a_btn > 0.02 {
            let start_lbl = tr(ctx.lang, "tour_start");
            let btn_w = (measure_text_width(hdc, assets.font_ui_bold, start_lbl) + s(76)).max(s(196));
            let btn_h = s(44);
            let btn_rc = rect_xywh(cx - btn_w / 2, top_y + s(364) + dy_btn, btn_w, btn_h);
            let start_idx = self.hits.len();
            draw_pill_button(
                canvas,
                hdc,
                assets,
                brand_theme,
                dpi,
                btn_rc,
                start_lbl,
                ButtonStyle::Primary,
                self.hover_for_idx(start_idx),
                a_btn,
            );
            self.hits.push(TourHit {
                rect: btn_rc,
                action: TourAction::NextStep,
            });

            let skip_lbl = tr(ctx.lang, "tour_skip");
            let skip_w = (measure_text_width(hdc, assets.font_ui_sm, skip_lbl) + s(36)).max(s(92));
            let skip_rc = rect_xywh(cx - skip_w / 2, top_y + s(418) + dy_btn, skip_w, s(30));
            let skip_idx = self.hits.len();
            draw_text_link(
                canvas,
                hdc,
                assets,
                brand_theme,
                skip_rc,
                skip_lbl,
                self.hover_for_idx(skip_idx),
                a_btn,
            );
            self.hits.push(TourHit {
                rect: skip_rc,
                action: TourAction::Skip,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_step_card<S, SF>(
        &mut self,
        hdc: HDC,
        canvas: &Canvas,
        assets: &GfxAssets,
        ctx: &TourPaintCtx<'_>,
        step_t: f32,
        s: &S,
        sf: &SF,
    ) where
        S: Fn(i32) -> i32,
        SF: Fn(i32) -> f32,
    {
        let c = ctx.viewport;
        let cw = (c.right - c.left).max(1);
        let ch = (c.bottom - c.top).max(1);
        let dpi = ctx.dpi;
        let stroke = (1.4 * dpi as f32 / 96.0).max(1.1);

        // Geser masuk dari kanan sambil fade-in sekitar 0,45 detik
        let slide_p = ease_out_cubic(step_t / STEP_SLIDE_DUR_SECS);
        let dx = ((1.0 - slide_p) * sf(72)).round() as i32;
        let alpha = slide_p;

        // Tinggi kartu proporsional sesuai isi tiap langkah (Langkah 4 lebih ringkas)
        let desired_h = match self.step {
            1 => s(548),
            2 => s(532),
            _ => s(372),
        };
        let card_w = (cw - s(72)).clamp(s(500), s(748));
        let card_h = desired_h.min((ch - s(92)).max(s(340)));
        let card_x = c.left + (cw - card_w) / 2 + dx;
        let card_y = c.top + (ch - card_h - s(24)) / 2;
        let card_rc = rect_xywh(card_x, card_y, card_w, card_h);

        // Kartu mengikuti tema & mode warna pengguna secara langsung (Dark / Light / AMOLED / Automatic)
        let card_theme = ctx.theme;
        canvas.fill_round_rect(
            card_rc.left as f32,
            card_rc.top as f32,
            card_w as f32,
            card_h as f32,
            sf(18),
            card_theme.toolbar_bg,
            (238.0 * alpha) as u8,
        );
        canvas.stroke_round_rect(
            card_rc.left as f32 + 0.5,
            card_rc.top as f32 + 0.5,
            card_w as f32 - 1.0,
            card_h as f32 - 1.0,
            sf(18),
            1.1,
            card_theme.border,
            (215.0 * alpha) as u8,
        );

        let pad = s(26);
        let inner_l = card_rc.left + pad;
        let inner_r = card_rc.right - pad;
        let inner_w = inner_r - inner_l;

        // Header kartu: logo mini + judul + subjudul + tautan Lewati di pojok kanan
        let mut y = card_rc.top + s(22);
        if let Some(logo) = assets.logo_large.as_ref().or(assets.icon_small.as_ref()) {
            canvas.draw_image(logo, inner_l as f32, (y + s(2)) as f32, sf(36), sf(36));
        }

        let skip_lbl = tr(ctx.lang, "tour_skip");
        let skip_w = (measure_text_width(hdc, assets.font_ui_sm, skip_lbl) + s(24)).max(s(72));
        let skip_rc = rect_xywh(inner_r - skip_w, y + s(4), skip_w, s(28));
        let skip_idx = self.hits.len();
        draw_text_link(
            canvas,
            hdc,
            assets,
            card_theme,
            skip_rc,
            skip_lbl,
            self.hover_for_idx(skip_idx),
            alpha,
        );
        self.hits.push(TourHit {
            rect: skip_rc,
            action: TourAction::Skip,
        });

        let (title_key, sub_key) = match self.step {
            1 => ("tour_step2_title", "tour_step2_sub"),
            2 => ("tour_step3_title", "tour_step3_sub"),
            _ => ("tour_step4_title", "tour_step4_sub"),
        };
        let title_col = lerp_rgb(card_theme.toolbar_bg, card_theme.text_primary, alpha);
        let sub_col = lerp_rgb(card_theme.toolbar_bg, card_theme.text_muted, alpha);

        draw_text_ellipsis(
            hdc,
            assets.font_ui_bold,
            tr(ctx.lang, title_key),
            RECT {
                left: inner_l + s(46),
                top: y,
                right: skip_rc.left - s(10),
                bottom: y + s(24),
            },
            title_col,
        );
        draw_text_ellipsis(
            hdc,
            assets.font_badge,
            tr(ctx.lang, sub_key),
            RECT {
                left: inner_l + s(46),
                top: y + s(24),
                right: skip_rc.left - s(10),
                bottom: y + s(42),
            },
            sub_col,
        );
        y += s(56);

        match self.step {
            1 => self.paint_step2_appearance(hdc, canvas, assets, ctx, card_theme, inner_l, inner_r, inner_w, y, alpha, stroke, s, sf),
            2 => self.paint_step3_preferences(hdc, canvas, assets, ctx, card_theme, inner_l, inner_r, inner_w, y, alpha, s, sf),
            _ => self.paint_step4_account(hdc, canvas, assets, ctx, card_theme, inner_l, inner_r, inner_w, y, alpha, stroke, s, sf),
        }

        // Tombol Kembali (kiri) & Lanjutkan/Selesai (kanan) di bagian bawah dalam kartu
        let btn_h = s(40);
        let footer_y = card_rc.bottom - s(22) - btn_h;
        let back_lbl = tr(ctx.lang, "tour_back");
        let back_w = (measure_text_width(hdc, assets.font_ui_bold, back_lbl) + s(48)).max(s(112));
        let back_rc = rect_xywh(inner_l, footer_y, back_w, btn_h);
        let back_idx = self.hits.len();
        draw_pill_button(
            canvas,
            hdc,
            assets,
            card_theme,
            dpi,
            back_rc,
            back_lbl,
            ButtonStyle::Secondary,
            self.hover_for_idx(back_idx),
            alpha,
        );
        self.hits.push(TourHit {
            rect: back_rc,
            action: TourAction::PrevStep,
        });

        let is_last = self.step + 1 >= TOUR_TOTAL_STEPS;
        let next_lbl = tr(ctx.lang, if is_last { "tour_finish" } else { "tour_next" });
        let next_w = (measure_text_width(hdc, assets.font_ui_bold, next_lbl) + s(58)).max(s(136));
        let next_rc = rect_xywh(inner_r - next_w, footer_y, next_w, btn_h);
        let next_idx = self.hits.len();
        draw_pill_button(
            canvas,
            hdc,
            assets,
            card_theme,
            dpi,
            next_rc,
            next_lbl,
            ButtonStyle::Primary,
            self.hover_for_idx(next_idx),
            alpha,
        );
        self.hits.push(TourHit {
            rect: next_rc,
            action: if is_last {
                TourAction::Finish
            } else {
                TourAction::NextStep
            },
        });

        // Indikator titik langkah DI BAWAH kartu (titik aktif memanjang seperti kapsul)
        let dots_cx = c.left + cw / 2;
        let dots_cy = (card_rc.bottom + s(22)).min(c.bottom - s(14));
        draw_step_dots(canvas, card_theme, dpi, dots_cx, dots_cy, TOUR_TOTAL_STEPS, self.step, alpha);
        let dot_hit_w = s(24);
        let dot_total_w = dot_hit_w * TOUR_TOTAL_STEPS as i32;
        let dot_start_x = dots_cx - dot_total_w / 2;
        for i in 0..TOUR_TOTAL_STEPS {
            self.hits.push(TourHit {
                rect: rect_xywh(dot_start_x + (i as i32) * dot_hit_w, dots_cy - s(12), dot_hit_w, s(24)),
                action: TourAction::GoToStep(i),
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_step2_appearance<S, SF>(
        &mut self,
        hdc: HDC,
        canvas: &Canvas,
        assets: &GfxAssets,
        ctx: &TourPaintCtx<'_>,
        th: &Theme,
        left: i32,
        right: i32,
        inner_w: i32,
        mut y: i32,
        alpha: f32,
        stroke: f32,
        s: &S,
        sf: &SF,
    ) where
        S: Fn(i32) -> i32,
        SF: Fn(i32) -> f32,
    {
        let title_col = lerp_rgb(th.toolbar_bg, th.text_primary, alpha);
        let muted_col = lerp_rgb(th.toolbar_bg, th.text_muted, alpha);

        // Baris mini paging wallpaper (< 1/3 >) di kanan atas grid
        let pages = wallpaper_page_count();
        let page = self.wp_page.min(pages.saturating_sub(1));
        let nav_h = s(22);
        let nav_w = s(26);
        let next_rc = rect_xywh(right - nav_w, y - s(24), nav_w, nav_h);
        let prev_rc = rect_xywh(right - nav_w * 2 - s(40), y - s(24), nav_w, nav_h);
        let page_lbl = format!("{}/{}", page + 1, pages);
        draw_text_centered(
            hdc,
            assets.font_badge,
            &page_lbl,
            RECT { left: prev_rc.right, top: y - s(24), right: next_rc.left, bottom: y - s(2) },
            muted_col,
        );
        for (rc, lbl, act) in [
            (prev_rc, "‹", TourAction::WallpaperPagePrev),
            (next_rc, "›", TourAction::WallpaperPageNext),
        ] {
            let idx = self.hits.len();
            let g = self.hover_for_idx(idx);
            let bg = lerp_rgb(th.card_bg, th.card_hover_bg, g);
            canvas.fill_round_rect(rc.left as f32, rc.top as f32, nav_w as f32, nav_h as f32, sf(7), bg, (220.0 * alpha) as u8);
            canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, nav_w as f32 - 1.0, nav_h as f32 - 1.0, sf(7), 1.0, lerp_rgb(th.border, CYAN, g * 0.6), (200.0 * alpha) as u8);
            draw_text_centered(hdc, assets.font_ui_bold, lbl, rc, title_col);
            self.hits.push(TourHit { rect: rc, action: act });
        }

        // Grid 3x2 Thumbnail Wallpaper (besar & jernih seperti gambar referensi)
        let cols = 3;
        let gap = s(12);
        let cell_w = (inner_w - gap * (cols - 1)) / cols;
        let cell_h = s(96);
        let resolved_active = resolve_wallpaper_id(&ctx.config.wallpaper_id);
        let start_idx = page * WP_PER_PAGE;
        let slice_end = (start_idx + WP_PER_PAGE).min(WALLPAPERS.len());

        for (slot, wp) in WALLPAPERS[start_idx..slice_end].iter().enumerate() {
            let r = (slot as i32) / cols;
            let c = (slot as i32) % cols;
            let bx = left + c * (cell_w + gap);
            let by = y + r * (cell_h + s(24));
            let rc = rect_xywh(bx, by, cell_w, cell_h);
            let active = resolved_active == wp.id;
            let hit_i = self.hits.len();
            let g = self.hover_for_idx(hit_i);

            canvas.set_clip_round_rect(bx as f32, by as f32, cell_w as f32, cell_h as f32, sf(11));
            paint_wallpaper(canvas, rc, wp.id, ctx.custom_wp_img, th, false, 0.2);
            canvas.reset_clip();

            if active {
                canvas.stroke_gradient_round_rect(
                    bx as f32 + 0.5,
                    by as f32 + 0.5,
                    cell_w as f32 - 1.0,
                    cell_h as f32 - 1.0,
                    sf(11),
                    2.0,
                    CYAN,
                    VIOLET,
                    (255.0 * alpha) as u8,
                );
                let cx_b = (bx + cell_w - s(16)) as f32;
                let cy_b = (by + s(16)) as f32;
                canvas.fill_linear_gradient_round_rect(
                    cx_b - sf(10),
                    cy_b - sf(10),
                    sf(20),
                    sf(20),
                    sf(10),
                    CYAN,
                    (255.0 * alpha) as u8,
                    VIOLET,
                    (255.0 * alpha) as u8,
                    false,
                );
                canvas.icon_check(cx_b, cy_b, sf(10), stroke * 1.15, Rgb::new(0xFF, 0xFF, 0xFF), (255.0 * alpha) as u8);
            } else {
                canvas.stroke_round_rect(
                    bx as f32 + 0.5,
                    by as f32 + 0.5,
                    cell_w as f32 - 1.0,
                    cell_h as f32 - 1.0,
                    sf(11),
                    1.0,
                    lerp_rgb(th.border, CYAN, g * 0.6),
                    (210.0 * alpha) as u8,
                );
            }

            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                wp.label,
                RECT { left: bx + s(2), top: by + cell_h + s(3), right: bx + cell_w, bottom: by + cell_h + s(20) },
                if active { title_col } else { muted_col },
            );
            self.hits.push(TourHit {
                rect: rc,
                action: TourAction::SetWallpaper(wp.id.to_string()),
            });
        }
        y += 2 * (cell_h + s(24)) + s(6);

        // Sub-kartu Theme (12 swatch lingkaran gradasi dengan ring aktif + centang)
        let dot_d_default = s(22);
        let dot_gap_default = s(10);
        let total_dots_default = (THEMES.len() as i32) * dot_d_default + ((THEMES.len() as i32) - 1) * dot_gap_default;
        let stack_dots = inner_w < s(540) || total_dots_default > (right - s(16)) - (left + s(136));
        let sub_h = if stack_dots { s(86) } else { s(60) };
        canvas.fill_round_rect(left as f32, y as f32, inner_w as f32, sub_h as f32, sf(12), th.card_bg, (235.0 * alpha) as u8);
        canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, inner_w as f32 - 1.0, sub_h as f32 - 1.0, sf(12), 1.0, th.border, (210.0 * alpha) as u8);

        let label_right = if stack_dots { right - s(16) } else { left + s(130) };
        draw_text_ellipsis(
            hdc,
            assets.font_ui_bold,
            tr(ctx.lang, "theme"),
            RECT { left: left + s(16), top: y + s(10), right: label_right, bottom: y + s(32) },
            title_col,
        );
        draw_text_ellipsis(
            hdc,
            assets.font_badge,
            ctx.theme.name,
            RECT { left: left + s(16), top: y + s(32), right: label_right, bottom: y + s(50) },
            muted_col,
        );

        let avail_dots_w = if stack_dots {
            (inner_w - s(32)).max(s(220))
        } else {
            ((right - s(16)) - (left + s(136))).max(s(220))
        };
        let mut dot_d = dot_d_default;
        let mut dot_gap = dot_gap_default;
        let mut total_dots_w = total_dots_default;
        if total_dots_w > avail_dots_w {
            let scale_f = avail_dots_w as f32 / total_dots_default.max(1) as f32;
            dot_d = ((dot_d_default as f32 * scale_f).floor() as i32).max(s(16));
            dot_gap = ((dot_gap_default as f32 * scale_f).floor() as i32).max(s(5));
            total_dots_w = (THEMES.len() as i32) * dot_d + ((THEMES.len() as i32) - 1) * dot_gap;
        }
        let mut sx = if stack_dots {
            left + (inner_w - total_dots_w) / 2
        } else {
            right - s(16) - total_dots_w
        };
        let sy = if stack_dots {
            y + s(54)
        } else {
            y + (sub_h - dot_d) / 2
        };
        for t_def in THEMES {
            let active = t_def.id.eq_ignore_ascii_case(ctx.theme.id);
            let hit_i = self.hits.len();
            let g = self.hover_for_idx(hit_i);
            let lift = (g * sf(1)).round() as f32;
            canvas.fill_linear_gradient_round_rect(
                sx as f32 - lift,
                sy as f32 - lift,
                dot_d as f32 + lift * 2.0,
                dot_d as f32 + lift * 2.0,
                (dot_d as f32) * 0.5 + lift,
                t_def.accent,
                (255.0 * alpha) as u8,
                t_def.accent_secondary,
                (255.0 * alpha) as u8,
                false,
            );
            if active {
                let dcx = (sx + dot_d / 2) as f32;
                let dcy = (sy + dot_d / 2) as f32;
                canvas.stroke_circle(dcx, dcy, (dot_d as f32) * 0.5 + sf(3), 1.6, t_def.accent, (255.0 * alpha) as u8);
                canvas.icon_check(dcx, dcy, sf(11), stroke * 1.1, Rgb::new(0xFF, 0xFF, 0xFF), (255.0 * alpha) as u8);
            }
            self.hits.push(TourHit {
                rect: rect_xywh(sx - s(3), sy - s(3), dot_d + s(6), dot_d + s(6)),
                action: TourAction::SetTheme(t_def.id.to_string()),
            });
            sx += dot_d + dot_gap;
        }
        y += sub_h + s(10);

        // Sub-kartu Color mode (Automatic | Dark | Light | AMOLED)
        canvas.fill_round_rect(left as f32, y as f32, inner_w as f32, sub_h as f32, sf(12), th.card_bg, (235.0 * alpha) as u8);
        canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, inner_w as f32 - 1.0, sub_h as f32 - 1.0, sf(12), 1.0, th.border, (210.0 * alpha) as u8);

        let cm = ctx.config.color_mode.as_str();
        let modes: [(&str, &str); 4] = [
            (tr(ctx.lang, "mode_automatic"), "automatic"),
            (tr(ctx.lang, "mode_dark"), "dark"),
            (tr(ctx.lang, "mode_light"), "light"),
            ("AMOLED", "amoled"),
        ];
        let seg_h = s(32);
        let seg_gap = s(4);
        let widths: Vec<i32> = modes
            .iter()
            .map(|(lbl, _)| (measure_text_width(hdc, assets.font_badge, lbl) + s(20)).max(s(58)))
            .collect();
        let total_seg_w: i32 = widths.iter().sum::<i32>() + seg_gap * (modes.len() as i32 - 1);
        let box_x = right - s(14) - total_seg_w - s(4);
        let box_y = y + (sub_h - (seg_h + s(6))) / 2;

        draw_text_ellipsis(
            hdc,
            assets.font_ui_bold,
            tr(ctx.lang, "color_mode"),
            RECT { left: left + s(16), top: y + s(10), right: box_x - s(12), bottom: y + s(32) },
            title_col,
        );
        draw_text_ellipsis(
            hdc,
            assets.font_badge,
            tr(ctx.lang, "color_mode_desc"),
            RECT { left: left + s(16), top: y + s(32), right: box_x - s(12), bottom: y + s(50) },
            muted_col,
        );

        canvas.fill_round_rect(box_x as f32, box_y as f32, (total_seg_w + s(8)) as f32, (seg_h + s(6)) as f32, sf(10), th.window_bg, (230.0 * alpha) as u8);
        canvas.stroke_round_rect(box_x as f32 + 0.5, box_y as f32 + 0.5, (total_seg_w + s(7)) as f32, (seg_h + s(5)) as f32, sf(10), 1.0, th.border, (180.0 * alpha) as u8);

        let mut mx = box_x + s(4);
        let my = box_y + s(3);
        for (i, (lbl, val)) in modes.iter().enumerate() {
            let mw = widths[i];
            let rc = rect_xywh(mx, my, mw, seg_h);
            let active = cm.eq_ignore_ascii_case(val);
            let hit_i = self.hits.len();
            let g = self.hover_for_idx(hit_i);
            if active {
                canvas.fill_linear_gradient_round_rect(
                    rc.left as f32,
                    rc.top as f32,
                    mw as f32,
                    seg_h as f32,
                    sf(7),
                    CYAN,
                    (235.0 * alpha) as u8,
                    VIOLET,
                    (235.0 * alpha) as u8,
                    false,
                );
            } else if g > 0.02 {
                canvas.fill_round_rect(rc.left as f32, rc.top as f32, mw as f32, seg_h as f32, sf(7), th.tab_hover_bg, (g * 220.0 * alpha) as u8);
            }
            draw_text_centered(
                hdc,
                assets.font_badge,
                lbl,
                rc,
                if active { Rgb::new(0xFF, 0xFF, 0xFF) } else { lerp_rgb(muted_col, title_col, g) },
            );
            self.hits.push(TourHit {
                rect: rc,
                action: TourAction::SetColorMode((*val).to_string()),
            });
            mx += mw + seg_gap;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_step3_preferences<S, SF>(
        &mut self,
        hdc: HDC,
        canvas: &Canvas,
        assets: &GfxAssets,
        ctx: &TourPaintCtx<'_>,
        th: &Theme,
        left: i32,
        right: i32,
        inner_w: i32,
        mut y: i32,
        alpha: f32,
        s: &S,
        sf: &SF,
    ) where
        S: Fn(i32) -> i32,
        SF: Fn(i32) -> f32,
    {
        let title_col = lerp_rgb(th.toolbar_bg, th.text_primary, alpha);
        let muted_col = lerp_rgb(th.toolbar_bg, th.text_muted, alpha);
        let row_h = s(62);
        let row_gap = s(10);

        // Helper gambar sub-kartu dengan segmented control di sisi kanan
        let draw_seg_card = |tour: &mut Self,
                             yy: i32,
                             heading: &str,
                             desc: &str,
                             opts: &[(&str, bool, TourAction)]| {
            canvas.fill_round_rect(left as f32, yy as f32, inner_w as f32, row_h as f32, sf(12), th.card_bg, (235.0 * alpha) as u8);
            canvas.stroke_round_rect(left as f32 + 0.5, yy as f32 + 0.5, inner_w as f32 - 1.0, row_h as f32 - 1.0, sf(12), 1.0, th.border, (210.0 * alpha) as u8);

            let seg_h = s(32);
            let seg_gap = s(4);
            let widths: Vec<i32> = opts
                .iter()
                .map(|(lbl, _, _)| (measure_text_width(hdc, assets.font_badge, lbl) + s(18)).max(s(52)))
                .collect();
            let total_seg_w: i32 = widths.iter().sum::<i32>() + seg_gap * (opts.len() as i32 - 1);
            let box_x = right - s(14) - total_seg_w - s(4);
            let box_y = yy + (row_h - (seg_h + s(6))) / 2;

            draw_text_ellipsis(
                hdc,
                assets.font_ui_bold,
                heading,
                RECT { left: left + s(16), top: yy + s(10), right: box_x - s(12), bottom: yy + s(32) },
                title_col,
            );
            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                desc,
                RECT { left: left + s(16), top: yy + s(33), right: box_x - s(12), bottom: yy + s(52) },
                muted_col,
            );

            canvas.fill_round_rect(box_x as f32, box_y as f32, (total_seg_w + s(8)) as f32, (seg_h + s(6)) as f32, sf(10), th.window_bg, (230.0 * alpha) as u8);
            canvas.stroke_round_rect(box_x as f32 + 0.5, box_y as f32 + 0.5, (total_seg_w + s(7)) as f32, (seg_h + s(5)) as f32, sf(10), 1.0, th.border, (180.0 * alpha) as u8);

            let mut cx = box_x + s(4);
            let cy = box_y + s(3);
            for (i, (lbl, active, act)) in opts.iter().enumerate() {
                let bw = widths[i];
                let rc = rect_xywh(cx, cy, bw, seg_h);
                let hit_i = tour.hits.len();
                let g = tour.hover_for_idx(hit_i);
                if *active {
                    canvas.fill_linear_gradient_round_rect(
                        rc.left as f32,
                        rc.top as f32,
                        bw as f32,
                        seg_h as f32,
                        sf(7),
                        CYAN,
                        (235.0 * alpha) as u8,
                        VIOLET,
                        (235.0 * alpha) as u8,
                        false,
                    );
                } else if g > 0.02 {
                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, bw as f32, seg_h as f32, sf(7), th.tab_hover_bg, (g * 220.0 * alpha) as u8);
                }
                draw_text_centered(
                    hdc,
                    assets.font_badge,
                    lbl,
                    rc,
                    if *active { Rgb::new(0xFF, 0xFF, 0xFF) } else { lerp_rgb(muted_col, title_col, g) },
                );
                tour.hits.push(TourHit { rect: rc, action: act.clone() });
                cx += bw + seg_gap;
            }
        };

        // 1. Mesin pencari default
        let se_opts: Vec<(&str, bool, TourAction)> = SEARCH_ENGINES
            .iter()
            .map(|se| (se.label, ctx.config.search_engine == se.value, TourAction::SetSearchEngine(se.value.to_string())))
            .collect();
        draw_seg_card(self, y, tr(ctx.lang, "search_engine"), tr(ctx.lang, "search_engine_desc"), &se_opts);
        y += row_h + row_gap;

        // 2. Batas memori (setting existing config.memory_limit_mb)
        let mem_opts: [(&str, bool, TourAction); 4] = [
            (tr(ctx.lang, "disable"), ctx.config.memory_limit_mb == 0, TourAction::SetMemoryLimit(0)),
            ("500 MB", ctx.config.memory_limit_mb == 500, TourAction::SetMemoryLimit(500)),
            ("800 MB", ctx.config.memory_limit_mb == 800, TourAction::SetMemoryLimit(800)),
            ("1.5 GB", ctx.config.memory_limit_mb == 1500, TourAction::SetMemoryLimit(1500)),
        ];
        draw_seg_card(self, y, tr(ctx.lang, "memory_limit"), tr(ctx.lang, "memory_limit_desc"), &mem_opts);
        y += row_h + row_gap;

        // 3–5. Toggle pill gaya setup (bercentang gradasi cyan->violet) untuk setting existing:
        let toggles: [(&str, &str, bool, TourAction); 3] = [
            (
                tr(ctx.lang, "adblock"),
                tr(ctx.lang, "tour_opt_adblock_desc"),
                ctx.config.adblock_enabled,
                TourAction::ToggleAdBlock,
            ),
            (
                tr(ctx.lang, "restore_session"),
                tr(ctx.lang, "tour_opt_restore_desc"),
                ctx.config.restore_session,
                TourAction::ToggleRestoreSession,
            ),
            (
                tr(ctx.lang, "bookmarks_bar"),
                tr(ctx.lang, "tour_opt_bmbar_desc"),
                ctx.config.show_bookmarks_bar,
                TourAction::ToggleBookmarksBar,
            ),
        ];

        let toggle_h = s(56);
        for (lbl, desc, checked, act) in toggles {
            let rc = rect_xywh(left, y, inner_w, toggle_h);
            let idx = self.hits.len();
            draw_toggle_pill(
                canvas,
                hdc,
                assets,
                th,
                ctx.dpi,
                rc,
                lbl,
                Some(desc),
                checked,
                self.hover_for_idx(idx),
                alpha,
            );
            self.hits.push(TourHit { rect: rc, action: act });
            y += toggle_h + row_gap;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_step4_account<S, SF>(
        &mut self,
        hdc: HDC,
        canvas: &Canvas,
        assets: &GfxAssets,
        ctx: &TourPaintCtx<'_>,
        th: &Theme,
        left: i32,
        right: i32,
        inner_w: i32,
        mut y: i32,
        alpha: f32,
        stroke: f32,
        s: &S,
        sf: &SF,
    ) where
        S: Fn(i32) -> i32,
        SF: Fn(i32) -> f32,
    {
        let title_col = lerp_rgb(th.toolbar_bg, th.text_primary, alpha);
        let muted_col = lerp_rgb(th.toolbar_bg, th.text_muted, alpha);

        // Kartu akun Google
        let card_h = s(108);
        canvas.fill_round_rect(left as f32, y as f32, inner_w as f32, card_h as f32, sf(14), th.card_bg, (235.0 * alpha) as u8);
        canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, inner_w as f32 - 1.0, card_h as f32 - 1.0, sf(14), 1.0, th.border, (215.0 * alpha) as u8);

        let av_x = left + s(20);
        let av_y = y + (card_h - s(58)) / 2;
        let av_d = sf(58);
        if ctx.account.is_some() {
            if let Some(av) = ctx.account_avatar {
                canvas.set_clip_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5);
                canvas.draw_image_cover(av, av_x as f32, av_y as f32, av_d, av_d);
                canvas.reset_clip();
                canvas.stroke_gradient_round_rect(av_x as f32 + 0.5, av_y as f32 + 0.5, av_d - 1.0, av_d - 1.0, av_d * 0.5, 1.6, CYAN, ORANGE, (230.0 * alpha) as u8);
            } else {
                canvas.fill_linear_gradient_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5, CYAN, (255.0 * alpha) as u8, VIOLET, (255.0 * alpha) as u8, false);
                canvas.icon_user(av_x as f32 + av_d * 0.5, av_y as f32 + av_d * 0.5, sf(24), stroke, Rgb::new(0xFF, 0xFF, 0xFF), (255.0 * alpha) as u8);
            }
        } else {
            canvas.fill_linear_gradient_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5, CYAN, (240.0 * alpha) as u8, VIOLET, (240.0 * alpha) as u8, false);
            canvas.icon_user(av_x as f32 + av_d * 0.5, av_y as f32 + av_d * 0.5, sf(24), stroke, Rgb::new(0xFF, 0xFF, 0xFF), (255.0 * alpha) as u8);
        }

        if let Some(acct) = ctx.account {
            let btn_lbl = tr(ctx.lang, "sign_out");
            let btn_w = (measure_text_width(hdc, assets.font_ui_bold, btn_lbl) + s(38)).max(s(106));
            let btn_rc = rect_xywh(right - s(18) - btn_w, y + (card_h - s(38)) / 2, btn_w, s(38));

            draw_text_ellipsis(
                hdc,
                assets.font_ui_bold,
                acct.display_name(),
                RECT { left: av_x + s(74), top: y + s(27), right: btn_rc.left - s(12), bottom: y + s(51) },
                title_col,
            );
            let sub = if !acct.email.is_empty() {
                acct.email.as_str()
            } else {
                tr(ctx.lang, "signed_in_google")
            };
            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                sub,
                RECT { left: av_x + s(74), top: y + s(53), right: btn_rc.left - s(12), bottom: y + s(75) },
                muted_col,
            );

            let idx = self.hits.len();
            draw_pill_button(
                canvas,
                hdc,
                assets,
                th,
                ctx.dpi,
                btn_rc,
                btn_lbl,
                ButtonStyle::Secondary,
                self.hover_for_idx(idx),
                alpha,
            );
            self.hits.push(TourHit {
                rect: btn_rc,
                action: TourAction::GoogleSignOut,
            });
        } else {
            let btn_lbl = if ctx.oauth_busy {
                tr(ctx.lang, "opening_btn")
            } else {
                tr(ctx.lang, "sign_in_google")
            };
            let btn_w = (measure_text_width(hdc, assets.font_ui_bold, btn_lbl) + s(40)).max(s(164));
            let btn_rc = rect_xywh(right - s(18) - btn_w, y + (card_h - s(40)) / 2, btn_w, s(40));

            let status_lbl = if ctx.oauth_busy {
                tr(ctx.lang, "waiting_google")
            } else {
                tr(ctx.lang, "not_signed_in")
            };
            draw_text_ellipsis(
                hdc,
                assets.font_ui_bold,
                status_lbl,
                RECT { left: av_x + s(74), top: y + s(27), right: btn_rc.left - s(12), bottom: y + s(51) },
                title_col,
            );
            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                tr(ctx.lang, "name_photo_hint"),
                RECT { left: av_x + s(74), top: y + s(53), right: btn_rc.left - s(12), bottom: y + s(75) },
                muted_col,
            );

            let idx = self.hits.len();
            draw_pill_button(
                canvas,
                hdc,
                assets,
                th,
                ctx.dpi,
                btn_rc,
                btn_lbl,
                ButtonStyle::Primary,
                self.hover_for_idx(idx),
                alpha,
            );
            self.hits.push(TourHit {
                rect: btn_rc,
                action: TourAction::GoogleSignIn,
            });
        }
        y += card_h + s(22);

        // Catatan lokal ringkas di tengah bawah kartu profil (seperti referensi)
        draw_text_wrapped(
            hdc,
            assets.font_badge,
            tr(ctx.lang, "tour_local_note"),
            RECT {
                left: left + s(24),
                top: y,
                right: right - s(24),
                bottom: y + s(48),
            },
            muted_col,
        );
    }
}

fn wallpaper_page_count() -> usize {
    WALLPAPERS.len().div_ceil(WP_PER_PAGE).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tour_steps_navigate_and_preserve_replay_flag() {
        let mut tour = WelcomeTour::new(false, false);
        assert!(!tour.is_replay());
        assert_eq!(tour.step(), 0);
        assert!(!tour.prev_step());

        assert!(tour.next_step());
        assert_eq!(tour.step(), 1);
        assert!(tour.next_step());
        assert_eq!(tour.step(), 2);
        assert!(tour.next_step());
        assert_eq!(tour.step(), 3);
        assert!(!tour.next_step());
        assert_eq!(tour.step(), 3);

        assert!(tour.prev_step());
        assert_eq!(tour.step(), 2);

        let replay = WelcomeTour::new(true, true);
        assert!(replay.is_replay());
        assert!(!replay.needs_animation());
    }

    #[test]
    fn tour_animation_stops_automatically_when_idle() {
        let mut tour = WelcomeTour::new(false, false);
        assert!(tour.needs_animation());

        let old = Instant::now() - Duration::from_secs(10);
        tour.started_at = old;
        tour.step_started_at = old;
        tour.last_activity = old;
        assert!(!tour.needs_animation());

        tour.wake();
        assert!(tour.needs_animation());
    }
}
