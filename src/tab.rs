use crate::config::INTERNAL_NEWTAB;
use crate::theme::Rgb;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CLOSED_HISTORY: usize = 25;

pub const GROUP_COLORS: &[Rgb] = &[
    Rgb::new(0x38, 0xBD, 0xF8), // Cyan
    Rgb::new(0xA8, 0x55, 0xF7), // Purple
    Rgb::new(0x10, 0xB9, 0x81), // Emerald
    Rgb::new(0xF5, 0x9E, 0x0B), // Amber
    Rgb::new(0xF4, 0x3F, 0x5E), // Rose
    Rgb::new(0x63, 0x66, 0xF1), // Indigo
];

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct TabGroup {
    pub id: u32,
    pub name: String,
    pub color_idx: usize,
    pub collapsed: bool,
}

impl TabGroup {
    pub fn color(&self) -> Rgb {
        GROUP_COLORS[self.color_idx % GROUP_COLORS.len()]
    }
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_private: bool,
    pub is_pinned: bool,
    pub group_id: Option<u32>,
    pub is_playing_audio: bool,
    pub is_muted: bool,
    pub is_sleeping: bool,
    pub blocked_count: u32,
    pub last_active_epoch: u64,
    pub zoom_pct: u32,
}

pub fn step_zoom_pct(current: u32, zoom_in: bool) -> u32 {
    if zoom_in {
        ((current / 10) * 10 + 10).clamp(25, 500)
    } else if current <= 30 {
        25
    } else {
        ((current.saturating_sub(1) / 10) * 10).clamp(25, 500)
    }
}

impl Tab {
    pub fn display_title(&self) -> &str {
        if !self.title.trim().is_empty() {
            &self.title
        } else if self.url == INTERNAL_NEWTAB {
            if self.is_private {
                "Private Tab"
            } else {
                "New Tab"
            }
        } else {
            &self.url
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClosedTab {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    pub is_pinned: bool,
    #[serde(default)]
    pub group_name: Option<String>,
    #[serde(default)]
    pub group_color: usize,
    #[serde(default)]
    pub group_collapsed: bool,
}

pub fn load_session(path: &Path) -> Vec<SessionTab> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_session(path: &Path, items: &[SessionTab]) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::config::atomic_write(path, json.as_bytes())
}

#[derive(Debug)]
pub struct TabManager {
    tabs: Vec<Tab>,
    groups: Vec<TabGroup>,
    active_index: usize,
    next_id: u64,
    next_group_id: u32,
    closed_history: Vec<ClosedTab>,
}

impl TabManager {
    pub fn new(initial_url: Option<String>) -> Self {
        Self::new_with_mode(initial_url, false)
    }

    pub fn new_with_mode(initial_url: Option<String>, is_private: bool) -> Self {
        let mut mgr = Self {
            tabs: Vec::new(),
            groups: Vec::new(),
            active_index: 0,
            next_id: 1,
            next_group_id: 1,
            closed_history: Vec::new(),
        };
        let url = initial_url.unwrap_or_else(|| INTERNAL_NEWTAB.to_string());
        mgr.new_tab(url, is_private);
        mgr
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    pub fn groups(&self) -> &[TabGroup] {
        &self.groups
    }

    pub fn group_by_id(&self, id: u32) -> Option<&TabGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active_index]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active_index]
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn by_id_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn find_index_by_id(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub fn new_tab(&mut self, url: String, is_private: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let title = if url == INTERNAL_NEWTAB {
            if is_private {
                "Private Tab".to_string()
            } else {
                "New Tab".to_string()
            }
        } else {
            url.clone()
        };
        self.tabs.push(Tab {
            id,
            title,
            url,
            is_loading: false,
            can_go_back: false,
            can_go_forward: false,
            is_private,
            is_pinned: false,
            group_id: None,
            is_playing_audio: false,
            is_muted: false,
            is_sleeping: false,
            blocked_count: 0,
            last_active_epoch: now_epoch(),
            zoom_pct: 100,
        });
        self.active_index = self.tabs.len() - 1;
        id
    }

    pub fn duplicate_tab(&mut self, index: usize) -> Option<u64> {
        let src = self.tabs.get(index)?.clone();
        let id = self.next_id;
        self.next_id += 1;
        let is_pinned = src.is_pinned;
        let insert_idx = if is_pinned {
            self.pinned_count()
        } else {
            (index + 1).min(self.tabs.len())
        };
        let group_id = if is_pinned { None } else { src.group_id };
        self.tabs.insert(
            insert_idx,
            Tab {
                id,
                title: src.title,
                url: src.url,
                is_loading: false,
                can_go_back: false,
                can_go_forward: false,
                is_private: src.is_private,
                is_pinned: false,
                group_id,
                is_playing_audio: false,
                is_muted: false,
                is_sleeping: false,
                blocked_count: 0,
                last_active_epoch: now_epoch(),
                zoom_pct: src.zoom_pct,
            },
        );
        self.active_index = insert_idx;
        Some(id)
    }

    pub fn close_tab(&mut self, index: usize) -> Option<u64> {
        if index >= self.tabs.len() {
            return None;
        }
        let removed = self.tabs.remove(index);
        if !removed.is_private {
            self.closed_history.push(ClosedTab {
                url: removed.url,
                title: removed.title,
            });
            if self.closed_history.len() > MAX_CLOSED_HISTORY {
                self.closed_history.remove(0);
            }
        }

        // Prune empty groups
        self.groups
            .retain(|g| self.tabs.iter().any(|t| t.group_id == Some(g.id)));

        if self.tabs.is_empty() {
            self.new_tab(INTERNAL_NEWTAB.to_string(), false);
        } else if index < self.active_index || self.active_index >= self.tabs.len() {
            self.active_index = self.active_index.saturating_sub(1).min(self.tabs.len() - 1);
        }
        Some(removed.id)
    }

    pub fn close_other_tabs(&mut self, keep_index: usize) -> Vec<u64> {
        let Some(keep_id) = self.tabs.get(keep_index).map(|t| t.id) else {
            return Vec::new();
        };
        let mut removed_ids = Vec::new();
        let mut i = 0;
        while i < self.tabs.len() {
            if self.tabs[i].id != keep_id && !self.tabs[i].is_pinned {
                if let Some(rid) = self.close_tab(i) {
                    removed_ids.push(rid);
                }
            } else {
                i += 1;
            }
        }
        if let Some(idx) = self.find_index_by_id(keep_id) {
            self.active_index = idx;
        }
        removed_ids
    }

    pub fn reopen_closed(&mut self) -> Option<u64> {
        let last = self.closed_history.pop()?;
        let id = self.new_tab(last.url, false);
        if let Some(tab) = self.by_id_mut(id) {
            tab.title = last.title;
        }
        Some(id)
    }

    pub fn activate(&mut self, index: usize) -> bool {
        if index < self.tabs.len() && index != self.active_index {
            self.tabs[self.active_index].last_active_epoch = now_epoch();
            self.active_index = index;
            self.tabs[self.active_index].is_sleeping = false;
            self.tabs[self.active_index].last_active_epoch = now_epoch();
            true
        } else {
            false
        }
    }

    pub fn sleeping_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.is_sleeping).count()
    }

    pub fn mark_sleeping_except(&mut self, active_id: u64, protected_ids: &[u64]) {
        for t in &mut self.tabs {
            if t.id != active_id
                && !protected_ids.contains(&t.id)
                && !crate::config::is_internal_url(&t.url)
            {
                t.is_sleeping = true;
            }
        }
    }

    /// Menentukan tab idle yang harus ditidurkan (TrySuspend) atau di-unload (Close controller).
    pub fn idle_tabs_to_sleep(
        &mut self,
        now: u64,
        sleep_secs: u64,
        unload_secs: u64,
        is_protected: impl Fn(&str) -> bool,
    ) -> (Vec<u64>, Vec<u64>) {
        let active_id = self.active().id;
        let mut to_sleep = Vec::new();
        let mut to_unload = Vec::new();
        for t in &mut self.tabs {
            if t.id == active_id
                || t.is_playing_audio
                || crate::config::is_internal_url(&t.url)
                || is_protected(&t.url)
            {
                continue;
            }
            let idle = now.saturating_sub(t.last_active_epoch);
            if unload_secs > 0 && idle >= unload_secs {
                t.is_sleeping = true;
                to_unload.push(t.id);
            } else if sleep_secs > 0 && idle >= sleep_secs && !t.is_sleeping {
                t.is_sleeping = true;
                to_sleep.push(t.id);
            }
        }
        (to_sleep, to_unload)
    }

    #[allow(dead_code)]
    pub fn touch_active(&mut self, epoch: u64) {
        if let Some(t) = self.tabs.get_mut(self.active_index) {
            t.last_active_epoch = epoch;
        }
    }

    pub fn next_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.tabs[self.active_index].last_active_epoch = now_epoch();
            self.active_index = (self.active_index + 1) % self.tabs.len();
            self.tabs[self.active_index].is_sleeping = false;
            self.tabs[self.active_index].last_active_epoch = now_epoch();
        }
    }

    pub fn prev_tab(&mut self) {
        if !self.tabs.is_empty() {
            self.tabs[self.active_index].last_active_epoch = now_epoch();
            self.active_index = (self.active_index + self.tabs.len() - 1) % self.tabs.len();
            self.tabs[self.active_index].is_sleeping = false;
            self.tabs[self.active_index].last_active_epoch = now_epoch();
        }
    }

    pub fn toggle_pin(&mut self, index: usize) {
        let Some(tab_id) = self.tabs.get(index).map(|t| t.id) else {
            return;
        };
        let active_id = self.active().id;
        let new_pinned = !self.tabs[index].is_pinned;
        self.tabs[index].is_pinned = new_pinned;
        if new_pinned {
            self.tabs[index].group_id = None;
        }

        // Keep pinned tabs sorted to the left while preserving relative order
        let mut pinned = Vec::new();
        let mut unpinned = Vec::new();
        for t in self.tabs.drain(..) {
            if t.is_pinned {
                pinned.push(t);
            } else {
                unpinned.push(t);
            }
        }
        pinned.extend(unpinned);
        self.tabs = pinned;
        self.groups
            .retain(|g| self.tabs.iter().any(|t| t.group_id == Some(g.id)));
        self.active_index = self.find_index_by_id(active_id).unwrap_or(0);
        let _ = tab_id;
    }

    pub fn create_group(&mut self, name: String, color_idx: usize) -> u32 {
        let id = self.next_group_id;
        self.next_group_id += 1;
        self.groups.push(TabGroup {
            id,
            name,
            color_idx: color_idx % GROUP_COLORS.len(),
            collapsed: false,
        });
        id
    }

    pub fn pinned_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.is_pinned).count()
    }

    pub fn group_tab_range(&self, group_id: u32) -> Option<(usize, usize)> {
        let mut start = None;
        let mut end = 0;
        for (i, t) in self.tabs.iter().enumerate() {
            if t.group_id == Some(group_id) {
                if start.is_none() {
                    start = Some(i);
                }
                end = i + 1;
            }
        }
        start.map(|s| (s, end))
    }

    pub fn assign_group(&mut self, tab_index: usize, group_id: Option<u32>) {
        if tab_index >= self.tabs.len() || self.tabs[tab_index].is_pinned {
            return;
        }
        let active_id = self.active().id;
        let old_gid = self.tabs[tab_index].group_id;
        if old_gid == group_id {
            return;
        }

        let mut tab = self.tabs.remove(tab_index);
        tab.group_id = group_id;
        let pin_count = self.pinned_count();

        let insert_idx = if let Some(gid) = group_id {
            // Keep all member tabs of `gid` contiguous
            self.tabs
                .iter()
                .rposition(|t| t.group_id == Some(gid))
                .map(|last| last + 1)
                .unwrap_or_else(|| tab_index.clamp(pin_count, self.tabs.len()))
        } else if let Some(ogid) = old_gid {
            // If removing a tab from the middle of a group, place it right after that group
            if let Some(last) = self.tabs.iter().rposition(|t| t.group_id == Some(ogid)) {
                let first = self
                    .tabs
                    .iter()
                    .position(|t| t.group_id == Some(ogid))
                    .unwrap_or(last);
                if tab_index > first && tab_index <= last {
                    last + 1
                } else {
                    tab_index.clamp(pin_count, self.tabs.len())
                }
            } else {
                tab_index.clamp(pin_count, self.tabs.len())
            }
        } else {
            tab_index.clamp(pin_count, self.tabs.len())
        };

        self.tabs.insert(insert_idx.clamp(pin_count, self.tabs.len()), tab);
        self.groups
            .retain(|g| self.tabs.iter().any(|t| t.group_id == Some(g.id)));
        self.active_index = self.find_index_by_id(active_id).unwrap_or(0);
    }

    pub fn rename_group(&mut self, group_id: u32, name: String) {
        let clean = name.trim();
        if clean.is_empty() {
            return;
        }
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group_id) {
            g.name = clean.to_string();
        }
    }

    pub fn set_group_color(&mut self, group_id: u32, color_idx: usize) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group_id) {
            g.color_idx = color_idx % GROUP_COLORS.len();
        }
    }

    pub fn ungroup(&mut self, group_id: u32) {
        for t in &mut self.tabs {
            if t.group_id == Some(group_id) {
                t.group_id = None;
            }
        }
        self.groups.retain(|g| g.id != group_id);
    }

    pub fn close_group_tabs(&mut self, group_id: u32) -> Vec<u64> {
        let ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.group_id == Some(group_id))
            .map(|t| t.id)
            .collect();
        for id in &ids {
            if let Some(idx) = self.find_index_by_id(*id) {
                self.close_tab(idx);
            }
        }
        self.groups.retain(|g| g.id != group_id);
        ids
    }

    pub fn new_tab_in_group(&mut self, group_id: u32, url: String) -> u64 {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group_id) {
            g.collapsed = false;
        }
        let id = self.new_tab(url, false);
        if let Some(idx) = self.find_index_by_id(id) {
            self.assign_group(idx, Some(group_id));
        }
        id
    }

    pub fn move_tab_to_group(&mut self, from_idx: usize, group_id: u32) -> bool {
        if from_idx >= self.tabs.len() || self.tabs[from_idx].is_pinned {
            return false;
        }
        if !self.groups.iter().any(|g| g.id == group_id) {
            return false;
        }
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group_id) {
            g.collapsed = false;
        }
        self.assign_group(from_idx, Some(group_id));
        true
    }

    /// Reorders tab `from_idx` to insertion slot `to_idx` (in original index coordinates).
    /// Respects pinned/unpinned partition and keeps tab groups contiguous.
    pub fn move_tab(
        &mut self,
        from_idx: usize,
        to_idx: usize,
        target_group: Option<Option<u32>>,
    ) -> bool {
        if from_idx >= self.tabs.len() {
            return false;
        }
        let active_id = self.active().id;
        let is_pinned = self.tabs[from_idx].is_pinned;
        let pin_count = self.pinned_count();

        let (min_idx, max_idx) = if is_pinned {
            (0, pin_count)
        } else {
            (pin_count, self.tabs.len())
        };

        let orig_group = self.tabs[from_idx].group_id;
        let mut tab = self.tabs.remove(from_idx);
        let mut insert_at = if to_idx > from_idx {
            to_idx.saturating_sub(1)
        } else {
            to_idx
        };
        let max_after = if is_pinned {
            max_idx.saturating_sub(1)
        } else {
            self.tabs.len()
        };
        insert_at = insert_at.clamp(min_idx, max_after);

        if !is_pinned {
            if let Some(g_opt) = target_group {
                if let Some(gid) = g_opt {
                    if let Some(g) = self.groups.iter_mut().find(|g| g.id == gid) {
                        g.collapsed = false;
                    }
                }
                tab.group_id = g_opt;
            }
            // Prevent splitting an unrelated group when inserting right between two of its tabs
            if insert_at > min_idx && insert_at < self.tabs.len() {
                let left_g = self.tabs[insert_at - 1].group_id;
                let right_g = self.tabs[insert_at].group_id;
                if left_g.is_some() && left_g == right_g && tab.group_id != left_g {
                    let ogid = left_g.unwrap();
                    if tab.group_id.is_none() && target_group.is_none() {
                        tab.group_id = Some(ogid);
                    } else if let Some(last) = self.tabs.iter().rposition(|t| t.group_id == Some(ogid)) {
                        insert_at = last + 1;
                    }
                }
            }
        }

        let changed = insert_at != from_idx || tab.group_id != orig_group;
        self.tabs.insert(insert_at, tab);
        self.groups
            .retain(|g| self.tabs.iter().any(|t| t.group_id == Some(g.id)));
        self.active_index = self.find_index_by_id(active_id).unwrap_or(0);
        changed
    }

    /// Moves an entire tab group block to `target_insert_idx` without splitting any other group.
    pub fn move_group(&mut self, group_id: u32, target_insert_idx: usize) -> bool {
        let Some((orig_start, _orig_end)) = self.group_tab_range(group_id) else {
            return false;
        };
        let active_id = self.active().id;
        let pin_count = self.pinned_count();

        let mut moved = Vec::new();
        let mut remaining = Vec::with_capacity(self.tabs.len());
        let mut removed_before = 0usize;
        for (i, t) in self.tabs.drain(..).enumerate() {
            if t.group_id == Some(group_id) {
                if i < target_insert_idx {
                    removed_before += 1;
                }
                moved.push(t);
            } else {
                remaining.push(t);
            }
        }

        if moved.is_empty() {
            self.tabs = remaining;
            return false;
        }

        let mut insert_at = target_insert_idx
            .saturating_sub(removed_before)
            .clamp(pin_count, remaining.len());

        // Snap outside another group's interior so groups stay intact
        if insert_at > pin_count && insert_at < remaining.len() {
            let left_g = remaining[insert_at - 1].group_id;
            let right_g = remaining[insert_at].group_id;
            if left_g.is_some() && left_g == right_g {
                let ogid = left_g.unwrap();
                if target_insert_idx < orig_start {
                    if let Some(first) = remaining.iter().position(|t| t.group_id == Some(ogid)) {
                        insert_at = first;
                    }
                } else if let Some(last) = remaining.iter().rposition(|t| t.group_id == Some(ogid)) {
                    insert_at = last + 1;
                }
            }
        }

        let changed = insert_at != orig_start;
        for (offset, t) in moved.into_iter().enumerate() {
            remaining.insert(insert_at + offset, t);
        }
        self.tabs = remaining;
        self.active_index = self.find_index_by_id(active_id).unwrap_or(0);
        changed
    }

    pub fn find_or_create_group(&mut self, name: &str, color_idx: usize) -> u32 {
        if let Some(g) = self
            .groups
            .iter()
            .find(|g| g.name.eq_ignore_ascii_case(name))
        {
            g.id
        } else {
            self.create_group(name.to_string(), color_idx)
        }
    }

    pub fn toggle_group_collapse(&mut self, group_id: u32) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group_id) {
            g.collapsed = !g.collapsed;
        }
    }

    /// Expires non-active private tabs that have been idle longer than `timeout_secs`.
    pub fn expire_idle_private_tabs(&mut self, now: u64, timeout_secs: u64) -> Vec<u64> {
        if timeout_secs == 0 {
            return Vec::new();
        }
        let active_id = self.active().id;
        let expired: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| {
                t.is_private
                    && t.id != active_id
                    && now.saturating_sub(t.last_active_epoch) >= timeout_secs
            })
            .map(|t| t.id)
            .collect();

        for id in &expired {
            if let Some(idx) = self.find_index_by_id(*id) {
                self.close_tab(idx);
            }
        }
        expired
    }

    pub fn export_session(&self) -> Vec<SessionTab> {
        self.tabs
            .iter()
            .filter(|t| !t.is_private)
            .map(|t| {
                let grp = t.group_id.and_then(|gid| self.group_by_id(gid));
                SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    is_pinned: t.is_pinned,
                    group_name: grp.map(|g| g.name.clone()),
                    group_color: grp.map(|g| g.color_idx).unwrap_or(0),
                    group_collapsed: grp.map(|g| g.collapsed).unwrap_or(false),
                }
            })
            .collect()
    }

    pub fn restore_session(&mut self, items: &[SessionTab]) {
        if items.is_empty() {
            return;
        }
        self.tabs.clear();
        self.groups.clear();
        for item in items {
            let id = self.new_tab(item.url.clone(), false);
            if let Some(t) = self.by_id_mut(id) {
                t.title = item.title.clone();
                t.is_pinned = item.is_pinned;
            }
            if !item.is_pinned {
                if let Some(ref gname) = item.group_name {
                    if !gname.trim().is_empty() {
                        let gid = self.find_or_create_group(gname.trim(), item.group_color);
                        if let Some(g) = self.groups.iter_mut().find(|g| g.id == gid) {
                            g.collapsed = item.group_collapsed;
                        }
                        if let Some(idx) = self.find_index_by_id(id) {
                            self.assign_group(idx, Some(gid));
                        }
                    }
                }
            }
        }
        self.active_index = 0;
    }

    /// Inisialisasi tab awal: pada peluncuran normal dengan `restore_session` aktif,
    /// sesi lama tetap dipulihkan terlebih dahulu dan `initial_url` (jika ada) dibuka sebagai tab baru aktif.
    /// Pada mode web-app, sesi browser utama tidak dipulihkan.
    pub fn init_tabs(
        initial_url: Option<String>,
        saved_session: &[SessionTab],
        restore_session: bool,
        is_webapp: bool,
    ) -> Self {
        if !is_webapp && restore_session && !saved_session.is_empty() {
            let mut mgr = Self::new(None);
            mgr.restore_session(saved_session);
            if let Some(url) = initial_url {
                mgr.new_tab(url, false);
            }
            return mgr;
        }
        Self::new(initial_url)
    }
}

/// Merges a secondary window's web tabs onto an existing saved session without
/// overwriting existing tabs or appending internal/duplicate URLs.
pub fn merge_session_tabs(existing: &[SessionTab], current: &[SessionTab]) -> Vec<SessionTab> {
    let mut merged: Vec<SessionTab> = existing.to_vec();
    for tab in current {
        if merged.len() >= 64 {
            break;
        }
        if crate::config::is_internal_url(&tab.url) {
            continue;
        }
        if merged.iter().any(|t| t.url == tab.url) {
            continue;
        }
        merged.push(tab.clone());
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinning_moves_tab_to_front() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let b = mgr.new_tab("https://b.test".to_string(), false);
        let c = mgr.new_tab("https://c.test".to_string(), false);
        mgr.toggle_pin(2); // pin c
        assert_eq!(mgr.tabs()[0].id, c);
        assert!(mgr.tabs()[0].is_pinned);
        assert_eq!(mgr.tabs()[2].id, b);
    }

    #[test]
    fn groups_and_collapse_work() {
        let mut mgr = TabManager::new(None);
        let gid = mgr.create_group("Dev".to_string(), 1);
        mgr.assign_group(0, Some(gid));
        assert_eq!(mgr.group_by_id(gid).unwrap().name, "Dev");
        mgr.toggle_group_collapse(gid);
        assert!(mgr.group_by_id(gid).unwrap().collapsed);
        mgr.assign_group(0, None);
        assert!(mgr.group_by_id(gid).is_none());
    }

    #[test]
    fn ember_closes_idle_private_tabs_only() {
        let mut mgr = TabManager::new(Some("https://normal.test".to_string()));
        let p_id = mgr.new_tab("https://priv.test".to_string(), true);
        mgr.by_id_mut(p_id).unwrap().last_active_epoch = 100;
        mgr.activate(0); // switch back to normal tab
        mgr.by_id_mut(p_id).unwrap().last_active_epoch = 100;

        let closed = mgr.expire_idle_private_tabs(100 + 901, 900);
        assert_eq!(closed, vec![p_id]);
        assert_eq!(mgr.len(), 1);
    }

    #[test]
    fn duplicate_and_close_others() {
        let mut mgr = TabManager::new(Some("https://one.test".to_string()));
        mgr.new_tab("https://two.test".to_string(), false);
        mgr.duplicate_tab(1);
        assert_eq!(mgr.len(), 3);
        let closed = mgr.close_other_tabs(1);
        assert_eq!(closed.len(), 2);
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.active().url, "https://two.test");
    }

    #[test]
    fn idle_sleep_respects_active_audio_and_never_sleep_sites() {
        let mut mgr = TabManager::new(Some("https://active.test".to_string()));
        let idle_id = mgr.new_tab("https://news.test".to_string(), false);
        let music_id = mgr.new_tab("https://open.spotify.com".to_string(), false);
        let audio_id = mgr.new_tab("https://video.test".to_string(), false);
        mgr.by_id_mut(audio_id).unwrap().is_playing_audio = true;
        mgr.activate(0);
        mgr.by_id_mut(idle_id).unwrap().last_active_epoch = 100;
        mgr.by_id_mut(music_id).unwrap().last_active_epoch = 100;
        mgr.by_id_mut(audio_id).unwrap().last_active_epoch = 100;

        let (to_sleep, to_unload) = mgr.idle_tabs_to_sleep(200, 30, 0, |u| u.contains("spotify.com"));
        assert_eq!(to_sleep, vec![idle_id]);
        assert!(to_unload.is_empty());
        assert_eq!(mgr.sleeping_count(), 1);

        let (to_sleep2, to_unload2) = mgr.idle_tabs_to_sleep(500, 30, 300, |u| u.contains("spotify.com"));
        assert!(to_sleep2.is_empty());
        assert_eq!(to_unload2, vec![idle_id]);
    }

    #[test]
    fn init_tabs_preserves_session_on_url_launch_and_isolates_webapp() {
        let saved = vec![
            SessionTab {
                url: "https://one.test".to_string(),
                title: "One".to_string(),
                is_pinned: true,
                group_name: None,
                group_color: 0,
                group_collapsed: false,
            },
            SessionTab {
                url: "https://two.test".to_string(),
                title: "Two".to_string(),
                is_pinned: false,
                group_name: None,
                group_color: 0,
                group_collapsed: false,
            },
        ];

        // Normal URL launch with restore_session enabled restores old tabs and opens initial_url as active
        let mgr = TabManager::init_tabs(
            Some("https://opened-link.test".to_string()),
            &saved,
            true,
            false,
        );
        assert_eq!(mgr.len(), 3);
        assert_eq!(mgr.tabs()[0].url, "https://one.test");
        assert!(mgr.tabs()[0].is_pinned);
        assert_eq!(mgr.tabs()[1].url, "https://two.test");
        assert_eq!(mgr.active().url, "https://opened-link.test");

        // Web-app mode never restores browser session
        let wa = TabManager::init_tabs(
            Some("https://app.example.test".to_string()),
            &saved,
            true,
            true,
        );
        assert_eq!(wa.len(), 1);
        assert_eq!(wa.active().url, "https://app.example.test");
    }

    #[test]
    fn steps_zoom_monotonically_within_bounds() {
        assert_eq!(step_zoom_pct(100, true), 110);
        assert_eq!(step_zoom_pct(125, true), 130);
        assert_eq!(step_zoom_pct(500, true), 500);
        assert_eq!(step_zoom_pct(100, false), 90);
        assert_eq!(step_zoom_pct(125, false), 120);
        assert_eq!(step_zoom_pct(30, false), 25);
        assert_eq!(step_zoom_pct(25, false), 25);
    }

    #[test]
    fn assign_group_keeps_group_tabs_contiguous() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let a = mgr.tabs()[0].id;
        let b = mgr.new_tab("https://b.test".to_string(), false);
        let c = mgr.new_tab("https://c.test".to_string(), false);
        let gid = mgr.create_group("Work".to_string(), 0);
        mgr.assign_group(0, Some(gid)); // a -> Work
        mgr.assign_group(2, Some(gid)); // c -> Work (must move next to a)
        assert_eq!(mgr.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), vec![a, c, b]);
        assert_eq!(mgr.group_tab_range(gid), Some((0, 2)));
    }

    #[test]
    fn move_tab_reorders_and_updates_group_membership() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let a = mgr.tabs()[0].id;
        let b = mgr.new_tab("https://b.test".to_string(), false);
        let c = mgr.new_tab("https://c.test".to_string(), false);
        let gid = mgr.create_group("Dev".to_string(), 1);
        mgr.assign_group(0, Some(gid));
        mgr.move_tab(2, 0, Some(Some(gid))); // drag c before a into Dev
        assert_eq!(mgr.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), vec![c, a, b]);
        assert_eq!(mgr.tabs()[0].group_id, Some(gid));
        assert_eq!(mgr.tabs()[2].group_id, None);
    }

    #[test]
    fn move_group_moves_entire_block_without_splitting_other_groups() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let a = mgr.tabs()[0].id;
        let b = mgr.new_tab("https://b.test".to_string(), false);
        let c = mgr.new_tab("https://c.test".to_string(), false);
        let d = mgr.new_tab("https://d.test".to_string(), false);
        let g1 = mgr.create_group("G1".to_string(), 0);
        let g2 = mgr.create_group("G2".to_string(), 2);
        mgr.assign_group(0, Some(g1));
        mgr.assign_group(1, Some(g1));
        mgr.assign_group(2, Some(g2));
        mgr.assign_group(3, Some(g2));
        // Move G1 after G2 (even targeting middle index 3 of G2)
        assert!(mgr.move_group(g1, 3));
        assert_eq!(mgr.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), vec![c, d, a, b]);
        assert_eq!(mgr.group_tab_range(g2), Some((0, 2)));
        assert_eq!(mgr.group_tab_range(g1), Some((2, 4)));
    }

    #[test]
    fn group_rename_recolor_ungroup_close_and_session_round_trip() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let gid = mgr.create_group("Old".to_string(), 0);
        mgr.assign_group(0, Some(gid));
        let _ = mgr.new_tab_in_group(gid, "https://b.test".to_string());
        mgr.rename_group(gid, "Renamed".to_string());
        mgr.set_group_color(gid, 3);
        mgr.toggle_group_collapse(gid);

        let exported = mgr.export_session();
        let mut restored = TabManager::new(None);
        restored.restore_session(&exported);
        assert_eq!(restored.groups().len(), 1);
        assert_eq!(restored.groups()[0].name, "Renamed");
        assert_eq!(restored.groups()[0].color_idx, 3);
        assert!(restored.groups()[0].collapsed);

        let closed = restored.close_group_tabs(restored.groups()[0].id);
        assert_eq!(closed.len(), 2);
        assert_eq!(restored.len(), 1); // always keeps a fallback tab

        mgr.ungroup(gid);
        assert!(mgr.groups().is_empty());
        assert!(mgr.tabs().iter().all(|t| t.group_id.is_none()));
    }

    #[test]
    fn duplicate_pin_wake_and_noop_move_behave_cleanly() {
        let mut mgr = TabManager::new(Some("https://a.test".to_string()));
        let a = mgr.tabs()[0].id;
        let b = mgr.new_tab("https://b.test".to_string(), false);
        let gid = mgr.create_group("Solo".to_string(), 0);
        mgr.assign_group(0, Some(gid));

        // Duplicate keeps tab inside group and contiguous right after source
        let dup = mgr.duplicate_tab(0).expect("dup");
        assert_eq!(mgr.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), vec![a, dup, b]);
        assert_eq!(mgr.group_tab_range(gid), Some((0, 2)));

        // Pinning last member of a group prunes the empty group
        let solo_gid = mgr.create_group("Temp".to_string(), 1);
        mgr.assign_group(2, Some(solo_gid));
        assert_eq!(mgr.groups().len(), 2);
        mgr.toggle_pin(2);
        assert!(mgr.group_by_id(solo_gid).is_none());

        // No-op move returns false
        assert!(!mgr.move_tab(1, 1, Some(Some(gid))));

        // next_tab and prev_tab wake sleeping tabs
        mgr.tabs_mut()[1].is_sleeping = true;
        mgr.tabs_mut()[2].is_sleeping = true;
        let _ = mgr.activate(0);
        mgr.next_tab();
        assert!(!mgr.active().is_sleeping);
        mgr.next_tab();
        assert!(!mgr.active().is_sleeping);
        mgr.tabs_mut()[0].is_sleeping = true;
        mgr.prev_tab();
        mgr.prev_tab();
        assert!(!mgr.active().is_sleeping);
    }

    #[test]
    fn merge_session_tabs_preserves_existing_and_skips_internal_duplicates() {
        let mk = |url: &str| SessionTab {
            url: url.to_string(),
            title: url.to_string(),
            is_pinned: false,
            group_name: None,
            group_color: 0,
            group_collapsed: false,
        };
        let existing = vec![mk("https://a.test"), mk("https://b.test")];
        let current = vec![
            mk(INTERNAL_NEWTAB),
            mk("https://b.test"),
            mk("kryon://settings"),
            mk("https://c.test"),
        ];
        let merged = merge_session_tabs(&existing, &current);
        assert_eq!(
            merged.iter().map(|t| t.url.as_str()).collect::<Vec<_>>(),
            vec!["https://a.test", "https://b.test", "https://c.test"]
        );
    }
}
