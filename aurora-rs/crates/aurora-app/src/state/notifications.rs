//! Notifications, WPN badges/presences, server-side Jump List registry (`jl-*`),
//! and 120s TTL live System Tray menu cache (`tm-*` / `tjl-*`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use aurora_core::{
    AppJumpListSnapshot, BackgroundTrayApp, JumpListItem, SystemToastNotification,
    TrayAppMenuSnapshot, TrayMenuItem,
};
use aurora_ui::IslandToastView;
use aurora_win32::{AppWpnBadge, AppWpnPresence};

pub const TRAY_MENU_CACHE_TTL: Duration = Duration::from_secs(120);

/// Resolved server-side action for a clicked tray menu item.
#[derive(Debug, Clone)]
pub enum ResolvedTrayMenuAction {
    NativeItem { item: TrayMenuItem, source: String },
    JumpListItem(JumpListItem),
}

/// Notifications, background tray, Jump Lists, and live tray context menu state slice.
pub struct NotificationsSlice {
    pub wpn_badges: Vec<AppWpnBadge>,
    pub wpn_presences: Vec<AppWpnPresence>,
    pub live_toast_unread: HashMap<String, Vec<(i64, i64)>>,
    pub acknowledged_stale_badges: HashMap<String, (i64, i64, Option<u32>, bool)>,
    pub notification_history: Vec<SystemToastNotification>,
    pub active_island_toast: Option<IslandToastView>,
    pub island_toast_until_ms: u64,
    pub tray_apps: Vec<BackgroundTrayApp>,
    pub promoted_tray_apps: Vec<String>,
    pub active_jump_list: Option<AppJumpListSnapshot>,
    pub active_jump_list_group_key: Option<String>,
    pub active_jump_list_items: HashMap<String, JumpListItem>,
    pub active_tray_menu: Option<TrayAppMenuSnapshot>,
    pub active_tray_menu_key: Option<String>,
    pub active_tray_menu_source: String,
    pub active_tray_menu_items: HashMap<String, TrayMenuItem>,
    pub active_tray_jump_items: HashMap<String, JumpListItem>,
    pub tray_menu_cache:
        HashMap<String, (Instant, TrayAppMenuSnapshot, Option<AppJumpListSnapshot>)>,
}

impl NotificationsSlice {
    pub fn new(history: Vec<SystemToastNotification>) -> Self {
        Self {
            wpn_badges: Vec::new(),
            wpn_presences: Vec::new(),
            live_toast_unread: HashMap::new(),
            acknowledged_stale_badges: HashMap::new(),
            notification_history: history,
            active_island_toast: None,
            island_toast_until_ms: 0,
            tray_apps: Vec::new(),
            promoted_tray_apps: Vec::new(),
            active_jump_list: None,
            active_jump_list_group_key: None,
            active_jump_list_items: HashMap::new(),
            active_tray_menu: None,
            active_tray_menu_key: None,
            active_tray_menu_source: String::new(),
            active_tray_menu_items: HashMap::new(),
            active_tray_jump_items: HashMap::new(),
            tray_menu_cache: HashMap::new(),
        }
    }

    pub fn push_island_toast(
        &mut self,
        notification_id: i64,
        app_name: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        now_ms: u64,
    ) {
        self.active_island_toast = Some(IslandToastView {
            notification_id,
            app_name: app_name.into(),
            title: title.into(),
            body: body.into(),
        });
        self.island_toast_until_ms = now_ms.saturating_add(4500);
    }

    /// Registers Jump List items under fresh opaque server IDs (`jl-0`, `jl-1`, ...).
    pub fn populate_jump_list(&mut self, group_key: &str, snapshot: AppJumpListSnapshot) {
        const MAX_ITEMS: usize = 64;
        self.active_jump_list_items.clear();
        self.active_jump_list_group_key = Some(group_key.to_string());

        let mut next_idx = 0usize;
        let mut sanitized = snapshot;
        for cat in &mut sanitized.categories {
            for item in &mut cat.items {
                if next_idx >= MAX_ITEMS {
                    break;
                }
                if item.is_separator || item.title.trim().is_empty() {
                    continue;
                }
                let id = format!("jl-{next_idx}");
                next_idx += 1;
                item.id = id.clone();
                self.active_jump_list_items.insert(id, item.clone());
            }
        }
        self.active_jump_list = Some(sanitized);
    }

    /// Resolves a Jump List item strictly by server-assigned ID, guarding against cross-group replay.
    pub fn resolve_jump_list_item(&self, group_key: &str, item_id: &str) -> Option<JumpListItem> {
        let id = item_id.trim();
        if id.is_empty() {
            return None;
        }
        if let Some(active_gk) = self.active_jump_list_group_key.as_deref() {
            let req = group_key.trim();
            if !req.is_empty() && !active_gk.eq_ignore_ascii_case(req) {
                return None;
            }
        }
        let item = self.active_jump_list_items.get(id)?.clone();
        (!item.is_separator).then_some(item)
    }

    /// Returns `true` if a tray menu probe contains actionable items worth caching.
    pub fn is_cacheable_tray_menu(
        snapshot: &TrayAppMenuSnapshot,
        jump_snapshot: Option<&AppJumpListSnapshot>,
    ) -> bool {
        if snapshot.source.trim() == "native_opened" {
            return false;
        }
        let has_native = snapshot
            .items
            .iter()
            .any(|it| it.kind != "separator" && !it.label.trim().is_empty());
        let has_jump = jump_snapshot.is_some_and(|js| {
            js.categories.iter().any(|c| {
                c.items
                    .iter()
                    .any(|it| !it.is_separator && !it.title.trim().is_empty())
            })
        });
        has_native || has_jump
    }

    pub fn store_cached_tray_menu(
        &mut self,
        app_id: &str,
        snapshot: &TrayAppMenuSnapshot,
        jump_snapshot: Option<&AppJumpListSnapshot>,
    ) -> bool {
        let key = app_id.to_ascii_lowercase();
        if !Self::is_cacheable_tray_menu(snapshot, jump_snapshot) {
            self.tray_menu_cache.remove(&key);
            return false;
        }
        self.tray_menu_cache
            .retain(|_, (ts, _, _)| ts.elapsed() < Duration::from_secs(180));
        if self.tray_menu_cache.len() >= 32 {
            if let Some(oldest) = self
                .tray_menu_cache
                .iter()
                .min_by_key(|(_, (ts, _, _))| *ts)
                .map(|(k, _)| k.clone())
            {
                self.tray_menu_cache.remove(&oldest);
            }
        }
        self.tray_menu_cache.insert(
            key,
            (Instant::now(), snapshot.clone(), jump_snapshot.cloned()),
        );
        true
    }

    pub fn lookup_cached_tray_menu(
        &self,
        app: &BackgroundTrayApp,
        force_refresh: bool,
    ) -> Option<(TrayAppMenuSnapshot, Option<AppJumpListSnapshot>)> {
        if force_refresh {
            return None;
        }
        let key = app.id.to_ascii_lowercase();
        let (ts, snap, jump) = self.tray_menu_cache.get(&key)?;
        if ts.elapsed() < TRAY_MENU_CACHE_TTL
            && snap.process_id == app.process_id
            && snap.tooltip == app.tooltip
            && Self::is_cacheable_tray_menu(snap, jump.as_ref())
        {
            Some((snap.clone(), jump.clone()))
        } else {
            None
        }
    }

    /// Flattens native tray items (`tm-*`) and fallback Jump List items (`tjl-*`) into server state.
    pub fn populate_tray_menu(
        &mut self,
        app: &BackgroundTrayApp,
        snapshot: TrayAppMenuSnapshot,
        jump_snapshot: Option<&AppJumpListSnapshot>,
    ) {
        self.active_tray_menu_key = Some(app.id.clone());
        self.active_tray_menu_items.clear();
        self.active_tray_jump_items.clear();

        let mut next_idx = 0usize;
        let mut sanitized = snapshot;
        assign_tray_ids(
            &mut sanitized.items,
            0,
            &mut next_idx,
            &mut self.active_tray_menu_items,
        );

        let has_native = !self.active_tray_menu_items.is_empty();
        let is_native_opened = !has_native && sanitized.source.trim() == "native_opened";
        if !has_native && !is_native_opened {
            if let Some(js) = jump_snapshot {
                let mut next_jl = 0usize;
                for cat in &js.categories {
                    for item in &cat.items {
                        if next_jl >= 64 || item.is_separator || item.title.trim().is_empty() {
                            continue;
                        }
                        let id = format!("tjl-{next_jl}");
                        next_jl += 1;
                        let mut stored = item.clone();
                        stored.id = id.clone();
                        self.active_tray_jump_items.insert(id, stored);
                    }
                }
            }
        }

        self.active_tray_menu_source = if has_native {
            match sanitized.source.trim() {
                "native_hmenu" | "native_uia" => sanitized.source.trim().to_string(),
                _ => "native_hmenu".into(),
            }
        } else if is_native_opened {
            "native_opened".into()
        } else if !self.active_tray_jump_items.is_empty() {
            "jump_list".into()
        } else {
            "fallback".into()
        };
        sanitized.source = self.active_tray_menu_source.clone();
        self.active_tray_menu = Some(sanitized);
    }

    /// Resolves a clicked tray menu item strictly from server state, rejecting cross-app/disabled/separator replays.
    pub fn resolve_tray_menu_action(
        &self,
        app_key: &str,
        item_id: &str,
    ) -> Option<ResolvedTrayMenuAction> {
        let req = app_key.trim();
        let id = item_id.trim();
        if req.is_empty() || id.is_empty() {
            return None;
        }
        if let Some(active) = self.active_tray_menu_key.as_deref() {
            if !active.eq_ignore_ascii_case(req) {
                return None;
            }
        }
        if id.starts_with("tjl-") {
            let item = self.active_tray_jump_items.get(id)?.clone();
            return (!item.is_separator).then_some(ResolvedTrayMenuAction::JumpListItem(item));
        }
        if id.starts_with("tm-") {
            let item = self.active_tray_menu_items.get(id)?.clone();
            if item.kind == "separator" || item.kind == "submenu" || item.disabled {
                return None;
            }
            return Some(ResolvedTrayMenuAction::NativeItem {
                item,
                source: self.active_tray_menu_source.clone(),
            });
        }
        None
    }
}

fn assign_tray_ids(
    items: &mut [TrayMenuItem],
    depth: usize,
    next_idx: &mut usize,
    map: &mut HashMap<String, TrayMenuItem>,
) {
    if depth > 4 || *next_idx >= 256 {
        return;
    }
    for item in items {
        if *next_idx >= 256 {
            break;
        }
        let kind = match item.kind.trim().to_ascii_lowercase().as_str() {
            "separator" => "separator",
            "submenu" => "submenu",
            _ if !item.children.is_empty() => "submenu",
            _ => "item",
        };
        item.kind = kind.to_string();
        if kind == "separator" {
            item.id = format!("sep-{}", *next_idx);
            *next_idx += 1;
            continue;
        }
        let id = format!("tm-{}", *next_idx);
        *next_idx += 1;
        item.id = id.clone();
        if kind == "submenu" && !item.children.is_empty() {
            assign_tray_ids(&mut item.children, depth + 1, next_idx, map);
        }
        map.insert(id, item.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_menu_and_jump_list_registries_reject_forged_cross_app_and_disabled_items() {
        let mut slice = NotificationsSlice::new(Vec::new());
        let app = BackgroundTrayApp {
            id: "forticlient".into(),
            name: "FortiClient".into(),
            subtitle: "VPN".into(),
            executable_path: r"C:\Apps\FortiTray.exe".into(),
            process_id: 1234,
            memory_mb: 24,
            tooltip: "Connected".into(),
            is_promoted: false,
            has_native_tray_icon: true,
            icon_guid: None,
            icon_uid: Some(0),
            tray_icon_b64: None,
        };
        let snap = TrayAppMenuSnapshot {
            key: "forticlient".into(),
            app_name: "FortiClient".into(),
            subtitle: "VPN".into(),
            tooltip: "Connected".into(),
            process_id: 1234,
            source: "native_hmenu".into(),
            has_native_popup: true,
            items: vec![
                TrayMenuItem {
                    id: String::new(),
                    kind: "item".into(),
                    label: "Disconnect".into(),
                    shortcut: String::new(),
                    command_id: 42,
                    menu_path: vec![0],
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: true,
                    children: Vec::new(),
                },
                TrayMenuItem {
                    id: String::new(),
                    kind: "item".into(),
                    label: "Disabled Entry".into(),
                    shortcut: String::new(),
                    command_id: 43,
                    menu_path: vec![1],
                    checked: false,
                    radio: false,
                    disabled: true,
                    is_default: false,
                    children: Vec::new(),
                },
            ],
        };

        assert!(slice.store_cached_tray_menu(&app.id, &snap, None));
        assert!(slice.lookup_cached_tray_menu(&app, false).is_some());
        assert!(slice.lookup_cached_tray_menu(&app, true).is_none());

        slice.populate_tray_menu(&app, snap, None);
        assert!(slice
            .resolve_tray_menu_action("forticlient", "tm-0")
            .is_some());
        assert!(slice
            .resolve_tray_menu_action("forticlient", "tm-1")
            .is_none());
        assert!(slice
            .resolve_tray_menu_action("other-app", "tm-0")
            .is_none());
        assert!(slice
            .resolve_tray_menu_action("forticlient", "forged")
            .is_none());
    }
}
