use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_F5: u32 = 0x74;
pub const VK_F11: u32 = 0x7A;
pub const VK_F12: u32 = 0x7B;
pub const VK_OEM_COMMA: u32 = 0xBC;
pub const VK_OEM_PLUS: u32 = 0xBB;
pub const VK_ADD: u32 = 0x6B;
pub const VK_OEM_MINUS: u32 = 0xBD;
pub const VK_SUBTRACT: u32 = 0x6D;
pub const VK_NUMPAD0: u32 = 0x60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShortcutAction {
    NewTab,
    NewWindow,
    NewPrivate,
    NewEmber,
    CloseTab,
    ReopenTab,
    FocusAddress,
    ReloadPage,
    ToggleVerticalTabs,
    ToggleBookmarksBar,
    BookmarkPage,
    OpenHistory,
    OpenDownloads,
    OpenSettings,
    ToggleFullscreen,
    ToggleDevTools,
    ScreenshotVisible,
    ScreenshotFullPage,
    ScreenshotRegion,
    ScanQrCode,
}

impl ShortcutAction {
    pub const ALL: &'static [ShortcutAction] = &[
        ShortcutAction::NewTab,
        ShortcutAction::NewWindow,
        ShortcutAction::NewPrivate,
        ShortcutAction::NewEmber,
        ShortcutAction::CloseTab,
        ShortcutAction::ReopenTab,
        ShortcutAction::FocusAddress,
        ShortcutAction::ReloadPage,
        ShortcutAction::ToggleVerticalTabs,
        ShortcutAction::ToggleBookmarksBar,
        ShortcutAction::BookmarkPage,
        ShortcutAction::OpenHistory,
        ShortcutAction::OpenDownloads,
        ShortcutAction::OpenSettings,
        ShortcutAction::ToggleFullscreen,
        ShortcutAction::ToggleDevTools,
        ShortcutAction::ScreenshotVisible,
        ShortcutAction::ScreenshotFullPage,
        ShortcutAction::ScreenshotRegion,
        ShortcutAction::ScanQrCode,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ShortcutAction::NewTab => "new_tab",
            ShortcutAction::NewWindow => "new_window",
            ShortcutAction::NewPrivate => "new_private",
            ShortcutAction::NewEmber => "new_ember",
            ShortcutAction::CloseTab => "close_tab",
            ShortcutAction::ReopenTab => "reopen_tab",
            ShortcutAction::FocusAddress => "focus_address",
            ShortcutAction::ReloadPage => "reload_page",
            ShortcutAction::ToggleVerticalTabs => "toggle_vtabs",
            ShortcutAction::ToggleBookmarksBar => "toggle_bmbar",
            ShortcutAction::BookmarkPage => "bookmark_page",
            ShortcutAction::OpenHistory => "open_history",
            ShortcutAction::OpenDownloads => "open_downloads",
            ShortcutAction::OpenSettings => "open_settings",
            ShortcutAction::ToggleFullscreen => "fullscreen",
            ShortcutAction::ToggleDevTools => "devtools",
            ShortcutAction::ScreenshotVisible => "screenshot_visible",
            ShortcutAction::ScreenshotFullPage => "screenshot_full",
            ShortcutAction::ScreenshotRegion => "screenshot_region",
            ShortcutAction::ScanQrCode => "scan_qr",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            ShortcutAction::NewTab => "sc_new_tab",
            ShortcutAction::NewWindow => "sc_new_window",
            ShortcutAction::NewPrivate => "sc_new_private",
            ShortcutAction::NewEmber => "sc_new_ember",
            ShortcutAction::CloseTab => "sc_close_tab",
            ShortcutAction::ReopenTab => "sc_reopen_tab",
            ShortcutAction::FocusAddress => "sc_focus_addr",
            ShortcutAction::ReloadPage => "sc_reload_page",
            ShortcutAction::ToggleVerticalTabs => "sc_toggle_vtabs",
            ShortcutAction::ToggleBookmarksBar => "sc_toggle_bmbar",
            ShortcutAction::BookmarkPage => "sc_bookmark_page",
            ShortcutAction::OpenHistory => "history",
            ShortcutAction::OpenDownloads => "sc_open_downloads",
            ShortcutAction::OpenSettings => "settings",
            ShortcutAction::ToggleFullscreen => "sc_fullscreen",
            ShortcutAction::ToggleDevTools => "devtools",
            ShortcutAction::ScreenshotVisible => "sc_screenshot",
            ShortcutAction::ScreenshotFullPage => "sc_screenshot_full",
            ShortcutAction::ScreenshotRegion => "sc_screenshot_region",
            ShortcutAction::ScanQrCode => "sc_scan_qr",
        }
    }

    pub fn default_binding(self) -> KeyBinding {
        match self {
            ShortcutAction::NewTab => KeyBinding::ctrl(b'T' as u32),
            ShortcutAction::NewWindow => KeyBinding::ctrl(b'N' as u32),
            ShortcutAction::NewPrivate => KeyBinding::ctrl_shift(b'N' as u32),
            ShortcutAction::NewEmber => KeyBinding::ctrl_shift(b'E' as u32),
            ShortcutAction::CloseTab => KeyBinding::ctrl(b'W' as u32),
            ShortcutAction::ReopenTab => KeyBinding::ctrl_shift(b'T' as u32),
            ShortcutAction::FocusAddress => KeyBinding::ctrl(b'L' as u32),
            ShortcutAction::ReloadPage => KeyBinding::ctrl(b'R' as u32),
            ShortcutAction::ToggleVerticalTabs => KeyBinding::ctrl_shift(b'V' as u32),
            ShortcutAction::ToggleBookmarksBar => KeyBinding::ctrl_shift(b'B' as u32),
            ShortcutAction::BookmarkPage => KeyBinding::ctrl(b'D' as u32),
            ShortcutAction::OpenHistory => KeyBinding::ctrl(b'H' as u32),
            ShortcutAction::OpenDownloads => KeyBinding::ctrl(b'J' as u32),
            ShortcutAction::OpenSettings => KeyBinding::ctrl(VK_OEM_COMMA),
            ShortcutAction::ToggleFullscreen => KeyBinding::plain(VK_F11),
            ShortcutAction::ToggleDevTools => KeyBinding::plain(VK_F12),
            ShortcutAction::ScreenshotVisible => KeyBinding::ctrl_shift(b'S' as u32),
            ShortcutAction::ScreenshotFullPage => KeyBinding::ctrl_shift(b'F' as u32),
            ShortcutAction::ScreenshotRegion => KeyBinding::ctrl_shift(b'X' as u32),
            ShortcutAction::ScanQrCode => KeyBinding::ctrl_shift(b'Q' as u32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyBinding {
    pub vk: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyBinding {
    pub const fn new(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Self {
        Self { vk, ctrl, shift, alt }
    }

    pub const fn plain(vk: u32) -> Self {
        Self::new(vk, false, false, false)
    }

    pub const fn ctrl(vk: u32) -> Self {
        Self::new(vk, true, false, false)
    }

    pub const fn ctrl_shift(vk: u32) -> Self {
        Self::new(vk, true, true, false)
    }

    pub fn matches(self, vk: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        self.vk == vk && self.ctrl == ctrl && self.shift == shift && self.alt == alt
    }

    /// Prevents binding bare modifiers, navigation/typing keys, or essential editor clipboard shortcuts.
    pub fn is_safe_for_rebind(self) -> bool {
        if matches!(self.vk, 0 | VK_SHIFT | VK_CONTROL | VK_MENU | 0x5B | 0x5C | VK_ESCAPE | VK_RETURN | VK_TAB) {
            return false;
        }
        // Reject unmodified typing keys / space / backspace
        let is_fn_key = (0x70..=0x87).contains(&self.vk);
        if !self.ctrl && !self.alt && !is_fn_key {
            return false;
        }
        // Protect clipboard & undo/redo editor shortcuts (Ctrl+C/V/X/A/Z/Y)
        if self.ctrl && !self.shift && !self.alt {
            if matches!(self.vk as u8, b'C' | b'V' | b'X' | b'A' | b'Z' | b'Y') {
                return false;
            }
        }
        // Reject bare Space with only Shift
        if self.vk == VK_SPACE && !self.ctrl && !self.alt {
            return false;
        }
        true
    }

    pub fn format_label(self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if self.ctrl { parts.push("Ctrl".to_string()); }
        if self.alt { parts.push("Alt".to_string()); }
        if self.shift { parts.push("Shift".to_string()); }
        parts.push(vk_display_name(self.vk));
        parts.join("+")
    }
}

pub fn vk_display_name(vk: u32) -> String {
    if (0x41..=0x5A).contains(&vk) || (0x30..=0x39).contains(&vk) {
        return (vk as u8 as char).to_string();
    }
    if (0x70..=0x87).contains(&vk) {
        return format!("F{}", vk - 0x6F);
    }
    match vk {
        VK_TAB => "Tab",
        VK_SPACE => "Space",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        VK_OEM_COMMA => ",",
        0xBE => ".",
        0xBF => "/",
        0xBA => ";",
        0xDE => "'",
        0xDB => "[",
        0xDD => "]",
        0xDC => "\\",
        VK_OEM_MINUS => "-",
        VK_OEM_PLUS => "=",
        0xC0 => "`",
        0x2D => "Ins",
        0x2E => "Del",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PgUp",
        0x22 => "PgDn",
        _ => return format!("0x{vk:02X}"),
    }
    .to_string()
}

#[derive(Debug, Clone)]
pub struct ShortcutMap {
    bindings: HashMap<ShortcutAction, KeyBinding>,
}

impl Default for ShortcutMap {
    fn default() -> Self {
        let mut bindings = HashMap::new();
        for &action in ShortcutAction::ALL {
            bindings.insert(action, action.default_binding());
        }
        Self { bindings }
    }
}

impl ShortcutMap {
    pub fn from_overrides(overrides: &HashMap<String, KeyBinding>) -> Self {
        let mut map = Self::default();
        for (id, binding) in overrides {
            if let Some(action) = ShortcutAction::from_id(id) {
                if binding.is_safe_for_rebind() {
                    map.bindings.insert(action, *binding);
                }
            }
        }
        map
    }

    pub fn binding_for(&self, action: ShortcutAction) -> KeyBinding {
        self.bindings
            .get(&action)
            .copied()
            .unwrap_or_else(|| action.default_binding())
    }

    pub fn match_action(&self, vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<ShortcutAction> {
        for &action in ShortcutAction::ALL {
            if self.binding_for(action).matches(vk, ctrl, shift, alt) {
                return Some(action);
            }
        }
        None
    }

    /// Returns true if this key combo should be intercepted from WebView2 by KryonWeb.
    pub fn is_intercepted(&self, vk: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        if self.match_action(vk, ctrl, shift, alt).is_some() {
            return true;
        }
        // Built-in secondary browser accelerators that stay active alongside custom bindings.
        if vk == VK_F5 {
            return true;
        }
        if alt && (vk == b'D' as u32 || vk == 0x25 || vk == 0x27) {
            return true;
        }
        if ctrl && !alt {
            if vk == VK_TAB {
                return true;
            }
            if matches!(vk, VK_OEM_PLUS | VK_ADD | VK_OEM_MINUS | VK_SUBTRACT | VK_NUMPAD0) {
                return true;
            }
            if !shift && (b'0'..=b'9').contains(&(vk as u8)) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebind_safety_and_matching_work() {
        let mut overrides = HashMap::new();
        overrides.insert("new_tab".to_string(), KeyBinding::ctrl_shift(b'K' as u32));
        overrides.insert("close_tab".to_string(), KeyBinding::ctrl(b'V' as u32)); // unsafe — must be ignored
        let map = ShortcutMap::from_overrides(&overrides);

        assert_eq!(map.binding_for(ShortcutAction::NewTab).format_label(), "Ctrl+Shift+K");
        assert_eq!(map.match_action(b'K' as u32, true, true, false), Some(ShortcutAction::NewTab));
        assert!(map.is_intercepted(b'K' as u32, true, true, false));

        // Clipboard shortcuts stay protected and pass through to WebView2
        assert_eq!(map.binding_for(ShortcutAction::CloseTab), KeyBinding::ctrl(b'W' as u32));
        assert!(!map.is_intercepted(b'V' as u32, true, false, false));
        assert!(!map.is_intercepted(b'C' as u32, true, false, false));
        assert!(!map.is_intercepted(b'X' as u32, true, false, false));
        assert!(!map.is_intercepted(b'A' as u32, true, false, false));
        assert!(!map.is_intercepted(b'B' as u32, true, false, false));
        assert!(!map.is_intercepted(b'E' as u32, true, false, false));
    }
}
