use crate::config::is_internal_url;
use crate::tab::now_epoch;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const MAX_HISTORY_ENTRIES: usize = 2000;

fn read_json_vec<T: for<'de> Deserialize<'de>>(path: &Path) -> Vec<T> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_json_vec<T: Serialize>(path: &Path, items: &[T]) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::config::atomic_write(path, json.as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub folder: String,
    pub added_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarkBarEntry {
    Folder(String),
    Bookmark(usize),
}

#[derive(Debug, Default)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}

fn strip_folder_prefix_ascii_ci<'a>(cur: &'a str, prefix: &str) -> Option<&'a str> {
    cur.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &cur[prefix.len()..])
}

impl BookmarkStore {
    pub fn load(path: &Path) -> Self {
        Self {
            items: read_json_vec(path),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_json_vec(path, &self.items)
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.items.iter().any(|b| b.url.eq_ignore_ascii_case(url))
    }

    pub fn toggle(&mut self, title: &str, url: &str) -> bool {
        if is_internal_url(url) {
            return false;
        }
        if let Some(pos) = self.items.iter().position(|b| b.url.eq_ignore_ascii_case(url)) {
            self.items.remove(pos);
            false
        } else {
            let label = if title.trim().is_empty() { url } else { title };
            self.items.push(Bookmark {
                title: label.to_string(),
                url: url.to_string(),
                folder: String::new(),
                added_at: now_epoch(),
            });
            true
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }

    pub fn folder_count(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        for bm in &self.items {
            if !bm.folder.trim().is_empty() {
                seen.insert(bm.folder.trim().to_string());
            }
        }
        seen.len()
    }

    #[allow(dead_code)]
    pub fn top_bar_entries(&self) -> Vec<BookmarkBarEntry> {
        self.top_bar_entries_with_options(true, &[])
    }

    pub fn top_bar_entries_with_options(&self, show_other: bool, extra_folders: &[String]) -> Vec<BookmarkBarEntry> {
        let mut out = Vec::new();
        let mut seen_folders = Vec::new();
        let is_hidden_other = |name: &str| !show_other && name.eq_ignore_ascii_case("Other Bookmarks");
        for (i, bm) in self.items.iter().enumerate() {
            let f = bm.folder.trim();
            if f.is_empty() {
                out.push(BookmarkBarEntry::Bookmark(i));
            } else {
                let top = f.split('/').next().unwrap_or(f).trim();
                if !top.is_empty()
                    && !is_hidden_other(top)
                    && !seen_folders.iter().any(|s: &String| s.eq_ignore_ascii_case(top))
                {
                    seen_folders.push(top.to_string());
                    out.push(BookmarkBarEntry::Folder(top.to_string()));
                }
            }
        }
        for extra in extra_folders {
            let top = extra.split('/').next().unwrap_or(extra).trim();
            if !top.is_empty()
                && !is_hidden_other(top)
                && !seen_folders.iter().any(|s: &String| s.eq_ignore_ascii_case(top))
            {
                seen_folders.push(top.to_string());
                out.push(BookmarkBarEntry::Folder(top.to_string()));
            }
        }
        out
    }

    pub fn add_bookmark_in_folder(&mut self, title: String, url: String, folder: String) {
        let clean_url = url.trim().to_string();
        if clean_url.is_empty() {
            return;
        }
        let final_title = if title.trim().is_empty() { clean_url.clone() } else { title.trim().to_string() };
        self.items.push(Bookmark {
            title: final_title,
            url: clean_url,
            folder: normalize_folder_path(&folder),
            added_at: now_epoch(),
        });
    }

    pub fn edit_bookmark(&mut self, index: usize, title: String, url: String) -> bool {
        let Some(bm) = self.items.get_mut(index) else {
            return false;
        };
        let clean_url = url.trim();
        if clean_url.is_empty() {
            return false;
        }
        bm.title = if title.trim().is_empty() { clean_url.to_string() } else { title.trim().to_string() };
        bm.url = clean_url.to_string();
        true
    }

    pub fn rename_folder(&mut self, old_folder: &str, new_folder: &str) -> usize {
        let old_norm = normalize_folder_path(old_folder);
        let new_norm = normalize_folder_path(new_folder);
        if old_norm.is_empty() || new_norm.is_empty() || old_norm == new_norm {
            return 0;
        }
        let prefix = format!("{old_norm}/");
        let mut changed = 0usize;
        for bm in &mut self.items {
            let cur = normalize_folder_path(&bm.folder);
            if cur.eq_ignore_ascii_case(&old_norm) {
                bm.folder = new_norm.clone();
                changed += 1;
            } else if let Some(rest) = strip_folder_prefix_ascii_ci(&cur, &prefix) {
                if !rest.is_empty() {
                    bm.folder = format!("{new_norm}/{rest}");
                    changed += 1;
                }
            }
        }
        changed
    }

    pub fn delete_folder(&mut self, folder: &str) -> usize {
        let target = normalize_folder_path(folder);
        if target.is_empty() {
            return 0;
        }
        let prefix = format!("{target}/");
        let before = self.items.len();
        self.items.retain(|bm| {
            let cur = normalize_folder_path(&bm.folder);
            !cur.eq_ignore_ascii_case(&target)
                && !strip_folder_prefix_ascii_ci(&cur, &prefix).is_some_and(|rest| !rest.is_empty())
        });
        before - self.items.len()
    }

    pub fn sort_folder_by_name(&mut self, folder: Option<&str>) {
        let target = folder.map(normalize_folder_path).unwrap_or_default();
        let mut indices = Vec::new();
        let mut group = Vec::new();
        for (i, bm) in self.items.iter().enumerate() {
            let cur = normalize_folder_path(&bm.folder);
            let matches = if target.is_empty() {
                cur.is_empty()
            } else {
                cur.eq_ignore_ascii_case(&target)
            };
            if matches {
                indices.push(i);
                group.push(bm.clone());
            }
        }
        group.sort_by(|a, b| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()));
        for (idx, item) in indices.into_iter().zip(group.into_iter()) {
            self.items[idx] = item;
        }
    }

    pub fn move_bookmark_to_folder(&mut self, index: usize, folder: &str) -> bool {
        let Some(bm) = self.items.get_mut(index) else {
            return false;
        };
        let norm = normalize_folder_path(folder);
        if bm.folder.eq_ignore_ascii_case(&norm) && bm.folder == norm {
            return false;
        }
        bm.folder = norm;
        true
    }

    /// Reorder a top-level bookmarks-bar entry (`Bookmark` or `Folder`) so it appears
    /// immediately before `insert_before`, or at the end when `insert_before` is `None`.
    pub fn reorder_top_entry(
        &mut self,
        src: &BookmarkBarEntry,
        insert_before: Option<&BookmarkBarEntry>,
    ) -> bool {
        fn top_folder(bm: &Bookmark) -> Option<&str> {
            let f = bm.folder.trim();
            if f.is_empty() {
                None
            } else {
                f.split('/').next().map(str::trim).filter(|s| !s.is_empty())
            }
        }
        let matches_entry = |i: usize, bm: &Bookmark, entry: &BookmarkBarEntry| -> bool {
            match entry {
                BookmarkBarEntry::Bookmark(idx) => i == *idx && top_folder(bm).is_none(),
                BookmarkBarEntry::Folder(name) => {
                    top_folder(bm).is_some_and(|t| t.eq_ignore_ascii_case(name))
                }
            }
        };
        if let Some(target) = insert_before {
            match (src, target) {
                (BookmarkBarEntry::Bookmark(a), BookmarkBarEntry::Bookmark(b)) if a == b => {
                    return false;
                }
                (BookmarkBarEntry::Folder(a), BookmarkBarEntry::Folder(b))
                    if a.eq_ignore_ascii_case(b) =>
                {
                    return false;
                }
                _ => {}
            }
        }

        let orig_order: Vec<usize> = (0..self.items.len()).collect();
        let tagged: Vec<(usize, Bookmark)> = self.items.drain(..).enumerate().collect();
        let mut moving = Vec::new();
        let mut remaining = Vec::new();
        for item in tagged {
            if matches_entry(item.0, &item.1, src) {
                moving.push(item);
            } else {
                remaining.push(item);
            }
        }
        if moving.is_empty() {
            self.items = remaining.into_iter().map(|(_, b)| b).collect();
            return false;
        }

        let insert_pos = match insert_before {
            Some(BookmarkBarEntry::Bookmark(target_idx)) => remaining
                .iter()
                .position(|(i, bm)| *i == *target_idx && top_folder(bm).is_none())
                .unwrap_or(remaining.len()),
            Some(BookmarkBarEntry::Folder(target_name)) => remaining
                .iter()
                .position(|(_, bm)| {
                    top_folder(bm).is_some_and(|t| t.eq_ignore_ascii_case(target_name))
                })
                .unwrap_or(remaining.len()),
            None => remaining.len(),
        };

        let mut merged = Vec::with_capacity(remaining.len() + moving.len());
        merged.extend(remaining.drain(..insert_pos));
        merged.extend(moving);
        merged.extend(remaining);

        let changed = merged
            .iter()
            .map(|(i, _)| *i)
            .ne(orig_order.iter().copied());
        self.items = merged.into_iter().map(|(_, b)| b).collect();
        changed
    }

    /// Reorder a direct bookmark within `folder_path` so it appears immediately before
    /// `insert_before_url`, or at the end of that folder's direct bookmarks when `None`.
    pub fn reorder_bookmark_in_folder(
        &mut self,
        folder_path: &str,
        src_url: &str,
        insert_before_url: Option<&str>,
    ) -> bool {
        let norm = normalize_folder_path(folder_path);
        let matches_folder = |bm: &Bookmark| normalize_folder_path(&bm.folder).eq_ignore_ascii_case(&norm);
        if let Some(target_url) = insert_before_url {
            if src_url.eq_ignore_ascii_case(target_url) {
                return false;
            }
        }
        let orig_order: Vec<usize> = (0..self.items.len()).collect();
        let Some(src_pos) = self
            .items
            .iter()
            .position(|bm| matches_folder(bm) && bm.url.eq_ignore_ascii_case(src_url))
        else {
            return false;
        };
        let mut tagged: Vec<(usize, Bookmark)> = self.items.drain(..).enumerate().collect();
        let moving = tagged.remove(src_pos);
        let insert_pos = match insert_before_url {
            Some(target_url) => tagged
                .iter()
                .position(|(_, bm)| matches_folder(bm) && bm.url.eq_ignore_ascii_case(target_url))
                .unwrap_or(tagged.len()),
            None => tagged
                .iter()
                .rposition(|(_, bm)| matches_folder(bm))
                .map(|p| p + 1)
                .unwrap_or(tagged.len()),
        };
        tagged.insert(insert_pos, moving);
        let changed = tagged
            .iter()
            .map(|(i, _)| *i)
            .ne(orig_order.iter().copied());
        self.items = tagged.into_iter().map(|(_, b)| b).collect();
        changed
    }

    /// Reorder an immediate subfolder inside `parent_folder` so all bookmarks under
    /// `src_subfolder_path` appear immediately before `insert_before_subfolder_path`,
    /// or after the last sibling subfolder when `None`.
    pub fn reorder_subfolder_in_folder(
        &mut self,
        parent_folder: &str,
        src_subfolder_path: &str,
        insert_before_subfolder_path: Option<&str>,
    ) -> bool {
        let src_norm = normalize_folder_path(src_subfolder_path);
        let parent_norm = normalize_folder_path(parent_folder);
        if src_norm.is_empty() {
            return false;
        }
        if let Some(target) = insert_before_subfolder_path {
            if src_norm.eq_ignore_ascii_case(&normalize_folder_path(target)) {
                return false;
            }
        }
        let in_subtree = |bm: &Bookmark, root: &str| -> bool {
            let cur = normalize_folder_path(&bm.folder);
            let prefix = format!("{root}/");
            cur.eq_ignore_ascii_case(root)
                || strip_folder_prefix_ascii_ci(&cur, &prefix).is_some_and(|rest| !rest.is_empty())
        };
        let in_parent_subfolders = |bm: &Bookmark| -> bool {
            if parent_norm.is_empty() {
                !normalize_folder_path(&bm.folder).is_empty()
            } else {
                let cur = normalize_folder_path(&bm.folder);
                let prefix = format!("{parent_norm}/");
                strip_folder_prefix_ascii_ci(&cur, &prefix).is_some_and(|rest| !rest.is_empty())
            }
        };

        let orig_order: Vec<usize> = (0..self.items.len()).collect();
        let tagged: Vec<(usize, Bookmark)> = self.items.drain(..).enumerate().collect();
        let mut moving = Vec::new();
        let mut remaining = Vec::new();
        for item in tagged {
            if in_subtree(&item.1, &src_norm) {
                moving.push(item);
            } else {
                remaining.push(item);
            }
        }
        if moving.is_empty() {
            self.items = remaining.into_iter().map(|(_, b)| b).collect();
            return false;
        }

        let insert_pos = match insert_before_subfolder_path {
            Some(target) => {
                let target_norm = normalize_folder_path(target);
                remaining
                    .iter()
                    .position(|(_, bm)| in_subtree(bm, &target_norm))
                    .unwrap_or(remaining.len())
            }
            None => remaining
                .iter()
                .rposition(|(_, bm)| in_parent_subfolders(bm))
                .map(|p| p + 1)
                .unwrap_or(remaining.len()),
        };

        let mut merged = Vec::with_capacity(remaining.len() + moving.len());
        merged.extend(remaining.drain(..insert_pos));
        merged.extend(moving);
        merged.extend(remaining);

        let changed = merged
            .iter()
            .map(|(i, _)| *i)
            .ne(orig_order.iter().copied());
        self.items = merged.into_iter().map(|(_, b)| b).collect();
        changed
    }

    pub fn bookmarks_in_folder(&self, folder: &str) -> Vec<Bookmark> {
        let target = normalize_folder_path(folder);
        let prefix = format!("{target}/");
        self.items
            .iter()
            .filter(|bm| {
                let cur = normalize_folder_path(&bm.folder);
                cur.eq_ignore_ascii_case(&target)
                    || strip_folder_prefix_ascii_ci(&cur, &prefix).is_some_and(|rest| !rest.is_empty())
            })
            .cloned()
            .collect()
    }

    fn upsert_bookmark(&mut self, title: String, url: String, folder: String, added_at: u64) -> bool {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return false;
        }
        let clean_folder = normalize_folder_path(&folder);
        if let Some(existing) = self.items.iter_mut().find(|b| b.url.eq_ignore_ascii_case(&url)) {
            if existing.folder.is_empty() && !clean_folder.is_empty() {
                existing.folder = clean_folder;
                return true;
            }
            return false;
        }
        let final_title = if title.trim().is_empty() { url.clone() } else { title.trim().to_string() };
        self.items.push(Bookmark {
            title: final_title,
            url,
            folder: clean_folder,
            added_at,
        });
        true
    }

    pub fn export_bookmarks_html(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Build nested folder tree preserving insertion order
        #[derive(Default)]
        struct FolderNode {
            children: Vec<(String, FolderNode)>,
            links: Vec<(String, String, u64)>,
        }
        impl FolderNode {
            fn insert(&mut self, path_parts: &[&str], title: String, url: String, added_at: u64) {
                if path_parts.is_empty() {
                    self.links.push((title, url, added_at));
                    return;
                }
                let head = path_parts[0];
                if let Some((_, child)) = self.children.iter_mut().find(|(n, _)| n == head) {
                    child.insert(&path_parts[1..], title, url, added_at);
                } else {
                    let mut child = FolderNode::default();
                    child.insert(&path_parts[1..], title, url, added_at);
                    self.children.push((head.to_string(), child));
                }
            }
            fn write_html(&self, out: &mut String, indent: usize) {
                let pad = "    ".repeat(indent);
                for (name, child) in &self.children {
                    out.push_str(&format!("{pad}<DT><H3>{}</H3>\n{pad}<DL><p>\n", escape_html(name)));
                    child.write_html(out, indent + 1);
                    out.push_str(&format!("{pad}</DL><p>\n"));
                }
                for (title, url, added_at) in &self.links {
                    out.push_str(&format!(
                        "{pad}<DT><A HREF=\"{}\" ADD_DATE=\"{added_at}\">{}</A>\n",
                        escape_html(url),
                        escape_html(title)
                    ));
                }
            }
        }

        let mut root = FolderNode::default();
        for bm in &self.items {
            let norm = normalize_folder_path(&bm.folder);
            if norm.is_empty() {
                root.insert(&[], bm.title.clone(), bm.url.clone(), bm.added_at);
            } else {
                let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
                root.insert(&parts, bm.title.clone(), bm.url.clone(), bm.added_at);
            }
        }

        let mut html = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
             <!-- This is an automatically generated file by KryonWeb. -->\n\
             <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
             <TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        root.write_html(&mut html, 1);
        html.push_str("</DL><p>\n");
        fs::write(path, html)
    }

    pub fn import_bookmarks_html(&mut self, html: &str) -> usize {
        let lower = html.to_ascii_lowercase();
        let mut pos = 0usize;
        let mut added = 0usize;
        let mut folder_stack: Vec<String> = Vec::new();
        let mut dl_pushed: Vec<bool> = Vec::new();
        let mut pending_folder: Option<String> = None;

        while let Some(rel) = lower[pos..].find('<') {
            let start = pos + rel;
            let rest = &lower[start..];

            if rest.starts_with("<h3") && rest.as_bytes().get(3).map(|b| b.is_ascii_whitespace() || *b == b'>').unwrap_or(false) {
                if let Some(gt_rel) = rest.find('>') {
                    let content_start = start + gt_rel + 1;
                    if let Some(end_rel) = lower[content_start..].find("</h3>") {
                        let name = unescape_html(html[content_start..content_start + end_rel].trim());
                        pending_folder = Some(name);
                        pos = content_start + end_rel + 5;
                        continue;
                    }
                    pos = content_start;
                    continue;
                }
            } else if rest.starts_with("<dl") && rest.as_bytes().get(3).map(|b| b.is_ascii_whitespace() || *b == b'>').unwrap_or(false) {
                let mut pushed = false;
                if let Some(fname) = pending_folder.take() {
                    let ftrim = fname.trim();
                    let fl = ftrim.to_ascii_lowercase();
                    let is_generic_root = folder_stack.is_empty()
                        && matches!(fl.as_str(), "bookmarks bar" | "favorites bar" | "bookmarks toolbar" | "bookmarks");
                    if !ftrim.is_empty() && !is_generic_root {
                        folder_stack.push(ftrim.to_string());
                        pushed = true;
                    }
                }
                dl_pushed.push(pushed);
                pos = start + 3;
                continue;
            } else if rest.starts_with("</dl") {
                if let Some(true) = dl_pushed.pop() {
                    folder_stack.pop();
                }
                pending_folder = None;
                pos = start + 4;
                continue;
            } else if rest.starts_with("<a ") {
                if let Some(gt_rel) = rest.find('>') {
                    let tag = &html[start..start + gt_rel + 1];
                    let content_start = start + gt_rel + 1;
                    if let Some(end_rel) = lower[content_start..].find("</a>") {
                        let title_raw = html[content_start..content_start + end_rel].trim();
                        pos = content_start + end_rel + 4;
                        if let Some(url) = extract_href_attr(tag) {
                            let url = unescape_html(&url);
                            let title = unescape_html(title_raw);
                            let folder = folder_stack.join("/");
                            if self.upsert_bookmark(title, url, folder, now_epoch()) {
                                added += 1;
                            }
                        }
                        continue;
                    }
                    pos = content_start;
                    continue;
                }
            }
            pos = start + 1;
        }
        added
    }

    #[allow(dead_code)]
    pub fn import_chromium_bookmarks(&mut self) -> usize {
        let mut added = 0usize;
        for src in detect_installed_browsers() {
            if src.kind == BrowserSourceKind::ChromiumBookmarks {
                if let Ok(n) = self.import_from_browser(&src) {
                    added += n;
                }
            }
        }
        added
    }

    pub fn import_from_browser(&mut self, src: &DetectedBrowser) -> Result<usize, String> {
        let path = Path::new(&src.path);
        match src.kind {
            BrowserSourceKind::ChromiumBookmarks => {
                let bytes = fs::read(path).map_err(|e| format!("Failed to read bookmarks: {e}"))?;
                let content = String::from_utf8_lossy(&bytes);
                let val: serde_json::Value = serde_json::from_str(&content)
                    .map_err(|e| format!("Invalid Chromium bookmarks JSON: {e}"))?;
                let mut added = 0usize;
                if let Some(roots) = val.get("roots").and_then(|r| r.as_object()) {
                    for (key, root) in roots {
                        let prefix = match key.as_str() {
                            "bookmark_bar" => "",
                            "other" => "Other Bookmarks",
                            "synced" => "Mobile Bookmarks",
                            _ => root.get("name").and_then(|v| v.as_str()).unwrap_or(key.as_str()),
                        };
                        added += self.import_chromium_node(root, prefix);
                    }
                }
                Ok(added)
            }
            BrowserSourceKind::FirefoxBookmarks => {
                let bytes = fs::read(path).map_err(|e| format!("Failed to read Firefox bookmarks: {e}"))?;
                let is_lz4 = src.path.to_ascii_lowercase().ends_with(".jsonlz4");
                if is_lz4 {
                    let plain = decompress_mozlz4(&bytes)?;
                    let val: serde_json::Value = serde_json::from_slice(&plain)
                        .map_err(|e| format!("Invalid Firefox bookmarks JSON: {e}"))?;
                    Ok(self.import_firefox_node(&val, ""))
                } else {
                    let html = String::from_utf8_lossy(&bytes);
                    Ok(self.import_bookmarks_html(&html))
                }
            }
        }
    }

    fn import_firefox_node(&mut self, node: &serde_json::Value, current_folder: &str) -> usize {
        let mut added = 0usize;
        let next_folder = if let Some(root_tag) = node.get("root").and_then(|v| v.as_str()) {
            match root_tag {
                "toolbarFolder" | "placesRoot" => String::new(),
                "bookmarksMenuFolder" => "Bookmarks Menu".to_string(),
                "unfiledBookmarksFolder" => "Other Bookmarks".to_string(),
                "mobileFolder" => "Mobile Bookmarks".to_string(),
                _ => current_folder.to_string(),
            }
        } else if node.get("type").and_then(|v| v.as_str()) == Some("text/x-moz-place-container") {
            let name = node.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
            join_folder(current_folder, name)
        } else {
            current_folder.to_string()
        };

        if let Some(url) = node.get("uri").and_then(|v| v.as_str()) {
            let title = node.get("title").and_then(|v| v.as_str()).unwrap_or(url);
            if self.upsert_bookmark(title.to_string(), url.to_string(), next_folder.clone(), now_epoch()) {
                added += 1;
            }
        }
        if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
            for ch in children {
                added += self.import_firefox_node(ch, &next_folder);
            }
        }
        added
    }

    fn import_chromium_node(&mut self, node: &serde_json::Value, current_folder: &str) -> usize {
        let mut added = 0usize;
        if let Some(kind) = node.get("type").and_then(|v| v.as_str()) {
            if kind == "url" {
                if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
                    let title = node.get("name").and_then(|v| v.as_str()).unwrap_or(url);
                    if self.upsert_bookmark(title.to_string(), url.to_string(), current_folder.to_string(), now_epoch()) {
                        added += 1;
                    }
                }
                return added;
            } else if kind == "folder" {
                let is_root = node.get("id").and_then(|v| v.as_str()).map(|id| matches!(id, "1" | "2" | "3")).unwrap_or(false)
                    || node.get("guid").is_some() && current_folder.is_empty() && node.get("name").and_then(|v| v.as_str()).map(|n| matches!(n.to_ascii_lowercase().as_str(), "bookmarks bar" | "favorites bar")).unwrap_or(false);
                let next_folder = if is_root {
                    current_folder.to_string()
                } else {
                    let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                    join_folder(current_folder, name)
                };
                if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                    for ch in children {
                        added += self.import_chromium_node(ch, &next_folder);
                    }
                }
                return added;
            }
        }
        if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
            for ch in children {
                added += self.import_chromium_node(ch, current_folder);
            }
        }
        added
    }
}

fn join_folder(parent: &str, name: &str) -> String {
    let clean_name = name.trim().replace('/', " - ");
    if clean_name.is_empty() {
        return normalize_folder_path(parent);
    }
    let clean_parent = normalize_folder_path(parent);
    if clean_parent.is_empty() {
        clean_name
    } else {
        format!("{clean_parent}/{clean_name}")
    }
}

fn normalize_folder_path(raw: &str) -> String {
    raw.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape_html(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

fn extract_href_attr(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = &tag[idx + 5..];
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let inner = &rest[1..];
        let end = inner.find(quote as char)?;
        Some(inner[..end].to_string())
    } else {
        let end = rest.find(|c: char| c.is_ascii_whitespace() || c == '>').unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: u64,
}

#[derive(Debug, Default)]
pub struct HistoryStore {
    pub items: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn load(path: &Path) -> Self {
        Self {
            items: read_json_vec(path),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_json_vec(path, &self.items)
    }

    pub fn record(&mut self, title: &str, url: &str) {
        if is_internal_url(url) || url.starts_with("about:") || url.starts_with("data:") {
            return;
        }
        let label = if title.trim().is_empty() { url } else { title };
        // Deduplicate by URL and move latest visit to the top
        self.items.retain(|h| !h.url.eq_ignore_ascii_case(url));
        self.items.insert(
            0,
            HistoryEntry {
                title: label.to_string(),
                url: url.to_string(),
                visited_at: now_epoch(),
            },
        );
        if self.items.len() > MAX_HISTORY_ENTRIES {
            self.items.truncate(MAX_HISTORY_ENTRIES);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Impor riwayat penjelajahan dari Chromium (`History`) atau Firefox (`places.sqlite`) memakai `winsqlite3.dll` bawaan Windows.
    pub fn import_from_browser(&mut self, src: &DetectedBrowser) -> Result<usize, String> {
        let Some(ref hist_path_str) = src.history_path else {
            return Ok(0);
        };
        let hist_path = Path::new(hist_path_str);
        if !hist_path.is_file() {
            return Ok(0);
        }

        // Salin DB + sidecar WAL/SHM ke folder temp agar tidak bentrok dengan lock browser yang sedang berjalan
        let stamp = now_epoch();
        let temp_base = std::env::temp_dir().join(format!("kryonweb_hist_{}_{}", std::process::id(), stamp));
        let temp_wal = temp_base.with_extension("db-wal");
        let temp_shm = temp_base.with_extension("db-shm");
        let temp_db = temp_base.with_extension("db");
        fs::copy(hist_path, &temp_db).map_err(|e| format!("Could not copy history database: {e}"))?;
        let orig_wal = std::path::PathBuf::from(format!("{hist_path_str}-wal"));
        let orig_shm = std::path::PathBuf::from(format!("{hist_path_str}-shm"));
        if orig_wal.is_file() {
            let _ = fs::copy(&orig_wal, &temp_wal);
        }
        if orig_shm.is_file() {
            let _ = fs::copy(&orig_shm, &temp_shm);
        }

        let is_firefox = src.kind == BrowserSourceKind::FirefoxBookmarks;
        let query = if is_firefox {
            "SELECT url, COALESCE(title, ''), last_visit_date FROM moz_places WHERE url LIKE 'http%' AND last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT 500"
        } else {
            "SELECT url, title, last_visit_time FROM urls WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 500"
        };

        let fetched = read_sqlite_history(&temp_db, query, is_firefox);
        let _ = fs::remove_file(&temp_db);
        let _ = fs::remove_file(&temp_wal);
        let _ = fs::remove_file(&temp_shm);

        let rows = fetched?;
        let mut added = 0usize;
        for (url, title, visited_at) in rows {
            if is_internal_url(&url) || (!url.starts_with("http://") && !url.starts_with("https://")) {
                continue;
            }
            if self.items.iter().any(|h| h.url.eq_ignore_ascii_case(&url)) {
                continue;
            }
            let label = if title.trim().is_empty() { url.clone() } else { title.trim().to_string() };
            self.items.push(HistoryEntry {
                title: label,
                url,
                visited_at,
            });
            added += 1;
        }
        if added > 0 {
            self.items.sort_by(|a, b| b.visited_at.cmp(&a.visited_at));
            if self.items.len() > MAX_HISTORY_ENTRIES {
                self.items.truncate(MAX_HISTORY_ENTRIES);
            }
        }
        Ok(added)
    }
}

fn read_sqlite_history(
    db_path: &Path,
    query: &str,
    is_firefox: bool,
) -> Result<Vec<(String, String, u64)>, String> {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use windows::core::{s, w};
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type Sqlite3OpenV2 = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type Sqlite3PrepareV2 = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
    type Sqlite3Step = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Sqlite3ColumnText = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    type Sqlite3ColumnInt64 = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
    type Sqlite3Finalize = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Sqlite3Close = unsafe extern "C" fn(*mut c_void) -> c_int;

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 1;

    unsafe {
        let Ok(hmod) = LoadLibraryW(w!("winsqlite3.dll")) else {
            return Ok(Vec::new());
        };

        let res = (|| -> Result<Vec<(String, String, u64)>, String> {
            let p_open = GetProcAddress(hmod, s!("sqlite3_open_v2")).ok_or("Missing sqlite3_open_v2")?;
            let p_prep = GetProcAddress(hmod, s!("sqlite3_prepare_v2")).ok_or("Missing sqlite3_prepare_v2")?;
            let p_step = GetProcAddress(hmod, s!("sqlite3_step")).ok_or("Missing sqlite3_step")?;
            let p_text = GetProcAddress(hmod, s!("sqlite3_column_text")).ok_or("Missing sqlite3_column_text")?;
            let p_int = GetProcAddress(hmod, s!("sqlite3_column_int64")).ok_or("Missing sqlite3_column_int64")?;
            let p_fin = GetProcAddress(hmod, s!("sqlite3_finalize")).ok_or("Missing sqlite3_finalize")?;
            let p_close = GetProcAddress(hmod, s!("sqlite3_close")).ok_or("Missing sqlite3_close")?;

            let open_v2: Sqlite3OpenV2 = std::mem::transmute(p_open);
            let prepare_v2: Sqlite3PrepareV2 = std::mem::transmute(p_prep);
            let step: Sqlite3Step = std::mem::transmute(p_step);
            let col_text: Sqlite3ColumnText = std::mem::transmute(p_text);
            let col_int64: Sqlite3ColumnInt64 = std::mem::transmute(p_int);
            let finalize: Sqlite3Finalize = std::mem::transmute(p_fin);
            let close: Sqlite3Close = std::mem::transmute(p_close);

            let c_path = CString::new(db_path.to_string_lossy().as_bytes())
                .map_err(|_| "Invalid history DB path")?;
            let mut db: *mut c_void = std::ptr::null_mut();
            if open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null()) != SQLITE_OK || db.is_null() {
                if !db.is_null() {
                    let _ = close(db);
                }
                return Ok(Vec::new());
            }

            let c_sql = CString::new(query).map_err(|_| "Invalid SQL query")?;
            let mut stmt: *mut c_void = std::ptr::null_mut();
            if prepare_v2(db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) != SQLITE_OK || stmt.is_null() {
                let _ = close(db);
                return Ok(Vec::new());
            }

            let mut out = Vec::new();
            while step(stmt) == SQLITE_ROW {
                let url_ptr = col_text(stmt, 0);
                if url_ptr.is_null() {
                    continue;
                }
                let url = CStr::from_ptr(url_ptr).to_string_lossy().to_string();
                let title_ptr = col_text(stmt, 1);
                let title = if title_ptr.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(title_ptr).to_string_lossy().to_string()
                };
                let raw_ts = col_int64(stmt, 2).max(0) as u64;
                let visited_at = if is_firefox {
                    raw_ts / 1_000_000
                } else {
                    (raw_ts / 1_000_000).saturating_sub(11_644_473_600)
                };
                out.push((url, title, visited_at));
            }
            let _ = finalize(stmt);
            let _ = close(db);
            Ok(out)
        })();

        let _ = FreeLibrary(hmod);
        res
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteItem {
    pub id: u64,
    pub text: String,
    pub created_at: u64,
}

#[derive(Debug, Default)]
pub struct NoteStore {
    pub items: Vec<NoteItem>,
}

impl NoteStore {
    pub fn load(path: &Path) -> Self {
        Self {
            items: read_json_vec(path),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_json_vec(path, &self.items)
    }

    pub fn add(&mut self, text: String) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let next_id = self.items.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        self.items.insert(
            0,
            NoteItem {
                id: next_id,
                text: trimmed.to_string(),
                created_at: now_epoch(),
            },
        );
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserSourceKind {
    ChromiumBookmarks,
    FirefoxBookmarks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedBrowser {
    pub label: String,
    pub path: String,
    pub history_path: Option<String>,
    pub kind: BrowserSourceKind,
}

pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut out = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) {
        let chromium_roots = [
            ("Edge", "Microsoft\\Edge\\User Data"),
            ("Chrome", "Google\\Chrome\\User Data"),
            ("Brave", "BraveSoftware\\Brave-Browser\\User Data"),
            ("Vivaldi", "Vivaldi\\User Data"),
        ];
        for (browser_name, rel) in chromium_roots {
            let user_data = local.join(rel);
            if !user_data.is_dir() {
                continue;
            }
            let local_state = fs::read(&user_data.join("Local State"))
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());

            let mut profile_dirs = Vec::new();
            let def = user_data.join("Default");
            if def.join("Bookmarks").is_file() {
                profile_dirs.push(("Default".to_string(), def));
            }
            if let Ok(entries) = fs::read_dir(&user_data) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.starts_with("Profile ") {
                        let pdir = entry.path();
                        if pdir.join("Bookmarks").is_file() {
                            profile_dirs.push((fname, pdir));
                        }
                    }
                }
            }
            profile_dirs.sort_by(|a, b| a.0.cmp(&b.0));

            for (dir_name, pdir) in profile_dirs {
                let tag = read_chromium_profile_label(&pdir, local_state.as_ref(), &dir_name);
                let label = match tag {
                    Some(t) if !t.is_empty() => format!("{browser_name} ({t})"),
                    _ => browser_name.to_string(),
                };
                let hist = pdir.join("History");
                out.push(DetectedBrowser {
                    label,
                    path: pdir.join("Bookmarks").to_string_lossy().to_string(),
                    history_path: hist.is_file().then(|| hist.to_string_lossy().to_string()),
                    kind: BrowserSourceKind::ChromiumBookmarks,
                });
            }
        }
    }

    if let Some(roaming) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) {
        for (name, rel) in [
            ("Opera", "Opera Software\\Opera Stable\\Bookmarks"),
            ("Opera GX", "Opera Software\\Opera GX Stable\\Bookmarks"),
        ] {
            let p = roaming.join(rel);
            if p.is_file() {
                let hist = p.parent().map(|d| d.join("History")).filter(|h| h.is_file());
                out.push(DetectedBrowser {
                    label: name.to_string(),
                    path: p.to_string_lossy().to_string(),
                    history_path: hist.map(|h| h.to_string_lossy().to_string()),
                    kind: BrowserSourceKind::ChromiumBookmarks,
                });
            }
        }

        // Firefox profiles
        let ff_root = roaming.join("Mozilla\\Firefox\\Profiles");
        if let Ok(entries) = fs::read_dir(&ff_root) {
            let mut found_ff = Vec::new();
            for entry in entries.flatten() {
                let pdir = entry.path();
                if !pdir.is_dir() {
                    continue;
                }
                let backups_dir = pdir.join("bookmarkbackups");
                let newest_lz4 = fs::read_dir(&backups_dir).ok().and_then(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .ends_with(".jsonlz4")
                        })
                        .max_by_key(|e| {
                            e.metadata()
                                .and_then(|m| m.modified())
                                .ok()
                        })
                        .map(|e| e.path())
                });
                let chosen = newest_lz4.or_else(|| {
                    let html = pdir.join("bookmarks.html");
                    html.is_file().then_some(html)
                });
                if let Some(path) = chosen {
                    let raw_name = entry.file_name().to_string_lossy().to_string();
                    let friendly = raw_name
                        .split_once('.')
                        .map(|(_, r)| r.to_string())
                        .unwrap_or(raw_name);
                    let places = pdir.join("places.sqlite");
                    let hist_path = places.is_file().then(|| places.to_string_lossy().to_string());
                    found_ff.push((friendly, path, hist_path));
                }
            }
            let multi = found_ff.len() > 1;
            for (friendly, path, history_path) in found_ff {
                let label = if multi && !friendly.is_empty() {
                    format!("Firefox ({friendly})")
                } else {
                    "Firefox".to_string()
                };
                out.push(DetectedBrowser {
                    label,
                    path: path.to_string_lossy().to_string(),
                    history_path,
                    kind: BrowserSourceKind::FirefoxBookmarks,
                });
            }
        }
    }

    out
}

fn read_chromium_profile_label(
    profile_dir: &Path,
    local_state: Option<&serde_json::Value>,
    dir_name: &str,
) -> Option<String> {
    let is_generic = |s: &str| {
        let l = s.trim().to_ascii_lowercase();
        l.is_empty() || l == "default" || l == "person 1" || l == "profile 1" || l == "your edge" || l == "your chrome"
    };

    if let Ok(bytes) = fs::read(profile_dir.join("Preferences")) {
        if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            if let Some(arr) = val.get("account_info").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(email) = item.get("email").and_then(|v| v.as_str()) {
                        if !email.trim().is_empty() {
                            return Some(email.trim().to_string());
                        }
                    }
                }
            }
            if let Some(name) = val
                .get("profile")
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
            {
                if !is_generic(name) {
                    return Some(name.trim().to_string());
                }
            }
        }
    }

    if let Some(cache) = local_state
        .and_then(|ls| ls.get("profile"))
        .and_then(|p| p.get("info_cache"))
        .and_then(|c| c.get(dir_name))
    {
        if let Some(user_name) = cache.get("user_name").and_then(|v| v.as_str()) {
            if !user_name.trim().is_empty() {
                return Some(user_name.trim().to_string());
            }
        }
        if let Some(name) = cache.get("name").and_then(|v| v.as_str()) {
            if !is_generic(name) {
                return Some(name.trim().to_string());
            }
        }
    }

    None
}

/// Pure-Rust decoder untuk berkas Firefox `mozLz40\0` (bookmarkbackups/*.jsonlz4).
pub fn decompress_mozlz4(data: &[u8]) -> Result<Vec<u8>, String> {
    const MAGIC: &[u8; 8] = b"mozLz40\0";
    const MAX_OUT: usize = 64 * 1024 * 1024;
    if data.len() < 12 || &data[0..8] != MAGIC {
        return Err("Invalid mozLz4 header".to_string());
    }
    let expected = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    if expected > MAX_OUT {
        return Err("mozLz4 payload exceeds safety limit".to_string());
    }
    let mut out = Vec::with_capacity(expected);
    let mut pos = 12usize;
    while pos < data.len() {
        let token = data[pos];
        pos += 1;

        // Literal length
        let mut lit_len = (token >> 4) as usize;
        if lit_len == 15 {
            loop {
                if pos >= data.len() {
                    return Err("Truncated mozLz4 literal length".to_string());
                }
                let b = data[pos];
                pos += 1;
                lit_len = lit_len.checked_add(b as usize).ok_or("mozLz4 overflow")?;
                if b != 255 {
                    break;
                }
            }
        }
        if pos + lit_len > data.len() {
            return Err("Truncated mozLz4 literal data".to_string());
        }
        out.extend_from_slice(&data[pos..pos + lit_len]);
        pos += lit_len;
        if out.len() > MAX_OUT {
            return Err("mozLz4 output exceeded safety limit".to_string());
        }

        if pos >= data.len() {
            break;
        }
        if pos + 2 > data.len() {
            return Err("Truncated mozLz4 match offset".to_string());
        }
        let offset = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2;
        if offset == 0 || offset > out.len() {
            return Err("Invalid mozLz4 match offset".to_string());
        }

        let mut match_len = (token & 0x0F) as usize + 4;
        if (token & 0x0F) == 15 {
            loop {
                if pos >= data.len() {
                    return Err("Truncated mozLz4 match length".to_string());
                }
                let b = data[pos];
                pos += 1;
                match_len = match_len.checked_add(b as usize).ok_or("mozLz4 overflow")?;
                if b != 255 {
                    break;
                }
            }
        }
        if out.len().saturating_add(match_len) > MAX_OUT {
            return Err("mozLz4 output exceeded safety limit".to_string());
        }
        for _ in 0..match_len {
            let b = out[out.len() - offset];
            out.push(b);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_toggle_and_internal_ignore() {
        let mut store = BookmarkStore::default();
        assert!(!store.toggle("New Tab", "kryon://newtab"));
        assert!(store.toggle("Rust", "https://www.rust-lang.org"));
        assert!(store.is_bookmarked("https://WWW.RUST-LANG.ORG"));
        assert!(!store.toggle("Rust", "https://www.rust-lang.org"));
        assert!(store.items.is_empty());
    }

    #[test]
    fn history_deduplicates_and_prepends() {
        let mut store = HistoryStore::default();
        store.record("A", "https://a.test");
        store.record("B", "https://b.test");
        store.record("A2", "https://a.test");
        assert_eq!(store.items.len(), 2);
        assert_eq!(store.items[0].title, "A2");
    }

    #[test]
    fn notes_add_and_remove() {
        let mut store = NoteStore::default();
        store.add("  First note  ".to_string());
        store.add("   ".to_string());
        store.add("Second note".to_string());
        assert_eq!(store.items.len(), 2);
        assert_eq!(store.items[0].text, "Second note");
        store.remove(0);
        assert_eq!(store.items[0].text, "First note");
    }

    #[test]
    fn bookmarks_html_export_and_import_round_trip() {
        let mut src = BookmarkStore::default();
        src.toggle("Rust & Go", "https://www.rust-lang.org/");
        src.toggle("BotSec", "https://botsec.dev/");
        let tmp = std::env::temp_dir().join("kryonweb_bm_test.html");
        src.export_bookmarks_html(&tmp).expect("export");
        let html = fs::read_to_string(&tmp).expect("read");
        let _ = fs::remove_file(&tmp);

        let mut dst = BookmarkStore::default();
        let count = dst.import_bookmarks_html(&html);
        assert_eq!(count, 2);
        assert_eq!(dst.items[0].title, "Rust & Go");
        assert!(dst.is_bookmarked("https://botsec.dev/"));
        assert_eq!(dst.import_bookmarks_html(&html), 0);
    }

    #[test]
    fn decompresses_mozlz4_literal_and_overlap_match() {
        // Uncompressed: "ab" + 6x "ab" = "ababababababab" (14 bytes)
        let mut buf = Vec::new();
        buf.extend_from_slice(b"mozLz40\0");
        buf.extend_from_slice(&14u32.to_le_bytes());
        buf.push((2u8 << 4) | 8u8); // 2 literals, match_len = 8 + 4 = 12
        buf.extend_from_slice(b"ab");
        buf.extend_from_slice(&2u16.to_le_bytes());
        let plain = decompress_mozlz4(&buf).expect("valid mozlz4");
        assert_eq!(plain, b"ababababababab");
        assert!(decompress_mozlz4(b"badheader12345").is_err());
    }

    #[test]
    fn imports_chromium_bookmarks_json_file() {
        let tmp = std::env::temp_dir().join("kryonweb_chr_bm.json");
        fs::write(
            &tmp,
            r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","name":"Example","url":"https://example.org/"},{"type":"url","name":"Internal","url":"chrome://settings"}]}}}"#,
        )
        .expect("write");
        let mut store = BookmarkStore::default();
        let src = DetectedBrowser {
            label: "Edge".into(),
            path: tmp.to_string_lossy().to_string(),
            history_path: None,
            kind: BrowserSourceKind::ChromiumBookmarks,
        };
        let added = store.import_from_browser(&src).expect("import");
        let _ = fs::remove_file(&tmp);
        assert_eq!(added, 1);
        assert!(store.is_bookmarked("https://example.org/"));
    }

    #[test]
    fn preserves_nested_folders_in_html_round_trip() {
        let mut src = BookmarkStore::default();
        src.upsert_bookmark("Home".into(), "https://home.test/".into(), "".into(), 1);
        src.upsert_bookmark("Docs".into(), "https://docs.test/".into(), "Dev/Rust".into(), 2);
        src.upsert_bookmark("Mail".into(), "https://mail.test/".into(), "Work".into(), 3);
        let tmp = std::env::temp_dir().join("kryonweb_bm_folders_test.html");
        src.export_bookmarks_html(&tmp).expect("export");
        let html = fs::read_to_string(&tmp).expect("read");
        let _ = fs::remove_file(&tmp);
        assert!(html.contains("<H3>Dev</H3>"));
        assert!(html.contains("<H3>Rust</H3>"));
        assert!(html.contains("<H3>Work</H3>"));

        let mut dst = BookmarkStore::default();
        let added = dst.import_bookmarks_html(&html);
        assert_eq!(added, 3);
        assert_eq!(dst.items.iter().find(|b| b.url == "https://home.test/").unwrap().folder, "");
        assert_eq!(dst.items.iter().find(|b| b.url == "https://docs.test/").unwrap().folder, "Dev/Rust");
        assert_eq!(dst.items.iter().find(|b| b.url == "https://mail.test/").unwrap().folder, "Work");
        assert_eq!(dst.folder_count(), 2);
    }

    #[test]
    fn preserves_chromium_folders_and_backfills_flat_bookmarks() {
        let tmp = std::env::temp_dir().join("kryonweb_chr_nested.json");
        fs::write(
            &tmp,
            r#"{
              "roots": {
                "bookmark_bar": {
                  "type": "folder",
                  "id": "1",
                  "name": "Bookmarks bar",
                  "children": [
                    { "type": "url", "name": "RootLink", "url": "https://root.test/" },
                    {
                      "type": "folder",
                      "name": "Work",
                      "children": [
                        {
                          "type": "folder",
                          "name": "Docs",
                          "children": [
                            { "type": "url", "name": "Spec", "url": "https://spec.test/" }
                          ]
                        }
                      ]
                    }
                  ]
                },
                "other": {
                  "type": "folder",
                  "id": "2",
                  "name": "Other bookmarks",
                  "children": [
                    { "type": "url", "name": "Saved", "url": "https://saved.test/" }
                  ]
                }
              }
            }"#,
        )
        .expect("write");

        let mut store = BookmarkStore::default();
        // Pre-seed flat bookmark to verify backfill updates its folder
        store.toggle("Spec", "https://spec.test/");
        let src = DetectedBrowser {
            label: "Edge".into(),
            path: tmp.to_string_lossy().to_string(),
            history_path: None,
            kind: BrowserSourceKind::ChromiumBookmarks,
        };
        let added = store.import_from_browser(&src).expect("import");
        let _ = fs::remove_file(&tmp);
        assert_eq!(added, 3);
        assert_eq!(store.items.iter().find(|b| b.url == "https://root.test/").unwrap().folder, "");
        assert_eq!(store.items.iter().find(|b| b.url == "https://spec.test/").unwrap().folder, "Work/Docs");
        assert_eq!(store.items.iter().find(|b| b.url == "https://saved.test/").unwrap().folder, "Other Bookmarks");
    }

    #[test]
    fn preserves_firefox_folders() {
        let tmp = std::env::temp_dir().join("kryonweb_ff_nested.html");
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p>
            <DT><H3>Bookmarks Toolbar</H3><DL><p>
                <DT><A HREF="https://bar.test/">Bar</A>
                <DT><H3>AI Tools</H3><DL><p>
                    <DT><A HREF="https://ai.test/">AI</A>
                </DL><p>
            </DL><p>
        </DL><p>"#;
        fs::write(&tmp, html).expect("write");
        let mut store = BookmarkStore::default();
        let src = DetectedBrowser {
            label: "Firefox".into(),
            path: tmp.to_string_lossy().to_string(),
            history_path: None,
            kind: BrowserSourceKind::FirefoxBookmarks,
        };
        let added = store.import_from_browser(&src).expect("import");
        let _ = fs::remove_file(&tmp);
        assert_eq!(added, 2);
        assert_eq!(store.items.iter().find(|b| b.url == "https://bar.test/").unwrap().folder, "");
        assert_eq!(store.items.iter().find(|b| b.url == "https://ai.test/").unwrap().folder, "AI Tools");
    }

    #[test]
    fn folder_management_rename_delete_sort_and_other_toggle() {
        let mut store = BookmarkStore::default();
        store.add_bookmark_in_folder("Zeta".into(), "https://z.test".into(), "Work".into());
        store.add_bookmark_in_folder("Alpha".into(), "https://a.test".into(), "Work".into());
        store.add_bookmark_in_folder("Sub".into(), "https://s.test".into(), "Work/Docs".into());
        store.add_bookmark_in_folder("Misc".into(), "https://m.test".into(), "Other Bookmarks".into());

        store.sort_folder_by_name(Some("Work"));
        assert_eq!(store.items[0].title, "Alpha");
        assert_eq!(store.items[1].title, "Zeta");

        let vis_no_other = store.top_bar_entries_with_options(false, &["Empty".into()]);
        assert!(!vis_no_other.iter().any(|e| matches!(e, BookmarkBarEntry::Folder(n) if n == "Other Bookmarks")));
        assert!(vis_no_other.iter().any(|e| matches!(e, BookmarkBarEntry::Folder(n) if n == "Empty")));

        assert_eq!(store.rename_folder("Work", "Projects"), 3);
        assert_eq!(store.items[2].folder, "Projects/Docs");
        assert_eq!(store.bookmarks_in_folder("Projects").len(), 3);
        assert_eq!(store.delete_folder("Projects"), 3);
        assert_eq!(store.items.len(), 1);
    }

    #[test]
    fn non_ascii_folder_names_never_panic_on_prefix_ops() {
        let mut store = BookmarkStore::default();
        store.add_bookmark_in_folder("JP".into(), "https://jp.test".into(), "日本語".into());
        store.add_bookmark_in_folder("AR".into(), "https://ar.test".into(), "المفضلة".into());
        store.add_bookmark_in_folder("Emoji".into(), "https://em.test".into(), "🚀 Dev".into());
        store.add_bookmark_in_folder("Sub".into(), "https://sub.test".into(), "Work/日本語".into());

        assert_eq!(store.bookmarks_in_folder("Work").len(), 1);
        assert_eq!(store.rename_folder("Work", "Projects"), 1);
        assert_eq!(store.bookmarks_in_folder("日本語").len(), 1);
        assert_eq!(store.delete_folder("Projects"), 1);
        assert_eq!(store.items.len(), 3);
    }

    #[test]
    fn reorder_top_entry_and_move_to_folder() {
        let mut store = BookmarkStore::default();
        store.add_bookmark_in_folder("A".into(), "https://a.test".into(), "".into());
        store.add_bookmark_in_folder("W1".into(), "https://w1.test".into(), "Work".into());
        store.add_bookmark_in_folder("B".into(), "https://b.test".into(), "".into());
        store.add_bookmark_in_folder("W2".into(), "https://w2.test".into(), "Work/Sub".into());
        store.add_bookmark_in_folder("C".into(), "https://c.test".into(), "".into());

        // Move folder "Work" before "A"
        assert!(store.reorder_top_entry(
            &BookmarkBarEntry::Folder("Work".into()),
            Some(&BookmarkBarEntry::Bookmark(0)),
        ));
        let entries = store.top_bar_entries_with_options(true, &[]);
        let labels: Vec<String> = entries
            .iter()
            .map(|e| match e {
                BookmarkBarEntry::Folder(n) => format!("F:{n}"),
                BookmarkBarEntry::Bookmark(i) => format!("B:{}", store.items[*i].title),
            })
            .collect();
        assert_eq!(labels, vec!["F:Work", "B:A", "B:B", "B:C"]);
        // Items inside "Work" preserve their relative order
        assert_eq!(store.items[0].title, "W1");
        assert_eq!(store.items[1].title, "W2");

        // Move "A" to the end
        let a_idx = store.items.iter().position(|b| b.title == "A").unwrap();
        assert!(store.reorder_top_entry(&BookmarkBarEntry::Bookmark(a_idx), None));
        let labels2: Vec<String> = store
            .top_bar_entries_with_options(true, &[])
            .iter()
            .map(|e| match e {
                BookmarkBarEntry::Folder(n) => format!("F:{n}"),
                BookmarkBarEntry::Bookmark(i) => format!("B:{}", store.items[*i].title),
            })
            .collect();
        assert_eq!(labels2, vec!["F:Work", "B:B", "B:C", "B:A"]);

        // Move "B" into folder "Work"
        let b_idx = store.items.iter().position(|b| b.title == "B").unwrap();
        assert!(store.move_bookmark_to_folder(b_idx, "Work"));
        assert_eq!(store.items[b_idx].folder, "Work");
        let labels3: Vec<String> = store
            .top_bar_entries_with_options(true, &[])
            .iter()
            .map(|e| match e {
                BookmarkBarEntry::Folder(n) => format!("F:{n}"),
                BookmarkBarEntry::Bookmark(i) => format!("B:{}", store.items[*i].title),
            })
            .collect();
        assert_eq!(labels3, vec!["F:Work", "B:C", "B:A"]);
    }

    #[test]
    fn reorder_inside_folder_bookmarks_and_subfolders() {
        let mut store = BookmarkStore::default();
        store.add_bookmark_in_folder("D1".into(), "https://d1.test".into(), "Root".into());
        store.add_bookmark_in_folder("S1a".into(), "https://s1a.test".into(), "Root/Alpha".into());
        store.add_bookmark_in_folder("D2".into(), "https://d2.test".into(), "Root".into());
        store.add_bookmark_in_folder("S2a".into(), "https://s2a.test".into(), "Root/Beta".into());
        store.add_bookmark_in_folder("D3".into(), "https://d3.test".into(), "Root".into());

        // Reorder direct bookmark D3 before D1 inside "Root"
        assert!(store.reorder_bookmark_in_folder("Root", "https://d3.test", Some("https://d1.test")));
        let direct: Vec<&str> = store
            .items
            .iter()
            .filter(|b| b.folder == "Root")
            .map(|b| b.title.as_str())
            .collect();
        assert_eq!(direct, vec!["D3", "D1", "D2"]);

        // Reorder direct bookmark D3 to end of "Root"
        assert!(store.reorder_bookmark_in_folder("Root", "https://d3.test", None));
        let direct2: Vec<&str> = store
            .items
            .iter()
            .filter(|b| b.folder == "Root")
            .map(|b| b.title.as_str())
            .collect();
        assert_eq!(direct2, vec!["D1", "D2", "D3"]);

        // Reorder subfolder "Root/Beta" before "Root/Alpha"
        assert!(store.reorder_subfolder_in_folder("Root", "Root/Beta", Some("Root/Alpha")));
        let subs: Vec<&str> = store
            .items
            .iter()
            .filter(|b| b.folder.starts_with("Root/"))
            .map(|b| b.folder.as_str())
            .collect();
        assert_eq!(subs, vec!["Root/Beta", "Root/Alpha"]);
    }
}
