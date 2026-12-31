use crate::config::{is_internal_url, is_newtab_url, AppConfig};
use crate::data::{BookmarkBarEntry, BookmarkStore};
use crate::extensions::ExtensionStore;
use crate::gfx::{draw_text_centered, draw_text_ellipsis, Canvas, GdiImage, GfxAssets};
use crate::i18n::{tr, Lang};
use crate::tab::{now_epoch, TabManager};
use crate::theme::{Rgb, Theme};
use crate::wallpaper::paint_wallpaper;
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC, IntersectClipRect, RestoreDC, SaveDC, HDC, HFONT};
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    None,
    CaptionDrag,
    Tab(usize),
    TabClose(usize),
    TabMute(usize),
    GroupHeader(u32),
    NewTab,
    NewPrivateTab,
    WinMin,
    WinMax,
    WinClose,
    Back,
    Forward,
    Reload,
    Home,
    VerticalToggle,
    VerticalCollapseToggle,
    Omnibox,
    ZoomPill,
    AddToTaskbar,
    OpenInMainBrowser,
    QuickTranslateBtn,
    CopyUrlBtn,
    BookmarkStar,
    AdBlock,
    PinnedExtension(usize),
    ExtensionsBtn,
    VpnBtn,
    ProfileBtn,
    HistoryBtn,
    DownloadsBtn,
    MediaBtn,
    MemoryPill,
    Menu,
    BookmarkItem(usize),
    BookmarkFolder(usize),
    BookmarkOverflow,
    StartSearch,
    StartSearchSubmit,
    EmberBottomBtn,
    WallpaperBottomBtn,
    StartBookmark(usize),
    SidePanelArea,
}

#[derive(Debug, Clone, Copy)]
pub struct TabRect {
    pub tab_index: usize,
    pub bounds: RECT,
    pub close: RECT,
    pub mute: Option<RECT>,
    pub is_pinned_tile: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GroupRect {
    pub group_id: u32,
    pub bounds: RECT,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TabDragVisual {
    pub dragging_tab: Option<usize>,
    pub dragging_group: Option<u32>,
    pub drop_bar: Option<RECT>,
    pub highlight_group: Option<u32>,
    pub dragging_bm_item: Option<usize>,
    pub dragging_bm_folder: Option<usize>,
    pub bm_drop_bar: Option<RECT>,
    pub bm_highlight_folder: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct BookmarkRect {
    pub index: usize,
    pub bounds: RECT,
}

#[derive(Debug, Clone)]
pub struct LayoutRects {
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub tab_layout: &'static str,
    pub vertical_tabs: bool,
    pub vtab_collapsed: bool,
    #[allow(dead_code)]
    pub compact: bool,
    pub header_bar: RECT,
    pub tab_strip: RECT,
    pub bookmarks_bar: RECT,
    pub vtab_sidebar: RECT,
    pub vtab_list_clip: RECT,
    pub vtab_collapse_btn: RECT,
    pub vtab_max_scroll: i32,
    pub bookmarks_icons_only: bool,
    pub webapp_mode: bool,
    pub side_panel: RECT,
    pub content: RECT,
    pub logo_icon: RECT,
    pub sep_left_x: i32,
    pub sep_right_x: i32,
    pub tabs: Vec<TabRect>,
    pub group_headers: Vec<GroupRect>,
    pub group_spans: Vec<(u32, RECT)>,
    pub bookmark_items: Vec<BookmarkRect>,
    pub bookmark_folders: Vec<(String, RECT)>,
    pub bookmark_overflow_btn: RECT,
    pub bookmark_overflow_entries: Vec<BookmarkBarEntry>,
    pub new_tab: RECT,
    pub new_private: RECT,
    pub win_min: RECT,
    pub win_max: RECT,
    pub win_close: RECT,
    pub back: RECT,
    pub forward: RECT,
    pub reload: RECT,
    pub home: RECT,
    pub vertical_toggle: RECT,
    pub omnibox: RECT,
    pub edit: RECT,
    pub zoom_pill: RECT,
    pub add_to_taskbar: RECT,
    pub quick_translate: RECT,
    pub copy_url_btn: RECT,
    pub bookmark_star: RECT,
    pub adblock: RECT,
    pub pinned_extensions: Vec<(usize, RECT)>,
    pub extensions_btn: RECT,
    pub vpn_btn: RECT,
    pub profile_btn: RECT,
    pub media_btn: RECT,
    pub history_btn: RECT,
    pub downloads_btn: RECT,
    pub memory_pill: RECT,
    pub menu: RECT,
    pub start_search: RECT,
    pub start_search_edit: RECT,
    pub start_search_btn: RECT,
    pub ember_bottom_btn: RECT,
    pub wallpaper_bottom_btn: RECT,
    pub start_bookmarks: Vec<BookmarkRect>,
}

#[inline]
pub fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

#[inline]
pub fn contains(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn rect_xywh(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

fn empty_rect() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

impl LayoutRects {
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        width: i32,
        height: i32,
        dpi: u32,
        edit_height: i32,
        font_badge: HFONT,
        tabs_mgr: &TabManager,
        bookmarks: &BookmarkStore,
        pinned_ext_indices: &[usize],
        config: &AppConfig,
        panel_open: bool,
        vtab_scroll: i32,
        vtab_hovered: bool,
        fullscreen: bool,
        webapp_mode: bool,
        dl_pill_mode: u8,
        vpn_show_traffic: bool,
    ) -> Self {
        let s = |v: i32| scale(v, dpi);
        if webapp_mode {
            let cap_w = s(38);
            let hh = if fullscreen { 0 } else { s(36) };
            let wc = rect_xywh(width - cap_w, 0, cap_w, hh);
            let wm = rect_xywh(width - cap_w * 2, 0, cap_w, hh);
            let wn = rect_xywh(width - cap_w * 3, 0, cap_w, hh);
            let bsz = s(26);
            let by = (hh - bsz) / 2;
            let open_main = rect_xywh(wn.left - s(38), by, bsz, bsz);
            let rel = rect_xywh(open_main.left - bsz - s(4), by, bsz, bsz);
            let bk = rect_xywh(rel.left - bsz - s(4), by, bsz, bsz);
            let li = rect_xywh(s(12), (hh - s(18)) / 2, s(18), s(18));
            return Self {
                width,
                height,
                dpi,
                tab_layout: "webapp",
                vertical_tabs: false,
                vtab_collapsed: false,
                compact: true,
                header_bar: rect_xywh(0, 0, width, hh),
                tab_strip: empty_rect(),
                bookmarks_bar: empty_rect(),
                vtab_sidebar: empty_rect(),
                vtab_list_clip: empty_rect(),
                vtab_collapse_btn: empty_rect(),
                vtab_max_scroll: 0,
                bookmarks_icons_only: false,
                webapp_mode: true,
                side_panel: empty_rect(),
                content: rect_xywh(0, hh, width, (height - hh).max(0)),
                logo_icon: li,
                sep_left_x: 0,
                sep_right_x: wn.left - s(6),
                tabs: Vec::new(),
                group_headers: Vec::new(),
                group_spans: Vec::new(),
                bookmark_items: Vec::new(),
                bookmark_folders: Vec::new(),
                bookmark_overflow_btn: empty_rect(),
                bookmark_overflow_entries: Vec::new(),
                new_tab: empty_rect(),
                new_private: empty_rect(),
                win_min: wn,
                win_max: wm,
                win_close: wc,
                back: bk,
                forward: empty_rect(),
                reload: rel,
                home: empty_rect(),
                vertical_toggle: empty_rect(),
                omnibox: empty_rect(),
                edit: empty_rect(),
                zoom_pill: empty_rect(),
                add_to_taskbar: open_main,
                quick_translate: empty_rect(),
                copy_url_btn: empty_rect(),
                bookmark_star: empty_rect(),
                adblock: empty_rect(),
                pinned_extensions: Vec::new(),
                extensions_btn: empty_rect(),
                vpn_btn: empty_rect(),
                profile_btn: empty_rect(),
                media_btn: empty_rect(),
                history_btn: empty_rect(),
                downloads_btn: empty_rect(),
                memory_pill: empty_rect(),
                menu: empty_rect(),
                start_search: empty_rect(),
                start_search_edit: empty_rect(),
                start_search_btn: empty_rect(),
                ember_bottom_btn: empty_rect(),
                wallpaper_bottom_btn: empty_rect(),
                start_bookmarks: Vec::new(),
            };
        }
        let tab_layout = config.effective_tab_layout();
        let vertical_tabs = tab_layout == "vertical";
        let horizontal_tabs = tab_layout == "horizontal";
        let vmode = config.effective_vertical_mode();
        let vtab_collapsed = vertical_tabs && (vmode == "icons" || (vmode == "hover" && !vtab_hovered));
        let compact = config.compact_layout;

        let header_h = if fullscreen { 0 } else if horizontal_tabs { if compact { s(38) } else { s(44) } } else if compact { s(42) } else { s(48) };
        let tabstrip_h = if fullscreen || vertical_tabs { 0 } else if horizontal_tabs { if compact { s(30) } else { s(36) } } else if compact { s(28) } else { s(34) };
        let bar_allowed = config.show_bookmarks_bar
            && (!config.bookmarks_bar_newtab_only || is_newtab_url(&tabs_mgr.active().url));
        let has_bm_bar = !fullscreen
            && bar_allowed
            && (!bookmarks.items.is_empty() || !config.empty_bookmark_folders.is_empty());
        let bm_h = if has_bm_bar { s(28) } else { 0 };
        let bookmarks_icons_only = config.bookmarks_bar_icons_only;
        let chrome_top = header_h + tabstrip_h + bm_h;

        let (header_bar, tab_strip) = if horizontal_tabs {
            (rect_xywh(0, tabstrip_h, width, header_h), rect_xywh(0, 0, width, tabstrip_h))
        } else {
            (rect_xywh(0, 0, width, header_h), rect_xywh(0, header_h, width, tabstrip_h))
        };
        let bookmarks_bar = rect_xywh(0, header_h + tabstrip_h, width, bm_h);

        let vtab_w = if !fullscreen && vertical_tabs {
            if vtab_collapsed { s(58) } else { s(236) }
        } else {
            0
        };
        let panel_w = if !fullscreen && panel_open { s(360).min((width - vtab_w - s(240)).max(s(260))) } else { 0 };

        let vtab_sidebar = rect_xywh(0, chrome_top, vtab_w, (height - chrome_top).max(0));
        let side_panel = rect_xywh(width - panel_w, chrome_top, panel_w, (height - chrome_top).max(0));
        let content = rect_xywh(vtab_w, chrome_top, (width - vtab_w - panel_w).max(0), (height - chrome_top).max(0));

        // --- Header Toolbar & Window Caption Controls ---
        let btn_sz = s(28);
        let btn_y = header_bar.top + (header_h - btn_sz) / 2;

        let logo_sz = s(22);
        let (logo_icon, vertical_toggle) = if horizontal_tabs {
            (
                rect_xywh(s(12), tab_strip.top + (tabstrip_h - logo_sz) / 2, logo_sz, logo_sz),
                rect_xywh(s(10), btn_y, s(30), btn_sz),
            )
        } else {
            let li = rect_xywh(s(12), header_bar.top + (header_h - logo_sz) / 2, logo_sz, logo_sz);
            let vt = rect_xywh(li.right + s(8), btn_y, s(30), btn_sz);
            (li, vt)
        };
        let sep_left_x = vertical_toggle.right + s(7);

        let tb = &config.toolbar_buttons;
        let mut lx = sep_left_x + s(7);
        let back = rect_xywh(lx, btn_y, btn_sz, btn_sz);
        lx = back.right + s(2);
        let forward = if tb.forward {
            let r = rect_xywh(lx, btn_y, btn_sz, btn_sz);
            lx = r.right + s(2);
            r
        } else {
            empty_rect()
        };
        let home = if tb.home {
            let r = rect_xywh(lx, btn_y, btn_sz, btn_sz);
            lx = r.right + s(2);
            r
        } else {
            empty_rect()
        };
        let adblock_w = s(50);
        let adblock = rect_xywh(lx + s(3), btn_y, adblock_w, btn_sz);
        let vpn_btn = if tb.vpn {
            let vpn_w = if vpn_show_traffic && width >= s(760) { s(142) } else { btn_sz };
            let r = rect_xywh(adblock.right + s(3), btn_y, vpn_w, btn_sz);
            r
        } else {
            empty_rect()
        };
        let left_cluster_right = if vpn_btn.right > vpn_btn.left { vpn_btn.right } else { adblock.right };

        let cap_w = s(38);
        let (win_close, win_max, win_min, sep_right_x, mut rx) = if horizontal_tabs {
            let wc = rect_xywh(width - cap_w, tab_strip.top, cap_w, tabstrip_h);
            let wm = rect_xywh(width - cap_w * 2, tab_strip.top, cap_w, tabstrip_h);
            let wn = rect_xywh(width - cap_w * 3, tab_strip.top, cap_w, tabstrip_h);
            (wc, wm, wn, 0, width - s(10))
        } else {
            let wc = rect_xywh(width - cap_w, header_bar.top, cap_w, header_h);
            let wm = rect_xywh(width - cap_w * 2, header_bar.top, cap_w, header_h);
            let wn = rect_xywh(width - cap_w * 3, header_bar.top, cap_w, header_h);
            let sr = wn.left - s(5);
            (wc, wm, wn, sr, sr - s(6))
        };

        let menu = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
        rx = menu.left - s(4);
        let memory_pill = if tb.memory {
            let mem_w = s(82);
            let r = rect_xywh(rx - mem_w, btn_y + s(1), mem_w, btn_sz - s(2));
            rx = r.left - s(4);
            r
        } else {
            empty_rect()
        };
        let downloads_btn = if tb.downloads {
            let dl_w = if width >= s(720) {
                match dl_pill_mode {
                    2 => s(108),
                    1 => s(68),
                    _ => btn_sz,
                }
            } else {
                btn_sz
            };
            let r = rect_xywh(rx - dl_w, btn_y, dl_w, btn_sz);
            rx = r.left - s(3);
            r
        } else {
            empty_rect()
        };
        let history_btn = if tb.history {
            let r = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
            rx = r.left - s(3);
            r
        } else {
            empty_rect()
        };
        let media_btn = if tb.media {
            let r = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
            rx = r.left - s(3);
            r
        } else {
            empty_rect()
        };
        let profile_btn = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
        rx = profile_btn.left - s(4);
        let mut pinned_extensions = Vec::new();
        let extensions_btn = if tb.extensions {
            let r = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
            rx = r.left - s(3);
            for &ext_idx in pinned_ext_indices.iter().take(6).rev() {
                let prc = rect_xywh(rx - btn_sz, btn_y, btn_sz, btn_sz);
                pinned_extensions.push((ext_idx, prc));
                rx = prc.left - s(3);
            }
            pinned_extensions.reverse();
            r
        } else {
            empty_rect()
        };
        let right_cluster_left = rx + s(3);

        // Centered Safari / Horizontal Address Capsule
        let pad_gap = s(14);
        let min_left = left_cluster_right + pad_gap;
        let max_right = (right_cluster_left - pad_gap).max(min_left + s(120));
        let avail_omni = (max_right - min_left).max(s(120));
        let omni_w = if horizontal_tabs { avail_omni.min(s(760)) } else { avail_omni.min(s(620)) };
        let ideal_left = (width - omni_w) / 2;
        let omni_x = ideal_left.clamp(min_left, (max_right - omni_w).max(min_left));
        let omni_h = if compact { s(28) } else { s(32) };
        let omni_y = header_bar.top + (header_h - omni_h) / 2;
        let omnibox = rect_xywh(omni_x, omni_y, omni_w, omni_h);

        let in_sz = s(22);
        let in_y = omnibox.top + (omni_h - in_sz) / 2;
        let mut ox_r = omnibox.right - s(5);
        let reload = if tb.reload {
            let r = rect_xywh(ox_r - in_sz, in_y, in_sz, in_sz);
            ox_r = r.left - s(2);
            r
        } else {
            empty_rect()
        };
        let bookmark_star = if tb.bookmark {
            let r = rect_xywh(ox_r - in_sz, in_y, in_sz, in_sz);
            ox_r = r.left - s(2);
            r
        } else {
            empty_rect()
        };
        let copy_url_btn = if tb.copy_url {
            let r = rect_xywh(ox_r - in_sz, in_y, in_sz, in_sz);
            ox_r = r.left - s(2);
            r
        } else {
            empty_rect()
        };
        let quick_translate = if tb.translate && omni_w >= s(260) {
            let r = rect_xywh(ox_r - in_sz, in_y, in_sz, in_sz);
            ox_r = r.left - s(2);
            r
        } else {
            empty_rect()
        };
        let active_tab_ref = tabs_mgr.active();
        let zoom_pill = if !is_internal_url(&active_tab_ref.url) && active_tab_ref.zoom_pct != 100 && omni_w >= s(220) {
            let zp_w = if active_tab_ref.zoom_pct >= 100 { s(44) } else { s(38) };
            let zp_h = s(20);
            let zp_y = omnibox.top + (omni_h - zp_h) / 2;
            let r = rect_xywh(ox_r - zp_w, zp_y, zp_w, zp_h);
            ox_r = r.left - s(4);
            r
        } else {
            empty_rect()
        };
        let add_to_taskbar = if !is_internal_url(&active_tab_ref.url) && omni_w >= s(240) {
            let r = rect_xywh(ox_r - in_sz, in_y, in_sz, in_sz);
            ox_r = r.left - s(2);
            r
        } else {
            empty_rect()
        };

        let edit_left = omnibox.left + s(28);
        let edit_right = ox_r - s(4);
        let eh = edit_height.clamp(s(16), omni_h - s(4));
        let edit = rect_xywh(edit_left, omnibox.top + (omni_h - eh) / 2, (edit_right - edit_left).max(s(36)), eh);

        // --- Tab Strip (Safari / Horizontal) OR Vertical Sidebar (Expanded / Collapsed Circles) ---
        let mut tabs = Vec::new();
        let mut group_headers = Vec::new();
        let mut group_spans = Vec::new();
        let mut vtab_list_clip = empty_rect();
        let mut vtab_collapse_btn = empty_rect();
        let mut vtab_max_scroll = 0;
        let new_tab;
        let new_private;

        if vertical_tabs && vtab_collapsed {
            let tile = s(36);
            let cx = (vtab_w - tile) / 2;
            let vy_top = chrome_top + s(8);
            vtab_collapse_btn = rect_xywh(cx, vy_top, tile, s(30));
            let list_top = vtab_collapse_btn.bottom + s(10);
            let circle_sz = s(38);
            let tx = (vtab_w - circle_sz) / 2;
            let tab_count = tabs_mgr.len() as i32;
            let btn_block_h = tile + s(6) + tile + s(12);
            let total_tabs_h = tab_count * (circle_sz + s(8));
            let avail_h = (height - list_top - s(6)).max(0);
            let fits_inline = total_tabs_h + btn_block_h <= avail_h;
            let list_h = if fits_inline { avail_h } else { (avail_h - btn_block_h).max(circle_sz) };
            vtab_list_clip = rect_xywh(0, list_top, vtab_w, list_h);
            let mut vy = list_top - vtab_scroll;
            for (i, _tab) in tabs_mgr.tabs().iter().enumerate() {
                let bounds = rect_xywh(tx, vy, circle_sz, circle_sz);
                let close = rect_xywh(tx - s(4), vy - s(4), s(17), s(17));
                tabs.push(TabRect { tab_index: i, bounds, close, mute: None, is_pinned_tile: true });
                vy += circle_sz + s(8);
            }
            if fits_inline {
                let by = (list_top + total_tabs_h + s(4)).min(height - btn_block_h);
                new_tab = rect_xywh(cx, by, tile, tile);
                new_private = rect_xywh(cx, by + tile + s(6), tile, tile);
                vtab_max_scroll = 0;
            } else {
                new_tab = rect_xywh(cx, height - tile * 2 - s(16), tile, tile);
                new_private = rect_xywh(cx, height - tile - s(10), tile, tile);
                vtab_max_scroll = (total_tabs_h + s(8) - list_h).max(0);
            }
        } else if vertical_tabs {
            let side_pad = s(10);
            let inner_w = (vtab_w - side_pad * 2).max(s(60));
            let col_sz = s(28);
            let btn_area = inner_w - col_sz - s(5);
            let half = (btn_area - s(5)) / 2;
            let vy_btn = chrome_top + s(10);
            new_tab = rect_xywh(side_pad, vy_btn, half, s(30));
            new_private = rect_xywh(new_tab.right + s(5), vy_btn, half, s(30));
            vtab_collapse_btn = rect_xywh(side_pad + inner_w - col_sz, vy_btn + s(1), col_sz, s(28));
            let list_top = new_tab.bottom + s(10);
            vtab_list_clip = rect_xywh(0, list_top, vtab_w, (height - list_top - s(6)).max(0));
            let mut vy = list_top - vtab_scroll;
            let list_right = side_pad + inner_w - s(4);

            let pinned_indices: Vec<usize> = tabs_mgr.tabs().iter().enumerate().filter(|(_, t)| t.is_pinned).map(|(i, _)| i).collect();
            if !pinned_indices.is_empty() {
                let pcols = 4;
                let pgap = s(5);
                let pw = (list_right - side_pad - pgap * (pcols - 1)) / pcols;
                let ph = s(32);
                for (slot, &tab_idx) in pinned_indices.iter().enumerate() {
                    let row = (slot as i32) / pcols;
                    let col = (slot as i32) % pcols;
                    tabs.push(TabRect { tab_index: tab_idx, bounds: rect_xywh(side_pad + col * (pw + pgap), vy + row * (ph + pgap), pw, ph), close: empty_rect(), mute: None, is_pinned_tile: true });
                }
                vy += (((pinned_indices.len() as i32) + pcols - 1) / pcols) * (ph + pgap) + s(6);
            }
            let mut seen_groups = Vec::new();
            for (i, tab) in tabs_mgr.tabs().iter().enumerate() {
                if tab.is_pinned { continue; }
                if let Some(gid) = tab.group_id {
                    if !seen_groups.contains(&gid) {
                        seen_groups.push(gid);
                        let count = tabs_mgr.tabs().iter().filter(|t| t.group_id == Some(gid)).count();
                        group_headers.push(GroupRect { group_id: gid, bounds: rect_xywh(side_pad, vy, list_right - side_pad, s(26)), count });
                        vy += s(30);
                    }
                    if tabs_mgr.group_by_id(gid).map(|g| g.collapsed).unwrap_or(false) { continue; }
                }
                let th = s(36);
                let bounds = rect_xywh(side_pad, vy, list_right - side_pad, th);
                let close = rect_xywh(bounds.right - s(26), bounds.top + (th - s(18)) / 2, s(18), s(18));
                let mute = if tab.is_playing_audio || tab.is_muted { Some(rect_xywh(close.left - s(20), close.top, s(18), s(18))) } else { None };
                tabs.push(TabRect { tab_index: i, bounds, close, mute, is_pinned_tile: false });
                vy += th + s(4);
            }
            vtab_max_scroll = ((vy + vtab_scroll) - list_top + s(8) - (vtab_list_clip.bottom - vtab_list_clip.top)).max(0);
        } else if horizontal_tabs {
            let tabs_left = logo_icon.right + s(10);
            let ts_btn = (tabstrip_h - s(10)).max(s(20));
            let ts_btn_y = tab_strip.top + (tabstrip_h - ts_btn) / 2;
            let tabs_right = (win_min.left - ts_btn * 2 - s(18)).max(tabs_left + s(60));
            let avail = tabs_right - tabs_left;
            let gap = s(4);
            let pin_w = s(36);
            let pinned_count = tabs_mgr.tabs().iter().filter(|t| t.is_pinned).count() as i32;
            let mut seen_groups_calc: Vec<u32> = Vec::new();
            let mut group_pills_w = 0i32;
            let mut group_pill_count = 0i32;
            let mut visible_unpinned = 0i32;
            let group_pill_width = |gid: u32| -> i32 {
                if let Some(grp) = tabs_mgr.group_by_id(gid) {
                    let count = tabs_mgr.tabs().iter().filter(|t| t.group_id == Some(gid)).count();
                    let lbl = if grp.collapsed {
                        format!("{} ({count})", grp.name)
                    } else {
                        grp.name.clone()
                    };
                    (lbl.chars().count() as i32 * s(6) + s(26)).clamp(s(46), s(132))
                } else {
                    s(52)
                }
            };
            for tab in tabs_mgr.tabs() {
                if tab.is_pinned { continue; }
                if let Some(gid) = tab.group_id {
                    if !seen_groups_calc.contains(&gid) {
                        seen_groups_calc.push(gid);
                        group_pills_w += group_pill_width(gid) + gap;
                        group_pill_count += 1;
                    }
                    if tabs_mgr.group_by_id(gid).map(|g| g.collapsed).unwrap_or(false) {
                        continue;
                    }
                }
                visible_unpinned += 1;
            }
            let _ = group_pill_count;
            let rem_avail = (avail - pinned_count * (pin_w + gap) - group_pills_w).max(s(60));
            let reg_w = if visible_unpinned > 0 {
                ((rem_avail - gap * (visible_unpinned - 1)) / visible_unpinned).clamp(s(76), s(228))
            } else {
                s(184)
            };
            let tab_margin_y = s(4);
            let tab_h = (tabstrip_h - tab_margin_y * 2).max(s(22));
            let mut cur_x = tabs_left;
            let mut seen_groups: Vec<u32> = Vec::new();
            let mut span_map: Vec<(u32, i32, i32)> = Vec::new();
            for (i, tab) in tabs_mgr.tabs().iter().enumerate() {
                if !tab.is_pinned {
                    if let Some(gid) = tab.group_id {
                        if !seen_groups.contains(&gid) {
                            seen_groups.push(gid);
                            let count = tabs_mgr.tabs().iter().filter(|t| t.group_id == Some(gid)).count();
                            let gw = group_pill_width(gid);
                            let gbounds = rect_xywh(cur_x, tab_strip.top + tab_margin_y + s(2), gw, (tab_h - s(4)).max(s(18)));
                            group_headers.push(GroupRect { group_id: gid, bounds: gbounds, count });
                            span_map.push((gid, gbounds.left, gbounds.right));
                            cur_x += gw + gap;
                        }
                        if tabs_mgr.group_by_id(gid).map(|g| g.collapsed).unwrap_or(false) {
                            continue;
                        }
                    }
                }
                let tw = if tab.is_pinned { pin_w } else { reg_w };
                let bounds = rect_xywh(cur_x, tab_strip.top + tab_margin_y, tw, tab_h);
                let close = if tab.is_pinned { empty_rect() } else { rect_xywh(bounds.right - s(24), bounds.top + (tab_h - s(17)) / 2, s(17), s(17)) };
                let mute = if !tab.is_pinned && (tab.is_playing_audio || tab.is_muted) { Some(rect_xywh(close.left - s(20), close.top, s(17), s(17))) } else { None };
                tabs.push(TabRect { tab_index: i, bounds, close, mute, is_pinned_tile: tab.is_pinned });
                if let Some(gid) = tab.group_id {
                    if let Some(entry) = span_map.iter_mut().find(|(g, _, _)| *g == gid) {
                        entry.2 = bounds.right;
                    }
                }
                cur_x += tw + gap;
            }
            for (gid, lx, rx) in span_map {
                group_spans.push((gid, RECT { left: lx, top: tab_strip.bottom - s(3), right: rx, bottom: tab_strip.bottom }));
            }
            new_tab = rect_xywh(cur_x + s(4), ts_btn_y, ts_btn, ts_btn);
            new_private = rect_xywh(new_tab.right + s(3), ts_btn_y, ts_btn, ts_btn);
        } else {
            let strip_pad_x = s(8);
            let ts_btn = (tabstrip_h - s(6)).max(s(20));
            let ts_btn_y = tab_strip.top + (tabstrip_h - ts_btn) / 2;
            new_private = rect_xywh(width - strip_pad_x - ts_btn, ts_btn_y, ts_btn, ts_btn);
            new_tab = rect_xywh(new_private.left - ts_btn - s(3), ts_btn_y, ts_btn, ts_btn);

            let tabs_left = strip_pad_x;
            let tabs_right = (new_tab.left - s(8)).max(tabs_left + s(60));
            let avail = tabs_right - tabs_left;
            let gap = s(4);
            let pin_w = s(36);
            let pinned_count = tabs_mgr.tabs().iter().filter(|t| t.is_pinned).count() as i32;
            let mut seen_groups_calc: Vec<u32> = Vec::new();
            let mut group_pills_w = 0i32;
            let mut visible_unpinned = 0i32;
            let group_pill_width = |gid: u32| -> i32 {
                if let Some(grp) = tabs_mgr.group_by_id(gid) {
                    let count = tabs_mgr.tabs().iter().filter(|t| t.group_id == Some(gid)).count();
                    let lbl = if grp.collapsed {
                        format!("{} ({count})", grp.name)
                    } else {
                        grp.name.clone()
                    };
                    (lbl.chars().count() as i32 * s(6) + s(26)).clamp(s(46), s(132))
                } else {
                    s(52)
                }
            };
            for tab in tabs_mgr.tabs() {
                if tab.is_pinned { continue; }
                if let Some(gid) = tab.group_id {
                    if !seen_groups_calc.contains(&gid) {
                        seen_groups_calc.push(gid);
                        group_pills_w += group_pill_width(gid) + gap;
                    }
                    if tabs_mgr.group_by_id(gid).map(|g| g.collapsed).unwrap_or(false) {
                        continue;
                    }
                }
                visible_unpinned += 1;
            }
            let rem_avail = (avail - pinned_count * (pin_w + gap) - group_pills_w).max(s(60));
            let reg_w = if visible_unpinned > 0 { ((rem_avail - gap * (visible_unpinned - 1)) / visible_unpinned).max(s(64)) } else { s(180) };
            let tab_margin_y = s(4);
            let tab_h = (tabstrip_h - tab_margin_y * 2).max(s(20));
            let mut cur_x = tabs_left;
            let mut seen_groups: Vec<u32> = Vec::new();
            let mut span_map: Vec<(u32, i32, i32)> = Vec::new();
            for (i, tab) in tabs_mgr.tabs().iter().enumerate() {
                if !tab.is_pinned {
                    if let Some(gid) = tab.group_id {
                        if !seen_groups.contains(&gid) {
                            seen_groups.push(gid);
                            let count = tabs_mgr.tabs().iter().filter(|t| t.group_id == Some(gid)).count();
                            let gw = group_pill_width(gid);
                            let gbounds = rect_xywh(cur_x, tab_strip.top + tab_margin_y + s(2), gw, (tab_h - s(4)).max(s(16)));
                            group_headers.push(GroupRect { group_id: gid, bounds: gbounds, count });
                            span_map.push((gid, gbounds.left, gbounds.right));
                            cur_x += gw + gap;
                        }
                        if tabs_mgr.group_by_id(gid).map(|g| g.collapsed).unwrap_or(false) {
                            continue;
                        }
                    }
                }
                let tw = if tab.is_pinned { pin_w } else { reg_w };
                let bounds = rect_xywh(cur_x, tab_strip.top + tab_margin_y, tw, tab_h);
                let close = if tab.is_pinned { empty_rect() } else { rect_xywh(bounds.right - s(24), bounds.top + (tab_h - s(17)) / 2, s(17), s(17)) };
                let mute = if !tab.is_pinned && (tab.is_playing_audio || tab.is_muted) { Some(rect_xywh(close.left - s(20), close.top, s(17), s(17))) } else { None };
                tabs.push(TabRect { tab_index: i, bounds, close, mute, is_pinned_tile: tab.is_pinned });
                if let Some(gid) = tab.group_id {
                    if let Some(entry) = span_map.iter_mut().find(|(g, _, _)| *g == gid) {
                        entry.2 = bounds.right;
                    }
                }
                cur_x += tw + gap;
            }
            for (gid, lx, rx) in span_map {
                group_spans.push((gid, RECT { left: lx, top: tab_strip.bottom - s(3), right: rx, bottom: tab_strip.bottom }));
            }
        }

        // Bookmarks bar (folders + root bookmarks in order; supports icons-only mode + overflow chevron)
        let mut bookmark_items = Vec::new();
        let mut bookmark_folders = Vec::new();
        let mut bookmark_overflow_btn = empty_rect();
        let mut bookmark_overflow_entries = Vec::new();
        if has_bm_bar {
            let all_entries = bookmarks.top_bar_entries_with_options(
                config.show_other_bookmarks,
                &config.empty_bookmark_folders,
            );
            let item_gap = s(if bookmarks_icons_only { 4 } else { 5 });
            let measure_dc = if !bookmarks_icons_only && !font_badge.0.is_null() {
                let dc = unsafe { CreateCompatibleDC(None) };
                if dc.0.is_null() { None } else { Some(dc) }
            } else {
                None
            };
            let measure_label = |text: &str| -> i32 {
                if let Some(dc) = measure_dc {
                    crate::brand_ui::measure_text_width(dc, font_badge, text)
                } else {
                    text.chars().count() as i32 * s(6)
                }
            };
            let entry_width = |entry: &BookmarkBarEntry| -> i32 {
                match entry {
                    BookmarkBarEntry::Folder(name) => {
                        if bookmarks_icons_only {
                            s(28)
                        } else {
                            // Match paint padding: s(23) left (icon + gap) + s(6) right + s(2) rounding buffer.
                            (measure_label(name) + s(31)).clamp(s(40), s(168))
                        }
                    }
                    BookmarkBarEntry::Bookmark(i) => {
                        let bm = &bookmarks.items[*i];
                        if bookmarks_icons_only {
                            s(28)
                        } else {
                            (measure_label(&bm.title) + s(31)).clamp(s(40), s(156))
                        }
                    }
                }
            };

            let mut total_w = s(10);
            let mut overflows = false;
            for (idx, entry) in all_entries.iter().enumerate() {
                let est_w = entry_width(entry);
                if total_w + est_w > width - s(10) {
                    overflows = true;
                    break;
                }
                total_w += est_w + if idx + 1 < all_entries.len() { item_gap } else { 0 };
            }

            let chev_w = s(26);
            let max_x = if overflows {
                bookmark_overflow_btn = rect_xywh(
                    (width - s(10) - chev_w).max(s(10)),
                    bookmarks_bar.top + s(3),
                    chev_w,
                    bm_h - s(6),
                );
                bookmark_overflow_btn.left - s(4)
            } else {
                width - s(10)
            };

            let mut bx = s(10);
            let mut overflow_started = false;
            for entry in all_entries {
                if overflow_started {
                    bookmark_overflow_entries.push(entry);
                    continue;
                }
                let est_w = entry_width(&entry);
                if bx + est_w > max_x {
                    overflow_started = true;
                    bookmark_overflow_entries.push(entry);
                    continue;
                }
                match entry {
                    BookmarkBarEntry::Folder(name) => {
                        bookmark_folders.push((name, rect_xywh(bx, bookmarks_bar.top + s(3), est_w, bm_h - s(6))));
                    }
                    BookmarkBarEntry::Bookmark(i) => {
                        bookmark_items.push(BookmarkRect { index: i, bounds: rect_xywh(bx, bookmarks_bar.top + s(3), est_w, bm_h - s(6)) });
                    }
                }
                bx += est_w + item_gap;
            }
            if let Some(dc) = measure_dc {
                unsafe { let _ = DeleteDC(dc); }
            }
            if bookmark_overflow_entries.is_empty() {
                bookmark_overflow_btn = empty_rect();
            }
        }

        // --- Start Page (Image 1) ---
        let cw = content.right - content.left;
        let ch = content.bottom - content.top;
        let cx = content.left + cw / 2;
        let cy = content.top + ch / 2;
        let search_w = (cw - s(64)).clamp(s(260), s(540));
        let search_h = s(46);
        let start_search = rect_xywh(cx - search_w / 2, cy + s(24), search_w, search_h);
        let start_search_btn = rect_xywh(
            start_search.right - s(40),
            start_search.top + s(4),
            s(34),
            (search_h - s(8)).max(s(24)),
        );
        let st_edit_h = edit_height.clamp(s(18), s(24));
        let start_search_edit = rect_xywh(
            start_search.left + s(46),
            start_search.top + (search_h - st_edit_h) / 2,
            (start_search_btn.left - (start_search.left + s(46)) - s(4)).max(s(60)),
            st_edit_h,
        );

        let bottom_h = s(34);
        let bottom_y = content.bottom - bottom_h - s(18);
        let ember_bottom_btn = if config.show_bottom_buttons {
            rect_xywh(content.left + s(18), bottom_y, s(112), bottom_h)
        } else {
            empty_rect()
        };
        let wallpaper_bottom_btn = if config.show_bottom_buttons {
            rect_xywh(content.right - s(114) - s(18), bottom_y, s(114), bottom_h)
        } else {
            empty_rect()
        };

        let mut start_bookmarks = Vec::new();
        if config.show_start_bookmarks && !bookmarks.items.is_empty() {
            let show_n = bookmarks.items.len().min(6);
            let bw = s(110);
            let bgap = s(10);
            let tot = show_n as i32 * bw + (show_n as i32 - 1) * bgap;
            let mut bx = cx - tot / 2;
            let by = start_search.bottom + s(24);
            for i in 0..show_n {
                start_bookmarks.push(BookmarkRect { index: i, bounds: rect_xywh(bx, by, bw, s(32)) });
                bx += bw + bgap;
            }
        }

        Self {
            width,
            height,
            dpi,
            tab_layout,
            vertical_tabs,
            vtab_collapsed,
            compact,
            header_bar,
            tab_strip,
            bookmarks_bar,
            vtab_sidebar,
            vtab_list_clip,
            vtab_collapse_btn,
            vtab_max_scroll,
            bookmarks_icons_only,
            webapp_mode: false,
            side_panel,
            content,
            logo_icon,
            sep_left_x,
            sep_right_x,
            tabs,
            group_headers,
            group_spans,
            bookmark_items,
            bookmark_folders,
            bookmark_overflow_btn,
            bookmark_overflow_entries,
            new_tab,
            new_private,
            win_min,
            win_max,
            win_close,
            back,
            forward,
            reload,
            home,
            vertical_toggle,
            omnibox,
            edit,
            zoom_pill,
            add_to_taskbar,
            quick_translate,
            copy_url_btn,
            bookmark_star,
            adblock,
            pinned_extensions,
            extensions_btn,
            vpn_btn,
            profile_btn,
            media_btn,
            history_btn,
            downloads_btn,
            memory_pill,
            menu,
            start_search,
            start_search_edit,
            start_search_btn,
            ember_bottom_btn,
            wallpaper_bottom_btn,
            start_bookmarks,
        }
    }

    pub fn hit_test(&self, x: i32, y: i32, show_start_page: bool) -> HitTarget {
        if contains(&self.win_close, x, y) { return HitTarget::WinClose; }
        if contains(&self.win_max, x, y) { return HitTarget::WinMax; }
        if contains(&self.win_min, x, y) { return HitTarget::WinMin; }
        if self.vtab_collapse_btn.right > self.vtab_collapse_btn.left && contains(&self.vtab_collapse_btn, x, y) {
            return HitTarget::VerticalCollapseToggle;
        }
        if contains(&self.new_tab, x, y) { return HitTarget::NewTab; }
        if contains(&self.new_private, x, y) { return HitTarget::NewPrivateTab; }

        if self.webapp_mode {
            if contains(&self.back, x, y) { return HitTarget::Back; }
            if contains(&self.reload, x, y) { return HitTarget::Reload; }
            if contains(&self.add_to_taskbar, x, y) { return HitTarget::OpenInMainBrowser; }
            return if contains(&self.header_bar, x, y) { HitTarget::CaptionDrag } else { HitTarget::None };
        }

        if self.header_bar.bottom > self.header_bar.top && contains(&self.header_bar, x, y) {
            if self.reload.right > self.reload.left && contains(&self.reload, x, y) { return HitTarget::Reload; }
            if self.bookmark_star.right > self.bookmark_star.left && contains(&self.bookmark_star, x, y) { return HitTarget::BookmarkStar; }
            if self.copy_url_btn.right > self.copy_url_btn.left && contains(&self.copy_url_btn, x, y) { return HitTarget::CopyUrlBtn; }
            if self.quick_translate.right > self.quick_translate.left && contains(&self.quick_translate, x, y) {
                return HitTarget::QuickTranslateBtn;
            }
            if self.zoom_pill.right > self.zoom_pill.left && contains(&self.zoom_pill, x, y) {
                return HitTarget::ZoomPill;
            }
            if self.add_to_taskbar.right > self.add_to_taskbar.left && contains(&self.add_to_taskbar, x, y) {
                return HitTarget::AddToTaskbar;
            }
            if contains(&self.omnibox, x, y) { return HitTarget::Omnibox; }

            if contains(&self.vertical_toggle, x, y) { return HitTarget::VerticalToggle; }
            if contains(&self.back, x, y) { return HitTarget::Back; }
            if self.forward.right > self.forward.left && contains(&self.forward, x, y) { return HitTarget::Forward; }
            if self.home.right > self.home.left && contains(&self.home, x, y) { return HitTarget::Home; }
            if contains(&self.adblock, x, y) { return HitTarget::AdBlock; }
            for &(ext_idx, ref prc) in &self.pinned_extensions {
                if contains(prc, x, y) { return HitTarget::PinnedExtension(ext_idx); }
            }
            if self.extensions_btn.right > self.extensions_btn.left && contains(&self.extensions_btn, x, y) { return HitTarget::ExtensionsBtn; }
            if self.vpn_btn.right > self.vpn_btn.left && contains(&self.vpn_btn, x, y) { return HitTarget::VpnBtn; }
            if self.profile_btn.right > self.profile_btn.left && contains(&self.profile_btn, x, y) { return HitTarget::ProfileBtn; }
            if self.media_btn.right > self.media_btn.left && contains(&self.media_btn, x, y) { return HitTarget::MediaBtn; }
            if self.history_btn.right > self.history_btn.left && contains(&self.history_btn, x, y) { return HitTarget::HistoryBtn; }
            if self.downloads_btn.right > self.downloads_btn.left && contains(&self.downloads_btn, x, y) { return HitTarget::DownloadsBtn; }
            if self.memory_pill.right > self.memory_pill.left && contains(&self.memory_pill, x, y) { return HitTarget::MemoryPill; }
            if contains(&self.menu, x, y) { return HitTarget::Menu; }
            if self.tab_layout != "horizontal" { return HitTarget::CaptionDrag; }
        }

        let check_vtab = !self.vertical_tabs || contains(&self.vtab_list_clip, x, y);
        if check_vtab {
            for gh in &self.group_headers {
                if contains(&gh.bounds, x, y) { return HitTarget::GroupHeader(gh.group_id); }
            }
            for tr in &self.tabs {
                if self.vtab_collapsed && tr.close.right > tr.close.left && contains(&tr.close, x, y) {
                    return HitTarget::TabClose(tr.tab_index);
                }
                if contains(&tr.bounds, x, y) {
                    if let Some(mr) = tr.mute {
                        if contains(&mr, x, y) { return HitTarget::TabMute(tr.tab_index); }
                    }
                    if tr.close.right > tr.close.left && contains(&tr.close, x, y) {
                        return HitTarget::TabClose(tr.tab_index);
                    }
                    return HitTarget::Tab(tr.tab_index);
                }
            }
        }
        if self.tab_layout == "horizontal" && contains(&self.tab_strip, x, y) {
            return HitTarget::CaptionDrag;
        }

        if self.bookmark_overflow_btn.right > self.bookmark_overflow_btn.left
            && contains(&self.bookmark_overflow_btn, x, y)
        {
            return HitTarget::BookmarkOverflow;
        }
        for (i, (_name, rc)) in self.bookmark_folders.iter().enumerate() {
            if contains(rc, x, y) { return HitTarget::BookmarkFolder(i); }
        }
        for bm in &self.bookmark_items {
            if contains(&bm.bounds, x, y) { return HitTarget::BookmarkItem(bm.index); }
        }

        if self.side_panel.right > self.side_panel.left && contains(&self.side_panel, x, y) {
            return HitTarget::SidePanelArea;
        }

        if show_start_page {
            if self.ember_bottom_btn.right > 0 && contains(&self.ember_bottom_btn, x, y) {
                return HitTarget::EmberBottomBtn;
            }
            if self.wallpaper_bottom_btn.right > 0 && contains(&self.wallpaper_bottom_btn, x, y) {
                return HitTarget::WallpaperBottomBtn;
            }
            for bm in &self.start_bookmarks {
                if contains(&bm.bounds, x, y) { return HitTarget::StartBookmark(bm.index); }
            }
            if contains(&self.start_search_btn, x, y) { return HitTarget::StartSearchSubmit; }
            if contains(&self.start_search, x, y) { return HitTarget::StartSearch; }
        }

        HitTarget::None
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn draw_reload_button(
    canvas: &Canvas,
    rc: &RECT,
    radius: f32,
    icon_size: f32,
    stroke: f32,
    theme: &Theme,
    idle_color: Rgb,
    idle_alpha: u8,
    is_hovered: bool,
    is_pressed: bool,
    is_loading: bool,
    load_phase: f32,
    reload_kick: f32,
) {
    let cx = center_x(rc);
    let cy = center_y(rc);
    let x = rc.left as f32;
    let y = rc.top as f32;
    let w = rect_w(rc);
    let h = rect_h(rc);

    if is_pressed {
        canvas.fill_round_rect(x, y, w, h, radius, theme.accent, 75);
        canvas.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.2, theme.accent, 215);
        if is_loading {
            canvas.icon_close(cx, cy, icon_size * 0.72, stroke * 1.05, theme.accent, 255);
        } else {
            canvas.icon_reload_rotated(cx, cy, icon_size * 0.90, stroke * 1.05, theme.accent, 255, -25.0);
        }
        return;
    }

    if reload_kick > 0.001 && (!is_loading || reload_kick > 0.35) {
        let t = (1.0 - reload_kick).clamp(0.0, 1.0);
        let angle = crate::brand_ui::ease_out_cubic(t) * 360.0;
        let fill_alpha = (reload_kick * 68.0).round() as u8;
        let ring_alpha = (reload_kick * 215.0).round() as u8;
        canvas.fill_round_rect(x, y, w, h, radius, theme.accent, fill_alpha);
        canvas.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.2, theme.accent, ring_alpha);
        canvas.icon_reload_rotated(cx, cy, icon_size, stroke * 1.08, theme.accent, 255, angle);
        return;
    }

    if is_loading {
        if is_hovered {
            canvas.fill_round_rect(x, y, w, h, radius, theme.tab_hover_bg, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, radius, theme.accent, 28);
        }
        let orbit_r = (w.min(h) * 0.40).max(icon_size * 0.62);
        canvas.stroke_arc(cx, cy, orbit_r, load_phase, 220.0, (stroke * 1.05).max(1.2), theme.accent, 235);
        canvas.icon_close(cx, cy, icon_size * 0.68, stroke, if is_hovered { theme.text_primary } else { theme.accent }, 255);
        return;
    }

    if is_hovered {
        draw_icon_btn_bg(canvas, rc, radius, true, theme);
        canvas.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.0, theme.accent, 100);
        canvas.icon_reload_rotated(cx, cy, icon_size, stroke, theme.text_primary, 255, 28.0);
        return;
    }

    canvas.icon_reload(cx, cy, icon_size, stroke, idle_color, idle_alpha);
}

#[allow(clippy::too_many_arguments)]
pub fn paint_chrome(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    layout: &LayoutRects,
    theme: &Theme,
    lang: Lang,
    config: &AppConfig,
    tabs: &TabManager,
    bookmarks: &BookmarkStore,
    extensions: &ExtensionStore,
    ext_icons: &HashMap<String, GdiImage>,
    tab_favicons: &HashMap<u64, GdiImage>,
    host_favicons: &HashMap<String, GdiImage>,
    account: Option<&crate::sync::AccountProfile>,
    account_avatar: Option<&GdiImage>,
    hover: HitTarget,
    pressed: HitTarget,
    edit_focused: bool,
    is_bookmarked: bool,
    is_maximized: bool,
    ram_mb: u32,
    memory_ratio: f32,
    vtab_scroll: i32,
    panel_open: bool,
    load_progress: f32,
    load_fade: f32,
    load_phase: f32,
    reload_kick: f32,
    download_state: crate::downloads::ToolbarDownloadSummary,
    vpn_status: &crate::vpn::VpnStatus,
    vpn_rx_bytes: u64,
    vpn_tx_bytes: u64,
    drag_visual: Option<&TabDragVisual>,
) {
    let s = |v: i32| scale(v, layout.dpi) as f32;
    let stroke = (1.4 * layout.dpi as f32 / 96.0).max(1.1);

    let is_horiz = layout.tab_layout == "horizontal";

    let draw_cap_buttons = || {
        let draw_cap_hover = |rc: &RECT, col: Rgb| {
            let pw = s(32);
            let ph = s(28);
            canvas.fill_round_rect(center_x(rc) - pw * 0.5, center_y(rc) - ph * 0.5, pw, ph, s(7), col, 255);
        };
        if hover == HitTarget::WinMin { draw_cap_hover(&layout.win_min, theme.tab_hover_bg); }
        canvas.icon_minimize(center_x(&layout.win_min), center_y(&layout.win_min), s(11), stroke, theme.text_muted, 255);
        if hover == HitTarget::WinMax { draw_cap_hover(&layout.win_max, theme.tab_hover_bg); }
        canvas.icon_maximize(center_x(&layout.win_max), center_y(&layout.win_max), s(11), stroke, theme.text_muted, 255, is_maximized);
        if hover == HitTarget::WinClose { draw_cap_hover(&layout.win_close, theme.danger); }
        canvas.icon_close(center_x(&layout.win_close), center_y(&layout.win_close), s(11), stroke, if hover == HitTarget::WinClose { Rgb::new(0xFF, 0xFF, 0xFF) } else { theme.text_muted }, 255);
    };

    if layout.webapp_mode {
        if layout.header_bar.bottom > layout.header_bar.top {
            let active_tab = tabs.active();
            canvas.fill_linear_gradient_rect(0.0, 0.0, layout.width as f32, rect_h(&layout.header_bar), theme.toolbar_bg, 255, theme.tabbar_bg, 255, 1);
            canvas.draw_line(0.0, layout.header_bar.bottom as f32 - 0.5, layout.width as f32, layout.header_bar.bottom as f32 - 0.5, 1.0, theme.border, 255);
            if let Some(img) = tab_favicons.get(&active_tab.id).or(assets.icon_small.as_ref()) {
                canvas.draw_image(img, layout.logo_icon.left as f32, layout.logo_icon.top as f32, rect_w(&layout.logo_icon), rect_h(&layout.logo_icon));
            }
            draw_text_ellipsis(hdc, assets.font_ui_sm, active_tab.display_title(), RECT { left: layout.logo_icon.right + scale(10, layout.dpi), top: 0, right: layout.back.left - scale(12, layout.dpi), bottom: layout.header_bar.bottom }, theme.text_primary);
            draw_icon_btn_bg(canvas, &layout.back, s(6), hover == HitTarget::Back && active_tab.can_go_back, theme);
            canvas.icon_back(center_x(&layout.back), center_y(&layout.back), s(11), stroke, if active_tab.can_go_back { theme.text_primary } else { theme.text_muted }, if active_tab.can_go_back { 255 } else { 90 });
            draw_reload_button(
                canvas,
                &layout.reload,
                s(6),
                s(11),
                stroke,
                theme,
                theme.text_primary,
                235,
                hover == HitTarget::Reload,
                pressed == HitTarget::Reload,
                active_tab.is_loading,
                load_phase,
                reload_kick,
            );
            draw_icon_btn_bg(canvas, &layout.add_to_taskbar, s(6), hover == HitTarget::OpenInMainBrowser, theme);
            canvas.icon_external(center_x(&layout.add_to_taskbar), center_y(&layout.add_to_taskbar), s(11), stroke, theme.accent, 240);
            canvas.draw_line(layout.sep_right_x as f32 + 0.5, s(9), layout.sep_right_x as f32 + 0.5, layout.header_bar.bottom as f32 - s(9), 1.0, theme.border, 210);
            draw_cap_buttons();
        }
        return;
    }

    if layout.header_bar.bottom > layout.header_bar.top {
        canvas.fill_linear_gradient_rect(0.0, layout.header_bar.top as f32, layout.width as f32, rect_h(&layout.header_bar), theme.toolbar_bg, 255, theme.tabbar_bg, 255, 1);
        canvas.draw_line(0.0, layout.header_bar.bottom as f32 - 0.5, layout.width as f32, layout.header_bar.bottom as f32 - 0.5, 1.0, theme.border, 255);

        if !is_horiz {
            if let Some(img) = &assets.icon_small {
                canvas.draw_image(img, layout.logo_icon.left as f32, layout.logo_icon.top as f32, rect_w(&layout.logo_icon), rect_h(&layout.logo_icon));
            }
        }

        let side_active = hover == HitTarget::VerticalToggle
            || (layout.vertical_tabs && !layout.vtab_collapsed)
            || (!layout.vertical_tabs && panel_open);
        draw_icon_btn_bg(canvas, &layout.vertical_toggle, s(7), side_active, theme);
        canvas.icon_sidebar(center_x(&layout.vertical_toggle), center_y(&layout.vertical_toggle), s(13), stroke, if side_active && hover != HitTarget::VerticalToggle { theme.accent } else { theme.text_primary }, 240);
        canvas.draw_line(layout.sep_left_x as f32 + 0.5, layout.header_bar.top as f32 + s(12), layout.sep_left_x as f32 + 0.5, layout.header_bar.bottom as f32 - s(12), 1.0, theme.border, 210);

        let active_tab = tabs.active();
        draw_icon_btn_bg(canvas, &layout.back, s(7), hover == HitTarget::Back && active_tab.can_go_back, theme);
        canvas.icon_back(center_x(&layout.back), center_y(&layout.back), s(12), stroke, if active_tab.can_go_back { theme.text_primary } else { theme.text_muted }, if active_tab.can_go_back { 255 } else { 85 });
        if layout.forward.right > layout.forward.left {
            draw_icon_btn_bg(canvas, &layout.forward, s(7), hover == HitTarget::Forward && active_tab.can_go_forward, theme);
            canvas.icon_forward(center_x(&layout.forward), center_y(&layout.forward), s(12), stroke, if active_tab.can_go_forward { theme.text_primary } else { theme.text_muted }, if active_tab.can_go_forward { 255 } else { 85 });
        }
        if layout.home.right > layout.home.left {
            draw_icon_btn_bg(canvas, &layout.home, s(7), hover == HitTarget::Home, theme);
            canvas.icon_home(center_x(&layout.home), center_y(&layout.home), s(12), stroke, theme.text_primary, 235);
        }

        // Shield pill
        let shield_col = if config.adblock_enabled { theme.accent } else { theme.text_muted };
        draw_icon_btn_bg(canvas, &layout.adblock, s(7), hover == HitTarget::AdBlock, theme);
        canvas.icon_shield(layout.adblock.left as f32 + s(15), center_y(&layout.adblock), s(13), stroke, shield_col, if config.adblock_enabled { 255 } else { 140 }, config.adblock_enabled);
        let cnt = if config.adblock_enabled { active_tab.blocked_count.to_string() } else { tr(lang, "disable").to_string() };
        draw_text_centered(hdc, assets.font_badge, &cnt, RECT { left: layout.adblock.left + scale(23, layout.dpi), top: layout.adblock.top, right: layout.adblock.right - scale(3, layout.dpi), bottom: layout.adblock.bottom }, shield_col);

        // WireGuard VPN button + traffic pill (next to Ad & Tracker Shield)
        if layout.vpn_btn.right > layout.vpn_btn.left {
            let is_connected = vpn_status.is_connected();
            let is_connecting = matches!(vpn_status, crate::vpn::VpnStatus::Connecting);
            let is_error = matches!(vpn_status, crate::vpn::VpnStatus::Error(_));
            let r = &layout.vpn_btn;
            let is_pill = rect_w(r) > s(40) && is_connected;
            let is_hov = hover == HitTarget::VpnBtn;
            let green = Rgb::new(0x22, 0xC5, 0x5E);
            let amber = Rgb::new(0xF5, 0x9E, 0x0B);
            let icon_col = if is_connected {
                green
            } else if is_connecting {
                amber
            } else if is_error {
                theme.danger
            } else {
                theme.text_primary
            };
            let icon_sz = s(15);
            let icon_cx = r.left as f32 + s(14);
            let vcy = center_y(r);
            if is_pill {
                let fill_alpha = if is_hov { 54 } else { 32 };
                canvas.fill_round_rect(r.left as f32, r.top as f32, rect_w(r), rect_h(r), s(7), green, fill_alpha);
                canvas.stroke_round_rect(r.left as f32 + 0.5, r.top as f32 + 0.5, rect_w(r) - 1.0, rect_h(r) - 1.0, s(7), 1.0, green, if is_hov { 170 } else { 110 });
                canvas.icon_wireguard(icon_cx, vcy, icon_sz, green, 255);
                let traffic = crate::vpn::format_traffic_compact(vpn_rx_bytes, vpn_tx_bytes);
                draw_text_centered(
                    hdc,
                    assets.font_badge,
                    &traffic,
                    RECT {
                        left: r.left + scale(27, layout.dpi),
                        top: r.top,
                        right: r.right - scale(7, layout.dpi),
                        bottom: r.bottom,
                    },
                    green,
                );
            } else {
                if is_connected {
                    canvas.fill_round_rect(r.left as f32, r.top as f32, rect_w(r), rect_h(r), s(7), green, if is_hov { 54 } else { 38 });
                } else {
                    draw_icon_btn_bg(canvas, r, s(7), is_hov, theme);
                }
                canvas.icon_wireguard(icon_cx, vcy, icon_sz, icon_col, 235);
                if is_connected || is_connecting || is_error {
                    let dot_col = if is_connected {
                        green
                    } else if is_connecting {
                        amber
                    } else {
                        theme.danger
                    };
                    let dx = r.right as f32 - s(6);
                    let dy = r.bottom as f32 - s(6);
                    canvas.fill_circle(dx, dy, s(4), theme.toolbar_bg, 255);
                    canvas.fill_circle(dx, dy, s(3) - 0.3, dot_col, 255);
                }
            }
        }

        // Centered Safari Address Pill
        let ox = layout.omnibox.left as f32;
        let oy = layout.omnibox.top as f32;
        let ow = rect_w(&layout.omnibox);
        let oh = rect_h(&layout.omnibox);
        canvas.fill_round_rect(ox, oy, ow, oh, s(10), theme.omnibox_bg, 255);
        if edit_focused {
            canvas.stroke_gradient_round_rect(ox + 0.5, oy + 0.5, ow - 1.0, oh - 1.0, s(10), 1.6, theme.accent, theme.accent_secondary, 255);
        } else {
            canvas.stroke_round_rect(ox + 0.5, oy + 0.5, ow - 1.0, oh - 1.0, s(10), 1.0, theme.omnibox_border, 230);
        }

        let icon_cx = ox + s(15);
        let icon_cy = oy + oh * 0.5;
        if active_tab.is_private {
            canvas.icon_private(icon_cx, icon_cy, s(12), stroke, theme.accent_secondary, 240);
        } else if active_tab.url.starts_with("https://") {
            canvas.icon_lock(icon_cx, icon_cy, s(11), stroke, theme.accent, 240);
        } else if is_internal_url(&active_tab.url) {
            canvas.icon_search(icon_cx, icon_cy, s(11), stroke, theme.text_muted, 210);
        } else {
            canvas.fill_circle(icon_cx, icon_cy, s(3), theme.accent_warm, 255);
        }

        if layout.add_to_taskbar.right > layout.add_to_taskbar.left {
            draw_icon_btn_bg(canvas, &layout.add_to_taskbar, s(6), hover == HitTarget::AddToTaskbar, theme);
            canvas.icon_install_app(center_x(&layout.add_to_taskbar), center_y(&layout.add_to_taskbar), s(11), stroke, if hover == HitTarget::AddToTaskbar { theme.accent } else { theme.text_muted }, 235);
        }
        if layout.zoom_pill.right > layout.zoom_pill.left {
            let zhovered = hover == HitTarget::ZoomPill;
            let zx = layout.zoom_pill.left as f32;
            let zy = layout.zoom_pill.top as f32;
            let zw = rect_w(&layout.zoom_pill);
            let zh = rect_h(&layout.zoom_pill);
            canvas.fill_round_rect(zx, zy, zw, zh, s(10), if zhovered { theme.tab_hover_bg } else { theme.card_bg }, 240);
            canvas.stroke_round_rect(zx + 0.5, zy + 0.5, zw - 1.0, zh - 1.0, s(10), 1.0, if zhovered { theme.accent } else { theme.border }, 200);
            let ztxt = format!("{}%", active_tab.zoom_pct);
            draw_text_centered(hdc, assets.font_badge, &ztxt, layout.zoom_pill, if zhovered { theme.accent } else { theme.text_primary });
        }
        if layout.quick_translate.right > layout.quick_translate.left {
            draw_icon_btn_bg(canvas, &layout.quick_translate, s(6), hover == HitTarget::QuickTranslateBtn, theme);
            canvas.icon_translate(center_x(&layout.quick_translate), center_y(&layout.quick_translate), s(11), stroke, theme.text_muted, 235);
        }
        if layout.copy_url_btn.right > layout.copy_url_btn.left {
            draw_icon_btn_bg(canvas, &layout.copy_url_btn, s(6), hover == HitTarget::CopyUrlBtn, theme);
            canvas.icon_copy(center_x(&layout.copy_url_btn), center_y(&layout.copy_url_btn), s(11), stroke, theme.text_muted, 235);
        }
        if layout.bookmark_star.right > layout.bookmark_star.left {
            draw_icon_btn_bg(canvas, &layout.bookmark_star, s(6), hover == HitTarget::BookmarkStar, theme);
            canvas.icon_star(center_x(&layout.bookmark_star), center_y(&layout.bookmark_star), s(11), stroke, if is_bookmarked { theme.accent_warm } else { theme.text_muted }, 255, is_bookmarked);
        }
        if layout.reload.right > layout.reload.left {
            draw_reload_button(
                canvas,
                &layout.reload,
                s(6),
                s(11),
                stroke,
                theme,
                theme.text_muted,
                240,
                hover == HitTarget::Reload,
                pressed == HitTarget::Reload,
                active_tab.is_loading,
                load_phase,
                reload_kick,
            );
        }

        // Right cluster: [pinned ext...] [🧩] [🔊] [🕘] [⬇] [🔥 X MB] [•••] | [─] [□] [×]
        for &(ext_idx, ref prc) in &layout.pinned_extensions {
            draw_icon_btn_bg(canvas, prc, s(7), hover == HitTarget::PinnedExtension(ext_idx), theme);
            if let Some(ext) = extensions.items.get(ext_idx) {
                let isz = s(18);
                let ix = center_x(prc) - isz * 0.5;
                let iy = center_y(prc) - isz * 0.5;
                if let Some(img) = ext_icons.get(&ext.id) {
                    canvas.draw_image(img, ix, iy, isz, isz);
                } else {
                    let ch = ext.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('E').to_ascii_uppercase().to_string();
                    canvas.fill_round_rect(ix, iy, isz, isz, s(4), theme.accent, 55);
                    draw_text_centered(hdc, assets.font_badge, &ch, *prc, theme.accent);
                }
            }
        }
        if layout.extensions_btn.right > layout.extensions_btn.left {
            draw_icon_btn_bg(canvas, &layout.extensions_btn, s(7), hover == HitTarget::ExtensionsBtn, theme);
            canvas.icon_puzzle(center_x(&layout.extensions_btn), center_y(&layout.extensions_btn), s(13), stroke, theme.text_primary, 235);
        }
        if layout.profile_btn.right > layout.profile_btn.left {
            let pr = &layout.profile_btn;
            let pcx = center_x(pr);
            let pcy = center_y(pr);
            let is_hov = hover == HitTarget::ProfileBtn;
            if is_hov {
                canvas.fill_circle(pcx, pcy, s(14), theme.tab_hover_bg, 255);
            }
            let asz = s(22);
            let ar = asz * 0.5;
            if let Some(img) = account_avatar {
                canvas.set_clip_round_rect(pcx - ar, pcy - ar, asz, asz, ar);
                canvas.draw_image_cover(img, pcx - ar, pcy - ar, asz, asz);
                canvas.reset_clip();
                canvas.stroke_circle(pcx, pcy, ar - 0.5, 1.2, if is_hov { theme.accent } else { theme.border }, 245);
            } else if let Some(acct) = account {
                canvas.fill_linear_gradient_round_rect(pcx - ar, pcy - ar, asz, asz, ar, theme.accent, 255, theme.accent_warm, 255, true);
                let init = acct.display_name().chars().find(|c| c.is_alphanumeric()).unwrap_or('U').to_ascii_uppercase().to_string();
                draw_text_centered(hdc, assets.font_badge, &init, *pr, Rgb::new(0xFF, 0xFF, 0xFF));
            } else {
                canvas.fill_circle(pcx, pcy, ar, theme.card_bg, 230);
                canvas.stroke_circle(pcx, pcy, ar - 0.5, 1.0, if is_hov { theme.accent } else { theme.border }, 230);
                canvas.icon_user(pcx, pcy, s(12), stroke, theme.text_primary, 235);
            }
        }
        if layout.media_btn.right > layout.media_btn.left {
            draw_icon_btn_bg(canvas, &layout.media_btn, s(7), hover == HitTarget::MediaBtn, theme);
            canvas.icon_speaker(center_x(&layout.media_btn), center_y(&layout.media_btn), s(13), stroke, theme.text_primary, 235, false);
        }
        if layout.history_btn.right > layout.history_btn.left {
            draw_icon_btn_bg(canvas, &layout.history_btn, s(7), hover == HitTarget::HistoryBtn, theme);
            canvas.icon_history(center_x(&layout.history_btn), center_y(&layout.history_btn), s(13), stroke, theme.text_primary, 235);
        }
        if layout.downloads_btn.right > layout.downloads_btn.left {
            let dl_active = download_state.active_count;
            let dl_paused = download_state.paused_count;
            let dl_frac = download_state.progress;
            let dl_total = download_state.total_count();
            let dl_col = if dl_active > 0 {
                theme.accent
            } else if dl_paused > 0 {
                Rgb::new(0xF5, 0x9E, 0x0B)
            } else {
                theme.text_primary
            };
            let b = &layout.downloads_btn;
            let is_pill = rect_w(b) > s(40) && dl_total > 0;
            if is_pill {
                let fill_alpha = if hover == HitTarget::DownloadsBtn { 44 } else { 26 };
                canvas.fill_round_rect(b.left as f32, b.top as f32, rect_w(b), rect_h(b), s(8), dl_col, fill_alpha);
                canvas.stroke_round_rect(b.left as f32 + 0.5, b.top as f32 + 0.5, rect_w(b) - 1.0, rect_h(b) - 1.0, s(8), 1.0, dl_col, 110);
                canvas.icon_download(
                    b.left as f32 + s(13),
                    center_y(b) - s(2),
                    s(12),
                    stroke,
                    dl_col,
                    255,
                );
                if let Some(txt) = download_state.pill_text() {
                    draw_text_ellipsis(
                        hdc,
                        assets.font_badge,
                        &txt,
                        RECT {
                            left: b.left + scale(23, layout.dpi),
                            top: b.top - scale(1, layout.dpi),
                            right: b.right - scale(if dl_total > 1 { 16 } else { 6 }, layout.dpi),
                            bottom: b.bottom - scale(2, layout.dpi),
                        },
                        theme.text_primary,
                    );
                }
                let track_w = (rect_w(b) - s(14)).max(s(16));
                let track_x = b.left as f32 + s(7);
                let track_y = b.bottom as f32 - s(5);
                let track_h = s(3).max(2.0);
                canvas.fill_round_rect(track_x, track_y, track_w, track_h, track_h * 0.5, theme.border, 220);
                let fill_w = (track_w * dl_frac.clamp(0.06, 1.0)).min(track_w);
                if dl_active > 0 {
                    canvas.fill_linear_gradient_round_rect(track_x, track_y, fill_w, track_h, track_h * 0.5, theme.accent, 255, theme.accent_secondary, 255, false);
                } else {
                    canvas.fill_round_rect(track_x, track_y, fill_w, track_h, track_h * 0.5, Rgb::new(0xF5, 0x9E, 0x0B), 255);
                }
                if dl_total > 1 {
                    let badge_r = s(6).max(5.0);
                    let bx = b.right as f32 - badge_r - s(2);
                    let by = b.top as f32 + badge_r + s(2);
                    canvas.fill_circle(bx, by, badge_r, dl_col, 255);
                    let badge_txt = if dl_total > 9 { "9+".to_string() } else { dl_total.to_string() };
                    draw_text_centered(
                        hdc,
                        assets.font_badge,
                        &badge_txt,
                        RECT {
                            left: (bx - badge_r) as i32,
                            top: (by - badge_r) as i32,
                            right: (bx + badge_r) as i32,
                            bottom: (by + badge_r) as i32,
                        },
                        if theme.is_dark { Rgb::new(0x09, 0x0D, 0x16) } else { Rgb::new(0xFF, 0xFF, 0xFF) },
                    );
                }
            } else {
                draw_icon_btn_bg(canvas, b, s(7), hover == HitTarget::DownloadsBtn, theme);
                canvas.icon_download(
                    center_x(b),
                    center_y(b) - if dl_total > 0 { s(2) } else { 0.0 },
                    s(13),
                    stroke,
                    dl_col,
                    if dl_total > 0 { 255 } else { 235 },
                );
                if dl_total > 0 {
                    let track_w = (rect_w(b) - s(10)).max(s(12));
                    let track_x = b.left as f32 + (rect_w(b) - track_w) * 0.5;
                    let track_y = b.bottom as f32 - s(5);
                    let track_h = s(3).max(2.0);
                    canvas.fill_round_rect(track_x, track_y, track_w, track_h, track_h * 0.5, theme.border, 230);
                    let fill_w = (track_w * dl_frac.clamp(0.08, 1.0)).min(track_w);
                    if dl_active > 0 {
                        canvas.fill_linear_gradient_round_rect(track_x, track_y, fill_w, track_h, track_h * 0.5, theme.accent, 255, theme.accent_secondary, 255, false);
                    } else {
                        canvas.fill_round_rect(track_x, track_y, fill_w, track_h, track_h * 0.5, Rgb::new(0xF5, 0x9E, 0x0B), 255);
                    }
                    let badge_r = s(6).max(5.0);
                    let bx = b.right as f32 - badge_r - s(1);
                    let by = b.top as f32 + badge_r + s(1);
                    canvas.fill_circle(bx, by, badge_r, dl_col, 255);
                    let badge_txt = if dl_total > 9 { "9+".to_string() } else { dl_total.to_string() };
                    draw_text_centered(
                        hdc,
                        assets.font_badge,
                        &badge_txt,
                        RECT {
                            left: (bx - badge_r) as i32,
                            top: (by - badge_r) as i32,
                            right: (bx + badge_r) as i32,
                            bottom: (by + badge_r) as i32,
                        },
                        if theme.is_dark { Rgb::new(0x09, 0x0D, 0x16) } else { Rgb::new(0xFF, 0xFF, 0xFF) },
                    );
                }
            }
        }

        if layout.memory_pill.right > layout.memory_pill.left {
            let mp = &layout.memory_pill;
            let mem_ratio = memory_ratio.clamp(0.0, 1.0);
            let mem_col = if mem_ratio >= 0.85 {
                Rgb::new(0xF4, 0x3F, 0x5E)
            } else if mem_ratio >= 0.65 {
                Rgb::new(0xF5, 0x9E, 0x0B)
            } else {
                Rgb::new(0x10, 0xB9, 0x81)
            };
            let glow_alpha = if mem_ratio >= 0.85 {
                48
            } else if mem_ratio >= 0.65 {
                34
            } else if hover == HitTarget::MemoryPill {
                26
            } else {
                0
            };
            if glow_alpha > 0 {
                canvas.fill_round_rect(mp.left as f32, mp.top as f32, rect_w(mp), rect_h(mp), s(12), mem_col, glow_alpha);
            }
            if hover == HitTarget::MemoryPill {
                canvas.fill_round_rect(mp.left as f32, mp.top as f32, rect_w(mp), rect_h(mp), s(12), theme.card_hover_bg, 210);
            }
            if mem_ratio >= 0.65 {
                canvas.stroke_round_rect(mp.left as f32 + 0.5, mp.top as f32 + 0.5, rect_w(mp) - 1.0, rect_h(mp) - 1.0, s(12), 1.0, mem_col, if mem_ratio >= 0.85 { 170 } else { 115 });
            }
            canvas.icon_flame(mp.left as f32 + s(13), center_y(mp), s(11), stroke, mem_col, 255);
            draw_text_ellipsis(hdc, assets.font_badge, &format!("{ram_mb} MB"), RECT { left: mp.left + scale(24, layout.dpi), top: mp.top, right: mp.right - scale(4, layout.dpi), bottom: mp.bottom }, if mem_ratio >= 0.85 { mem_col } else { theme.text_primary });
        }

        draw_icon_btn_bg(canvas, &layout.menu, s(7), hover == HitTarget::Menu, theme);
        // Horizontal three dots (•••)
        let mcx = center_x(&layout.menu);
        let mcy = center_y(&layout.menu);
        canvas.fill_circle(mcx - s(5), mcy, 1.5 * layout.dpi as f32 / 96.0, theme.text_primary, 240);
        canvas.fill_circle(mcx, mcy, 1.5 * layout.dpi as f32 / 96.0, theme.text_primary, 240);
        canvas.fill_circle(mcx + s(5), mcy, 1.5 * layout.dpi as f32 / 96.0, theme.text_primary, 240);

        if !is_horiz {
            canvas.draw_line(layout.sep_right_x as f32 + 0.5, layout.header_bar.top as f32 + s(14), layout.sep_right_x as f32 + 0.5, layout.header_bar.bottom as f32 - s(14), 1.0, theme.border, 210);
            draw_cap_buttons();
        }
    }

    if layout.vtab_sidebar.right > layout.vtab_sidebar.left {
        canvas.fill_rect(0.0, layout.vtab_sidebar.top as f32, rect_w(&layout.vtab_sidebar), rect_h(&layout.vtab_sidebar), theme.tabbar_bg, 255);
        canvas.draw_line(layout.vtab_sidebar.right as f32 - 0.5, layout.vtab_sidebar.top as f32, layout.vtab_sidebar.right as f32 - 0.5, layout.vtab_sidebar.bottom as f32, 1.0, theme.border, 255);

        if layout.vtab_collapsed {
            let cb_hov = hover == HitTarget::VerticalCollapseToggle;
            canvas.fill_round_rect(layout.vtab_collapse_btn.left as f32, layout.vtab_collapse_btn.top as f32, rect_w(&layout.vtab_collapse_btn), rect_h(&layout.vtab_collapse_btn), s(9), if cb_hov { theme.card_hover_bg } else { theme.tab_hover_bg }, 230);
            canvas.icon_forward(center_x(&layout.vtab_collapse_btn), center_y(&layout.vtab_collapse_btn), s(12), stroke, theme.text_primary, 240);

            let nt_hov = hover == HitTarget::NewTab;
            if nt_hov {
                canvas.fill_round_rect(layout.new_tab.left as f32, layout.new_tab.top as f32, rect_w(&layout.new_tab), rect_h(&layout.new_tab), rect_w(&layout.new_tab) * 0.5, theme.tab_hover_bg, 255);
            }
            canvas.icon_plus(center_x(&layout.new_tab), center_y(&layout.new_tab), s(13), stroke, theme.text_primary, 235);

            let np_hov = hover == HitTarget::NewPrivateTab;
            if np_hov {
                canvas.fill_round_rect(layout.new_private.left as f32, layout.new_private.top as f32, rect_w(&layout.new_private), rect_h(&layout.new_private), rect_w(&layout.new_private) * 0.5, theme.tab_hover_bg, 255);
            }
            canvas.icon_flame(center_x(&layout.new_private), center_y(&layout.new_private), s(13), stroke, theme.accent_warm, 245);
        } else {
            let nt_hov = hover == HitTarget::NewTab;
            canvas.fill_round_rect(layout.new_tab.left as f32, layout.new_tab.top as f32, rect_w(&layout.new_tab), rect_h(&layout.new_tab), s(8), if nt_hov { theme.card_hover_bg } else { theme.card_bg }, 255);
            draw_text_centered(hdc, assets.font_badge, tr(lang, "vtab_new_tab"), layout.new_tab, theme.text_primary);
            let np_hov = hover == HitTarget::NewPrivateTab;
            canvas.fill_round_rect(layout.new_private.left as f32, layout.new_private.top as f32, rect_w(&layout.new_private), rect_h(&layout.new_private), s(8), if np_hov { theme.card_hover_bg } else { theme.card_bg }, 255);
            draw_text_centered(hdc, assets.font_badge, "+ Ember", layout.new_private, theme.accent_warm);

            let cb_hov = hover == HitTarget::VerticalCollapseToggle;
            canvas.fill_round_rect(layout.vtab_collapse_btn.left as f32, layout.vtab_collapse_btn.top as f32, rect_w(&layout.vtab_collapse_btn), rect_h(&layout.vtab_collapse_btn), s(7), if cb_hov { theme.card_hover_bg } else { theme.tab_hover_bg }, 230);
            canvas.icon_back(center_x(&layout.vtab_collapse_btn), center_y(&layout.vtab_collapse_btn), s(11), stroke, theme.text_primary, 240);
        }

        let saved_dc = unsafe { SaveDC(hdc) };
        unsafe { let _ = IntersectClipRect(hdc, layout.vtab_list_clip.left, layout.vtab_list_clip.top, layout.vtab_list_clip.right, layout.vtab_list_clip.bottom); }
        for gr in &layout.group_headers {
            if let Some(grp) = tabs.group_by_id(gr.group_id) {
                let gcol = grp.color();
                let is_hi = drag_visual.and_then(|d| d.highlight_group) == Some(gr.group_id);
                let is_drag = drag_visual.and_then(|d| d.dragging_group) == Some(gr.group_id);
                let is_hov = hover == HitTarget::GroupHeader(gr.group_id);
                canvas.fill_round_rect(gr.bounds.left as f32, gr.bounds.top as f32, rect_w(&gr.bounds), rect_h(&gr.bounds), s(6), if is_hi { gcol } else { theme.tab_hover_bg }, if is_hi { 75 } else if is_drag { 130 } else if is_hov { 255 } else { 220 });
                if is_hi || is_drag {
                    canvas.stroke_round_rect(gr.bounds.left as f32 + 0.5, gr.bounds.top as f32 + 0.5, rect_w(&gr.bounds) - 1.0, rect_h(&gr.bounds) - 1.0, s(6), 1.4, gcol, 240);
                }
                canvas.fill_circle(gr.bounds.left as f32 + s(11), center_y(&gr.bounds), s(4), gcol, 255);
                let arrow = if grp.collapsed { "▸ " } else { "▾ " };
                draw_text_ellipsis(hdc, assets.font_badge, &format!("{arrow}{}", grp.name), RECT { left: gr.bounds.left + scale(20, layout.dpi), top: gr.bounds.top, right: gr.bounds.right - scale(26, layout.dpi), bottom: gr.bounds.bottom }, theme.text_primary);
                draw_text_centered(hdc, assets.font_badge, &gr.count.to_string(), RECT { left: gr.bounds.right - scale(24, layout.dpi), top: gr.bounds.top, right: gr.bounds.right - scale(4, layout.dpi), bottom: gr.bounds.bottom }, theme.text_muted);
            }
        }
        paint_tabs_list(hdc, canvas, assets, layout, theme, lang, config, tabs, tab_favicons, host_favicons, hover, stroke, true, load_phase, drag_visual);
        if let Some(bar) = drag_visual.and_then(|d| d.drop_bar) {
            canvas.fill_round_rect(bar.left as f32, bar.top as f32, rect_w(&bar).max(2.0), rect_h(&bar).max(2.0), s(2), theme.accent, 255);
        }
        unsafe { let _ = RestoreDC(hdc, saved_dc); }
        if layout.vtab_max_scroll > 0 {
            draw_scrollbar(canvas, layout.vtab_sidebar.right - scale(6, layout.dpi), layout.vtab_list_clip.top + scale(4, layout.dpi), layout.vtab_list_clip.bottom - layout.vtab_list_clip.top - scale(8, layout.dpi), vtab_scroll, layout.vtab_max_scroll, layout.dpi, theme);
        }
    } else if layout.tab_strip.bottom > layout.tab_strip.top {
        canvas.fill_rect(0.0, layout.tab_strip.top as f32, layout.width as f32, rect_h(&layout.tab_strip), theme.tabbar_bg, 255);
        canvas.draw_line(0.0, layout.tab_strip.bottom as f32 - 0.5, layout.width as f32, layout.tab_strip.bottom as f32 - 0.5, 1.0, theme.border, 255);
        if is_horiz {
            if let Some(img) = &assets.icon_small {
                canvas.draw_image(img, layout.logo_icon.left as f32, layout.logo_icon.top as f32, rect_w(&layout.logo_icon), rect_h(&layout.logo_icon));
            }
        }
        for &(gid, ref span) in &layout.group_spans {
            if let Some(grp) = tabs.group_by_id(gid) {
                canvas.fill_round_rect(span.left as f32, span.top as f32, rect_w(span), rect_h(span).max(2.0), 1.5, grp.color(), 220);
            }
        }
        for gr in &layout.group_headers {
            if let Some(grp) = tabs.group_by_id(gr.group_id) {
                let gcol = grp.color();
                let is_hi = drag_visual.and_then(|d| d.highlight_group) == Some(gr.group_id);
                let is_drag = drag_visual.and_then(|d| d.dragging_group) == Some(gr.group_id);
                let is_hov = hover == HitTarget::GroupHeader(gr.group_id);
                let rad = rect_h(&gr.bounds) * 0.5;
                canvas.fill_round_rect(gr.bounds.left as f32, gr.bounds.top as f32, rect_w(&gr.bounds), rect_h(&gr.bounds), rad, gcol, if is_hi { 115 } else if is_hov { 76 } else if is_drag { 32 } else { 52 });
                canvas.stroke_round_rect(gr.bounds.left as f32 + 0.5, gr.bounds.top as f32 + 0.5, rect_w(&gr.bounds) - 1.0, rect_h(&gr.bounds) - 1.0, rad, if is_hi { 1.6 } else { 1.1 }, gcol, 230);
                canvas.fill_circle(gr.bounds.left as f32 + s(10), center_y(&gr.bounds), s(3), gcol, 255);
                let lbl = if grp.collapsed { format!("{} ({})", grp.name, gr.count) } else { grp.name.clone() };
                draw_text_ellipsis(hdc, assets.font_badge, &lbl, RECT { left: gr.bounds.left + scale(17, layout.dpi), top: gr.bounds.top, right: gr.bounds.right - scale(8, layout.dpi), bottom: gr.bounds.bottom }, theme.text_primary);
            }
        }
        paint_tabs_list(hdc, canvas, assets, layout, theme, lang, config, tabs, tab_favicons, host_favicons, hover, stroke, false, load_phase, drag_visual);
        if let Some(bar) = drag_visual.and_then(|d| d.drop_bar) {
            canvas.fill_round_rect(bar.left as f32, bar.top as f32, rect_w(&bar).max(2.0), rect_h(&bar).max(2.0), s(2), theme.accent, 255);
        }
        draw_icon_btn_bg(canvas, &layout.new_tab, s(6), hover == HitTarget::NewTab, theme);
        canvas.icon_plus(center_x(&layout.new_tab), center_y(&layout.new_tab), s(11), stroke, theme.text_primary, 225);
        draw_icon_btn_bg(canvas, &layout.new_private, s(6), hover == HitTarget::NewPrivateTab, theme);
        canvas.icon_flame(center_x(&layout.new_private), center_y(&layout.new_private), s(12), stroke, theme.accent_warm, 225);
        if is_horiz {
            draw_cap_buttons();
        }
    }

    if layout.bookmarks_bar.bottom > layout.bookmarks_bar.top {
        canvas.fill_rect(0.0, layout.bookmarks_bar.top as f32, layout.width as f32, rect_h(&layout.bookmarks_bar), theme.toolbar_bg, 255);
        canvas.draw_line(0.0, layout.bookmarks_bar.bottom as f32 - 0.5, layout.width as f32, layout.bookmarks_bar.bottom as f32 - 0.5, 1.0, theme.border, 255);
        for (i, (name, frc)) in layout.bookmark_folders.iter().enumerate() {
            let is_bm_dragged = drag_visual.and_then(|d| d.dragging_bm_folder) == Some(i);
            let is_bm_hl = drag_visual.and_then(|d| d.bm_highlight_folder) == Some(i);
            if is_bm_hl {
                canvas.fill_round_rect(frc.left as f32, frc.top as f32, rect_w(frc), rect_h(frc), s(6), theme.accent, 52);
                canvas.stroke_round_rect(frc.left as f32 + 0.5, frc.top as f32 + 0.5, rect_w(frc) - 1.0, rect_h(frc) - 1.0, s(6), 1.4, theme.accent, 235);
            } else if is_bm_dragged {
                canvas.fill_round_rect(frc.left as f32, frc.top as f32, rect_w(frc), rect_h(frc), s(6), theme.card_hover_bg, 120);
                canvas.stroke_round_rect(frc.left as f32 + 0.5, frc.top as f32 + 0.5, rect_w(frc) - 1.0, rect_h(frc) - 1.0, s(6), 1.0, theme.accent, 140);
            } else if hover == HitTarget::BookmarkFolder(i) {
                canvas.fill_round_rect(frc.left as f32, frc.top as f32, rect_w(frc), rect_h(frc), s(6), theme.card_hover_bg, 255);
            }
            let ic_alpha = if is_bm_dragged { 125 } else { 235 };
            if layout.bookmarks_icons_only {
                canvas.icon_folder(center_x(frc), center_y(frc), s(12), stroke * 0.9, theme.accent_warm, if is_bm_dragged { 125 } else { 240 });
            } else {
                canvas.icon_folder(frc.left as f32 + s(12), center_y(frc), s(11), stroke * 0.9, theme.accent_warm, ic_alpha);
                draw_text_ellipsis(hdc, assets.font_badge, name, RECT { left: frc.left + scale(23, layout.dpi), top: frc.top, right: frc.right - scale(6, layout.dpi), bottom: frc.bottom }, if is_bm_dragged { theme.text_muted } else { theme.text_primary });
            }
        }
        for br in &layout.bookmark_items {
            if let Some(bm) = bookmarks.items.get(br.index) {
                let is_bm_dragged = drag_visual.and_then(|d| d.dragging_bm_item) == Some(br.index);
                if is_bm_dragged {
                    canvas.fill_round_rect(br.bounds.left as f32, br.bounds.top as f32, rect_w(&br.bounds), rect_h(&br.bounds), s(6), theme.card_hover_bg, 120);
                    canvas.stroke_round_rect(br.bounds.left as f32 + 0.5, br.bounds.top as f32 + 0.5, rect_w(&br.bounds) - 1.0, rect_h(&br.bounds) - 1.0, s(6), 1.0, theme.accent, 140);
                } else if hover == HitTarget::BookmarkItem(br.index) {
                    canvas.fill_round_rect(br.bounds.left as f32, br.bounds.top as f32, rect_w(&br.bounds), rect_h(&br.bounds), s(6), theme.card_hover_bg, 255);
                }
                let bm_fav = crate::blocker::extract_host(&bm.url)
                    .and_then(|h| host_favicons.get(&h.to_ascii_lowercase()));
                if layout.bookmarks_icons_only {
                    if let Some(img) = bm_fav {
                        let fsz = s(16);
                        canvas.draw_image(img, center_x(&br.bounds) - fsz * 0.5, center_y(&br.bounds) - fsz * 0.5, fsz, fsz);
                    } else {
                        let ch = bm.title.chars().find(|c| c.is_alphanumeric()).unwrap_or('★').to_ascii_uppercase().to_string();
                        canvas.fill_round_rect(br.bounds.left as f32 + s(3), br.bounds.top as f32 + s(2), rect_w(&br.bounds) - s(6), rect_h(&br.bounds) - s(4), s(5), theme.accent, 38);
                        draw_text_centered(hdc, assets.font_badge, &ch, br.bounds, theme.accent);
                    }
                } else {
                    if let Some(img) = bm_fav {
                        let fsz = s(14);
                        canvas.draw_image(img, br.bounds.left as f32 + s(5), center_y(&br.bounds) - fsz * 0.5, fsz, fsz);
                    } else {
                        canvas.icon_star(br.bounds.left as f32 + s(11), center_y(&br.bounds), s(9), stroke * 0.85, theme.accent_warm, if is_bm_dragged { 120 } else { 220 }, true);
                    }
                    draw_text_ellipsis(hdc, assets.font_badge, &bm.title, RECT { left: br.bounds.left + scale(23, layout.dpi), top: br.bounds.top, right: br.bounds.right - scale(6, layout.dpi), bottom: br.bounds.bottom }, if is_bm_dragged { theme.text_muted } else { theme.text_primary });
                }
            }
        }
        if let Some(bar) = drag_visual.and_then(|d| d.bm_drop_bar) {
            canvas.fill_round_rect(bar.left as f32, bar.top as f32, rect_w(&bar).max(2.0), rect_h(&bar).max(2.0), s(2), theme.accent, 255);
        }
        if layout.bookmark_overflow_btn.right > layout.bookmark_overflow_btn.left {
            let orc = &layout.bookmark_overflow_btn;
            if hover == HitTarget::BookmarkOverflow {
                canvas.fill_round_rect(orc.left as f32, orc.top as f32, rect_w(orc), rect_h(orc), s(6), theme.card_hover_bg, 255);
            }
            let cx = center_x(orc);
            let cy = center_y(orc);
            let sf = layout.dpi as f32 / 96.0;
            let sz = 3.2 * sf;
            let off = 2.4 * sf;
            let col = if hover == HitTarget::BookmarkOverflow { theme.text_primary } else { theme.text_muted };
            let st = (stroke * 0.95).max(1.1);
            // Double chevron (>>)
            canvas.draw_line(cx - off - sz * 0.5, cy - sz, cx - off + sz * 0.5, cy, st, col, 240);
            canvas.draw_line(cx - off + sz * 0.5, cy, cx - off - sz * 0.5, cy + sz, st, col, 240);
            canvas.draw_line(cx + off - sz * 0.5, cy - sz, cx + off + sz * 0.5, cy, st, col, 240);
            canvas.draw_line(cx + off + sz * 0.5, cy, cx + off - sz * 0.5, cy + sz, st, col, 240);
        }
    }

    if load_fade > 0.01 && layout.content.top > 0 {
        let bar_alpha = (255.0 * load_fade).clamp(0.0, 255.0) as u8;
        let bar_h = (2.0 * layout.dpi as f32 / 96.0).max(1.5);
        let prog_w = (layout.width as f32 * load_progress.clamp(0.05, 1.0)).max(s(24));
        let bar_y = layout.content.top as f32 - bar_h;
        canvas.fill_linear_gradient_rect(0.0, bar_y, prog_w, bar_h, theme.accent, bar_alpha, theme.accent_warm, bar_alpha, 0);
    }

    if !is_maximized && layout.header_bar.bottom > 0 {
        canvas.stroke_rect(0.5, 0.5, layout.width as f32 - 1.0, layout.height as f32 - 1.0, 1.0, theme.border, 230);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_tabs_list(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    layout: &LayoutRects,
    theme: &Theme,
    lang: Lang,
    config: &AppConfig,
    tabs: &TabManager,
    tab_favicons: &HashMap<u64, GdiImage>,
    host_favicons: &HashMap<String, GdiImage>,
    hover: HitTarget,
    stroke: f32,
    is_vertical: bool,
    load_phase: f32,
    drag_visual: Option<&TabDragVisual>,
) {
    let s = |v: i32| scale(v, layout.dpi) as f32;
    let sf = |v: f32| v * layout.dpi as f32 / 96.0;
    let active_idx = tabs.active_index();
    let now = now_epoch();

    for tr in &layout.tabs {
        let tab = &tabs.tabs()[tr.tab_index];
        let is_active = tr.tab_index == active_idx;
        let is_dragged = drag_visual.and_then(|d| d.dragging_tab) == Some(tr.tab_index);
        let is_hovered = !is_dragged && (hover == HitTarget::Tab(tr.tab_index) || hover == HitTarget::TabClose(tr.tab_index) || hover == HitTarget::TabMute(tr.tab_index));
        let x = tr.bounds.left as f32;
        let y = tr.bounds.top as f32;
        let w = rect_w(&tr.bounds);
        let h = rect_h(&tr.bounds);
        let accent = tab.group_id.and_then(|gid| tabs.group_by_id(gid).map(|g| g.color())).unwrap_or(if tab.is_private { theme.accent_warm } else { theme.accent });

        if tr.is_pinned_tile && layout.vtab_collapsed {
            let r = w * 0.5;
            if is_active {
                canvas.fill_round_rect(x, y, w, h, r, theme.tab_active_bg, if is_dragged { 130 } else { 255 });
                canvas.stroke_gradient_round_rect(x + 0.75, y + 0.75, w - 1.5, h - 1.5, r, 1.6, accent, theme.accent_warm, 255);
            } else if is_hovered {
                canvas.fill_round_rect(x, y, w, h, r, theme.tab_hover_bg, 235);
            } else if tab.group_id.is_some() {
                canvas.stroke_circle(x + r, y + r, r - 0.75, 1.4, accent, 200);
            }
            if tab.is_loading {
                let orbit_r = s(8);
                canvas.draw_comet_ring_loader(x + r, y + r, orbit_r, load_phase, stroke * 1.25, theme.border);
            } else if is_newtab_url(&tab.url) {
                if tab.is_private {
                    canvas.icon_flame(x + r, y + r, s(15), stroke, theme.accent_warm, 250);
                } else if let Some(img) = &assets.icon_small {
                    canvas.draw_image(img, x + (w - s(20)) * 0.5, y + (h - s(20)) * 0.5, s(20), s(20));
                }
            } else if tab.url.starts_with("kryon://settings") {
                canvas.icon_settings(x + r, y + r, s(15), stroke, if is_active { theme.accent } else { theme.text_primary }, 245);
            } else if tab.url.starts_with("kryon://extensions") {
                canvas.icon_puzzle(x + r, y + r, s(15), stroke, if is_active { theme.accent } else { theme.text_primary }, 245);
            } else if let Some(img) = tab_favicons.get(&tab.id).or_else(|| crate::blocker::extract_host(&tab.url).and_then(|h| host_favicons.get(&h.to_ascii_lowercase()))) {
                let fsz = s(20);
                canvas.draw_image(img, x + (w - fsz) * 0.5, y + (h - fsz) * 0.5, fsz, fsz);
            } else {
                let ch = tab.display_title().chars().find(|c| c.is_alphanumeric()).unwrap_or('K').to_ascii_uppercase().to_string();
                draw_text_centered(hdc, assets.font_ui_bold, &ch, tr.bounds, if is_active { accent } else { theme.text_primary });
            }
            // Sleeping crescent badge on collapsed vertical icon tiles
            if tab.is_sleeping && !is_active && !tab.is_loading {
                let mx = x + w - sf(7.0);
                let my = y + h - sf(7.0);
                canvas.fill_circle(mx, my, sf(5.8), theme.toolbar_bg, 245);
                canvas.icon_theme(mx, my, sf(8.5), stroke * 0.8, theme.accent_secondary, 235, true);
            }
            // Top-left circular close badge on hover (Firefox style)
            if is_hovered && tr.close.right > tr.close.left {
                let ccx = center_x(&tr.close);
                let ccy = center_y(&tr.close);
                let cr = rect_w(&tr.close) * 0.5;
                let close_hov = hover == HitTarget::TabClose(tr.tab_index);
                canvas.fill_circle(ccx, ccy, cr, if close_hov { theme.danger } else { theme.toolbar_bg }, 252);
                canvas.stroke_circle(ccx, ccy, cr - 0.5, 1.0, if close_hov { theme.danger } else { theme.border }, 250);
                canvas.icon_close(ccx, ccy, sf(6.5), stroke * 0.9, if close_hov { Rgb::new(0xFF, 0xFF, 0xFF) } else { theme.text_primary }, 255);
            }
            continue;
        }

        // Firefox-style full-pill active & hover geometry for Horizontal, Safari, and Vertical Expanded tabs
        let radius = h * 0.5;
        if is_active {
            canvas.fill_round_rect(x, y, w, h, radius, theme.tab_active_bg, if is_dragged { 140 } else { 255 });
            canvas.stroke_gradient_round_rect(x + 0.75, y + 0.75, w - 1.5, h - 1.5, radius, 1.5, accent, theme.accent_warm, if is_dragged { 170 } else { 255 });
        } else if is_dragged {
            canvas.fill_round_rect(x, y, w, h, radius, theme.tab_hover_bg, 140);
            canvas.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.2, accent, 200);
        } else if is_hovered {
            canvas.fill_round_rect(x, y, w, h, radius, theme.tab_hover_bg, 235);
        }

        if tr.is_pinned_tile {
            if !is_active && !is_hovered { canvas.fill_round_rect(x, y, w, h, radius, theme.card_bg, 190); }
            if let Some(img) = tab_favicons.get(&tab.id).or_else(|| crate::blocker::extract_host(&tab.url).and_then(|h| host_favicons.get(&h.to_ascii_lowercase()))) {
                let fsz = s(16);
                canvas.draw_image(img, x + (w - fsz) * 0.5, y + (h - fsz) * 0.5, fsz, fsz);
            } else {
                let ch = tab.display_title().chars().find(|c| c.is_alphanumeric()).unwrap_or('K').to_ascii_uppercase().to_string();
                draw_text_centered(hdc, assets.font_ui_bold, &ch, tr.bounds, if is_active { theme.accent } else { theme.text_primary });
            }
            canvas.fill_circle(x + w - s(7), y + s(7), sf(2.5), accent, 220);
            continue;
        }

        let ember_badge = if tab.is_private && !is_active && config.ember_timeout_mins > 0 {
            let rem = (config.ember_timeout_mins as u64 * 60).saturating_sub(now.saturating_sub(tab.last_active_epoch)).div_ceil(60);
            Some(format!("{rem}m"))
        } else {
            None
        };

        let show_close = is_active || is_hovered || (!is_vertical && w >= s(110));
        let mut right_edge = if let Some(mr) = tr.mute {
            mr.left - scale(3, layout.dpi)
        } else if show_close && tr.close.right > tr.close.left {
            tr.close.left - scale(4, layout.dpi)
        } else {
            tr.bounds.right - scale(10, layout.dpi)
        };
        if let Some(ref badge) = ember_badge {
            let bw = scale(26, layout.dpi);
            let brc = RECT { left: right_edge - bw, top: tr.bounds.top + scale(4, layout.dpi), right: right_edge, bottom: tr.bounds.bottom - scale(4, layout.dpi) };
            canvas.fill_round_rect(brc.left as f32, brc.top as f32, rect_w(&brc), rect_h(&brc), s(5), theme.accent_warm, 45);
            draw_text_centered(hdc, assets.font_badge, badge, brc, theme.accent_warm);
            right_edge = brc.left - scale(4, layout.dpi);
        }

        // Tab favicon / emblem / orbital loading spinner / sleeping crescent
        let fav_x = x + s(if is_vertical { 11 } else { 10 });
        let fav_cx = fav_x + s(7);
        let fav_cy = y + h * 0.5;
        let is_sleeping_dim = tab.is_sleeping && !is_active && !tab.is_loading;
        if tab.is_loading {
            let orbit_r = sf(6.0);
            canvas.draw_comet_ring_loader(fav_cx, fav_cy, orbit_r, load_phase, stroke * 1.15, theme.border);
        } else if is_sleeping_dim {
            canvas.icon_theme(fav_cx, fav_cy, s(12), stroke * 0.9, theme.accent_secondary, 220, true);
        } else if is_newtab_url(&tab.url) {
            if let Some(img) = &assets.icon_small {
                canvas.draw_image(img, fav_x, y + (h - s(15)) * 0.5, s(15), s(15));
            }
        } else if tab.url.starts_with("kryon://settings") {
            canvas.icon_settings(fav_cx, fav_cy, s(12), stroke, accent, 240);
        } else if tab.url.starts_with("kryon://extensions") {
            canvas.icon_puzzle(fav_cx, fav_cy, s(12), stroke, accent, 240);
        } else if let Some(img) = tab_favicons.get(&tab.id).or_else(|| crate::blocker::extract_host(&tab.url).and_then(|h| host_favicons.get(&h.to_ascii_lowercase()))) {
            let fsz = s(15);
            canvas.draw_image(img, fav_x, y + (h - fsz) * 0.5, fsz, fsz);
        } else {
            canvas.fill_circle(fav_x + s(6), fav_cy, sf(3.0), if tab.is_sleeping && !is_active { theme.text_muted } else { accent }, if is_active || tab.is_loading { 255 } else if tab.is_sleeping { 80 } else { 150 });
        }

        let inner_l = tr.bounds.left + scale(if is_vertical { 32 } else { 30 }, layout.dpi);
        if right_edge > inner_l + 8 {
            let text_rc = RECT { left: inner_l, top: tr.bounds.top, right: right_edge, bottom: tr.bounds.bottom };
            let tab_lbl = if is_newtab_url(&tab.url) {
                if tab.is_private { crate::i18n::tr(lang, "ember_tab") } else { crate::i18n::tr(lang, "new_tab") }
            } else if tab.url.starts_with("kryon://settings") {
                crate::i18n::tr(lang, "settings")
            } else if tab.url.starts_with("kryon://extensions") {
                crate::i18n::tr(lang, "extensions")
            } else {
                tab.display_title()
            };
            let title_col = if is_sleeping_dim && !is_hovered {
                theme.text_muted
            } else if is_active || is_hovered {
                theme.text_primary
            } else {
                theme.text_muted
            };
            draw_text_ellipsis(hdc, if is_active { assets.font_ui_bold } else { assets.font_ui_sm }, tab_lbl, text_rc, title_col);
        }

        if let Some(mr) = tr.mute {
            canvas.icon_speaker(center_x(&mr), center_y(&mr), s(10), stroke, if tab.is_muted { theme.accent_warm } else { theme.accent }, 255, tab.is_muted);
        }
        if show_close && tr.close.right > tr.close.left {
            let ccx = center_x(&tr.close);
            let ccy = center_y(&tr.close);
            if hover == HitTarget::TabClose(tr.tab_index) { canvas.fill_circle(ccx, ccy, s(8), theme.border, 230); }
            let x_alpha = if is_active || is_hovered { 255 } else { 145 };
            canvas.icon_close(ccx, ccy, sf(7.5), stroke, if hover == HitTarget::TabClose(tr.tab_index) { theme.text_primary } else { theme.text_muted }, x_alpha);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_start_page(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    layout: &LayoutRects,
    theme: &Theme,
    lang: Lang,
    config: &AppConfig,
    bookmarks: &BookmarkStore,
    custom_wp_img: Option<&GdiImage>,
    hover: HitTarget,
    is_private: bool,
    memory_ratio: f32,
) {
    let s = |v: i32| scale(v, layout.dpi) as f32;
    let si = |v: i32| scale(v, layout.dpi);
    let stroke = (1.45 * layout.dpi as f32 / 96.0).max(1.2);

    let cw = rect_w(&layout.content);
    let ch = rect_h(&layout.content);
    if cw <= 10.0 || ch <= 10.0 { return; }

    let saved = unsafe { SaveDC(hdc) };
    unsafe { let _ = IntersectClipRect(hdc, layout.content.left, layout.content.top, layout.content.right, layout.content.bottom); }

    // 1. Full-bleed scenic procedural wallpaper (Image 1)
    let wp_id = if is_private && config.wallpaper_id == "cosmic_horizon" { "nebula" } else { config.wallpaper_id.as_str() };
    paint_wallpaper(canvas, layout.content, wp_id, custom_wp_img, theme, config.living_wallpaper, memory_ratio);

    let on_wp_fg = if wp_id == "blank" && !theme.is_dark { theme.text_primary } else { Rgb::new(0xFA, 0xFA, 0xFD) };
    let on_wp_sub = if wp_id == "blank" && !theme.is_dark { theme.text_muted } else { Rgb::new(0xE2, 0xE8, 0xF0) };

    let lt = unsafe { GetLocalTime() };
    let sr = &layout.start_search;
    let on_wallpaper = !(wp_id == "blank" && !theme.is_dark);
    let shadow_col = Rgb::new(0x09, 0x07, 0x11);
    let gy = sr.top - si(44);

    // 2. Clock (centered above greeting & search bar — large & crisp)
    if config.show_clock {
        let time_str = if config.clock_12h {
            let h12 = match lt.wHour % 12 { 0 => 12, h => h };
            format!("{}:{:02}", h12, lt.wMinute)
        } else {
            format!("{:02}:{:02}", lt.wHour, lt.wMinute)
        };
        let clock_h = si(104);
        let clock_bottom = if config.show_greeting { gy - si(2) } else { sr.top - si(22) };
        let clock_y = clock_bottom - clock_h;
        if on_wallpaper {
            draw_text_centered(
                hdc,
                assets.font_clock,
                &time_str,
                RECT { left: layout.content.left, top: clock_y + si(2), right: layout.content.right, bottom: clock_y + clock_h + si(2) },
                shadow_col,
            );
        }
        draw_text_centered(
            hdc,
            assets.font_clock,
            &time_str,
            RECT { left: layout.content.left, top: clock_y, right: layout.content.right, bottom: clock_y + clock_h },
            on_wp_fg,
        );
    }

    // 3. Personalized greeting + full date
    if config.show_greeting {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "Explorer".to_string());
        let greet = if is_private {
            tr(lang, "ember_private_session").to_string()
        } else if lt.wHour < 12 {
            format!("{}, {user}", tr(lang, "greet_morning"))
        } else if lt.wHour < 18 {
            format!("{}, {user}", tr(lang, "greet_afternoon"))
        } else {
            format!("{}, {user}", tr(lang, "greet_evening"))
        };
        let dow_key = match lt.wDayOfWeek {
            0 => "dow_0", 1 => "dow_1", 2 => "dow_2", 3 => "dow_3", 4 => "dow_4", 5 => "dow_5", _ => "dow_6",
        };
        let mon_key = match lt.wMonth {
            1 => "mon_1", 2 => "mon_2", 3 => "mon_3", 4 => "mon_4", 5 => "mon_5", 6 => "mon_6",
            7 => "mon_7", 8 => "mon_8", 9 => "mon_9", 10 => "mon_10", 11 => "mon_11", _ => "mon_12",
        };
        let dow = tr(lang, dow_key);
        let mon = tr(lang, mon_key);
        let date_str = match lang {
            Lang::Zh => format!("{}年{}{}日 {dow}", lt.wYear, mon, lt.wDay),
            Lang::Ja => format!("{}年{}{}日 ({dow})", lt.wYear, mon, lt.wDay),
            Lang::Ko => format!("{}년 {} {}일 {dow}", lt.wYear, mon, lt.wDay),
            Lang::En => format!("{dow}, {mon} {}, {}", lt.wDay, lt.wYear),
            _ => format!("{dow}, {} {mon} {}", lt.wDay, lt.wYear),
        };
        let line = format!("{greet}  ·  {date_str}");
        if on_wallpaper {
            draw_text_centered(
                hdc,
                assets.font_ui_sm,
                &line,
                RECT { left: layout.content.left, top: gy + si(1), right: layout.content.right, bottom: gy + si(27) },
                shadow_col,
            );
        }
        draw_text_centered(hdc, assets.font_ui_sm, &line, RECT { left: layout.content.left, top: gy, right: layout.content.right, bottom: gy + si(26) }, on_wp_sub);
    }

    // 4. Centered KryonWeb Hero Search Pill (backed by real `start_edit_hwnd`)
    let pill_bg = if wp_id == "blank" && !theme.is_dark { Rgb::new(0xFF, 0xFF, 0xFF) } else { Rgb::new(0x1E, 0x18, 0x2B) };
    let hov_s = hover == HitTarget::StartSearch || hover == HitTarget::StartSearchSubmit;
    canvas.fill_round_rect(sr.left as f32, sr.top as f32, rect_w(sr), rect_h(sr), rect_h(sr) * 0.5, pill_bg, 255);
    canvas.stroke_gradient_round_rect(
        sr.left as f32 + 0.5,
        sr.top as f32 + 0.5,
        rect_w(sr) - 1.0,
        rect_h(sr) - 1.0,
        rect_h(sr) * 0.5,
        if hov_s { 1.6 } else { 1.3 },
        theme.accent_warm,
        theme.accent,
        if hov_s { 255 } else { 215 },
    );
    if let Some(img) = &assets.icon_small {
        canvas.draw_image(img, sr.left as f32 + s(13), center_y(sr) - s(12), s(24), s(24));
    }
    let sbtn = &layout.start_search_btn;
    if hover == HitTarget::StartSearchSubmit {
        canvas.fill_circle(center_x(sbtn), center_y(sbtn), s(14), theme.accent, 52);
    }
    let search_ic_col = if wp_id == "blank" && !theme.is_dark { theme.text_muted } else { Rgb::new(0xE2, 0xE8, 0xF0) };
    canvas.icon_search(center_x(sbtn), center_y(sbtn), s(13), stroke, search_ic_col, 235);

    // 5. Optional Start Page Bookmarks Row
    for br in &layout.start_bookmarks {
        if let Some(bm) = bookmarks.items.get(br.index) {
            let hov = hover == HitTarget::StartBookmark(br.index);
            canvas.fill_round_rect(br.bounds.left as f32, br.bounds.top as f32, rect_w(&br.bounds), rect_h(&br.bounds), s(9), Rgb::new(0x16, 0x12, 0x22), if hov { 230 } else { 180 });
            canvas.stroke_round_rect(br.bounds.left as f32 + 0.5, br.bounds.top as f32 + 0.5, rect_w(&br.bounds) - 1.0, rect_h(&br.bounds) - 1.0, s(9), 1.0, if hov { theme.accent } else { Rgb::new(0x40, 0x38, 0x52) }, 210);
            draw_text_centered(hdc, assets.font_badge, &bm.title, br.bounds, Rgb::new(0xF1, 0xF5, 0xF9));
        }
    }

    // 6. Bottom-left Ember tab pill & Bottom-right Wallpaper pill (Image 1)
    if config.show_bottom_buttons {
        let eb = &layout.ember_bottom_btn;
        let e_hov = hover == HitTarget::EmberBottomBtn;
        canvas.fill_round_rect(eb.left as f32, eb.top as f32, rect_w(eb), rect_h(eb), rect_h(eb) * 0.5, Rgb::new(0x14, 0x11, 0x1C), if e_hov { 235 } else { 195 });
        canvas.stroke_round_rect(eb.left as f32 + 0.5, eb.top as f32 + 0.5, rect_w(eb) - 1.0, rect_h(eb) - 1.0, rect_h(eb) * 0.5, 1.0, if e_hov { theme.accent_warm } else { Rgb::new(0x36, 0x30, 0x45) }, 220);
        canvas.icon_flame(eb.left as f32 + s(18), center_y(eb), s(12), stroke, theme.accent_warm, 255);
        draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "ember_tab"), RECT { left: eb.left + si(30), top: eb.top, right: eb.right - si(10), bottom: eb.bottom }, Rgb::new(0xF8, 0xFA, 0xFC));

        let wb = &layout.wallpaper_bottom_btn;
        let w_hov = hover == HitTarget::WallpaperBottomBtn;
        canvas.fill_round_rect(wb.left as f32, wb.top as f32, rect_w(wb), rect_h(wb), rect_h(wb) * 0.5, Rgb::new(0x14, 0x11, 0x1C), if w_hov { 235 } else { 195 });
        canvas.stroke_round_rect(wb.left as f32 + 0.5, wb.top as f32 + 0.5, rect_w(wb) - 1.0, rect_h(wb) - 1.0, rect_h(wb) * 0.5, 1.0, if w_hov { theme.accent } else { Rgb::new(0x36, 0x30, 0x45) }, 220);
        canvas.icon_palette(wb.left as f32 + s(18), center_y(wb), s(12), stroke, theme.accent_warm, 255);
        draw_text_ellipsis(hdc, assets.font_ui_sm, tr(lang, "wallpaper"), RECT { left: wb.left + si(30), top: wb.top, right: wb.right - si(10), bottom: wb.bottom }, Rgb::new(0xF8, 0xFA, 0xFC));
    }

    unsafe { let _ = RestoreDC(hdc, saved); }
}

pub fn draw_scrollbar(canvas: &Canvas, x: i32, y: i32, track_h: i32, scroll: i32, max_scroll: i32, dpi: u32, theme: &Theme) {
    if max_scroll <= 0 || track_h <= 20 { return; }
    let w = scale(4, dpi).max(3) as f32;
    canvas.fill_round_rect(x as f32, y as f32, w, track_h as f32, w * 0.5, theme.border, 90);
    let thumb_h = ((track_h as f32 / (track_h + max_scroll) as f32) * track_h as f32).max(scale(28, dpi) as f32).min(track_h as f32);
    let ratio = (scroll as f32 / max_scroll as f32).clamp(0.0, 1.0);
    canvas.fill_round_rect(x as f32, y as f32 + ratio * (track_h as f32 - thumb_h), w, thumb_h, w * 0.5, theme.accent, 185);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// Toast in-app di bagian bawah tengah dengan warna semantik GitHub Dark (menggantikan MessageBox OS).
#[allow(clippy::too_many_arguments)]
pub fn paint_toast(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    win_w: i32,
    win_h: i32,
    message: &str,
    kind: ToastKind,
    dpi: u32,
    _theme: &Theme,
) {
    let s = |v: i32| scale(v, dpi);
    let tw = (crate::brand_ui::measure_text_width(hdc, assets.font_ui_sm, message) + s(44))
        .clamp(s(220), (win_w - s(48)).max(s(220)));
    let th = s(38);
    let x = (win_w - tw) / 2;
    let y = (win_h - th - s(24)).max(s(64));
    let accent = match kind {
        ToastKind::Success => Rgb::new(0x3F, 0xB9, 0x50),
        ToastKind::Info => Rgb::new(0x58, 0xA6, 0xFF),
        ToastKind::Warning => Rgb::new(0xE3, 0xB3, 0x41),
        ToastKind::Error => Rgb::new(0xF8, 0x51, 0x49),
    };
    canvas.fill_round_rect(x as f32, y as f32, tw as f32, th as f32, s(10) as f32, Rgb::new(0x16, 0x1B, 0x22), 246);
    canvas.stroke_round_rect(x as f32 + 0.5, y as f32 + 0.5, tw as f32 - 1.0, th as f32 - 1.0, s(10) as f32, 1.2, accent, 230);
    canvas.fill_round_rect((x + s(12)) as f32, (y + s(11)) as f32, s(4) as f32, (th - s(22)) as f32, 2.0, accent, 255);
    draw_text_ellipsis(
        hdc,
        assets.font_ui_sm,
        message,
        RECT { left: x + s(24), top: y, right: x + tw - s(14), bottom: y + th },
        Rgb::new(0xE6, 0xED, 0xF3),
    );
}

/// Tooltip ringkas khusus tombol icon-only (AGENTS.md Section 4).
#[allow(dead_code)]
pub fn tooltip_for_hover(
    layout: &LayoutRects,
    tabs: &TabManager,
    bookmarks: &BookmarkStore,
    extensions: &ExtensionStore,
    account: Option<&crate::sync::AccountProfile>,
    lang: Lang,
    hover: HitTarget,
) -> Option<(String, RECT, bool)> {
    let (label, anchor): (String, RECT) = match hover {
        HitTarget::VerticalToggle => (
            if layout.vertical_tabs {
                if layout.vtab_collapsed { tr(lang, "tt_expand_vtabs") } else { tr(lang, "tt_collapse_vtabs") }
            } else {
                tr(lang, "tt_toggle_panel")
            }.to_string(),
            layout.vertical_toggle,
        ),
        HitTarget::VerticalCollapseToggle => (
            if layout.vtab_collapsed { tr(lang, "tt_expand_vtabs") } else { tr(lang, "tt_collapse_icons") }.to_string(),
            layout.vtab_collapse_btn,
        ),
        HitTarget::Back => (tr(lang, "tt_back").into(), layout.back),
        HitTarget::Forward => (tr(lang, "tt_forward").into(), layout.forward),
        HitTarget::Home => (tr(lang, "tb_home").into(), layout.home),
        HitTarget::AdBlock => (tr(lang, "tt_adblock").into(), layout.adblock),
        HitTarget::ZoomPill => (tr(lang, "tt_zoom_reset").into(), layout.zoom_pill),
        HitTarget::AddToTaskbar => (tr(lang, "tt_add_taskbar").into(), layout.add_to_taskbar),
        HitTarget::OpenInMainBrowser => (tr(lang, "tt_open_in_kryon").into(), layout.add_to_taskbar),
        HitTarget::QuickTranslateBtn => (tr(lang, "tt_quick_translate").into(), layout.quick_translate),
        HitTarget::CopyUrlBtn => (tr(lang, "tb_copy_addr").into(), layout.copy_url_btn),
        HitTarget::BookmarkStar => (tr(lang, "tt_bookmark_page").into(), layout.bookmark_star),
        HitTarget::Reload => (if tabs.active().is_loading { "Stop loading".into() } else { tr(lang, "tt_reload").into() }, layout.reload),
        HitTarget::PinnedExtension(idx) => {
            let (_, prc) = layout.pinned_extensions.iter().find(|(i, _)| *i == idx)?;
            let ext = extensions.items.get(idx)?;
            (ext.name.clone(), *prc)
        }
        HitTarget::ExtensionsBtn => (tr(lang, "extensions").into(), layout.extensions_btn),
        HitTarget::VpnBtn => ("WireGuard VPN".into(), layout.vpn_btn),
        HitTarget::ProfileBtn => (
            account.map(|a| a.display_name().to_string()).unwrap_or_else(|| tr(lang, "tt_profile").to_string()),
            layout.profile_btn,
        ),
        HitTarget::MediaBtn => (tr(lang, "tt_mini_player").into(), layout.media_btn),
        HitTarget::HistoryBtn => (tr(lang, "tt_history").into(), layout.history_btn),
        HitTarget::DownloadsBtn => (tr(lang, "tt_downloads").into(), layout.downloads_btn),
        HitTarget::BookmarkFolder(i) if layout.bookmarks_icons_only => {
            let (name, rc) = layout.bookmark_folders.get(i)?;
            (name.clone(), *rc)
        }
        HitTarget::BookmarkItem(i) if layout.bookmarks_icons_only => {
            let bm = bookmarks.items.get(i)?;
            let br = layout.bookmark_items.iter().find(|b| b.index == i)?;
            (bm.title.clone(), br.bounds)
        }
        HitTarget::BookmarkOverflow => (tr(lang, "tt_more_bookmarks").into(), layout.bookmark_overflow_btn),
        HitTarget::Menu => (tr(lang, "tt_menu").into(), layout.menu),
        HitTarget::WinMin => (tr(lang, "tt_minimize").into(), layout.win_min),
        HitTarget::WinMax => (tr(lang, "tt_maximize").into(), layout.win_max),
        HitTarget::WinClose => (tr(lang, "tt_close").into(), layout.win_close),
        HitTarget::NewTab => (tr(lang, "tt_new_tab").into(), layout.new_tab),
        HitTarget::NewPrivateTab => (tr(lang, "tt_ember_tab").into(), layout.new_private),
        _ => return None,
    };
    if anchor.right <= anchor.left { return None; }
    Some((label, anchor, false))
}

#[allow(dead_code, clippy::too_many_arguments)]
pub fn paint_tooltip(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    layout: &LayoutRects,
    bookmarks: &BookmarkStore,
    extensions: &ExtensionStore,
    hover: HitTarget,
    dpi: u32,
    theme: &Theme,
) {
    let (label, anchor) = match hover {
        HitTarget::VerticalToggle => (
            if layout.vertical_tabs {
                if layout.vtab_collapsed { "Expand vertical tabs" } else { "Collapse vertical tabs" }
            } else {
                "Toggle side panel"
            },
            layout.vertical_toggle,
        ),
        HitTarget::VerticalCollapseToggle => (
            if layout.vtab_collapsed { "Expand vertical tabs" } else { "Collapse to circular icons" },
            layout.vtab_collapse_btn,
        ),
        HitTarget::Back => ("Back (Alt+Left)", layout.back),
        HitTarget::Forward => ("Forward (Alt+Right)", layout.forward),
        HitTarget::Home => ("Home", layout.home),
        HitTarget::AdBlock => ("Ad & tracker shield", layout.adblock),
        HitTarget::QuickTranslateBtn => ("Quick translate", layout.quick_translate),
        HitTarget::CopyUrlBtn => ("Copy address", layout.copy_url_btn),
        HitTarget::BookmarkStar => ("Bookmark this page (Ctrl+D)", layout.bookmark_star),
        HitTarget::Reload => ("Reload (F5)", layout.reload),
        HitTarget::PinnedExtension(idx) => {
            let Some((_, prc)) = layout.pinned_extensions.iter().find(|(i, _)| *i == idx) else { return };
            let Some(ext) = extensions.items.get(idx) else { return };
            (ext.name.as_str(), *prc)
        }
        HitTarget::ExtensionsBtn => ("Extensions", layout.extensions_btn),
        HitTarget::VpnBtn => ("WireGuard VPN", layout.vpn_btn),
        HitTarget::MediaBtn => ("Mini player", layout.media_btn),
        HitTarget::HistoryBtn => ("History (Ctrl+H)", layout.history_btn),
        HitTarget::DownloadsBtn => ("Downloads (Ctrl+J)", layout.downloads_btn),
        HitTarget::BookmarkFolder(i) if layout.bookmarks_icons_only => {
            let Some((name, rc)) = layout.bookmark_folders.get(i) else { return };
            (name.as_str(), *rc)
        }
        HitTarget::BookmarkItem(i) if layout.bookmarks_icons_only => {
            let Some(bm) = bookmarks.items.get(i) else { return };
            let Some(br) = layout.bookmark_items.iter().find(|b| b.index == i) else { return };
            (bm.title.as_str(), br.bounds)
        }
        HitTarget::BookmarkOverflow => ("More bookmarks", layout.bookmark_overflow_btn),
        HitTarget::Menu => ("Menu", layout.menu),
        HitTarget::WinMin => ("Minimize", layout.win_min),
        HitTarget::WinMax => ("Maximize / Restore", layout.win_max),
        HitTarget::WinClose => ("Close", layout.win_close),
        HitTarget::NewTab => ("New tab (Ctrl+T)", layout.new_tab),
        HitTarget::NewPrivateTab => ("Ember tab (Ctrl+Shift+E)", layout.new_private),
        _ => return,
    };
    if anchor.right <= anchor.left {
        return;
    }
    let s = |v: i32| scale(v, dpi);
    let tw = ((label.len() as i32) * s(6) + s(22)).max(s(64));
    let th = s(24);
    let cx = (anchor.left + anchor.right) / 2;
    let x = (cx - tw / 2).clamp(s(6), (layout.width - tw - s(6)).max(s(6)));
    let y = (anchor.bottom + s(6)).min((layout.height - th - s(6)).max(0));
    canvas.fill_round_rect(x as f32, y as f32, tw as f32, th as f32, s(6) as f32, theme.toolbar_bg, 245);
    canvas.stroke_round_rect(x as f32 + 0.5, y as f32 + 0.5, tw as f32 - 1.0, th as f32 - 1.0, s(6) as f32, 1.0, theme.border, 240);
    draw_text_centered(hdc, assets.font_badge, label, RECT { left: x, top: y, right: x + tw, bottom: y + th }, theme.text_primary);
}

/// Tooltip nama tab saat sidebar vertikal dilipat menjadi ikon bulat.
#[allow(dead_code, clippy::too_many_arguments)]
pub fn paint_collapsed_tab_tooltip(
    hdc: HDC,
    canvas: &Canvas,
    assets: &GfxAssets,
    layout: &LayoutRects,
    tabs: &TabManager,
    hover: HitTarget,
    dpi: u32,
    theme: &Theme,
) {
    if !layout.vtab_collapsed {
        return;
    }
    let HitTarget::Tab(idx) = hover else { return };
    let Some(tab) = tabs.tabs().get(idx) else { return };
    let Some(tr) = layout.tabs.iter().find(|t| t.tab_index == idx) else { return };
    let label = tab.display_title();
    let s = |v: i32| scale(v, dpi);
    let tw = ((label.len() as i32) * s(6) + s(24)).clamp(s(64), s(260));
    let th = s(26);
    let x = tr.bounds.right + s(10);
    let y = (tr.bounds.top + tr.bounds.bottom - th) / 2;
    canvas.fill_round_rect(x as f32, y as f32, tw as f32, th as f32, s(7) as f32, theme.toolbar_bg, 246);
    canvas.stroke_round_rect(x as f32 + 0.5, y as f32 + 0.5, tw as f32 - 1.0, th as f32 - 1.0, s(7) as f32, 1.0, theme.border, 240);
    draw_text_ellipsis(hdc, assets.font_badge, label, RECT { left: x + s(10), top: y, right: x + tw - s(8), bottom: y + th }, theme.text_primary);
}

fn draw_icon_btn_bg(canvas: &Canvas, rc: &RECT, radius: f32, hovered: bool, theme: &Theme) {
    if hovered {
        canvas.fill_round_rect(rc.left as f32, rc.top as f32, rect_w(rc), rect_h(rc), radius, theme.tab_hover_bg, 255);
    }
}

#[inline] fn center_x(r: &RECT) -> f32 { (r.left + r.right) as f32 * 0.5 }
#[inline] fn center_y(r: &RECT) -> f32 { (r.top + r.bottom) as f32 * 0.5 }
#[inline] fn rect_w(r: &RECT) -> f32 { (r.right - r.left) as f32 }
#[inline] fn rect_h(r: &RECT) -> f32 { (r.bottom - r.top) as f32 }
