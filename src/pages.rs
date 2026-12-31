use crate::config::{
    AppConfig, DOH_PROVIDERS, EMBER_TIMEOUT_OPTIONS, SEARCH_ENGINES, SLEEP_AFTER_OPTIONS,
    UI_SCALE_OPTIONS, UNLOAD_AFTER_OPTIONS, MEMORY_LIMIT_OPTIONS,
};
use crate::extensions::ExtensionStore;
use crate::gfx::{draw_text_centered, draw_text_ellipsis, draw_text_right, Canvas, GdiImage, GfxAssets};
use crate::i18n::{tr, ALL_LANGS, Lang};
use crate::sync::AccountProfile;
use crate::theme::{Rgb, Theme, THEMES};
use crate::ui::{draw_scrollbar, scale};
use crate::updater::{
    APP_VERSION, DEV_EMAIL, DONATE_URL, GITHUB_PROFILE_URL, GITHUB_REPO_URL, TELEGRAM_URL,
    WEBSITE_URL,
};
use crate::wallpaper::{paint_wallpaper, WALLPAPERS};
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{IntersectClipRect, RestoreDC, SaveDC, HDC};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Appearance,
    Tabs,
    Downloads,
    Privacy,
    Dns,
    Performance,
    Shortcuts,
    AccountData,
    About,
}

impl SettingsSection {
    pub fn from_url(url: &str) -> Self {
        let lower = url.to_ascii_lowercase();
        if let Some((_, frag)) = lower.split_once('#') {
            match frag.trim() {
                "appearance" => SettingsSection::Appearance,
                "tabs" => SettingsSection::Tabs,
                "downloads" => SettingsSection::Downloads,
                "privacy" => SettingsSection::Privacy,
                "dns" => SettingsSection::Dns,
                "performance" => SettingsSection::Performance,
                "shortcuts" => SettingsSection::Shortcuts,
                "account" | "data" => SettingsSection::AccountData,
                "about" => SettingsSection::About,
                _ => SettingsSection::General,
            }
        } else {
            SettingsSection::General
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageAction {
    SelectSection(SettingsSection),
    SearchSettingsPrompt,
    SetLanguage(String),
    OpenDefaultBrowserSettings,
    UnregisterDefaultBrowser,
    SetSearchEngine(String),
    AddCustomSearchEngine,
    RemoveCustomSearchEngine(usize),
    ToggleAutocomplete,
    SetTheme(String),
    SetWallpaper(String),
    ToggleShowAllWallpapers,
    ChooseWallpaperImage,
    ToggleLivingWallpaper,
    SetColorMode(String),
    SetUiScale(u32),
    ToggleCompactLayout,
    ToggleDarkenWebsites,
    CustomizeStartPage,
    ToggleBookmarksBar,
    ToggleBookmarksBarNewtabOnly,
    ToggleBookmarksBarIconsOnly,
    ToggleToolbarButton(String),
    #[allow(dead_code)]
    ToggleVerticalTabs,
    SetTabLayout(String),
    SetVerticalTabsMode(String),
    #[allow(dead_code)]
    ToggleVerticalCollapse,
    ToggleRestoreSession,
    SetSleepAfter(u32),
    SetUnloadAfter(u32),
    DouseNow,
    AddNeverSleepSite,
    RemoveNeverSleepSite(usize),
    SetEmberTimeout(u32),
    OpenEmberTab,
    ChangeDownloadFolder,
    ToggleAskDownloadLocation,
    ToggleDownloadCategorize,
    SetFastDlConnections(u8),
    SetFastDlSpeedLimit(u32),
    ToggleAdBlock,
    ToggleCosmeticAdBlock,
    ToggleEasyList,
    ToggleEasyPrivacy,
    UpdateFilterLists,
    ToggleHttpsFirst,
    ToggleAntiAdblock,
    ToggleStopAutoplay,
    ToggleNotifications,
    ClearHistory,
    ClearAllSiteData,
    SetDoh(String),
    SetCustomDoh,
    ShowMemoryDetails,
    SetMemoryLimit(u32),
    ToggleReduceSsd,
    ToggleHardwareAccel,
    ToggleForceSmoothAnimations,
    ToggleReducedMotion,
    ResetCarbonStats,
    RebindShortcut(String),
    ResetShortcuts,
    GoogleSignIn,
    GoogleSignOut,
    GoogleSyncNow,
    #[allow(dead_code)]
    ConfigureGoogleClientId,
    ToggleGoogleSync,
    ImportBookmarks,
    ImportPasswords,
    ExportBookmarks,
    ExportFullBackup,
    ImportFullBackup,
    ToggleAutoCheckUpdates,
    ReplayWelcomeTour,
    CheckForUpdates,
    DownloadAndInstallUpdate,
    OpenExternalUrl(String),
    OpenDataFolder,
    #[allow(dead_code)]
    OpenPasswordsPanel,
    #[allow(dead_code)]
    OpenBookmarksPanel,
    #[allow(dead_code)]
    OpenHistoryPanel,
    LoadExtensionCrx,
    LoadExtensionFolder,
    OpenChromeWebStore,
    InstallCuratedExtension(String),
    SwitchProfile(String),
    CreateProfile,
    DeleteProfile(String),
    PinExtension(usize),
    ReloadExtension(usize),
    ExtensionOptions(usize),
    ToggleExtension(usize),
    RemoveExtension(usize),
}

pub struct SettingsRuntime<'a> {
    pub account: Option<&'a AccountProfile>,
    pub account_avatar: Option<&'a GdiImage>,
    pub sync_busy: bool,
    pub oauth_busy: bool,
    pub update_status: &'a str,
    pub update_available_version: Option<&'a str>,
    pub update_busy: bool,
    pub webview_version: &'a str,
    pub app_dir: &'a str,
    pub data_dir: &'a str,
    pub is_portable: bool,
    pub is_default_browser: bool,
    pub is_browser_registered: bool,
    pub filter_lists_status: &'a str,
    pub filter_lists_busy: bool,
    pub capturing_shortcut: Option<&'a str>,
    pub active_profile_id: &'a str,
    pub profiles: &'a [crate::profiles::BrowserProfile],
    pub carbon: &'a crate::carbon::CarbonStats,
}

#[derive(Debug, Clone)]
pub struct PageHit {
    pub rect: RECT,
    pub action: PageAction,
}

fn clip_rect(a: RECT, clip: RECT) -> Option<RECT> {
    let r = RECT {
        left: a.left.max(clip.left),
        top: a.top.max(clip.top),
        right: a.right.min(clip.right),
        bottom: a.bottom.min(clip.bottom),
    };
    if r.right > r.left && r.bottom > r.top { Some(r) } else { None }
}

fn rect_w(r: &RECT) -> f32 { (r.right - r.left) as f32 }
fn rect_h(r: &RECT) -> f32 { (r.bottom - r.top) as f32 }

#[allow(clippy::too_many_arguments)]
pub fn paint_extensions_page(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    content: RECT,
    dpi: u32,
    theme: &Theme,
    lang: Lang,
    extensions: &ExtensionStore,
    ext_icons: &HashMap<String, GdiImage>,
    scroll_y: i32,
    hover_idx: Option<usize>,
) -> (Vec<PageHit>, i32) {
    let s = |v: i32| scale(v, dpi);
    let sf = |v: i32| s(v) as f32;
    let stroke = (1.35 * dpi as f32 / 96.0).max(1.1);
    let mut hits: Vec<PageHit> = Vec::new();

    canvas.fill_rect(content.left as f32, content.top as f32, rect_w(&content), rect_h(&content), theme.window_bg, 255);

    let saved = unsafe { SaveDC(hdc) };
    unsafe { let _ = IntersectClipRect(hdc, content.left, content.top, content.right, content.bottom); }

    let cw = (content.right - content.left - s(80)).clamp(s(380), s(820));
    let left = content.left + (content.right - content.left - cw) / 2;
    let right = left + cw;
    let mut y = content.top + s(38) - scroll_y;

    let push_hit = |hits: &mut Vec<PageHit>, rc: RECT, action: PageAction| {
        if let Some(c) = clip_rect(rc, content) {
            hits.push(PageHit { rect: c, action });
        }
    };

    // Gradient hero banner (Image 7)
    let crx_lbl = tr(lang, "load_crx");
    let fld_lbl = tr(lang, "load_folder");
    let cws_lbl = "Chrome Web Store";
    let b_gap = s(8);
    let mut b1_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, crx_lbl) + s(24)).max(s(88));
    let mut b2_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, fld_lbl) + s(24)).max(s(96));
    let mut b3_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, cws_lbl) + s(24)).max(s(128));
    let total_btn_w = b1_w + b2_w + b3_w + b_gap * 2;
    let stack_banner = left + s(180) + total_btn_w > right - s(18);
    let banner_h = if stack_banner { s(134) } else { s(96) };
    canvas.fill_linear_gradient_round_rect(
        left as f32,
        y as f32,
        cw as f32,
        banner_h as f32,
        sf(14),
        theme.accent,
        245,
        theme.accent_warm,
        235,
        false,
    );
    // Subtle secondary glow on banner right
    canvas.fill_radial_glow(left as f32 + cw as f32 * 0.55, y as f32 + banner_h as f32 * 0.5, cw as f32 * 0.35, banner_h as f32, theme.accent_secondary, 85);

    let (btn1, btn2, btn3, title_r) = if stack_banner {
        let avail_w = (cw - s(48) - b_gap * 2).max(s(120));
        let sum_w = b1_w + b2_w + b3_w;
        if sum_w > avail_w {
            let ratio = avail_w as f32 / sum_w.max(1) as f32;
            b1_w = ((b1_w as f32 * ratio).floor() as i32).max(s(48));
            b2_w = ((b2_w as f32 * ratio).floor() as i32).max(s(48));
            b3_w = (avail_w - b1_w - b2_w).max(s(48));
        }
        let by = y + s(86);
        let r1 = RECT { left: left + s(24), top: by, right: left + s(24) + b1_w, bottom: by + s(34) };
        let r2 = RECT { left: r1.right + b_gap, top: by, right: r1.right + b_gap + b2_w, bottom: by + s(34) };
        let r3 = RECT { left: r2.right + b_gap, top: by, right: r2.right + b_gap + b3_w, bottom: by + s(34) };
        (r1, r2, r3, right - s(24))
    } else {
        let r3 = RECT { left: right - s(18) - b3_w, top: y + s(30), right: right - s(18), bottom: y + s(66) };
        let r2 = RECT { left: r3.left - b_gap - b2_w, top: y + s(30), right: r3.left - b_gap, bottom: y + s(66) };
        let r1 = RECT { left: r2.left - b_gap - b1_w, top: y + s(30), right: r2.left - b_gap, bottom: y + s(66) };
        (r1, r2, r3, r1.left - s(14))
    };

    draw_text_ellipsis(hdc, assets.font_title, tr(lang, "extensions"), RECT { left: left + s(26), top: y + s(16), right: title_r.max(left + s(60)), bottom: y + s(60) }, Rgb::new(0xFF, 0xFF, 0xFF));
    draw_text_ellipsis(hdc, assets.font_ui_sm, &format!("{} {}", extensions.items.len(), tr(lang, "installed_word")), RECT { left: left + s(28), top: y + s(58), right: title_r.max(left + s(60)), bottom: y + s(80) }, Rgb::new(0xF8, 0xFA, 0xFC));

    // Banner buttons: [Load .crx] [Load folder] [Chrome Web Store]
    let b1_hov = hover_idx == Some(hits.len());
    canvas.fill_round_rect(btn1.left as f32, btn1.top as f32, rect_w(&btn1), rect_h(&btn1), sf(8), if b1_hov { Rgb::new(0x2F, 0x35, 0x4A) } else { Rgb::new(0x1C, 0x20, 0x30) }, 240);
    draw_text_centered(hdc, assets.font_ui_sm, crx_lbl, btn1, Rgb::new(0xFF, 0xFF, 0xFF));
    push_hit(&mut hits, btn1, PageAction::LoadExtensionCrx);

    let b2_hov = hover_idx == Some(hits.len());
    canvas.fill_round_rect(btn2.left as f32, btn2.top as f32, rect_w(&btn2), rect_h(&btn2), sf(8), if b2_hov { Rgb::new(0x2F, 0x35, 0x4A) } else { Rgb::new(0x1C, 0x20, 0x30) }, 240);
    draw_text_centered(hdc, assets.font_ui_sm, fld_lbl, btn2, Rgb::new(0xFF, 0xFF, 0xFF));
    push_hit(&mut hits, btn2, PageAction::LoadExtensionFolder);

    let b3_hov = hover_idx == Some(hits.len());
    canvas.fill_round_rect(btn3.left as f32, btn3.top as f32, rect_w(&btn3), rect_h(&btn3), sf(8), if b3_hov { Rgb::new(0x2F, 0x35, 0x4A) } else { Rgb::new(0x1C, 0x20, 0x30) }, 240);
    draw_text_centered(hdc, assets.font_ui_sm, cws_lbl, btn3, Rgb::new(0xFF, 0xFF, 0xFF));
    push_hit(&mut hits, btn3, PageAction::OpenChromeWebStore);

    y += banner_h + s(20);

    if extensions.items.is_empty() {
        canvas.fill_round_rect(left as f32, y as f32, cw as f32, sf(110), sf(12), theme.card_bg, 255);
        canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, cw as f32 - 1.0, sf(109), sf(12), 1.0, theme.border, 220);
        draw_text_centered(hdc, assets.font_ui_bold, tr(lang, "no_extensions_title"), RECT { left, top: y + s(24), right, bottom: y + s(54) }, theme.text_primary);
        draw_text_centered(hdc, assets.font_ui_sm, tr(lang, "no_extensions_desc"), RECT { left, top: y + s(54), right, bottom: y + s(82) }, theme.text_muted);
        y += s(126);
    } else {
        for (i, ext) in extensions.items.iter().enumerate() {
            let ch = s(76);
            canvas.fill_round_rect(left as f32, y as f32, cw as f32, ch as f32, sf(12), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, cw as f32 - 1.0, ch as f32 - 1.0, sf(12), 1.0, theme.border, 220);

            // Real extension icon (transparent, fallback to monogram badge)
            let ib = RECT { left: left + s(18), top: y + s(19), right: left + s(56), bottom: y + s(57) };
            if let Some(img) = ext_icons.get(&ext.id) {
                canvas.draw_image(img, ib.left as f32, ib.top as f32, rect_w(&ib), rect_h(&ib));
            } else {
                let badge_col = if i % 2 == 0 { theme.accent } else { theme.danger };
                canvas.fill_round_rect(ib.left as f32, ib.top as f32, rect_w(&ib), rect_h(&ib), sf(10), badge_col, 42);
                let ch_lbl = ext.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('E').to_ascii_uppercase().to_string();
                draw_text_centered(hdc, assets.font_ui_bold, &ch_lbl, ib, badge_col);
            }

            let text_right = if ext.builtin { right - s(212) } else { right - s(248) };
            let title = if ext.builtin {
                format!("{}   {}   •   Built-in", ext.name, ext.version)
            } else {
                format!("{}   {}", ext.name, ext.version)
            };
            draw_text_ellipsis(hdc, assets.font_ui_bold, &title, RECT { left: left + s(70), top: y + s(16), right: text_right, bottom: y + s(38) }, theme.text_primary);
            let desc = if ext.description.trim().is_empty() { ext.id.as_str() } else { ext.description.as_str() };
            draw_text_ellipsis(hdc, assets.font_ui_sm, desc, RECT { left: left + s(70), top: y + s(38), right: text_right, bottom: y + s(60) }, theme.text_muted);

            // Action icon buttons: [Pin] [Reload] [Options] ([Trash] if removable) [Toggle]
            let btn_top = y + s(24);
            let btn_bot = y + s(52);
            let shift_x = if ext.builtin { s(36) } else { 0 };

            let pin_rc = RECT { left: right - s(222) + shift_x, top: btn_top, right: right - s(194) + shift_x, bottom: btn_bot };
            let pin_hov = hover_idx == Some(hits.len());
            if pin_hov {
                canvas.fill_round_rect(pin_rc.left as f32, pin_rc.top as f32, rect_w(&pin_rc), rect_h(&pin_rc), sf(7), theme.tab_hover_bg, 255);
            }
            let pin_col = if ext.pinned { theme.accent_warm } else if pin_hov { theme.text_primary } else { theme.text_muted };
            canvas.icon_pin((pin_rc.left + pin_rc.right) as f32 * 0.5, (pin_rc.top + pin_rc.bottom) as f32 * 0.5, sf(13), stroke, pin_col, 240);
            push_hit(&mut hits, pin_rc, PageAction::PinExtension(i));

            let rel_rc = RECT { left: right - s(186) + shift_x, top: btn_top, right: right - s(158) + shift_x, bottom: btn_bot };
            let rel_hov = hover_idx == Some(hits.len());
            if rel_hov {
                canvas.fill_round_rect(rel_rc.left as f32, rel_rc.top as f32, rect_w(&rel_rc), rect_h(&rel_rc), sf(7), theme.tab_hover_bg, 255);
            }
            canvas.icon_reload((rel_rc.left + rel_rc.right) as f32 * 0.5, (rel_rc.top + rel_rc.bottom) as f32 * 0.5, sf(13), stroke, if rel_hov { theme.text_primary } else { theme.text_muted }, 230);
            push_hit(&mut hits, rel_rc, PageAction::ReloadExtension(i));

            let opt_rc = RECT { left: right - s(150) + shift_x, top: btn_top, right: right - s(122) + shift_x, bottom: btn_bot };
            let opt_hov = hover_idx == Some(hits.len());
            if opt_hov {
                canvas.fill_round_rect(opt_rc.left as f32, opt_rc.top as f32, rect_w(&opt_rc), rect_h(&opt_rc), sf(7), theme.tab_hover_bg, 255);
            }
            canvas.icon_settings((opt_rc.left + opt_rc.right) as f32 * 0.5, (opt_rc.top + opt_rc.bottom) as f32 * 0.5, sf(13), stroke, if opt_hov { theme.text_primary } else { theme.text_muted }, 230);
            push_hit(&mut hits, opt_rc, PageAction::ExtensionOptions(i));

            if !ext.builtin {
                let del_rc = RECT { left: right - s(114), top: btn_top, right: right - s(86), bottom: btn_bot };
                let del_hov = hover_idx == Some(hits.len());
                if del_hov {
                    canvas.fill_round_rect(del_rc.left as f32, del_rc.top as f32, rect_w(&del_rc), rect_h(&del_rc), sf(7), theme.tab_hover_bg, 255);
                }
                canvas.icon_trash((del_rc.left + del_rc.right) as f32 * 0.5, (del_rc.top + del_rc.bottom) as f32 * 0.5, sf(13), stroke, if del_hov { theme.danger } else { theme.text_muted }, 230);
                push_hit(&mut hits, del_rc, PageAction::RemoveExtension(i));
            }

            // Toggle switch
            let tog_rc = RECT { left: right - s(64), top: y + s(27), right: right - s(20), bottom: y + s(49) };
            let pill_col = if ext.enabled { theme.accent } else { theme.border };
            canvas.fill_round_rect(tog_rc.left as f32, tog_rc.top as f32, rect_w(&tog_rc), sf(22), sf(11), pill_col, 255);
            let kx = if ext.enabled { tog_rc.right - s(12) } else { tog_rc.left + s(12) };
            canvas.fill_circle(kx as f32, tog_rc.top as f32 + sf(11), sf(8), Rgb::new(0xFF, 0xFF, 0xFF), 255);
            push_hit(&mut hits, tog_rc, PageAction::ToggleExtension(i));

            y += ch + s(12);
        }
    }

    // Curated Extensions Catalog (2-column grid)
    y += s(16);
    draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "ext_catalog_title"), RECT { left, top: y, right, bottom: y + s(26) }, theme.text_primary);
    y += s(24);
    draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "ext_catalog_desc"), RECT { left, top: y, right, bottom: y + s(20) }, theme.text_muted);
    y += s(28);

    let gap = s(12);
    let col_w = (cw - gap) / 2;
    let cat_h = s(92);
    for (idx, item) in crate::extensions::CURATED_EXTENSIONS.iter().enumerate() {
        let col = (idx % 2) as i32;
        let row = (idx / 2) as i32;
        let cx = left + col * (col_w + gap);
        let cy = y + row * (cat_h + gap);
        let installed = extensions.items.iter().any(|e| e.id == item.id);

        canvas.fill_round_rect(cx as f32, cy as f32, col_w as f32, cat_h as f32, sf(12), theme.card_bg, 255);
        canvas.stroke_round_rect(cx as f32 + 0.5, cy as f32 + 0.5, col_w as f32 - 1.0, cat_h as f32 - 1.0, sf(12), 1.0, theme.border, 220);

        draw_text_ellipsis(hdc, assets.font_ui_bold, item.name, RECT { left: cx + s(14), top: cy + s(12), right: cx + col_w - s(98), bottom: cy + s(34) }, theme.text_primary);
        let cat_rc = RECT { left: cx + s(14), top: cy + s(36), right: cx + s(96), bottom: cy + s(53) };
        canvas.fill_round_rect(cat_rc.left as f32, cat_rc.top as f32, rect_w(&cat_rc), rect_h(&cat_rc), sf(5), theme.accent, 36);
        draw_text_centered(hdc, assets.font_badge, item.category, cat_rc, theme.accent);
        draw_text_ellipsis(hdc, assets.font_badge, item.description, RECT { left: cx + s(14), top: cy + s(58), right: cx + col_w - s(14), bottom: cy + s(78) }, theme.text_muted);

        let btn_rc = RECT { left: cx + col_w - s(90), top: cy + s(14), right: cx + col_w - s(14), bottom: cy + s(40) };
        if installed {
            canvas.fill_round_rect(btn_rc.left as f32, btn_rc.top as f32, rect_w(&btn_rc), rect_h(&btn_rc), sf(7), theme.tab_hover_bg, 200);
            draw_text_centered(hdc, assets.font_badge, tr(lang, "ext_installed_badge"), btn_rc, theme.text_muted);
        } else {
            let hov = hover_idx == Some(hits.len());
            canvas.fill_round_rect(btn_rc.left as f32, btn_rc.top as f32, rect_w(&btn_rc), rect_h(&btn_rc), sf(7), theme.accent, if hov { 255 } else { 220 });
            draw_text_centered(hdc, assets.font_badge, tr(lang, "ext_install_btn"), btn_rc, Rgb::new(0xFF, 0xFF, 0xFF));
            push_hit(&mut hits, btn_rc, PageAction::InstallCuratedExtension(item.id.to_string()));
        }
    }
    let catalog_rows = (crate::extensions::CURATED_EXTENSIONS.len() + 1) / 2;
    y += catalog_rows as i32 * (cat_h + gap);

    unsafe { let _ = RestoreDC(hdc, saved); }
    let total_h = (y + scroll_y) - content.top + s(24);
    let max_scroll = (total_h - (content.bottom - content.top)).max(0);
    if max_scroll > 0 {
        draw_scrollbar(canvas, content.right - s(8), content.top + s(6), content.bottom - content.top - s(12), scroll_y, max_scroll, dpi, theme);
    }
    (hits, max_scroll)
}

#[allow(clippy::too_many_arguments)]
pub fn paint_settings_page(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    content: RECT,
    dpi: u32,
    theme: &Theme,
    lang: Lang,
    config: &AppConfig,
    section: SettingsSection,
    search_filter: &str,
    show_all_wallpapers: bool,
    custom_wp_img: Option<&GdiImage>,
    blocked_session: u64,
    history_count: usize,
    ram_total_mb: f64,
    ram_app_mb: f64,
    sleeping_tabs: usize,
    unloaded_tabs: usize,
    rule_count: usize,
    runtime: &SettingsRuntime<'_>,
    scroll_y: i32,
    hover_idx: Option<usize>,
) -> (Vec<PageHit>, i32) {
    let s = |v: i32| scale(v, dpi);
    let sf = |v: i32| s(v) as f32;
    let stroke = (1.35 * dpi as f32 / 96.0).max(1.1);
    let mut hits: Vec<PageHit> = Vec::new();

    canvas.fill_rect(content.left as f32, content.top as f32, rect_w(&content), rect_h(&content), theme.window_bg, 255);

    // Left Settings Sidebar (226px)
    let sb_w = s(226).min((content.right - content.left) / 3).max(s(170));
    let sb_rc = RECT { left: content.left, top: content.top, right: content.left + sb_w, bottom: content.bottom };
    canvas.fill_rect(sb_rc.left as f32, sb_rc.top as f32, rect_w(&sb_rc), rect_h(&sb_rc), theme.tabbar_bg, 255);
    canvas.draw_line(sb_rc.right as f32 - 0.5, sb_rc.top as f32, sb_rc.right as f32 - 0.5, sb_rc.bottom as f32, 1.0, theme.border, 220);

    // Search settings pill
    let sr_rc = RECT { left: sb_rc.left + s(12), top: sb_rc.top + s(16), right: sb_rc.right - s(12), bottom: sb_rc.top + s(50) };
    canvas.fill_round_rect(sr_rc.left as f32, sr_rc.top as f32, rect_w(&sr_rc), rect_h(&sr_rc), sf(10), theme.card_bg, 255);
    canvas.stroke_round_rect(sr_rc.left as f32 + 0.5, sr_rc.top as f32 + 0.5, rect_w(&sr_rc) - 1.0, rect_h(&sr_rc) - 1.0, sf(10), 1.0, theme.border, 220);
    canvas.icon_search((sr_rc.left + s(18)) as f32, (sr_rc.top + sr_rc.bottom) as f32 * 0.5, sf(12), stroke, theme.text_muted, 220);
    let sr_lbl = if search_filter.is_empty() { tr(lang, "search_settings") } else { search_filter };
    draw_text_ellipsis(hdc, assets.font_ui_sm, sr_lbl, RECT { left: sr_rc.left + s(32), top: sr_rc.top, right: sr_rc.right - s(8), bottom: sr_rc.bottom }, if search_filter.is_empty() { theme.text_muted } else { theme.text_primary });
    hits.push(PageHit { rect: sr_rc, action: PageAction::SearchSettingsPrompt });

    let mut sy = sr_rc.bottom + s(18);
    let nav_groups: &[(&str, &[(SettingsSection, &str, u8)])] = &[
        (tr(lang, "grp_everyday"), &[
            (SettingsSection::General, tr(lang, "sec_general"), 1),
            (SettingsSection::Appearance, tr(lang, "sec_appearance"), 2),
            (SettingsSection::Tabs, tr(lang, "sec_tabs"), 3),
            (SettingsSection::Downloads, tr(lang, "downloads"), 4),
        ]),
        (tr(lang, "grp_protection"), &[
            (SettingsSection::Privacy, tr(lang, "sec_privacy"), 5),
            (SettingsSection::Dns, "DNS", 6),
        ]),
        (tr(lang, "grp_more"), &[
            (SettingsSection::Performance, tr(lang, "sec_performance"), 7),
            (SettingsSection::Shortcuts, tr(lang, "sec_shortcuts"), 8),
            (SettingsSection::AccountData, tr(lang, "sec_account_data"), 9),
            (SettingsSection::About, tr(lang, "sec_about"), 10),
        ]),
    ];

    for (grp_label, items) in nav_groups {
        draw_text_ellipsis(hdc, assets.font_badge, grp_label, RECT { left: sb_rc.left + s(18), top: sy, right: sb_rc.right - s(10), bottom: sy + s(20) }, theme.text_muted);
        sy += s(24);
        for &(sec, label, ic) in *items {
            let irc = RECT { left: sb_rc.left + s(12), top: sy, right: sb_rc.right - s(12), bottom: sy + s(34) };
            let active = sec == section;
            let hov = hover_idx == Some(hits.len());
            if active {
                canvas.fill_linear_gradient_round_rect(irc.left as f32, irc.top as f32, rect_w(&irc), rect_h(&irc), sf(9), theme.accent, 60, theme.card_hover_bg, 220, false);
                canvas.stroke_round_rect(irc.left as f32 + 0.5, irc.top as f32 + 0.5, rect_w(&irc) - 1.0, rect_h(&irc) - 1.0, sf(9), 1.0, theme.accent, 110);
            } else if hov {
                canvas.fill_round_rect(irc.left as f32, irc.top as f32, rect_w(&irc), rect_h(&irc), sf(9), theme.tab_hover_bg, 255);
            }
            let icx = (irc.left + s(18)) as f32;
            let icy = (irc.top + irc.bottom) as f32 * 0.5;
            let ic_col = if active { theme.accent } else { theme.text_muted };
            match ic {
                1 => canvas.icon_settings(icx, icy, sf(12), stroke, ic_col, 245),
                2 => canvas.icon_palette(icx, icy, sf(12), stroke, ic_col, 245),
                3 => canvas.icon_sidebar(icx, icy, sf(12), stroke, ic_col, 245),
                4 => canvas.icon_download(icx, icy, sf(12), stroke, ic_col, 245),
                5 => canvas.icon_shield(icx, icy, sf(12), stroke, ic_col, 245, true),
                6 => canvas.icon_translate(icx, icy, sf(12), stroke, ic_col, 245),
                7 => canvas.icon_ram(icx, icy, sf(12), stroke, ic_col, 245),
                8 => canvas.icon_keyboard(icx, icy, sf(12), stroke, ic_col, 245),
                9 => canvas.icon_user(icx, icy, sf(12), stroke, ic_col, 245),
                _ => canvas.icon_info(icx, icy, sf(12), stroke, ic_col, 245),
            }
            draw_text_ellipsis(hdc, if active { assets.font_ui_bold } else { assets.font_ui_sm }, label, RECT { left: irc.left + s(34), top: irc.top, right: irc.right - s(8), bottom: irc.bottom }, if active { theme.text_primary } else { theme.text_muted });
            hits.push(PageHit { rect: irc, action: PageAction::SelectSection(sec) });
            sy += s(38);
        }
        sy += s(10);
    }

    // Main Content Pane (scrollable)
    let main_rc = RECT { left: sb_rc.right, top: content.top, right: content.right, bottom: content.bottom };
    let saved = unsafe { SaveDC(hdc) };
    unsafe { let _ = IntersectClipRect(hdc, main_rc.left, main_rc.top, main_rc.right, main_rc.bottom); }

    let max_w = (main_rc.right - main_rc.left - s(96)).clamp(s(380), s(780));
    let left = main_rc.left + s(48);
    let right = left + max_w;
    let mut y = main_rc.top + s(34) - scroll_y;

    let push_hit = |hits: &mut Vec<PageHit>, rc: RECT, action: PageAction| {
        if let Some(c) = clip_rect(rc, main_rc) {
            hits.push(PageHit { rect: c, action });
        }
    };

    let (title, subtitle) = match section {
        SettingsSection::General => (tr(lang, "sec_general"), tr(lang, "sec_general_sub")),
        SettingsSection::Appearance => (tr(lang, "sec_appearance"), tr(lang, "sec_appearance_sub")),
        SettingsSection::Tabs => (tr(lang, "sec_tabs"), tr(lang, "sec_tabs_sub")),
        SettingsSection::Downloads => (tr(lang, "downloads"), tr(lang, "sec_downloads_sub")),
        SettingsSection::Privacy => (tr(lang, "sec_privacy"), tr(lang, "sec_privacy_sub")),
        SettingsSection::Dns => ("DNS", tr(lang, "sec_dns_sub")),
        SettingsSection::Performance => (tr(lang, "sec_performance"), tr(lang, "sec_performance_sub")),
        SettingsSection::Shortcuts => (tr(lang, "sec_shortcuts"), tr(lang, "sec_shortcuts_sub")),
        SettingsSection::AccountData => (tr(lang, "sec_account_data"), tr(lang, "sec_account_data_sub")),
        SettingsSection::About => (tr(lang, "sec_about"), tr(lang, "sec_about_sub")),
    };

    draw_text_ellipsis(hdc, assets.font_title, title, RECT { left, top: y, right: right - s(160), bottom: y + s(42) }, theme.text_primary);
    draw_text_ellipsis(hdc, assets.font_ui_sm, subtitle, RECT { left, top: y + s(42), right: right - s(160), bottom: y + s(64) }, theme.text_muted);

    // Decorative KryonWeb emblem silhouette on top right of header (like Images 8-14)
    if let Some(logo) = assets.logo_large.as_ref().or(assets.icon_small.as_ref()) {
        canvas.fill_radial_glow((right - s(56)) as f32, (y + s(34)) as f32, sf(68), sf(44), theme.accent, if theme.is_dark { 42 } else { 28 });
        canvas.draw_image(logo, (right - s(86)) as f32, (y + s(6)) as f32, sf(58), sf(58));
    }
    y += s(82);

    let divider = |yy: i32| {
        canvas.draw_line(left as f32, yy as f32 + 0.5, right as f32, yy as f32 + 0.5, 1.0, theme.border, 200);
    };

    let draw_btn = |canvas: &Canvas, hdc: HDC, hits: &mut Vec<PageHit>, rc: RECT, label: &str, act: PageAction| {
        let hov = hover_idx == Some(hits.len());
        canvas.fill_round_rect(rc.left as f32, rc.top as f32, rect_w(&rc), rect_h(&rc), sf(8), if hov { theme.card_hover_bg } else { theme.card_bg }, 255);
        canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, rect_w(&rc) - 1.0, rect_h(&rc) - 1.0, sf(8), 1.0, if hov { theme.accent } else { theme.border }, 255);
        draw_text_centered(hdc, assets.font_ui_sm, label, rc, theme.text_primary);
        push_hit(hits, rc, act);
    };

    let draw_toggle_row = |canvas: &Canvas, hdc: HDC, hits: &mut Vec<PageHit>, yy: i32, heading: &str, desc: &str, on: bool, act: PageAction| {
        draw_text_ellipsis(hdc, assets.font_ui_bold, heading, RECT { left, top: yy + s(10), right: right - s(80), bottom: yy + s(32) }, theme.text_primary);
        draw_text_ellipsis(hdc, assets.font_badge, desc, RECT { left, top: yy + s(32), right: right - s(80), bottom: yy + s(50) }, theme.text_muted);
        let trc = RECT { left: right - s(46), top: yy + s(18), right, bottom: yy + s(42) };
        let col = if on { theme.accent } else { theme.border };
        canvas.fill_round_rect(trc.left as f32, trc.top as f32, rect_w(&trc), sf(22), sf(11), col, 255);
        let kx = if on { trc.right - s(12) } else { trc.left + s(12) };
        canvas.fill_circle(kx as f32, trc.top as f32 + sf(11), sf(8), Rgb::new(0xFF, 0xFF, 0xFF), 255);
        push_hit(hits, trc, act);
    };

    let draw_segmented_row = |canvas: &Canvas, hdc: HDC, hits: &mut Vec<PageHit>, yy: &mut i32, heading: &str, desc: &str, opts: &[(&str, bool, PageAction)]| {
        let gap = s(4);
        let pad_x = s(22);
        let mut widths: Vec<i32> = opts
            .iter()
            .map(|(l, _, _)| (crate::brand_ui::measure_text_width(hdc, assets.font_badge, l) + pad_x).max(s(46)))
            .collect();
        let mut total_w: i32 = widths.iter().sum::<i32>() + gap * (opts.len() as i32 - 1).max(0);
        let stack = total_w > max_w * 56 / 100;
        let max_box_w = (max_w - s(8)).max(s(120));
        if total_w > max_box_w && total_w > 0 {
            let avail = (max_box_w - gap * (opts.len() as i32 - 1).max(0)).max(s(40));
            let sum_w: i32 = widths.iter().sum();
            if sum_w > 0 {
                for w in &mut widths {
                    *w = ((*w as i64 * avail as i64) / sum_w as i64).max(s(32) as i64) as i32;
                }
                total_w = widths.iter().sum::<i32>() + gap * (opts.len() as i32 - 1).max(0);
            }
        }
        let (text_right, box_x, box_y, next_dy) = if stack {
            (right, left + s(4), *yy + s(54), s(98))
        } else {
            (right - total_w - s(24), right - total_w, *yy + s(12), s(62))
        };
        draw_text_ellipsis(hdc, assets.font_ui_bold, heading, RECT { left, top: *yy + s(8), right: text_right.max(left + s(60)), bottom: *yy + s(30) }, theme.text_primary);
        draw_text_ellipsis(hdc, assets.font_badge, desc, RECT { left, top: *yy + s(30), right: text_right.max(left + s(60)), bottom: *yy + s(48) }, theme.text_muted);
        canvas.fill_round_rect((box_x - s(4)) as f32, (box_y - s(3)) as f32, (total_w + s(8)) as f32, sf(36), sf(10), theme.card_bg, 255);
        canvas.stroke_round_rect((box_x - s(4)) as f32 + 0.5, (box_y - s(3)) as f32 + 0.5, (total_w + s(7)) as f32, sf(35), sf(10), 1.0, theme.border, 200);
        let mut cx = box_x;
        for (i, (label, active, act)) in opts.iter().enumerate() {
            let bw = widths[i];
            let rc = RECT { left: cx, top: box_y, right: cx + bw, bottom: box_y + s(30) };
            let hov = hover_idx == Some(hits.len());
            if *active || hov {
                canvas.fill_round_rect(rc.left as f32, rc.top as f32, bw as f32, sf(30), sf(7), if *active { theme.tab_active_bg } else { theme.tab_hover_bg }, 255);
                if *active {
                    canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, bw as f32 - 1.0, sf(29), sf(7), 1.0, theme.accent, 140);
                }
            }
            draw_text_centered(hdc, assets.font_badge, label, rc, if *active { theme.text_primary } else { theme.text_muted });
            push_hit(hits, rc, act.clone());
            cx += bw + gap;
        }
        *yy += next_dy;
    };

    match section {
        SettingsSection::General => {
            // Language 6x2 pill grid (12 languages)
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "language"), RECT { left, top: y + s(6), right, bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "lang_desc"), RECT { left, top: y + s(28), right, bottom: y + s(46) }, theme.text_muted);
            y += s(52);
            let cur_lang = config.language.as_str();
            let lg_gap = s(6);
            let lg_cols = 6i32;
            let lg_w = (max_w - lg_gap * (lg_cols - 1)) / lg_cols;
            let lg_h = s(30);
            for (idx, &l) in ALL_LANGS.iter().enumerate() {
                let col = (idx as i32) % lg_cols;
                let row = (idx as i32) / lg_cols;
                let bx = left + col * (lg_w + lg_gap);
                let by = y + row * (lg_h + lg_gap);
                let rc = RECT { left: bx, top: by, right: bx + lg_w, bottom: by + lg_h };
                let active = cur_lang.eq_ignore_ascii_case(l.code());
                let hov = hover_idx == Some(hits.len());
                canvas.fill_round_rect(
                    bx as f32,
                    by as f32,
                    lg_w as f32,
                    lg_h as f32,
                    sf(8),
                    if active { theme.tab_active_bg } else if hov { theme.card_hover_bg } else { theme.card_bg },
                    255,
                );
                canvas.stroke_round_rect(
                    bx as f32 + 0.5,
                    by as f32 + 0.5,
                    lg_w as f32 - 1.0,
                    lg_h as f32 - 1.0,
                    sf(8),
                    if active { 1.3 } else { 1.0 },
                    if active || hov { theme.accent } else { theme.border },
                    if active { 220 } else { 195 },
                );
                draw_text_centered(hdc, assets.font_badge, l.label(), rc, if active { theme.text_primary } else { theme.text_muted });
                push_hit(&mut hits, rc, PageAction::SetLanguage(l.code().to_string()));
            }
            let lg_rows = (ALL_LANGS.len() as i32 + lg_cols - 1) / lg_cols;
            y += lg_rows * (lg_h + lg_gap) + s(8); divider(y); y += s(10);

            let show_unregister = runtime.is_browser_registered;
            let is_default = runtime.is_browser_registered && runtime.is_default_browser;
            let db_desc = if is_default {
                tr(lang, "default_browser_is_default")
            } else if show_unregister {
                tr(lang, "default_browser_registered")
            } else {
                tr(lang, "default_browser_desc")
            };
            let db_text_right = if show_unregister {
                right - s(266)
            } else {
                right - s(160)
            };
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "default_browser"), RECT { left, top: y + s(8), right: db_text_right, bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, db_desc, RECT { left, top: y + s(30), right: db_text_right, bottom: y + s(48) }, if is_default { Rgb::new(0x3F, 0xB9, 0x50) } else { theme.text_muted });
            if show_unregister {
                draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(254), top: y + s(10), right: right - s(144), bottom: y + s(44) }, tr(lang, "unregister_btn"), PageAction::UnregisterDefaultBrowser);
            }
            let primary_lbl = if is_default {
                tr(lang, "win_settings_btn")
            } else {
                tr(lang, "make_default")
            };
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(134), top: y + s(10), right, bottom: y + s(44) }, primary_lbl, PageAction::OpenDefaultBrowserSettings);
            y += s(66);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "search_heading"), RECT { left, top: y, right, bottom: y + s(28) }, theme.text_primary);
            y += s(36);
            let se_opts: Vec<(&str, bool, PageAction)> = SEARCH_ENGINES.iter().map(|se| {
                (se.label, config.search_engine == se.value, PageAction::SetSearchEngine(se.value.to_string()))
            }).collect();
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "search_engine"), tr(lang, "search_engine_desc"), &se_opts);
            divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "custom_search_engines"), RECT { left, top: y + s(8), right: right - s(120), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "custom_search_engines_desc"), RECT { left, top: y + s(30), right: right - s(120), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(10), right, bottom: y + s(44) }, tr(lang, "add_btn"), PageAction::AddCustomSearchEngine);
            y += s(58);
            for (ci, eng) in config.custom_search_engines.iter().enumerate() {
                let row_h = s(48);
                canvas.fill_round_rect(left as f32, y as f32, max_w as f32, row_h as f32, sf(9), theme.card_bg, 255);
                canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, row_h as f32 - 1.0, sf(9), 1.0, if config.search_engine == eng.template { theme.accent } else { theme.border }, 220);
                draw_text_ellipsis(hdc, assets.font_ui_bold, &eng.name, RECT { left: left + s(14), top: y + s(6), right: right - s(136), bottom: y + s(26) }, theme.text_primary);
                draw_text_ellipsis(hdc, assets.font_badge, &eng.template, RECT { left: left + s(14), top: y + s(26), right: right - s(136), bottom: y + s(42) }, theme.text_muted);
                let is_act = config.search_engine == eng.template;
                draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(122), top: y + s(10), right: right - s(48), bottom: y + s(38) }, if is_act { tr(lang, "active_btn") } else { tr(lang, "use_btn") }, PageAction::SetSearchEngine(eng.template.clone()));
                let del_rc = RECT { left: right - s(40), top: y + s(10), right: right - s(10), bottom: y + s(38) };
                let del_hov = hover_idx == Some(hits.len());
                if del_hov {
                    canvas.fill_round_rect(del_rc.left as f32, del_rc.top as f32, rect_w(&del_rc), rect_h(&del_rc), sf(7), theme.tab_hover_bg, 255);
                }
                canvas.icon_trash((del_rc.left + del_rc.right) as f32 * 0.5, (del_rc.top + del_rc.bottom) as f32 * 0.5, sf(12), stroke, if del_hov { theme.danger } else { theme.text_muted }, 230);
                push_hit(&mut hits, del_rc, PageAction::RemoveCustomSearchEngine(ci));
                y += row_h + s(8);
            }
            y += s(4); divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "autocomplete_addr"), tr(lang, "autocomplete_addr_desc"), config.autocomplete_address, PageAction::ToggleAutocomplete);
            y += s(64);
        }
        SettingsSection::Appearance => {
            // 6x2 Gradient Theme swatches (Image 9a)
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "theme"), RECT { left, top: y, right, bottom: y + s(26) }, theme.text_primary);
            y += s(32);
            let cols = 6;
            let gap = s(10);
            let tw = (max_w - gap * (cols - 1)) / cols;
            let th_h = s(38);
            for (i, t) in THEMES.iter().enumerate() {
                let r = (i as i32) / cols;
                let c = (i as i32) % cols;
                let bx = left + c * (tw + gap);
                let by = y + r * (th_h + s(26));
                let rc = RECT { left: bx, top: by, right: bx + tw, bottom: by + th_h };
                let active = t.id == theme.id;
                canvas.fill_linear_gradient_round_rect(bx as f32, by as f32, tw as f32, th_h as f32, sf(8), t.accent, 255, t.accent_secondary, 255, false);
                if active {
                    canvas.stroke_round_rect(bx as f32 - 2.0, by as f32 - 2.0, tw as f32 + 4.0, th_h as f32 + 4.0, sf(10), 2.0, theme.text_primary, 255);
                }
                draw_text_centered(hdc, assets.font_badge, t.name, RECT { left: bx, top: by + th_h + s(2), right: bx + tw, bottom: by + th_h + s(20) }, if active { theme.text_primary } else { theme.text_muted });
                push_hit(&mut hits, rc, PageAction::SetTheme(t.id.to_string()));
            }
            y += 2 * (th_h + s(26)) + s(12);

            // Wallpaper live thumbnails (tampilkan Custom Image di slot pertama bila sudah dipilih)
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "wallpaper"), RECT { left, top: y, right, bottom: y + s(26) }, theme.text_primary);
            y += s(32);
            let mut wp_entries: Vec<(&str, &str)> = Vec::with_capacity(WALLPAPERS.len() + 1);
            if custom_wp_img.is_some() {
                wp_entries.push(("custom", tr(lang, "custom_image")));
            }
            for wp in WALLPAPERS {
                wp_entries.push((wp.id, wp.label));
            }
            let wp_count = if show_all_wallpapers { wp_entries.len() } else { wp_entries.len().min(3) };
            let wp_w = s(174).min((max_w - s(140)) / 3);
            let wp_h = s(100);
            let wp_gap = s(14);
            for (i, &(wp_id, wp_label)) in wp_entries.iter().take(wp_count).enumerate() {
                let r = (i as i32) / 3;
                let c = (i as i32) % 3;
                let bx = left + c * (wp_w + wp_gap);
                let by = y + r * (wp_h + s(28));
                let rc = RECT { left: bx, top: by, right: bx + wp_w, bottom: by + wp_h };
                let active = config.wallpaper_id.eq_ignore_ascii_case(wp_id);
                canvas.set_clip_round_rect(bx as f32, by as f32, wp_w as f32, wp_h as f32, sf(10));
                paint_wallpaper(canvas, rc, wp_id, custom_wp_img, theme, false, 0.2);
                canvas.reset_clip();
                canvas.stroke_round_rect(bx as f32 + 0.5, by as f32 + 0.5, wp_w as f32 - 1.0, wp_h as f32 - 1.0, sf(10), if active { 2.2 } else { 1.0 }, if active { theme.accent } else { theme.border }, 255);
                if active {
                    canvas.fill_circle((bx + wp_w - s(14)) as f32, (by + s(14)) as f32, sf(9), theme.accent, 255);
                    canvas.icon_check((bx + wp_w - s(14)) as f32, (by + s(14)) as f32, sf(9), stroke * 1.1, Rgb::new(0x0B, 0x0D, 0x14), 255);
                }
                draw_text_ellipsis(hdc, assets.font_badge, wp_label, RECT { left: bx, top: by + wp_h + s(4), right: bx + wp_w, bottom: by + wp_h + s(22) }, if active { theme.text_primary } else { theme.text_muted });
                push_hit(&mut hits, rc, PageAction::SetWallpaper(wp_id.to_string()));
            }
            // Show all / Choose image buttons next to first row (or below on narrow windows)
            let wp_rows = ((wp_count as i32) + 2) / 3;
            let b_x = left + 3 * (wp_w + wp_gap);
            if b_x + s(112) <= right + s(16) {
                draw_btn(canvas, hdc, &mut hits, RECT { left: b_x, top: y + s(14), right: b_x + s(112), bottom: y + s(46) }, if show_all_wallpapers { tr(lang, "show_less") } else { tr(lang, "show_all") }, PageAction::ToggleShowAllWallpapers);
                draw_btn(canvas, hdc, &mut hits, RECT { left: b_x, top: y + s(54), right: b_x + s(112), bottom: y + s(86) }, tr(lang, "choose_image"), PageAction::ChooseWallpaperImage);
                y += wp_rows * (wp_h + s(28)) + s(6);
            } else {
                let y_btns = y + wp_rows * (wp_h + s(28));
                draw_btn(canvas, hdc, &mut hits, RECT { left, top: y_btns, right: left + s(118), bottom: y_btns + s(32) }, if show_all_wallpapers { tr(lang, "show_less") } else { tr(lang, "show_all") }, PageAction::ToggleShowAllWallpapers);
                draw_btn(canvas, hdc, &mut hits, RECT { left: left + s(128), top: y_btns, right: left + s(252), bottom: y_btns + s(32) }, tr(lang, "choose_image"), PageAction::ChooseWallpaperImage);
                y = y_btns + s(42);
            }

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "living_wallpaper"), tr(lang, "living_wallpaper_desc"), config.living_wallpaper, PageAction::ToggleLivingWallpaper);
            y += s(64);

            // Window section (Image 9b)
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "window_heading"), RECT { left, top: y, right, bottom: y + s(28) }, theme.text_primary);
            y += s(34);
            let cm = config.color_mode.as_str();
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "color_mode"), tr(lang, "color_mode_desc"), &[
                (tr(lang, "mode_automatic"), cm == "automatic", PageAction::SetColorMode("automatic".into())),
                (tr(lang, "mode_dark"), cm == "dark", PageAction::SetColorMode("dark".into())),
                (tr(lang, "mode_light"), cm == "light", PageAction::SetColorMode("light".into())),
                ("AMOLED", cm == "amoled", PageAction::SetColorMode("amoled".into())),
            ]);
            divider(y); y += s(10);

            let sc_opts: Vec<(&str, bool, PageAction)> = [
                (90u32, "90%"), (100, "100%"), (110, "110%"), (125, "125%"), (150, "150%"),
            ].iter().map(|&(v, lbl)| (lbl, config.ui_scale_pct == v, PageAction::SetUiScale(v))).collect();
            let _ = UI_SCALE_OPTIONS;
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "interface_size"), tr(lang, "interface_size_desc"), &sc_opts);
            divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "compact_layout"), tr(lang, "compact_layout_desc"), config.compact_layout, PageAction::ToggleCompactLayout);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "darken_websites"), tr(lang, "darken_websites_desc"), config.darken_websites, PageAction::ToggleDarkenWebsites);
            y += s(60); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "start_page"), RECT { left, top: y + s(8), right: right - s(140), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "start_page_desc"), RECT { left, top: y + s(30), right: right - s(140), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(116), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "customize"), PageAction::CustomizeStartPage);
            y += s(60); divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "bookmarks_bar"), tr(lang, "bookmarks_bar_desc"), config.show_bookmarks_bar, PageAction::ToggleBookmarksBar);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "bookmarks_bar_newtab"), tr(lang, "bookmarks_bar_newtab_desc"), config.bookmarks_bar_newtab_only, PageAction::ToggleBookmarksBarNewtabOnly);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "bookmarks_bar_icons"), tr(lang, "bookmarks_bar_icons_desc"), config.bookmarks_bar_icons_only, PageAction::ToggleBookmarksBarIconsOnly);
            y += s(64); divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "toolbar_buttons"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "toolbar_buttons_desc"), RECT { left, top: y + s(24), right, bottom: y + s(42) }, theme.text_muted);
            y += s(48);
            let tb = &config.toolbar_buttons;
            let tb_items: [(&str, &str, bool); 11] = [
                ("forward", tr(lang, "tb_forward"), tb.forward),
                ("reload", tr(lang, "tb_reload"), tb.reload),
                ("home", tr(lang, "tb_home"), tb.home),
                ("translate", tr(lang, "translate"), tb.translate),
                ("bookmark", tr(lang, "tb_bookmark"), tb.bookmark),
                ("copy_url", tr(lang, "tb_copy_addr"), tb.copy_url),
                ("history", tr(lang, "history"), tb.history),
                ("downloads", tr(lang, "downloads"), tb.downloads),
                ("media", tr(lang, "media"), tb.media),
                ("extensions", tr(lang, "extensions"), tb.extensions),
                ("memory", tr(lang, "tb_memory"), tb.memory),
            ];
            let mut cx = left;
            let chip_h = s(30);
            let chip_gap = s(8);
            for (key, lbl, on) in tb_items {
                let cw = (lbl.chars().count() as i32 * s(8) + s(38)).max(s(82));
                if cx + cw > right && cx > left {
                    cx = left;
                    y += chip_h + chip_gap;
                }
                let rc = RECT { left: cx, top: y, right: cx + cw, bottom: y + chip_h };
                let hov = hover_idx == Some(hits.len());
                canvas.fill_round_rect(rc.left as f32, rc.top as f32, cw as f32, chip_h as f32, sf(8), if on { theme.tab_active_bg } else if hov { theme.card_hover_bg } else { theme.card_bg }, 255);
                canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, cw as f32 - 1.0, chip_h as f32 - 1.0, sf(8), 1.0, if on { theme.accent } else { theme.border }, if on { 220 } else { 200 });
                if on {
                    canvas.icon_check((rc.left + s(13)) as f32, (rc.top + rc.bottom) as f32 * 0.5, sf(9), stroke, theme.accent, 255);
                    draw_text_ellipsis(hdc, assets.font_badge, lbl, RECT { left: rc.left + s(23), top: rc.top, right: rc.right - s(6), bottom: rc.bottom }, theme.text_primary);
                } else {
                    draw_text_centered(hdc, assets.font_badge, lbl, rc, theme.text_muted);
                }
                push_hit(&mut hits, rc, PageAction::ToggleToolbarButton(key.to_string()));
                cx += cw + chip_gap;
            }
            y += chip_h + s(16); divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "force_smooth_anim"), tr(lang, "force_smooth_anim_desc"), config.force_smooth_animations, PageAction::ToggleForceSmoothAnimations);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "reduced_motion"), tr(lang, "reduced_motion_desc"), config.reduced_motion, PageAction::ToggleReducedMotion);
            y += s(64);
        }
        SettingsSection::Tabs => {
            let mode = config.effective_tab_layout();
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "tab_layout"), tr(lang, "tab_layout_desc"), &[
                ("Safari", mode == "safari", PageAction::SetTabLayout("safari".into())),
                (tr(lang, "layout_horizontal"), mode == "horizontal", PageAction::SetTabLayout("horizontal".into())),
                (tr(lang, "layout_vertical"), mode == "vertical", PageAction::SetTabLayout("vertical".into())),
            ]);
            divider(y); y += s(6);

            let vmode = config.effective_vertical_mode();
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "vtab_panel_mode"), tr(lang, "vtab_panel_mode_desc"), &[
                (tr(lang, "vtab_always"), vmode == "always", PageAction::SetVerticalTabsMode("always".into())),
                (tr(lang, "vtab_hover"), vmode == "hover", PageAction::SetVerticalTabsMode("hover".into())),
                (tr(lang, "vtab_icons"), vmode == "icons", PageAction::SetVerticalTabsMode("icons".into())),
            ]);
            divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "restore_tabs_open"), tr(lang, "restore_tabs_open_desc"), config.restore_session, PageAction::ToggleRestoreSession);
            y += s(66);

            let u_s = tr(lang, "unit_s");
            let u_m = tr(lang, "unit_min");
            let s15 = format!("15 {u_s}");
            let s30 = format!("30 {u_s}");
            let m1 = format!("1 {u_m}");
            let m5 = format!("5 {u_m}");
            let m10 = format!("10 {u_m}");
            let m15 = format!("15 {u_m}");
            let m30 = format!("30 {u_m}");

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "sleeping_tabs"), RECT { left, top: y, right, bottom: y + s(28) }, theme.text_primary);
            y += s(34);
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "put_tabs_sleep"), tr(lang, "put_tabs_sleep_desc"), &[
                (&s15, config.sleep_after_secs == 15, PageAction::SetSleepAfter(15)),
                (&s30, config.sleep_after_secs == 30, PageAction::SetSleepAfter(30)),
                (&m1, config.sleep_after_secs == 60, PageAction::SetSleepAfter(60)),
                (&m5, config.sleep_after_secs == 300, PageAction::SetSleepAfter(300)),
            ]);
            let _ = SLEEP_AFTER_OPTIONS;
            divider(y); y += s(10);

            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "unload_memory"), tr(lang, "unload_memory_desc"), &[
                (tr(lang, "never"), config.unload_after_mins == 0, PageAction::SetUnloadAfter(0)),
                (&m5, config.unload_after_mins == 5, PageAction::SetUnloadAfter(5)),
                (&m15, config.unload_after_mins == 15, PageAction::SetUnloadAfter(15)),
                (&m30, config.unload_after_mins == 30, PageAction::SetUnloadAfter(30)),
            ]);
            let _ = UNLOAD_AFTER_OPTIONS;
            divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "douse"), RECT { left, top: y + s(8), right: right - s(130), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "douse_desc"), RECT { left, top: y + s(30), right: right - s(130), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(108), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "douse"), PageAction::DouseNow);
            y += s(62); divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "never_sleep_sites"), RECT { left, top: y + s(6), right: right - s(110), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "never_sleep_sites_desc"), RECT { left, top: y + s(28), right: right - s(110), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "add_btn"), PageAction::AddNeverSleepSite);
            y += s(52);
            if config.never_sleep_sites.is_empty() {
                draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "never_sleep_empty"), RECT { left, top: y, right, bottom: y + s(22) }, theme.text_muted);
                y += s(30);
            } else {
                let mut cx = left;
                let ch_h = s(28);
                let ch_gap = s(8);
                for (si, dom) in config.never_sleep_sites.iter().enumerate() {
                    let lbl = format!("{dom}  ×");
                    let cw = (lbl.chars().count() as i32 * s(7) + s(20)).max(s(70));
                    if cx + cw > right && cx > left {
                        cx = left;
                        y += ch_h + ch_gap;
                    }
                    let rc = RECT { left: cx, top: y, right: cx + cw, bottom: y + ch_h };
                    let hov = hover_idx == Some(hits.len());
                    canvas.fill_round_rect(rc.left as f32, rc.top as f32, cw as f32, ch_h as f32, sf(14), if hov { theme.card_hover_bg } else { theme.card_bg }, 255);
                    canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, cw as f32 - 1.0, ch_h as f32 - 1.0, sf(14), 1.0, if hov { theme.danger } else { theme.border }, 220);
                    draw_text_centered(hdc, assets.font_badge, &lbl, rc, if hov { theme.danger } else { theme.text_primary });
                    push_hit(&mut hits, rc, PageAction::RemoveNeverSleepSite(si));
                    cx += cw + ch_gap;
                }
                y += ch_h + s(14);
            }
            y += s(6);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "ember_tab"), RECT { left, top: y, right, bottom: y + s(28) }, theme.text_primary);
            y += s(34);
            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "ember_burn_time"), tr(lang, "ember_burn_desc"), &[
                (&m5, config.ember_timeout_mins == 5, PageAction::SetEmberTimeout(5)),
                (&m10, config.ember_timeout_mins == 10, PageAction::SetEmberTimeout(10)),
                (&m30, config.ember_timeout_mins == 30, PageAction::SetEmberTimeout(30)),
                (tr(lang, "unit_1hour"), config.ember_timeout_mins == 60, PageAction::SetEmberTimeout(60)),
            ]);
            let _ = EMBER_TIMEOUT_OPTIONS;
            divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "open_ember_tab"), RECT { left, top: y + s(8), right: right - s(120), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "open_ember_tab_desc"), RECT { left, top: y + s(30), right: right - s(120), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(96), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "light_it"), PageAction::OpenEmberTab);
            y += s(66);
        }
        SettingsSection::Downloads => {
            let dl_path = config.effective_download_dir().to_string_lossy().to_string();
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "download_folder"), RECT { left, top: y + s(8), right: right - s(120), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, &dl_path, RECT { left, top: y + s(30), right: right - s(120), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(96), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "change_btn"), PageAction::ChangeDownloadFolder);
            y += s(62); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "ask_download_loc"), tr(lang, "ask_download_loc_desc"), config.ask_download_location, PageAction::ToggleAskDownloadLocation);
            y += s(62); divider(y); y += s(6);
            draw_toggle_row(
                canvas,
                hdc,
                &mut hits,
                y,
                "Auto-categorize downloads",
                "Sort into Compressed, Documents, Music, Programs, and Video folders",
                config.download_categorize,
                PageAction::ToggleDownloadCategorize,
            );
            y += s(62); divider(y); y += s(10);
            let conn = config.fast_dl_connections.clamp(1, 16);
            draw_segmented_row(
                canvas,
                hdc,
                &mut hits,
                &mut y,
                "Parallel connections",
                "Multi-connection segments for large HTTP/HTTPS downloads (>= 2 MB)",
                &[
                    ("2", conn == 2, PageAction::SetFastDlConnections(2)),
                    ("4", conn == 4, PageAction::SetFastDlConnections(4)),
                    ("6", conn == 6, PageAction::SetFastDlConnections(6)),
                    ("8", conn == 8, PageAction::SetFastDlConnections(8)),
                    ("16", conn == 16, PageAction::SetFastDlConnections(16)),
                ],
            );
            divider(y); y += s(10);
            let spd = config.fast_dl_speed_limit_kbps;
            draw_segmented_row(
                canvas,
                hdc,
                &mut hits,
                &mut y,
                "Speed limit",
                "Throttle accelerated downloads (Off = unlimited speed)",
                &[
                    ("Off", spd == 0, PageAction::SetFastDlSpeedLimit(0)),
                    ("512 KB/s", spd == 512, PageAction::SetFastDlSpeedLimit(512)),
                    ("2 MB/s", spd == 2048, PageAction::SetFastDlSpeedLimit(2048)),
                    ("5 MB/s", spd == 5120, PageAction::SetFastDlSpeedLimit(5120)),
                    ("10 MB/s", spd == 10240, PageAction::SetFastDlSpeedLimit(10240)),
                ],
            );
            y += s(6);
        }
        SettingsSection::Privacy => {
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "block_ads_trackers"), &format!("{blocked_session} {} ({rule_count} {})", tr(lang, "requests_blocked_mid"), tr(lang, "rules_word")), config.adblock_enabled, PageAction::ToggleAdBlock);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "cosmetic_adblock"), tr(lang, "easylist_desc"), config.cosmetic_adblock, PageAction::ToggleCosmeticAdBlock);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "easylist_lbl"), tr(lang, "easylist_desc"), config.easylist_enabled, PageAction::ToggleEasyList);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "easyprivacy_lbl"), tr(lang, "easyprivacy_desc"), config.easyprivacy_enabled, PageAction::ToggleEasyPrivacy);
            y += s(60); divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "filter_lists_lbl"), RECT { left, top: y + s(8), right: right - s(140), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, runtime.filter_lists_status, RECT { left, top: y + s(30), right: right - s(140), bottom: y + s(48) }, theme.text_muted);
            let fl_lbl = if runtime.filter_lists_busy { tr(lang, "updating_filters_btn") } else { tr(lang, "update_filters_btn") };
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(126), top: y + s(10), right, bottom: y + s(42) }, fl_lbl, PageAction::UpdateFilterLists);
            y += s(62); divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "https_first_lbl"), tr(lang, "https_first_desc"), config.https_first, PageAction::ToggleHttpsFirst);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "anti_adblock_lbl"), tr(lang, "anti_adblock_desc"), config.anti_adblock_dismiss, PageAction::ToggleAntiAdblock);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "stop_autoplay"), tr(lang, "stop_autoplay_desc"), config.stop_autoplay, PageAction::ToggleStopAutoplay);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "win_notifications"), tr(lang, "win_notifications_desc"), config.windows_notifications, PageAction::ToggleNotifications);
            y += s(60); divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "history"), RECT { left, top: y + s(8), right: right - s(140), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, &format!("{history_count} {}", tr(lang, "pages_saved_suffix")), RECT { left, top: y + s(30), right: right - s(140), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(126), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "clear_history"), PageAction::ClearHistory);
            y += s(62); divider(y); y += s(10);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "cookies_cache_data"), RECT { left, top: y + s(8), right: right - s(140), bottom: y + s(30) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "cookies_cache_desc"), RECT { left, top: y + s(30), right: right - s(140), bottom: y + s(48) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(126), top: y + s(10), right, bottom: y + s(42) }, tr(lang, "clear_data"), PageAction::ClearAllSiteData);
            y += s(68);
        }
        SettingsSection::Dns => {
            // 4x2 DNS Card Grid (Image 13)
            let cols = 4;
            let gap = s(12);
            let card_w = (max_w - gap * (cols - 1)) / cols;
            let card_h = s(92);
            for (i, d) in DOH_PROVIDERS.iter().enumerate() {
                let r = (i as i32) / cols;
                let c = (i as i32) % cols;
                let bx = left + c * (card_w + gap);
                let by = y + r * (card_h + gap);
                let rc = RECT { left: bx, top: by, right: bx + card_w, bottom: by + card_h };
                let active = config.doh_provider.eq_ignore_ascii_case(d.id);
                let hov = hover_idx == Some(hits.len());
                canvas.fill_round_rect(bx as f32, by as f32, card_w as f32, card_h as f32, sf(12), if hov { theme.card_hover_bg } else { theme.card_bg }, 255);
                if active {
                    canvas.stroke_gradient_round_rect(bx as f32 + 0.5, by as f32 + 0.5, card_w as f32 - 1.0, card_h as f32 - 1.0, sf(12), 1.6, theme.accent, theme.accent_warm, 255);
                } else {
                    canvas.stroke_round_rect(bx as f32 + 0.5, by as f32 + 0.5, card_w as f32 - 1.0, card_h as f32 - 1.0, sf(12), 1.0, theme.border, 220);
                }

                // Icon box
                let ic_col = if active { theme.accent } else { theme.text_muted };
                canvas.fill_round_rect((bx + s(14)) as f32, (by + s(14)) as f32, sf(28), sf(28), sf(8), ic_col, 34);
                canvas.icon_translate((bx + s(28)) as f32, (by + s(28)) as f32, sf(13), stroke, ic_col, 240);
                if active {
                    canvas.icon_check((bx + card_w - s(18)) as f32, (by + s(24)) as f32, sf(11), stroke * 1.1, theme.accent, 255);
                }

                let d_label = match d.id {
                    "off" => tr(lang, "dns_system"),
                    "custom" => tr(lang, "dns_custom"),
                    _ => d.label,
                };
                let d_desc = match d.id {
                    "off" => tr(lang, "dns_system_desc"),
                    "quad9" => tr(lang, "dns_quad9_desc"),
                    "adguard" => tr(lang, "dns_adguard_desc"),
                    "cleanbrowsing" => tr(lang, "dns_cleanbrowsing_desc"),
                    "custom" => tr(lang, "dns_custom_desc"),
                    _ => d.desc,
                };

                draw_text_ellipsis(hdc, assets.font_ui_bold, d_label, RECT { left: bx + s(14), top: by + s(50), right: bx + card_w - s(10), bottom: by + s(70) }, theme.text_primary);
                draw_text_ellipsis(hdc, assets.font_badge, d_desc, RECT { left: bx + s(14), top: by + s(69), right: bx + card_w - s(10), bottom: by + s(86) }, theme.text_muted);

                let act = if d.id == "custom" { PageAction::SetCustomDoh } else { PageAction::SetDoh(d.id.to_string()) };
                push_hit(&mut hits, rc, act);
            }
            y += 2 * (card_h + gap) + s(16);
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "using_chosen_dns"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_primary);
            let status_desc = if config.doh_provider == "off" {
                tr(lang, "dns_status_off")
            } else {
                tr(lang, "dns_status_on")
            };
            draw_text_ellipsis(hdc, assets.font_badge, status_desc, RECT { left, top: y + s(24), right, bottom: y + s(44) }, theme.text_muted);
            y += s(54);
        }
        SettingsSection::Performance => {
            // Donut Memory Gauge (Image 14)
            let gauge_r = sf(44);
            let gcx = (left + s(52)) as f32;
            let gcy = (y + s(54)) as f32;
            let pct = if config.memory_limit_mb > 0 {
                (ram_total_mb / config.memory_limit_mb as f64 * 100.0).clamp(1.0, 100.0)
            } else {
                5.0
            };
            canvas.stroke_circle(gcx, gcy, gauge_r, sf(7), theme.border, 220);
            canvas.stroke_arc(gcx, gcy, gauge_r, -90.0, (pct as f32 * 3.6).max(12.0), sf(7), theme.accent, 255);
            draw_text_centered(hdc, assets.font_ui_bold, &format!("{:.0}%", pct), RECT { left: (gcx - gauge_r) as i32, top: (gcy - gauge_r) as i32, right: (gcx + gauge_r) as i32, bottom: (gcy + gauge_r) as i32 }, theme.text_primary);

            draw_text_ellipsis(hdc, assets.font_title, &format!("{:.0} MB", ram_total_mb), RECT { left: left + s(120), top: y + s(14), right: right - s(130), bottom: y + s(54) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_ui_sm, &format!("{} {:.1} MB, {}", tr(lang, "perf_app_prefix"), ram_app_mb, tr(lang, "perf_engine_suffix")), RECT { left: left + s(120), top: y + s(56), right: right - s(130), bottom: y + s(76) }, theme.text_muted);
            draw_text_ellipsis(hdc, assets.font_badge, &format!("{sleeping_tabs} {}  ·  {unloaded_tabs} {}", tr(lang, "tabs_asleep"), tr(lang, "tabs_not_loaded")), RECT { left: left + s(120), top: y + s(78), right: right - s(130), bottom: y + s(96) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(106), top: y + s(34), right, bottom: y + s(68) }, tr(lang, "details_btn"), PageAction::ShowMemoryDetails);
            y += s(122);

            draw_segmented_row(canvas, hdc, &mut hits, &mut y, tr(lang, "memory_limit"), tr(lang, "memory_limit_desc"), &[
                (tr(lang, "disable"), config.memory_limit_mb == 0, PageAction::SetMemoryLimit(0)),
                ("500 MB", config.memory_limit_mb == 500, PageAction::SetMemoryLimit(500)),
                ("800 MB", config.memory_limit_mb == 800, PageAction::SetMemoryLimit(800)),
                ("1.5 GB", config.memory_limit_mb == 1500, PageAction::SetMemoryLimit(1500)),
            ]);
            let _ = MEMORY_LIMIT_OPTIONS;
            divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "reduce_ssd"), tr(lang, "reduce_ssd_desc"), config.reduce_ssd_writes, PageAction::ToggleReduceSsd);
            y += s(60); divider(y); y += s(6);
            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "hw_accel"), tr(lang, "hw_accel_desc"), config.hardware_acceleration, PageAction::ToggleHardwareAccel);
            y += s(68);

            // Carbon Footprint Meter Card (SWD v4) + 30-Day History
            let card_h = s(198);
            let grade = runtime.carbon.eco_grade();
            let grade_col = match grade {
                "A+" | "A" => Rgb::new(0x10, 0xB9, 0x81),
                "B" => Rgb::new(0x84, 0xCC, 0x16),
                "C" => Rgb::new(0xF5, 0x9E, 0x0B),
                _ => Rgb::new(0xF4, 0x3F, 0x5E),
            };
            canvas.fill_round_rect(left as f32, y as f32, max_w as f32, card_h as f32, sf(12), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, card_h as f32 - 1.0, sf(12), 1.0, theme.border, 220);

            let badge_rc = RECT { left: left + s(18), top: y + s(18), right: left + s(74), bottom: y + s(74) };
            canvas.fill_round_rect(badge_rc.left as f32, badge_rc.top as f32, rect_w(&badge_rc), rect_h(&badge_rc), sf(12), grade_col, 42);
            canvas.stroke_round_rect(badge_rc.left as f32 + 0.5, badge_rc.top as f32 + 0.5, rect_w(&badge_rc) - 1.0, rect_h(&badge_rc) - 1.0, sf(12), 1.3, grade_col, 200);
            draw_text_centered(hdc, assets.font_title, grade, badge_rc, grade_col);

            let mb_tx = runtime.carbon.total_bytes_transferred as f64 / (1024.0 * 1024.0);
            let emitted_line = format!(
                "{} {}  ·  {mb_tx:.1} MB  ·  {} {}",
                crate::carbon::CarbonStats::format_grams(runtime.carbon.emitted_grams()),
                tr(lang, "carbon_emitted_suffix"),
                runtime.carbon.pages_measured,
                tr(lang, "carbon_pages_word")
            );
            let saved_line = format!(
                "{} {} ({} blocked)",
                tr(lang, "carbon_saved_prefix"),
                crate::carbon::CarbonStats::format_grams(runtime.carbon.saved_grams()),
                runtime.carbon.blocked_requests
            );
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "carbon_title"), RECT { left: left + s(92), top: y + s(12), right: right - s(112), bottom: y + s(34) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_ui_sm, &emitted_line, RECT { left: left + s(92), top: y + s(37), right: right - s(112), bottom: y + s(57) }, theme.text_muted);
            draw_text_ellipsis(hdc, assets.font_badge, &saved_line, RECT { left: left + s(92), top: y + s(59), right: right - s(112), bottom: y + s(79) }, Rgb::new(0x10, 0xB9, 0x81));
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(98), top: y + s(30), right: right - s(16), bottom: y + s(62) }, tr(lang, "carbon_reset_btn"), PageAction::ResetCarbonStats);

            // Subtle divider between summary and 30-day chart
            let div_y = y + s(92);
            canvas.fill_rect((left + s(18)) as f32, div_y as f32, (max_w - s(36)) as f32, 1.0, theme.border, 150);

            let history = runtime.carbon.last_30_days();
            let max_emitted = history
                .iter()
                .map(|d| d.emitted_grams())
                .fold(0.0_f64, f64::max);
            let today_emitted = history.last().map(|d| d.emitted_grams()).unwrap_or(0.0);
            let has_any_data = history
                .iter()
                .any(|d| d.bytes_transferred > 0 || d.blocked_requests > 0);
            let meta_line = format!(
                "{}: {}  ·  {}: {}",
                tr(lang, "carbon_today_label"),
                crate::carbon::CarbonStats::format_grams(today_emitted),
                tr(lang, "carbon_peak_label"),
                crate::carbon::CarbonStats::format_grams(max_emitted)
            );
            draw_text_ellipsis(
                hdc,
                assets.font_ui_sm,
                tr(lang, "carbon_history_title"),
                RECT { left: left + s(18), top: div_y + s(8), right: left + s(210), bottom: div_y + s(26) },
                theme.text_primary,
            );
            draw_text_right(
                hdc,
                assets.font_badge,
                &meta_line,
                RECT { left: left + s(200), top: div_y + s(9), right: right - s(18), bottom: div_y + s(26) },
                theme.text_muted,
            );

            let chart_left = left + s(18);
            let chart_right = right - s(18);
            let chart_top = div_y + s(32);
            let chart_h = s(48);
            let chart_w = (chart_right - chart_left).max(s(60));
            let n = history.len().max(1);
            let gap = s(3).max(1);
            let total_gaps = gap * (n as i32 - 1);
            let bar_w = ((chart_w - total_gaps) as f32 / n as f32).max(2.0);
            let scale_max = if max_emitted > 0.0 { max_emitted } else { 1.0 };

            for (i, day) in history.iter().enumerate() {
                let bx = chart_left as f32 + i as f32 * (bar_w + gap as f32);
                let is_today = i + 1 == history.len();
                // Background slot track
                canvas.fill_round_rect(bx, chart_top as f32, bar_w, chart_h as f32, 2.0, theme.border, 55);

                let g = day.emitted_grams();
                if g > 0.0 {
                    let frac = (g / scale_max).clamp(0.10, 1.0) as f32;
                    let bh = (chart_h as f32 * frac).max(3.0);
                    let by = chart_top as f32 + chart_h as f32 - bh;
                    let avg = day.avg_grams_per_page();
                    let bar_col = if avg <= 0.30 {
                        Rgb::new(0x10, 0xB9, 0x81)
                    } else if avg <= 0.55 {
                        Rgb::new(0x84, 0xCC, 0x16)
                    } else if avg <= 0.90 {
                        Rgb::new(0xF5, 0x9E, 0x0B)
                    } else {
                        Rgb::new(0xF4, 0x3F, 0x5E)
                    };
                    let alpha = if is_today { 245 } else { 195 };
                    canvas.fill_round_rect(bx, by, bar_w, bh, 2.0, bar_col, alpha);
                } else if day.blocked_requests > 0 {
                    // Show a tiny emerald tick if shields blocked trackers even with 0 measured page bytes
                    canvas.fill_round_rect(bx, (chart_top + chart_h - 3) as f32, bar_w, 3.0, 1.5, Rgb::new(0x10, 0xB9, 0x81), 180);
                }
                if is_today {
                    canvas.stroke_round_rect(bx, chart_top as f32, bar_w, chart_h as f32, 2.0, 1.0, theme.accent, 140);
                }
            }

            if !has_any_data {
                draw_text_centered(
                    hdc,
                    assets.font_badge,
                    tr(lang, "carbon_no_history"),
                    RECT { left: chart_left, top: chart_top, right: chart_right, bottom: chart_top + chart_h },
                    theme.text_muted,
                );
            }

            let axis_y = chart_top + chart_h + s(5);
            let start_label = history.first().map(|d| d.date.as_str()).unwrap_or("");
            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                start_label,
                RECT { left: chart_left, top: axis_y, right: chart_left + s(120), bottom: axis_y + s(16) },
                theme.text_muted,
            );
            draw_text_right(
                hdc,
                assets.font_badge,
                tr(lang, "carbon_today_label"),
                RECT { left: chart_right - s(120), top: axis_y, right: chart_right, bottom: axis_y + s(16) },
                theme.text_muted,
            );
            y += card_h + s(12);
        }
        SettingsSection::Shortcuts => {
            let smap = crate::shortcuts::ShortcutMap::from_overrides(&config.custom_shortcuts);
            draw_text_ellipsis(
                hdc,
                assets.font_badge,
                tr(lang, "sc_click_rebind_hint"),
                RECT { left, top: y + s(4), right: right - s(138), bottom: y + s(32) },
                theme.text_muted,
            );
            draw_btn(
                canvas,
                hdc,
                &mut hits,
                RECT { left: right - s(130), top: y + s(2), right, bottom: y + s(32) },
                tr(lang, "sc_reset_defaults"),
                PageAction::ResetShortcuts,
            );
            y += s(44);
            divider(y);
            y += s(6);

            for &action in crate::shortcuts::ShortcutAction::ALL {
                let id = action.id();
                let is_capturing = runtime.capturing_shortcut == Some(id);
                let label = tr(lang, action.label_key());
                let key_text = if is_capturing {
                    tr(lang, "sc_press_keys").to_string()
                } else {
                    smap.binding_for(action).format_label()
                };

                draw_text_ellipsis(
                    hdc,
                    assets.font_ui_sm,
                    label,
                    RECT { left, top: y + s(6), right: right - s(166), bottom: y + s(32) },
                    theme.text_primary,
                );

                let pill_w = s(142);
                let pill_rc = RECT {
                    left: right - pill_w,
                    top: y + s(5),
                    right,
                    bottom: y + s(33),
                };
                let pill_hov = hover_idx == Some(hits.len());
                canvas.fill_round_rect(
                    pill_rc.left as f32,
                    pill_rc.top as f32,
                    rect_w(&pill_rc),
                    rect_h(&pill_rc),
                    sf(8),
                    if is_capturing {
                        theme.accent
                    } else if pill_hov {
                        theme.card_hover_bg
                    } else {
                        theme.card_bg
                    },
                    if is_capturing { 48 } else { 255 },
                );
                canvas.stroke_round_rect(
                    pill_rc.left as f32 + 0.5,
                    pill_rc.top as f32 + 0.5,
                    rect_w(&pill_rc) - 1.0,
                    rect_h(&pill_rc) - 1.0,
                    sf(8),
                    if is_capturing { 1.4 } else { 1.0 },
                    if is_capturing || pill_hov { theme.accent } else { theme.border },
                    235,
                );
                draw_text_centered(
                    hdc,
                    assets.font_badge,
                    &key_text,
                    pill_rc,
                    if is_capturing { theme.text_primary } else { theme.accent },
                );
                push_hit(&mut hits, pill_rc, PageAction::RebindShortcut(id.to_string()));

                y += s(38);
                divider(y);
                y += s(4);
            }
        }
        SettingsSection::AccountData => {
            // Profile Card (matching reference Image 1)
            let card_h = s(96);
            canvas.fill_round_rect(left as f32, y as f32, max_w as f32, card_h as f32, sf(14), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, card_h as f32 - 1.0, sf(14), 1.0, theme.border, 220);

            let av_x = left + s(20);
            let av_y = y + s(20);
            let av_d = sf(56);
            if runtime.account.is_some() {
                if let Some(av) = runtime.account_avatar {
                    canvas.set_clip_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5);
                    canvas.draw_image_cover(av, av_x as f32, av_y as f32, av_d, av_d);
                    canvas.reset_clip();
                    canvas.stroke_gradient_round_rect(av_x as f32 + 0.5, av_y as f32 + 0.5, av_d - 1.0, av_d - 1.0, av_d * 0.5, 1.6, theme.accent, theme.accent_warm, 225);
                } else {
                    canvas.fill_linear_gradient_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5, theme.accent_warm, 255, theme.accent_secondary, 255, false);
                    canvas.icon_user(av_x as f32 + av_d * 0.5, av_y as f32 + av_d * 0.5, sf(24), stroke, Rgb::new(0xFF, 0xFF, 0xFF), 255);
                }
            } else {
                canvas.fill_linear_gradient_round_rect(av_x as f32, av_y as f32, av_d, av_d, av_d * 0.5, theme.accent_warm, 255, theme.accent_secondary, 255, false);
                canvas.icon_user(av_x as f32 + av_d * 0.5, av_y as f32 + av_d * 0.5, sf(24), stroke, Rgb::new(0xFF, 0xFF, 0xFF), 255);
            }

            if let Some(acct) = runtime.account {
                draw_text_ellipsis(hdc, assets.font_ui_bold, acct.display_name(), RECT { left: av_x + s(74), top: y + s(22), right: right - s(232), bottom: y + s(46) }, theme.text_primary);
                let sub = if runtime.sync_busy {
                    tr(lang, "syncing_drive").to_string()
                } else if !acct.email.is_empty() {
                    acct.email.clone()
                } else {
                    tr(lang, "signed_in_google").to_string()
                };
                draw_text_ellipsis(hdc, assets.font_badge, &sub, RECT { left: av_x + s(74), top: y + s(48), right: right - s(232), bottom: y + s(68) }, theme.text_muted);

                draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(224), top: y + s(30), right: right - s(112), bottom: y + s(64) }, if runtime.sync_busy { tr(lang, "syncing_btn") } else { tr(lang, "sync_now") }, PageAction::GoogleSyncNow);
                draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(102), top: y + s(30), right: right - s(18), bottom: y + s(64) }, tr(lang, "sign_out"), PageAction::GoogleSignOut);
            } else {
                draw_text_ellipsis(hdc, assets.font_ui_bold, if runtime.oauth_busy { tr(lang, "waiting_google") } else { tr(lang, "not_signed_in") }, RECT { left: av_x + s(74), top: y + s(22), right: right - s(186), bottom: y + s(46) }, theme.text_primary);
                draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "name_photo_hint"), RECT { left: av_x + s(74), top: y + s(48), right: right - s(186), bottom: y + s(68) }, theme.text_muted);

                let gbtn = RECT { left: right - s(172), top: y + s(29), right: right - s(20), bottom: y + s(66) };
                canvas.fill_linear_gradient_round_rect(gbtn.left as f32, gbtn.top as f32, rect_w(&gbtn), rect_h(&gbtn), sf(9), theme.accent_secondary, 255, theme.accent_warm, 255, false);
                draw_text_centered(hdc, assets.font_ui_sm, if runtime.oauth_busy { tr(lang, "opening_btn") } else { tr(lang, "sign_in_google") }, gbtn, Rgb::new(0xFF, 0xFF, 0xFF));
                push_hit(&mut hits, gbtn, PageAction::GoogleSignIn);
            }
            y += card_h + s(22);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "account_privacy"), RECT { left, top: y, right, bottom: y + s(22) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "account_privacy_desc"), RECT { left, top: y + s(22), right, bottom: y + s(40) }, theme.text_muted);
            y += s(52); divider(y); y += s(6);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "sync_devices_opt"), tr(lang, "sync_devices_desc"), config.google_sync_enabled, PageAction::ToggleGoogleSync);
            y += s(70);

            // Profiles Section (Multi-Profile Switcher)
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "profiles_heading"), RECT { left, top: y + s(4), right: right - s(130), bottom: y + s(30) }, theme.text_primary);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(120), top: y, right, bottom: y + s(30) }, tr(lang, "new_profile_btn"), PageAction::CreateProfile);
            y += s(40);
            for prof in runtime.profiles {
                let row_h = s(50);
                let is_active = prof.id == runtime.active_profile_id;
                canvas.fill_round_rect(left as f32, y as f32, max_w as f32, row_h as f32, sf(10), theme.card_bg, 255);
                canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, row_h as f32 - 1.0, sf(10), 1.0, if is_active { theme.accent } else { theme.border }, 220);
                let badge_col = crate::tab::GROUP_COLORS[prof.color_idx % crate::tab::GROUP_COLORS.len()];
                let bcx = (left + s(24)) as f32;
                let bcy = (y + row_h / 2) as f32;
                canvas.fill_circle(bcx, bcy, sf(13), badge_col, 235);
                let init = prof.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('P').to_ascii_uppercase().to_string();
                draw_text_centered(hdc, assets.font_ui_bold, &init, RECT { left: (bcx - sf(13)) as i32, top: (bcy - sf(13)) as i32, right: (bcx + sf(13)) as i32, bottom: (bcy + sf(13)) as i32 }, Rgb::new(0xFF, 0xFF, 0xFF));
                draw_text_ellipsis(hdc, assets.font_ui_bold, &prof.name, RECT { left: left + s(48), top: y + s(8), right: right - s(170), bottom: y + s(28) }, theme.text_primary);
                draw_text_ellipsis(hdc, assets.font_badge, &prof.id, RECT { left: left + s(48), top: y + s(26), right: right - s(170), bottom: y + s(44) }, theme.text_muted);
                if is_active {
                    let act_rc = RECT { left: right - s(86), top: y + s(13), right: right - s(12), bottom: y + s(37) };
                    canvas.fill_round_rect(act_rc.left as f32, act_rc.top as f32, rect_w(&act_rc), rect_h(&act_rc), sf(7), theme.accent, 42);
                    draw_text_centered(hdc, assets.font_badge, tr(lang, "active_badge"), act_rc, theme.accent);
                } else {
                    if prof.id != crate::profiles::DEFAULT_PROFILE_ID {
                        draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(164), top: y + s(11), right: right - s(88), bottom: y + s(39) }, tr(lang, "open_profile_btn"), PageAction::SwitchProfile(prof.id.clone()));
                        draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(82), top: y + s(11), right: right - s(10), bottom: y + s(39) }, tr(lang, "delete"), PageAction::DeleteProfile(prof.id.clone()));
                    } else {
                        draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(11), right: right - s(12), bottom: y + s(39) }, tr(lang, "open_profile_btn"), PageAction::SwitchProfile(prof.id.clone()));
                    }
                }
                y += row_h + s(8);
            }
            y += s(14);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "data_heading"), RECT { left, top: y, right, bottom: y + s(26) }, theme.text_primary);
            y += s(32);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "import_bm_hist"), RECT { left, top: y + s(6), right: right - s(120), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "import_bm_hist_desc"), RECT { left, top: y + s(28), right: right - s(120), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "import_btn"), PageAction::ImportBookmarks);
            y += s(58); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "import_passwords"), RECT { left, top: y + s(6), right: right - s(120), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "import_passwords_desc"), RECT { left, top: y + s(28), right: right - s(120), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "import_btn"), PageAction::ImportPasswords);
            y += s(58); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "export_bookmarks"), RECT { left, top: y + s(6), right: right - s(120), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "export_bookmarks_desc"), RECT { left, top: y + s(28), right: right - s(120), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "export_btn"), PageAction::ExportBookmarks);
            y += s(58); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "full_backup_lbl"), RECT { left, top: y + s(6), right: right - s(210), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "full_backup_desc"), RECT { left, top: y + s(28), right: right - s(210), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(202), top: y + s(8), right: right - s(106), bottom: y + s(40) }, tr(lang, "backup_btn"), PageAction::ExportFullBackup);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(98), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "restore_btn"), PageAction::ImportFullBackup);
            y += s(58); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "data_folder_lbl"), RECT { left, top: y + s(6), right: right - s(130), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, runtime.data_dir, RECT { left, top: y + s(28), right: right - s(130), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(122), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "open_folder"), PageAction::OpenDataFolder);
            y += s(62);
        }
        SettingsSection::About => {
            // Header block matching reference Image 2
            if let Some(logo) = assets.logo_large.as_ref().or(assets.icon_small.as_ref()) {
                canvas.draw_image(logo, (left + s(6)) as f32, (y + s(4)) as f32, sf(76), sf(76));
            }
            draw_text_ellipsis(hdc, assets.font_title, "KryonWeb", RECT { left: left + s(102), top: y + s(4), right, bottom: y + s(42) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_ui_bold, &format!("{} {APP_VERSION}", tr(lang, "version_word")), RECT { left: left + s(102), top: y + s(42), right, bottom: y + s(64) }, theme.accent_warm);
            draw_text_ellipsis(hdc, assets.font_badge, &format!("{} {}", tr(lang, "about_engine_prefix"), runtime.webview_version), RECT { left: left + s(102), top: y + s(64), right, bottom: y + s(84) }, theme.text_muted);
            y += s(102);

            draw_toggle_row(canvas, hdc, &mut hits, y, tr(lang, "auto_check_upd"), tr(lang, "auto_check_upd_desc"), config.auto_check_updates, PageAction::ToggleAutoCheckUpdates);
            y += s(60); divider(y); y += s(8);

            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "replay_tour"), RECT { left, top: y + s(6), right: right - s(110), bottom: y + s(28) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, tr(lang, "replay_tour_desc"), RECT { left, top: y + s(28), right: right - s(110), bottom: y + s(46) }, theme.text_muted);
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(92), top: y + s(8), right, bottom: y + s(40) }, tr(lang, "play_btn"), PageAction::ReplayWelcomeTour);
            y += s(66);

            // Application Update Card (AGENTS.md Section 4)
            let upd_h = s(76);
            canvas.fill_round_rect(left as f32, y as f32, max_w as f32, upd_h as f32, sf(12), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, upd_h as f32 - 1.0, sf(12), 1.0, theme.border, 220);
            draw_text_ellipsis(hdc, assets.font_ui_bold, tr(lang, "app_update"), RECT { left: left + s(18), top: y + s(14), right: right - s(260), bottom: y + s(36) }, theme.text_primary);
            draw_text_ellipsis(hdc, assets.font_badge, runtime.update_status, RECT { left: left + s(18), top: y + s(38), right: right - s(260), bottom: y + s(58) }, if runtime.update_available_version.is_some() { Rgb::new(0x3F, 0xB9, 0x50) } else { theme.text_muted });
            if let Some(_new_ver) = runtime.update_available_version {
                draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(258), top: y + s(21), right: right - s(132), bottom: y + s(54) }, if runtime.update_busy { tr(lang, "updating_btn") } else { tr(lang, "download_update") }, PageAction::DownloadAndInstallUpdate);
            }
            draw_btn(canvas, hdc, &mut hits, RECT { left: right - s(124), top: y + s(21), right: right - s(16), bottom: y + s(54) }, if runtime.update_busy { tr(lang, "checking_btn") } else { tr(lang, "check_updates") }, PageAction::CheckForUpdates);
            y += upd_h + s(18);

            // Metadata Card (AGENTS.md Section 4 — zero underlines, clickable links)
            let mode_lbl = if runtime.is_portable { tr(lang, "mode_portable") } else { tr(lang, "mode_installed") };
            let rows: Vec<(&str, String, Option<&str>)> = vec![
                (tr(lang, "version_word"), format!("v{APP_VERSION} ({mode_lbl})"), None),
                (tr(lang, "meta_developer"), "Aozora Kenzu".into(), None),
                (tr(lang, "meta_org"), "AKZ Team".into(), None),
                ("Email", DEV_EMAIL.into(), None),
                ("Website", WEBSITE_URL.into(), Some(WEBSITE_URL)),
                ("Telegram", "@AozoraKZ".into(), Some(TELEGRAM_URL)),
                ("GitHub", GITHUB_REPO_URL.into(), Some(GITHUB_REPO_URL)),
                (tr(lang, "meta_donate"), DONATE_URL.into(), Some(DONATE_URL)),
                (tr(lang, "meta_license"), "MIT License (Copyright (c) 2026 Aozora Kenzu / AKZ Team)".into(), None),
                ("Stack", "Rust · Win32 · GDI+ · Microsoft Edge WebView2".into(), None),
                (tr(lang, "meta_app_folder"), runtime.app_dir.to_string(), None),
                (tr(lang, "meta_data_folder"), runtime.data_dir.to_string(), None),
            ];
            let row_h = s(28);
            let meta_h = (rows.len() as i32) * row_h + s(20);
            canvas.fill_round_rect(left as f32, y as f32, max_w as f32, meta_h as f32, sf(12), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, max_w as f32 - 1.0, meta_h as f32 - 1.0, sf(12), 1.0, theme.border, 220);

            let mut my = y + s(10);
            for (k, v, link) in rows {
                draw_text_ellipsis(hdc, assets.font_badge, k, RECT { left: left + s(18), top: my, right: left + s(146), bottom: my + row_h }, theme.text_muted);
                let val_rc = RECT { left: left + s(150), top: my, right: right - s(16), bottom: my + row_h };
                let col = if link.is_some() { Rgb::new(0x58, 0xA6, 0xFF) } else { theme.text_primary };
                draw_text_ellipsis(hdc, assets.font_badge, &v, val_rc, col);
                if let Some(url) = link {
                    push_hit(&mut hits, val_rc, PageAction::OpenExternalUrl(url.to_string()));
                }
                my += row_h;
            }
            y += meta_h + s(18);

            // Bottom Action Buttons (AGENTS.md Section 4)
            let b_gap = s(10);
            let donate_lbl = tr(lang, "donate_sociabuzz");
            let gh_lbl = tr(lang, "github_profile");
            let tg_lbl = "Telegram";
            let b1_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, donate_lbl) + s(28)).max(s(120)).min(max_w);
            let b2_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, gh_lbl) + s(28)).max(s(100)).min(max_w);
            let b3_w = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, tg_lbl) + s(28)).max(s(100)).min(max_w);
            let mut bx = left;
            let mut by = y;
            let bh = s(36);

            let b1 = RECT { left: bx, top: by, right: bx + b1_w, bottom: by + bh };
            canvas.fill_linear_gradient_round_rect(b1.left as f32, b1.top as f32, rect_w(&b1), rect_h(&b1), sf(9), Rgb::new(0xD2, 0x99, 0x22), 255, Rgb::new(0xE3, 0xB3, 0x41), 255, false);
            draw_text_centered(hdc, assets.font_ui_sm, donate_lbl, b1, Rgb::new(0x0D, 0x11, 0x17));
            push_hit(&mut hits, b1, PageAction::OpenExternalUrl(DONATE_URL.to_string()));
            bx = b1.right + b_gap;

            if bx + b2_w > right && bx > left {
                bx = left;
                by += bh + b_gap;
            }
            let b2 = RECT { left: bx, top: by, right: bx + b2_w, bottom: by + bh };
            draw_btn(canvas, hdc, &mut hits, b2, gh_lbl, PageAction::OpenExternalUrl(GITHUB_PROFILE_URL.to_string()));
            bx = b2.right + b_gap;

            if bx + b3_w > right && bx > left {
                bx = left;
                by += bh + b_gap;
            }
            let b3 = RECT { left: bx, top: by, right: bx + b3_w, bottom: by + bh };
            draw_btn(canvas, hdc, &mut hits, b3, tg_lbl, PageAction::OpenExternalUrl(TELEGRAM_URL.to_string()));
            y = by + bh + s(16);
        }
    }

    unsafe { let _ = RestoreDC(hdc, saved); }
    let total_h = (y + scroll_y) - main_rc.top + s(28);
    let vis_h = main_rc.bottom - main_rc.top;
    let max_scroll = (total_h - vis_h).max(0);
    if max_scroll > 0 {
        draw_scrollbar(canvas, main_rc.right - s(10), main_rc.top + s(8), vis_h - s(16), scroll_y, max_scroll, dpi, theme);
    }
    (hits, max_scroll)
}
