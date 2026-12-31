use crate::config::{AppConfig, DOH_PROVIDERS, EMBER_TIMEOUT_OPTIONS, SEARCH_ENGINES};
use crate::data::{BookmarkStore, HistoryStore, NoteStore};
use crate::downloads::{DownloadState, DownloadStore};
use crate::extensions::ExtensionStore;
use crate::gfx::{draw_text_centered, draw_text_ellipsis, draw_text_wrapped, Canvas, GfxAssets};
use crate::i18n::{tr, ALL_LANGS, Lang};
use crate::passwords::PasswordVault;
use crate::theme::{Rgb, Theme, THEMES};
use crate::translate::TRANSLATE_LANGS;
use crate::ui::draw_scrollbar;
use std::collections::HashSet;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{IntersectClipRect, RestoreDC, SaveDC, HDC};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Bookmarks,
    History,
    Downloads,
    Passwords,
    Translate,
    Media,
    Notes,
    Extensions,
    Settings,
}

pub const ALL_PANEL_TABS: &[PanelTab] = &[
    PanelTab::Bookmarks,
    PanelTab::History,
    PanelTab::Downloads,
    PanelTab::Passwords,
    PanelTab::Translate,
    PanelTab::Media,
    PanelTab::Notes,
    PanelTab::Extensions,
    PanelTab::Settings,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelAction {
    SwitchTab(PanelTab),
    Close,
    OpenUrl(String),
    RemoveBookmark(usize),
    ToggleBookmarkFolder(String),
    AddCurrentBookmark,
    RemoveHistory(usize),
    ClearHistory,
    PauseDownload(u64),
    ResumeDownload(u64),
    CancelDownload(u64),
    ToggleDownloadDetails(u64),
    RetryDownload(u64),
    RemoveDownload(u64),
    OpenDownload(String),
    OpenDownloadFolder(String),
    ClearDownloads,
    AddPassword,
    ImportPasswordsCsv,
    CopyPasswordUser(usize),
    CopyPasswordPass(usize),
    AutofillPassword(usize),
    RemovePassword(usize),
    SetTranslateTarget(String),
    TranslatePage,
    RestoreOriginalPage,
    QuickTranslateSelection,
    CopyTranslateOutput,
    MediaPlayPause,
    MediaMute,
    MediaPiP,
    MediaSpeed(String),
    ScanPageMedia,
    DownloadMedia(usize),
    CopyMediaUrl(usize),
    AddNote,
    CopyNote(usize),
    RemoveNote(usize),
    InstallExtensionStore,
    InstallExtensionCrx,
    ToggleExtension(usize),
    RemoveExtension(usize),
    SetTheme(String),
    SetLanguage(String),
    SetSearchEngine(String),
    SetDoh(String),
    SetEmberTimeout(u32),
    ToggleAdBlock,
    ToggleCosmeticAdBlock,
    ToggleVerticalTabs,
    ToggleBookmarksBar,
    ToggleRestoreSession,
    ToggleExtensionsEnabled,
    OpenDataFolder,
}

#[derive(Debug, Clone)]
pub struct PanelHit {
    pub rect: RECT,
    pub action: PanelAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelBmDragItem {
    Bookmark(usize),
    Folder(String),
}

#[derive(Debug, Clone)]
pub struct PanelBmSlot {
    pub rect: RECT,
    pub item: PanelBmDragItem,
    /// Owning folder path (empty for root bookmarks and top-level folder headers).
    pub parent_folder: String,
}

#[derive(Debug, Clone, Default)]
pub struct PanelBmDragVisual {
    pub dragging: Option<PanelBmDragItem>,
    /// Horizontal drop indicator line: `(left, right, y)`.
    pub drop_line: Option<(i32, i32, i32)>,
    /// Folder header highlighted as a drop destination.
    pub highlight_folder: Option<String>,
}

fn clip_rect(a: RECT, clip: RECT) -> Option<RECT> {
    let r = RECT {
        left: a.left.max(clip.left),
        top: a.top.max(clip.top),
        right: a.right.min(clip.right),
        bottom: a.bottom.min(clip.bottom),
    };
    if r.right > r.left && r.bottom > r.top {
        Some(r)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_side_panel(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    panel_rect: RECT,
    dpi: u32,
    theme: &Theme,
    lang: Lang,
    active_tab: PanelTab,
    scroll_y: i32,
    hover_idx: Option<usize>,
    config: &AppConfig,
    bookmarks: &BookmarkStore,
    collapsed_bm_folders: &HashSet<String>,
    history: &HistoryStore,
    downloads: &DownloadStore,
    passwords: &PasswordVault,
    notes: &NoteStore,
    extensions: &ExtensionStore,
    translate_output: &str,
    translate_busy: bool,
    ext_busy: bool,
    media_status: &str,
    detected_media: &[crate::media::DetectedMedia],
    rule_count: usize,
    bm_drag_visual: Option<&PanelBmDragVisual>,
) -> (Vec<PanelHit>, i32, Vec<PanelBmSlot>) {
    let s = |v: i32| (v * dpi as i32 + 48) / 96;
    let sf = |v: i32| s(v) as f32;
    let stroke = (1.4 * dpi as f32 / 96.0).max(1.1);

    let mut hits: Vec<PanelHit> = Vec::new();
    let mut bm_slots: Vec<PanelBmSlot> = Vec::new();
    let pw = (panel_rect.right - panel_rect.left) as f32;
    let ph = (panel_rect.bottom - panel_rect.top) as f32;
    if pw <= 10.0 || ph <= 10.0 {
        return (hits, 0, bm_slots);
    }

    canvas.fill_rect(panel_rect.left as f32, panel_rect.top as f32, pw, ph, theme.toolbar_bg, 255);
    canvas.draw_line(panel_rect.left as f32 + 0.5, panel_rect.top as f32, panel_rect.left as f32 + 0.5, panel_rect.bottom as f32, 1.0, theme.border, 255);

    // Top 9-icon strip (pushed unclipped BEFORE body clipping)
    let strip_h = s(40);
    let close_w = s(34);
    let avail_w = (panel_rect.right - panel_rect.left - close_w - s(6)).max(s(60));
    let btn_w = avail_w / ALL_PANEL_TABS.len() as i32;
    for (i, &ptab) in ALL_PANEL_TABS.iter().enumerate() {
        let bx = panel_rect.left + s(4) + i as i32 * btn_w;
        let rc = RECT {
            left: bx,
            top: panel_rect.top + s(5),
            right: bx + btn_w - s(2),
            bottom: panel_rect.top + strip_h - s(5),
        };
        let is_act = ptab == active_tab;
        let is_hov = hover_idx == Some(hits.len());
        if is_act || is_hov {
            canvas.fill_round_rect(
                rc.left as f32,
                rc.top as f32,
                (rc.right - rc.left) as f32,
                (rc.bottom - rc.top) as f32,
                sf(7),
                if is_act { theme.tab_active_bg } else { theme.tab_hover_bg },
                255,
            );
            if is_act {
                canvas.fill_linear_gradient_round_rect(
                    rc.left as f32 + sf(6),
                    rc.bottom as f32 - sf(2.5 as i32).min(sf(2)),
                    ((rc.right - rc.left) as f32 - sf(12)).max(sf(6)),
                    sf(2),
                    sf(1),
                    theme.accent,
                    255,
                    theme.accent_secondary,
                    255,
                    false,
                );
            }
        }
        let col = if is_act { theme.accent } else if is_hov { theme.text_primary } else { theme.text_muted };
        let cx = (rc.left + rc.right) as f32 * 0.5;
        let cy = (rc.top + rc.bottom) as f32 * 0.5;
        match ptab {
            PanelTab::Bookmarks => canvas.icon_star(cx, cy, sf(12), stroke, col, 255, is_act),
            PanelTab::History => canvas.icon_history(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Downloads => canvas.icon_download(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Passwords => canvas.icon_key(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Translate => canvas.icon_translate(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Media => canvas.icon_speaker(cx, cy, sf(12), stroke, col, 255, false),
            PanelTab::Notes => canvas.icon_note(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Extensions => canvas.icon_puzzle(cx, cy, sf(12), stroke, col, 255),
            PanelTab::Settings => canvas.icon_settings(cx, cy, sf(12), stroke, col, 255),
        }
        hits.push(PanelHit { rect: rc, action: PanelAction::SwitchTab(ptab) });
    }

    let close_rc = RECT {
        left: panel_rect.right - close_w,
        top: panel_rect.top + s(5),
        right: panel_rect.right - s(4),
        bottom: panel_rect.top + strip_h - s(5),
    };
    if hover_idx == Some(hits.len()) {
        canvas.fill_round_rect(close_rc.left as f32, close_rc.top as f32, (close_rc.right - close_rc.left) as f32, (close_rc.bottom - close_rc.top) as f32, sf(7), theme.tab_hover_bg, 255);
    }
    canvas.icon_close(
        (close_rc.left + close_rc.right) as f32 * 0.5,
        (close_rc.top + close_rc.bottom) as f32 * 0.5,
        sf(10),
        stroke,
        theme.text_muted,
        255,
    );
    hits.push(PanelHit { rect: close_rc, action: PanelAction::Close });

    canvas.draw_line(panel_rect.left as f32, (panel_rect.top + strip_h) as f32, panel_rect.right as f32, (panel_rect.top + strip_h) as f32, 1.0, theme.border, 255);

    // Header title + count badge
    let header_top = panel_rect.top + strip_h + s(8);
    let (title_key, count_badge) = match active_tab {
        PanelTab::Bookmarks => ("bookmarks", Some(bookmarks.items.len())),
        PanelTab::History => ("history", Some(history.items.len())),
        PanelTab::Downloads => ("downloads", Some(downloads.items.len())),
        PanelTab::Passwords => ("passwords", Some(passwords.entries.len())),
        PanelTab::Translate => ("translate", None),
        PanelTab::Media => ("media", None),
        PanelTab::Notes => ("notes", Some(notes.items.len())),
        PanelTab::Extensions => ("extensions", Some(extensions.items.len())),
        PanelTab::Settings => ("settings", None),
    };
    let title_text = if let Some(n) = count_badge {
        format!("{} ({n})", tr(lang, title_key))
    } else {
        tr(lang, title_key).to_string()
    };
    draw_text_ellipsis(
        hdc,
        assets.font_ui_bold,
        &title_text,
        RECT { left: panel_rect.left + s(14), top: header_top, right: panel_rect.right - s(14), bottom: header_top + s(26) },
        theme.text_primary,
    );

    // Scrollable body area (reserve 10px on right for scrollbar!)
    let body_top = header_top + s(32);
    let body_rc = RECT {
        left: panel_rect.left + s(1),
        top: body_top,
        right: panel_rect.right - s(1),
        bottom: panel_rect.bottom - s(2),
    };

    let saved_dc = unsafe { SaveDC(hdc) };
    unsafe {
        let _ = IntersectClipRect(hdc, body_rc.left, body_rc.top, body_rc.right, body_rc.bottom);
    }

    let left = body_rc.left + s(12);
    let right = body_rc.right - s(16);
    let mut y = body_top + s(4) - scroll_y;
    let body_w = right - left;

    // Clipped hit helper — guarantees scrolled-off controls NEVER leak click targets
    let push_hit = |hits: &mut Vec<PanelHit>, rc: RECT, action: PanelAction| {
        if let Some(clipped) = clip_rect(rc, body_rc) {
            hits.push(PanelHit { rect: clipped, action });
        }
    };

    let draw_pill = |canvas: &Canvas,
                     hdc: HDC,
                     hits: &mut Vec<PanelHit>,
                     rc: RECT,
                     label: &str,
                     active: bool,
                     action: PanelAction| {
        let hovered = hover_idx == Some(hits.len());
        let bg = if active {
            theme.accent
        } else if hovered {
            theme.card_hover_bg
        } else {
            theme.card_bg
        };
        let fg = if active {
            if theme.is_dark { Rgb::new(0x09, 0x0D, 0x16) } else { Rgb::new(0xFF, 0xFF, 0xFF) }
        } else {
            theme.text_primary
        };
        canvas.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sf(7), bg, 255);
        if !active {
            canvas.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (rc.right - rc.left) as f32 - 1.0, (rc.bottom - rc.top) as f32 - 1.0, sf(7), 1.0, if hovered { theme.accent } else { theme.border }, 255);
        }
        draw_text_centered(hdc, assets.font_badge, label, rc, fg);
        push_hit(hits, rc, action);
    };

    let section_label = |hdc: HDC, text: &str, yy: i32| {
        draw_text_ellipsis(
            hdc,
            assets.font_badge,
            text,
            RECT { left, top: yy, right, bottom: yy + s(18) },
            theme.accent,
        );
    };

    match active_tab {
        PanelTab::Bookmarks => {
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "add_new"), true, PanelAction::AddCurrentBookmark);
            y += s(40);
            if bookmarks.items.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                // Root bookmarks first
                for (i, bm) in bookmarks.items.iter().enumerate() {
                    if !bm.folder.trim().is_empty() { continue; }
                    let row = RECT { left, top: y, right: right - s(46), bottom: y + s(48) };
                    let r_hov = hover_idx == Some(hits.len());
                    let is_dragging = bm_drag_visual
                        .and_then(|v| v.dragging.as_ref())
                        .is_some_and(|d| matches!(d, PanelBmDragItem::Bookmark(idx) if *idx == i));
                    let fill_alpha = if is_dragging { 125 } else { 255 };
                    let border_col = if is_dragging { theme.accent } else { theme.border };
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(48), sf(9), if r_hov { theme.card_hover_bg } else { theme.card_bg }, fill_alpha);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(47), sf(9), if is_dragging { 1.6 } else { 1.0 }, border_col, if is_dragging { 220 } else { 200 });
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &bm.title, RECT { left: left + s(10), top: y + s(6), right: row.right - s(4), bottom: y + s(25) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &bm.url, RECT { left: left + s(10), top: y + s(25), right: row.right - s(4), bottom: y + s(42) }, theme.text_muted);
                    if let Some(clipped) = clip_rect(row, body_rc) {
                        bm_slots.push(PanelBmSlot {
                            rect: clipped,
                            item: PanelBmDragItem::Bookmark(i),
                            parent_folder: String::new(),
                        });
                    }
                    push_hit(&mut hits, row, PanelAction::OpenUrl(bm.url.clone()));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: right - s(42), top: y + s(12), right: right - s(6), bottom: y + s(36) }, tr(lang, "delete"), false, PanelAction::RemoveBookmark(i));
                    y += s(54);
                }

                // Grouped bookmark folders (collapsible)
                let mut folders: Vec<String> = Vec::new();
                for bm in &bookmarks.items {
                    let f = bm.folder.trim();
                    if !f.is_empty() && !folders.iter().any(|x| x == f) {
                        folders.push(f.to_string());
                    }
                }
                for folder in folders {
                    let members: Vec<(usize, &crate::data::Bookmark)> = bookmarks
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| b.folder.trim() == folder)
                        .collect();
                    let collapsed = collapsed_bm_folders.contains(&folder);
                    let hdr_rc = RECT { left, top: y, right, bottom: y + s(34) };
                    let h_hov = hover_idx == Some(hits.len());
                    let is_dragging_folder = bm_drag_visual
                        .and_then(|v| v.dragging.as_ref())
                        .is_some_and(|d| matches!(d, PanelBmDragItem::Folder(ref name) if name.eq_ignore_ascii_case(&folder)));
                    let is_drop_folder = bm_drag_visual
                        .and_then(|v| v.highlight_folder.as_ref())
                        .is_some_and(|name| name.eq_ignore_ascii_case(&folder));
                    let hdr_bg = if is_drop_folder {
                        theme.tab_active_bg
                    } else if h_hov {
                        theme.card_hover_bg
                    } else {
                        theme.tab_hover_bg
                    };
                    canvas.fill_round_rect(hdr_rc.left as f32, hdr_rc.top as f32, body_w as f32, sf(34), sf(8), hdr_bg, if is_dragging_folder { 130 } else { 240 });
                    if is_drop_folder || is_dragging_folder {
                        canvas.stroke_round_rect(hdr_rc.left as f32 + 0.5, hdr_rc.top as f32 + 0.5, body_w as f32 - 1.0, sf(33), sf(8), if is_drop_folder { 2.0 } else { 1.4 }, theme.accent, 255);
                    }
                    canvas.icon_folder((left + s(16)) as f32, (y + s(17)) as f32, sf(13), stroke, theme.accent_warm, 240);
                    let arrow = if collapsed { "▸" } else { "▾" };
                    let label = folder.replace('/', " / ");
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &label, RECT { left: left + s(32), top: y, right: right - s(48), bottom: y + s(34) }, theme.text_primary);
                    draw_text_centered(hdc, assets.font_badge, &format!("{} {arrow}", members.len()), RECT { left: right - s(46), top: y, right: right - s(6), bottom: y + s(34) }, theme.text_muted);
                    if let Some(clipped) = clip_rect(hdr_rc, body_rc) {
                        bm_slots.push(PanelBmSlot {
                            rect: clipped,
                            item: PanelBmDragItem::Folder(folder.clone()),
                            parent_folder: String::new(),
                        });
                    }
                    push_hit(&mut hits, hdr_rc, PanelAction::ToggleBookmarkFolder(folder.clone()));
                    y += s(40);

                    if !collapsed {
                        let il = left + s(10);
                        let iw = (right - il).max(s(60));
                        for (i, bm) in members {
                            let row = RECT { left: il, top: y, right: right - s(46), bottom: y + s(46) };
                            let r_hov = hover_idx == Some(hits.len());
                            let is_dragging = bm_drag_visual
                                .and_then(|v| v.dragging.as_ref())
                                .is_some_and(|d| matches!(d, PanelBmDragItem::Bookmark(idx) if *idx == i));
                            canvas.fill_round_rect(il as f32, y as f32, iw as f32, sf(46), sf(8), if r_hov { theme.card_hover_bg } else { theme.card_bg }, if is_dragging { 125 } else { 255 });
                            canvas.stroke_round_rect(il as f32 + 0.5, y as f32 + 0.5, iw as f32 - 1.0, sf(45), sf(8), if is_dragging { 1.6 } else { 1.0 }, if is_dragging { theme.accent } else { theme.border }, if is_dragging { 220 } else { 190 });
                            draw_text_ellipsis(hdc, assets.font_ui_bold, &bm.title, RECT { left: il + s(10), top: y + s(5), right: row.right - s(4), bottom: y + s(24) }, theme.text_primary);
                            draw_text_ellipsis(hdc, assets.font_badge, &bm.url, RECT { left: il + s(10), top: y + s(24), right: row.right - s(4), bottom: y + s(40) }, theme.text_muted);
                            if let Some(clipped) = clip_rect(row, body_rc) {
                                bm_slots.push(PanelBmSlot {
                                    rect: clipped,
                                    item: PanelBmDragItem::Bookmark(i),
                                    parent_folder: folder.clone(),
                                });
                            }
                            push_hit(&mut hits, row, PanelAction::OpenUrl(bm.url.clone()));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: right - s(42), top: y + s(11), right: right - s(6), bottom: y + s(35) }, tr(lang, "delete"), false, PanelAction::RemoveBookmark(i));
                            y += s(52);
                        }
                        y += s(4);
                    }
                }
                if let Some((lx, rx, ly)) = bm_drag_visual.and_then(|v| v.drop_line) {
                    let h = sf(3).max(2.0);
                    let w = (rx - lx).max(s(20)) as f32;
                    canvas.fill_linear_gradient_round_rect(
                        lx as f32,
                        ly as f32 - h * 0.5,
                        w,
                        h,
                        h * 0.5,
                        theme.accent,
                        255,
                        theme.accent_secondary,
                        255,
                        false,
                    );
                }
            }
        }
        PanelTab::History => {
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(30) }, tr(lang, "clear_all"), false, PanelAction::ClearHistory);
            y += s(38);
            if history.items.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for (i, h) in history.items.iter().take(60).enumerate() {
                    let row = RECT { left, top: y, right: right - s(46), bottom: y + s(46) };
                    let r_hov = hover_idx == Some(hits.len());
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(46), sf(9), if r_hov { theme.card_hover_bg } else { theme.card_bg }, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(45), sf(9), 1.0, theme.border, 200);
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &h.title, RECT { left: left + s(10), top: y + s(5), right: row.right - s(4), bottom: y + s(24) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &h.url, RECT { left: left + s(10), top: y + s(24), right: row.right - s(4), bottom: y + s(40) }, theme.text_muted);
                    push_hit(&mut hits, row, PanelAction::OpenUrl(h.url.clone()));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: right - s(42), top: y + s(11), right: right - s(6), bottom: y + s(35) }, tr(lang, "delete"), false, PanelAction::RemoveHistory(i));
                    y += s(52);
                }
            }
        }
        PanelTab::Downloads => {
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(30) }, tr(lang, "clear_all"), false, PanelAction::ClearDownloads);
            y += s(38);
            if downloads.items.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for d in downloads.items.iter().take(40) {
                    let is_exec = crate::downloads::is_executable_download(if d.path.is_empty() { &d.filename } else { &d.path });
                    let has_segs = !d.segments.is_empty();
                    let expanded = has_segs && d.show_details;
                    let max_rows = d.segments.len().min(16);
                    let extra_h = if expanded { s(18) + (max_rows as i32) * s(18) + s(6) } else { 0 };
                    let card_h = s(78) + extra_h;
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, card_h as f32, sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, (card_h - 1) as f32, sf(9), 1.0, if is_exec && d.state == DownloadState::Completed { Rgb::new(0xF5, 0x9E, 0x0B) } else { theme.border }, 210);
                    let title_right = if is_exec { right - s(48) } else { right - s(10) };
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &d.filename, RECT { left: left + s(10), top: y + s(6), right: title_right, bottom: y + s(24) }, theme.text_primary);
                    if is_exec {
                        let warn_rc = RECT { left: right - s(44), top: y + s(7), right: right - s(10), bottom: y + s(23) };
                        canvas.fill_round_rect(warn_rc.left as f32, warn_rc.top as f32, (warn_rc.right - warn_rc.left) as f32, (warn_rc.bottom - warn_rc.top) as f32, sf(5), Rgb::new(0xF5, 0x9E, 0x0B), 48);
                        draw_text_centered(hdc, assets.font_badge, "!", warn_rc, Rgb::new(0xF5, 0x9E, 0x0B));
                    }
                    draw_text_ellipsis(hdc, assets.font_badge, &d.status_label(), RECT { left: left + s(10), top: y + s(24), right: right - s(10), bottom: y + s(40) }, theme.text_muted);

                    let bar_w = (body_w - s(20)) as f32;
                    let bar_y = (y + s(43)) as f32;
                    canvas.fill_round_rect((left + s(10)) as f32, bar_y, bar_w, sf(5), sf(2.5 as i32).max(2.0), theme.border, 255);
                    let frac = d.progress_fraction();
                    match d.state {
                        DownloadState::Paused if frac > 0.0 => {
                            canvas.fill_round_rect((left + s(10)) as f32, bar_y, (bar_w * frac).max(sf(4)), sf(5), 2.5, Rgb::new(0xF5, 0x9E, 0x0B), 240);
                        }
                        DownloadState::Interrupted | DownloadState::Canceled => {
                            let w = if frac > 0.0 { (bar_w * frac).max(sf(6)) } else { bar_w };
                            canvas.fill_round_rect((left + s(10)) as f32, bar_y, w, sf(5), 2.5, Rgb::new(0xF4, 0x3F, 0x5E), if frac > 0.0 { 200 } else { 70 });
                        }
                        _ if has_segs && d.total_bytes > 0 => {
                            let tot_f = d.total_bytes as f32;
                            for &(st, _en, dl) in &d.segments {
                                let seg_x = (left + s(10)) as f32 + bar_w * (st as f32 / tot_f);
                                let seg_w = bar_w * (dl as f32 / tot_f);
                                if seg_w >= 1.0 {
                                    canvas.fill_round_rect(seg_x, bar_y, seg_w, sf(5), 1.5, theme.accent, 255);
                                }
                            }
                        }
                        _ if frac > 0.0 => {
                            canvas.fill_linear_gradient_round_rect((left + s(10)) as f32, bar_y, bar_w * frac, sf(5), 2.5, theme.accent, 255, theme.accent_secondary, 255, false);
                        }
                        _ => {}
                    }

                    let by = y + s(52);
                    let bh = s(22);
                    let del_left = right - s(52);
                    match d.state {
                        DownloadState::InProgress => {
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(80), bottom: by + bh }, tr(lang, "pause"), false, PanelAction::PauseDownload(d.id));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(86), top: by, right: left + s(156), bottom: by + bh }, tr(lang, "cancel"), false, PanelAction::CancelDownload(d.id));
                            if has_segs {
                                draw_pill(canvas, hdc, &mut hits, RECT { left: right - s(66), top: by, right: right - s(8), bottom: by + bh }, if expanded { "Hide" } else { "Details" }, expanded, PanelAction::ToggleDownloadDetails(d.id));
                            }
                        }
                        DownloadState::Paused => {
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(80), bottom: by + bh }, tr(lang, "resume"), true, PanelAction::ResumeDownload(d.id));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(86), top: by, right: left + s(156), bottom: by + bh }, tr(lang, "cancel"), false, PanelAction::CancelDownload(d.id));
                            if has_segs {
                                draw_pill(canvas, hdc, &mut hits, RECT { left: right - s(66), top: by, right: right - s(8), bottom: by + bh }, if expanded { "Hide" } else { "Details" }, expanded, PanelAction::ToggleDownloadDetails(d.id));
                            }
                        }
                        DownloadState::Completed => {
                            let max_two = (del_left - s(6) - (left + s(10)) - s(6)).max(s(80));
                            let b1 = (max_two / 2).min(s(76));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(10) + b1, bottom: by + bh }, tr(lang, "open"), true, PanelAction::OpenDownload(d.path.clone()));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(16) + b1, top: by, right: left + s(16) + b1 * 2, bottom: by + bh }, tr(lang, "folder"), false, PanelAction::OpenDownloadFolder(d.path.clone()));
                            draw_pill(canvas, hdc, &mut hits, RECT { left: del_left, top: by, right: right - s(8), bottom: by + bh }, tr(lang, "delete"), false, PanelAction::RemoveDownload(d.id));
                        }
                        DownloadState::Interrupted | DownloadState::Canceled => {
                            if !d.url.is_empty() {
                                draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(92), bottom: by + bh }, tr(lang, "retry"), true, PanelAction::RetryDownload(d.id));
                            }
                            draw_pill(canvas, hdc, &mut hits, RECT { left: del_left, top: by, right: right - s(8), bottom: by + bh }, tr(lang, "delete"), false, PanelAction::RemoveDownload(d.id));
                        }
                    }

                    if expanded {
                        let mut sy = y + s(80);
                        draw_text_ellipsis(
                            hdc,
                            assets.font_badge,
                            &format!("Parallel segments ({})", d.segments.len()),
                            RECT { left: left + s(10), top: sy, right: right - s(10), bottom: sy + s(14) },
                            theme.text_muted,
                        );
                        sy += s(16);
                        let seg_bar_left = left + s(38);
                        let seg_bar_right = right - s(54);
                        let seg_bar_w = (seg_bar_right - seg_bar_left).max(s(40)) as f32;
                        for (idx, &(st, en, dl)) in d.segments.iter().take(max_rows).enumerate() {
                            let len = en.saturating_sub(st).saturating_add(1).max(1);
                            let pct = ((dl.min(len) as f32 / len as f32) * 100.0).clamp(0.0, 100.0);
                            draw_text_ellipsis(
                                hdc,
                                assets.font_badge,
                                &format!("#{}", idx + 1),
                                RECT { left: left + s(10), top: sy, right: seg_bar_left - s(4), bottom: sy + s(15) },
                                theme.text_muted,
                            );
                            let sb_y = (sy + s(5)) as f32;
                            canvas.fill_round_rect(seg_bar_left as f32, sb_y, seg_bar_w, sf(5), 2.0, theme.border, 255);
                            let fill_w = seg_bar_w * (pct / 100.0);
                            if fill_w >= 1.0 {
                                let col = if dl >= len {
                                    Rgb::new(0x10, 0xB9, 0x81)
                                } else if d.state == DownloadState::Paused {
                                    Rgb::new(0xF5, 0x9E, 0x0B)
                                } else {
                                    theme.accent
                                };
                                canvas.fill_round_rect(seg_bar_left as f32, sb_y, fill_w, sf(5), 2.0, col, 255);
                            }
                            draw_text_ellipsis(
                                hdc,
                                assets.font_badge,
                                &format!("{:.0}%", pct),
                                RECT { left: seg_bar_right + s(6), top: sy, right: right - s(8), bottom: sy + s(15) },
                                theme.text_primary,
                            );
                            sy += s(18);
                        }
                    }

                    y += card_h + s(8);
                }
            }
        }
        PanelTab::Passwords => {
            let half = (body_w - s(8)) / 2;
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right: left + half, bottom: y + s(32) }, tr(lang, "add_new"), true, PanelAction::AddPassword);
            draw_pill(canvas, hdc, &mut hits, RECT { left: left + half + s(8), top: y, right, bottom: y + s(32) }, tr(lang, "import_csv"), false, PanelAction::ImportPasswordsCsv);
            y += s(40);
            if passwords.entries.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for (i, entry) in passwords.entries.iter().take(60).enumerate() {
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(78), sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(77), sf(9), 1.0, theme.border, 210);
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &entry.name, RECT { left: left + s(10), top: y + s(6), right: right - s(10), bottom: y + s(25) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &entry.username, RECT { left: left + s(10), top: y + s(25), right: right - s(10), bottom: y + s(42) }, theme.text_muted);
                    let by = y + s(48);
                    let bw = (body_w - s(32)) / 4;
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(8), top: by, right: left + s(8) + bw, bottom: by + s(24) }, tr(lang, "autofill"), true, PanelAction::AutofillPassword(i));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(12) + bw, top: by, right: left + s(12) + bw * 2, bottom: by + s(24) }, "User", false, PanelAction::CopyPasswordUser(i));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(16) + bw * 2, top: by, right: left + s(16) + bw * 3, bottom: by + s(24) }, tr(lang, "copy"), false, PanelAction::CopyPasswordPass(i));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(20) + bw * 3, top: by, right: right - s(8), bottom: by + s(24) }, tr(lang, "delete"), false, PanelAction::RemovePassword(i));
                    y += s(86);
                }
            }
        }
        PanelTab::Translate => {
            section_label(hdc, "TARGET LANGUAGE", y);
            y += s(22);
            let cols = 2i32;
            let gap = s(6);
            let cell_w = (body_w - gap) / cols;
            let rows = (TRANSLATE_LANGS.len() as i32 + cols - 1) / cols;
            for (i, (code, label)) in TRANSLATE_LANGS.iter().enumerate() {
                let r = (i as i32) / cols;
                let c = (i as i32) % cols;
                let bx = left + c * (cell_w + gap);
                let by = y + r * s(32);
                draw_pill(
                    canvas,
                    hdc,
                    &mut hits,
                    RECT { left: bx, top: by, right: bx + cell_w, bottom: by + s(26) },
                    label,
                    config.translate_target.eq_ignore_ascii_case(code),
                    PanelAction::SetTranslateTarget((*code).to_string()),
                );
            }
            y += rows * s(32) + s(8);
            let lbl = if translate_busy { "Translating..." } else { tr(lang, "translate_page") };
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(34) }, lbl, true, PanelAction::TranslatePage);
            y += s(40);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "restore_original"), false, PanelAction::RestoreOriginalPage);
            y += s(38);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "quick_translate"), false, PanelAction::QuickTranslateSelection);
            y += s(42);
            if !translate_output.is_empty() {
                canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(136), sf(9), theme.card_bg, 255);
                canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(135), sf(9), 1.0, theme.border, 220);
                draw_text_wrapped(
                    hdc,
                    assets.font_ui_sm,
                    translate_output,
                    RECT { left: left + s(10), top: y + s(10), right: right - s(10), bottom: y + s(98) },
                    theme.text_primary,
                );
                draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: y + s(104), right: left + s(92), bottom: y + s(128) }, tr(lang, "copy"), false, PanelAction::CopyTranslateOutput);
                y += s(146);
            }
        }
        PanelTab::Media => {
            canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(56), sf(9), theme.card_bg, 255);
            canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(55), sf(9), 1.0, theme.border, 220);
            draw_text_wrapped(hdc, assets.font_ui_sm, media_status, RECT { left: left + s(12), top: y + s(10), right: right - s(12), bottom: y + s(48) }, theme.text_primary);
            y += s(66);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(34) }, tr(lang, "play_pause"), true, PanelAction::MediaPlayPause);
            y += s(40);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "mute_toggle"), false, PanelAction::MediaMute);
            y += s(38);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "pip_toggle"), false, PanelAction::MediaPiP);
            y += s(46);
            section_label(hdc, "PLAYBACK SPEED", y);
            y += s(22);
            let speeds = ["0.5", "1.0", "1.25", "1.5", "2.0"];
            let gap = s(5);
            let sw = (body_w - gap * (speeds.len() as i32 - 1)) / speeds.len() as i32;
            for (i, sp) in speeds.iter().enumerate() {
                let bx = left + i as i32 * (sw + gap);
                draw_pill(canvas, hdc, &mut hits, RECT { left: bx, top: y, right: bx + sw, bottom: y + s(28) }, &format!("{sp}x"), false, PanelAction::MediaSpeed((*sp).to_string()));
            }
            y += s(44);
            section_label(hdc, &tr(lang, "media_detected_title").to_ascii_uppercase(), y);
            y += s(20);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(30) }, tr(lang, "media_scan_btn"), false, PanelAction::ScanPageMedia);
            y += s(38);
            if detected_media.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "media_none_detected"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for (i, item) in detected_media.iter().enumerate() {
                    let ch = s(74);
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, ch as f32, sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, ch as f32 - 1.0, sf(9), 1.0, theme.border, 210);
                    let badge_rc = RECT { left: left + s(10), top: y + s(9), right: left + s(58), bottom: y + s(26) };
                    canvas.fill_round_rect(badge_rc.left as f32, badge_rc.top as f32, (badge_rc.right - badge_rc.left) as f32, (badge_rc.bottom - badge_rc.top) as f32, sf(5), theme.accent, 42);
                    draw_text_centered(hdc, assets.font_badge, &item.kind, badge_rc, theme.accent);
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &item.filename, RECT { left: left + s(64), top: y + s(7), right: right - s(10), bottom: y + s(27) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &item.url, RECT { left: left + s(10), top: y + s(28), right: right - s(10), bottom: y + s(43) }, theme.text_muted);
                    let b_half = (body_w - s(26)) / 2;
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: y + s(45), right: left + s(10) + b_half, bottom: y + s(67) }, tr(lang, "media_download_btn"), true, PanelAction::DownloadMedia(i));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(16) + b_half, top: y + s(45), right: right - s(10), bottom: y + s(67) }, tr(lang, "media_copy_url"), false, PanelAction::CopyMediaUrl(i));
                    y += ch + s(8);
                }
            }
            let active_media: Vec<_> = downloads
                .items
                .iter()
                .filter(|d| d.id >= 1_000_000 && matches!(d.state, DownloadState::InProgress | DownloadState::Paused))
                .collect();
            if !active_media.is_empty() {
                y += s(8);
                section_label(hdc, &tr(lang, "downloads").to_ascii_uppercase(), y);
                y += s(20);
                for d in active_media {
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(74), sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(73), sf(9), 1.0, theme.border, 210);
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &d.filename, RECT { left: left + s(10), top: y + s(6), right: right - s(10), bottom: y + s(24) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &d.status_label(), RECT { left: left + s(10), top: y + s(24), right: right - s(10), bottom: y + s(40) }, theme.text_muted);
                    let bar_w = (body_w - s(20)) as f32;
                    let bar_y = (y + s(42)) as f32;
                    canvas.fill_round_rect((left + s(10)) as f32, bar_y, bar_w, sf(5), 2.5, theme.border, 255);
                    let frac = d.progress_fraction();
                    if frac > 0.0 {
                        canvas.fill_linear_gradient_round_rect((left + s(10)) as f32, bar_y, bar_w * frac, sf(5), 2.5, theme.accent, 255, theme.accent_secondary, 255, false);
                    }
                    let by = y + s(50);
                    let bh = s(20);
                    if d.state == DownloadState::InProgress {
                        draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(88), bottom: by + bh }, tr(lang, "pause"), false, PanelAction::PauseDownload(d.id));
                    } else {
                        draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: by, right: left + s(88), bottom: by + bh }, tr(lang, "resume"), true, PanelAction::ResumeDownload(d.id));
                    }
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(94), top: by, right: left + s(172), bottom: by + bh }, tr(lang, "cancel"), false, PanelAction::CancelDownload(d.id));
                    y += s(82);
                }
            }
        }
        PanelTab::Notes => {
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "add_new"), true, PanelAction::AddNote);
            y += s(40);
            if notes.items.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for (i, note) in notes.items.iter().enumerate() {
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(76), sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(75), sf(9), 1.0, theme.border, 210);
                    draw_text_wrapped(hdc, assets.font_ui_sm, &note.text, RECT { left: left + s(10), top: y + s(8), right: right - s(10), bottom: y + s(44) }, theme.text_primary);
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: y + s(48), right: left + s(80), bottom: y + s(70) }, tr(lang, "copy"), false, PanelAction::CopyNote(i));
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(86), top: y + s(48), right: left + s(150), bottom: y + s(70) }, tr(lang, "delete"), false, PanelAction::RemoveNote(i));
                    y += s(84);
                }
            }
        }
        PanelTab::Extensions => {
            let lbl1 = if ext_busy { tr(lang, "installing") } else { tr(lang, "install_store") };
            let half = (body_w - s(8)) / 2;
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right: left + half, bottom: y + s(32) }, lbl1, true, PanelAction::InstallExtensionStore);
            draw_pill(canvas, hdc, &mut hits, RECT { left: left + half + s(8), top: y, right, bottom: y + s(32) }, tr(lang, "install_crx"), false, PanelAction::InstallExtensionCrx);
            y += s(40);
            if extensions.items.is_empty() {
                draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "empty"), RECT { left, top: y, right, bottom: y + s(24) }, theme.text_muted);
                y += s(28);
            } else {
                for (i, ext) in extensions.items.iter().enumerate() {
                    canvas.fill_round_rect(left as f32, y as f32, body_w as f32, sf(70), sf(9), theme.card_bg, 255);
                    canvas.stroke_round_rect(left as f32 + 0.5, y as f32 + 0.5, body_w as f32 - 1.0, sf(69), sf(9), 1.0, theme.border, 210);
                    draw_text_ellipsis(hdc, assets.font_ui_bold, &ext.name, RECT { left: left + s(10), top: y + s(6), right: right - s(10), bottom: y + s(24) }, theme.text_primary);
                    draw_text_ellipsis(hdc, assets.font_badge, &format!("v{}  •  {}", ext.version, ext.id), RECT { left: left + s(10), top: y + s(24), right: right - s(10), bottom: y + s(39) }, theme.text_muted);
                    let tog = if ext.enabled { tr(lang, "enable") } else { tr(lang, "disable") };
                    draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(10), top: y + s(43), right: left + s(82), bottom: y + s(64) }, tog, ext.enabled, PanelAction::ToggleExtension(i));
                    if ext.builtin {
                        let b_rc = RECT { left: left + s(88), top: y + s(43), right: left + s(150), bottom: y + s(64) };
                        canvas.fill_round_rect(b_rc.left as f32, b_rc.top as f32, (b_rc.right - b_rc.left) as f32, (b_rc.bottom - b_rc.top) as f32, sf(6), theme.tab_hover_bg, 180);
                        draw_text_centered(hdc, assets.font_badge, "Built-in", b_rc, theme.text_muted);
                    } else {
                        draw_pill(canvas, hdc, &mut hits, RECT { left: left + s(88), top: y + s(43), right: left + s(166), bottom: y + s(64) }, tr(lang, "remove"), false, PanelAction::RemoveExtension(i));
                    }
                    y += s(78);
                }
            }
        }
        PanelTab::Settings => {
            section_label(hdc, "PRIVACY & SHIELD", y);
            y += s(20);
            let draw_toggle = |canvas: &Canvas, hdc: HDC, hits: &mut Vec<PanelHit>, yy: i32, label: &str, on: bool, action: PanelAction| {
                let row = RECT { left, top: yy, right, bottom: yy + s(32) };
                let hovered = hover_idx == Some(hits.len());
                canvas.fill_round_rect(left as f32, yy as f32, body_w as f32, sf(32), sf(8), if hovered { theme.card_hover_bg } else { theme.card_bg }, 255);
                canvas.stroke_round_rect(left as f32 + 0.5, yy as f32 + 0.5, body_w as f32 - 1.0, sf(31), sf(8), 1.0, theme.border, 190);
                draw_text_ellipsis(hdc, assets.font_ui_sm, label, RECT { left: left + s(10), top: yy, right: right - s(56), bottom: yy + s(32) }, theme.text_primary);
                let pill_col = if on { theme.accent } else { theme.border };
                canvas.fill_round_rect((right - s(46)) as f32, (yy + s(8)) as f32, sf(36), sf(16), sf(8), pill_col, 255);
                let knob_x = if on { right - s(18) } else { right - s(38) };
                canvas.fill_circle(knob_x as f32, (yy + s(16)) as f32, sf(6), Rgb::new(0xFF, 0xFF, 0xFF), 255);
                push_hit(hits, row, action);
            };

            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "adblock"), config.adblock_enabled, PanelAction::ToggleAdBlock);
            y += s(36);
            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "cosmetic_adblock"), config.cosmetic_adblock, PanelAction::ToggleCosmeticAdBlock);
            y += s(36);
            draw_text_ellipsis(hdc, assets.font_badge, &format!("{rule_count} active filter rules loaded"), RECT { left: left + s(4), top: y, right, bottom: y + s(18) }, theme.text_muted);
            y += s(26);

            section_label(hdc, "INTERFACE", y);
            y += s(20);
            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "vertical_tabs"), config.vertical_tabs, PanelAction::ToggleVerticalTabs);
            y += s(36);
            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "bookmarks_bar"), config.show_bookmarks_bar, PanelAction::ToggleBookmarksBar);
            y += s(36);
            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "restore_session"), config.restore_session, PanelAction::ToggleRestoreSession);
            y += s(36);
            draw_toggle(canvas, hdc, &mut hits, y, tr(lang, "extensions_enabled"), config.extensions_enabled, PanelAction::ToggleExtensionsEnabled);
            y += s(44);

            // Language (6x2 pill grid — 12 languages)
            section_label(hdc, "LANGUAGE", y);
            y += s(20);
            let lg = s(4);
            let l_cols = 6i32;
            let lw = (body_w - lg * (l_cols - 1)) / l_cols;
            for (i, &l) in ALL_LANGS.iter().enumerate() {
                let r = (i as i32) / l_cols;
                let c = (i as i32) % l_cols;
                let bx = left + c * (lw + lg);
                let by = y + r * (s(26) + lg);
                draw_pill(canvas, hdc, &mut hits, RECT { left: bx, top: by, right: bx + lw, bottom: by + s(26) }, l.label(), l == lang, PanelAction::SetLanguage(l.code().to_string()));
            }
            let l_rows = (ALL_LANGS.len() as i32 + l_cols - 1) / l_cols;
            y += l_rows * (s(26) + lg) + s(8);

            // Search Engine (2x2 grid — full names, zero truncation!)
            section_label(hdc, "SEARCH ENGINE", y);
            y += s(20);
            let sg = s(6);
            let sw = (body_w - sg) / 2;
            for (i, se) in SEARCH_ENGINES.iter().enumerate() {
                let r = (i as i32) / 2;
                let c = (i as i32) % 2;
                let bx = left + c * (sw + sg);
                let by = y + r * s(32);
                draw_pill(canvas, hdc, &mut hits, RECT { left: bx, top: by, right: bx + sw, bottom: by + s(26) }, se.label, config.search_engine == se.value, PanelAction::SetSearchEngine(se.value.to_string()));
            }
            let se_rows = (SEARCH_ENGINES.len() as i32 + 1) / 2;
            y += se_rows * s(32) + s(8);

            // Encrypted DNS (2-column grid — full names!)
            section_label(hdc, "ENCRYPTED DNS (DoH)", y);
            y += s(20);
            let dg = s(6);
            let dw = (body_w - dg) / 2;
            for (i, doh) in DOH_PROVIDERS.iter().enumerate() {
                let r = (i as i32) / 2;
                let c = (i as i32) % 2;
                let bx = left + c * (dw + dg);
                let by = y + r * s(32);
                draw_pill(canvas, hdc, &mut hits, RECT { left: bx, top: by, right: bx + dw, bottom: by + s(26) }, doh.label, config.doh_provider.eq_ignore_ascii_case(doh.id), PanelAction::SetDoh(doh.id.to_string()));
            }
            let doh_rows = ((DOH_PROVIDERS.len() as i32) + 1) / 2;
            y += doh_rows * s(32) + s(8);

            // Ember private timer
            section_label(hdc, "EMBER PRIVATE TIMER", y);
            y += s(20);
            let eg = s(5);
            let en = EMBER_TIMEOUT_OPTIONS.len().max(1) as i32;
            let ew = (body_w - eg * (en - 1)) / en;
            for (i, &mins) in EMBER_TIMEOUT_OPTIONS.iter().enumerate() {
                let bx = left + i as i32 * (ew + eg);
                let lbl = if mins == 0 { "Off".to_string() } else { format!("{mins}m") };
                draw_pill(canvas, hdc, &mut hits, RECT { left: bx, top: y, right: bx + ew, bottom: y + s(26) }, &lbl, config.ember_timeout_mins == mins, PanelAction::SetEmberTimeout(mins));
            }
            y += s(38);

            // 12-Theme swatch grid (3 color dots per theme!)
            section_label(hdc, "THEMES (12)", y);
            y += s(22);
            let tg = s(6);
            let tw = (body_w - tg) / 2;
            for (i, th) in THEMES.iter().enumerate() {
                let r = (i as i32) / 2;
                let c = (i as i32) % 2;
                let bx = left + c * (tw + tg);
                let by = y + r * s(36);
                let rc = RECT { left: bx, top: by, right: bx + tw, bottom: by + s(30) };
                let active = th.id == theme.id;
                let hovered = hover_idx == Some(hits.len());
                canvas.fill_round_rect(bx as f32, by as f32, tw as f32, sf(30), sf(8), th.card_bg, 255);
                if active {
                    canvas.stroke_gradient_round_rect(bx as f32 + 0.5, by as f32 + 0.5, tw as f32 - 1.0, sf(29), sf(8), 1.8, theme.accent, theme.accent_secondary, 255);
                } else {
                    canvas.stroke_round_rect(bx as f32 + 0.5, by as f32 + 0.5, tw as f32 - 1.0, sf(29), sf(8), 1.0, if hovered { theme.accent } else { theme.border }, 255);
                }
                // 3-dot palette preview
                canvas.fill_circle(bx as f32 + sf(11), by as f32 + sf(15), sf(4), th.accent, 255);
                canvas.fill_circle(bx as f32 + sf(19), by as f32 + sf(15), sf(3.5 as i32).max(3.0), th.accent_secondary, 235);
                draw_text_ellipsis(hdc, assets.font_badge, th.name, RECT { left: bx + s(27), top: by, right: bx + tw - s(5), bottom: by + s(30) }, th.text_primary);
                push_hit(&mut hits, rc, PanelAction::SetTheme(th.id.to_string()));
            }
            y += ((THEMES.len() as i32 + 1) / 2) * s(36) + s(12);

            draw_text_wrapped(hdc, assets.font_badge, tr(lang, "restart_hint"), RECT { left: left + s(2), top: y, right, bottom: y + s(34) }, theme.text_muted);
            y += s(38);
            draw_pill(canvas, hdc, &mut hits, RECT { left, top: y, right, bottom: y + s(32) }, tr(lang, "data_folder"), false, PanelAction::OpenDataFolder);
            y += s(42);
        }
    }

    unsafe { let _ = RestoreDC(hdc, saved_dc); }

    let total_content_h = (y + scroll_y) - body_top + s(14);
    let visible_h = body_rc.bottom - body_rc.top;
    let max_scroll = (total_content_h - visible_h).max(0);

    // Draw visible scrollbar track + thumb when overflowing
    if max_scroll > 0 {
        draw_scrollbar(
            canvas,
            panel_rect.right - s(8),
            body_rc.top + s(4),
            visible_h - s(8),
            scroll_y,
            max_scroll,
            dpi,
            theme,
        );
    }

    (hits, max_scroll, bm_slots)
}
