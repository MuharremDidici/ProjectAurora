//! Notifications, WPN badges/presences, server-side Jump List registry (`jl-*`),
//! and 120s TTL live System Tray menu cache (`tm-*` / `tjl-*`).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use aurora_core::{
    AppJumpListSnapshot, BackgroundTrayApp, DockAppGroup, JumpListItem, SystemToastNotification,
    TrayAppMenuSnapshot, TrayMenuItem,
};
use aurora_design::BgraSurface;
use aurora_ui::IslandToastView;
use aurora_win32::{AppWpnBadge, AppWpnPresence, WpnPollUpdate};

use super::badges::{
    is_notification_app_muted, is_system_noise_primary_id, reconcile_title_badge_hold,
    resolve_best_group_key_for_primary_id, HeldTitleBadge,
};

pub const TRAY_MENU_CACHE_TTL: Duration = Duration::from_secs(120);
pub const JUMP_LIST_CACHE_TTL: Duration = Duration::from_secs(15);

type JumpListCacheEntry = (Instant, AppJumpListSnapshot, Vec<(usize, BgraSurface)>);

/// Resolved server-side action for a clicked tray menu item.
#[derive(Debug, Clone)]
pub enum ResolvedTrayMenuAction {
    NativeItem { item: TrayMenuItem, source: String },
    JumpListItem(JumpListItem),
}

/// Notifications, background tray, Jump Lists, and live tray context menu state slice.
pub struct NotificationsSlice {
    pub created_at: Instant,
    pub wpn_current_boot_id: i64,
    pub wpn_badges: Vec<AppWpnBadge>,
    pub wpn_presences: Vec<AppWpnPresence>,
    pub live_toast_unread: HashMap<String, Vec<(i64, i64)>>,
    pub acknowledged_stale_badges: HashMap<String, (i64, i64, Option<u32>, bool)>,
    pub title_badge_hold: HashMap<String, HeldTitleBadge>,
    pub notification_history: Vec<SystemToastNotification>,
    pub active_island_toast: Option<IslandToastView>,
    pub island_toast_until_ms: u64,
    pub tray_apps: Vec<BackgroundTrayApp>,
    pub promoted_tray_apps: Vec<String>,
    pub active_jump_list: Option<AppJumpListSnapshot>,
    pub active_jump_list_group_key: Option<String>,
    pub active_jump_list_loading: bool,
    pub active_jump_list_items: HashMap<String, JumpListItem>,
    pub jump_list_cache: HashMap<String, JumpListCacheEntry>,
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
            created_at: Instant::now(),
            wpn_current_boot_id: 0,
            wpn_badges: Vec::new(),
            wpn_presences: Vec::new(),
            live_toast_unread: HashMap::new(),
            acknowledged_stale_badges: HashMap::new(),
            title_badge_hold: HashMap::new(),
            notification_history: history,
            active_island_toast: None,
            island_toast_until_ms: 0,
            tray_apps: Vec::new(),
            promoted_tray_apps: Vec::new(),
            active_jump_list: None,
            active_jump_list_group_key: None,
            active_jump_list_loading: false,
            active_jump_list_items: HashMap::new(),
            jump_list_cache: HashMap::new(),
            active_tray_menu: None,
            active_tray_menu_key: None,
            active_tray_menu_source: String::new(),
            active_tray_menu_items: HashMap::new(),
            active_tray_jump_items: HashMap::new(),
            tray_menu_cache: HashMap::new(),
        }
    }

    pub fn monotonic_ms(&self) -> u64 {
        self.created_at.elapsed().as_millis() as u64
    }

    /// Reconciles title-badge hysteresis, clears active-group toast unreads, and records
    /// pre-boot stale WPN badges (never live `row_id < 0` watcher badges) on focus.
    pub fn reconcile_with_dock_groups(&mut self, groups: &[DockAppGroup], now_ms: u64) -> bool {
        let mut changed = reconcile_title_badge_hold(&mut self.title_badge_hold, groups, now_ms);
        let active_keys: HashSet<&str> = groups
            .iter()
            .filter(|g| g.has_active)
            .map(|g| g.group_key.as_str())
            .collect();
        if active_keys.is_empty() {
            return changed;
        }
        let before = self.live_toast_unread.len();
        self.live_toast_unread.retain(|pid, _| {
            resolve_best_group_key_for_primary_id(groups, pid)
                .is_none_or(|gk| !active_keys.contains(gk))
        });
        changed |= self.live_toast_unread.len() != before;
        if self.wpn_current_boot_id > 0 {
            for b in &self.wpn_badges {
                if b.row_id >= 0
                    && b.boot_id > 0
                    && b.boot_id < self.wpn_current_boot_id
                    && resolve_best_group_key_for_primary_id(groups, &b.primary_id)
                        .is_some_and(|gk| active_keys.contains(gk))
                {
                    let pid = b.primary_id.trim().to_ascii_lowercase();
                    let sig = (b.row_id, b.arrival_ft, b.count, b.is_dot);
                    if self.acknowledged_stale_badges.get(&pid) != Some(&sig) {
                        self.acknowledged_stale_badges.insert(pid, sig);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Immediately clears held title badges and toast unreads for the group owning `hwnd`.
    pub fn clear_active_hwnd_holds(&mut self, groups: &[DockAppGroup], hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        let Some(gk) = groups
            .iter()
            .find(|g| g.windows.iter().any(|w| w.hwnd == hwnd))
            .map(|g| g.group_key.clone())
        else {
            return false;
        };
        let cleared_hold = self.title_badge_hold.remove(&gk).is_some();
        let before = self.live_toast_unread.len();
        self.live_toast_unread.retain(|pid, _| {
            resolve_best_group_key_for_primary_id(groups, pid).is_none_or(|r| r != gk)
        });
        cleared_hold || self.live_toast_unread.len() != before
    }

    /// Applies a `WpnPollUpdate` with stale-ack pruning, cleared-badge toast cleanup,
    /// active-app deduplication, and Island toast scheduling. Returns toasts to persist.
    pub fn apply_wpn_update(
        &mut self,
        groups: &[DockAppGroup],
        muted_apps: &[String],
        focus_mode_enabled: bool,
        upd: WpnPollUpdate,
        now_ms: u64,
    ) -> Vec<SystemToastNotification> {
        if upd.current_boot_id > 0 {
            self.wpn_current_boot_id = upd.current_boot_id;
        }
        let next_sigs: HashMap<String, (i64, i64, Option<u32>, bool)> = upd
            .app_badges
            .iter()
            .map(|b| {
                (
                    b.primary_id.trim().to_ascii_lowercase(),
                    (b.row_id, b.arrival_ft, b.count, b.is_dot),
                )
            })
            .collect();
        self.acknowledged_stale_badges
            .retain(|pid, sig| sig.0 >= 0 && next_sigs.get(pid) == Some(sig));
        let cleared: Vec<String> = self
            .wpn_badges
            .iter()
            .map(|b| b.primary_id.trim().to_ascii_lowercase())
            .filter(|pid| !next_sigs.contains_key(pid))
            .collect();
        for pid in cleared {
            self.live_toast_unread.remove(&pid);
        }
        self.wpn_badges = upd.app_badges;
        self.wpn_presences = upd.app_presences;

        let active_keys: HashSet<&str> = groups
            .iter()
            .filter(|g| g.has_active)
            .map(|g| g.group_key.as_str())
            .collect();
        let incoming: HashSet<String> = upd
            .new_toasts
            .iter()
            .map(|(t, _)| t.primary_id.trim().to_ascii_lowercase())
            .collect();
        self.live_toast_unread.retain(|pid, evs| {
            let live = upd.active_toast_primary_ids.contains(pid) || incoming.contains(pid);
            let active = resolve_best_group_key_for_primary_id(groups, pid)
                .is_some_and(|gk| active_keys.contains(gk));
            !evs.is_empty() && live && !active
        });

        let mut persisted = Vec::with_capacity(upd.new_toasts.len());
        for (toast, arrival_ft) in upd.new_toasts {
            let muted = is_notification_app_muted(muted_apps, &toast.app_name, &toast.primary_id);
            persisted.push(toast.clone());
            self.notification_history
                .retain(|e| e.notification_id != toast.notification_id);
            self.notification_history.insert(0, toast.clone());
            self.notification_history.truncate(80);
            if muted || is_system_noise_primary_id(&toast.primary_id) {
                continue;
            }
            let pid = toast.primary_id.trim().to_ascii_lowercase();
            let active = resolve_best_group_key_for_primary_id(groups, &toast.primary_id)
                .is_some_and(|gk| active_keys.contains(gk));
            if !pid.is_empty() && !active {
                let entry = self.live_toast_unread.entry(pid).or_default();
                let ev = (toast.notification_id, arrival_ft);
                if !entry.contains(&ev) {
                    entry.push(ev);
                }
            }
            if !focus_mode_enabled {
                self.push_island_toast(
                    toast.notification_id,
                    toast.app_name,
                    toast.title,
                    toast.body,
                    now_ms,
                );
            }
        }
        persisted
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

    /// Clears any stale Jump List from a previous app and marks `group_key` as loading.
    pub fn begin_jump_list_loading(&mut self, group_key: &str) {
        self.active_jump_list = None;
        self.active_jump_list_items.clear();
        self.active_jump_list_group_key = Some(group_key.to_string());
        self.active_jump_list_loading = true;
    }

    /// Looks up a fresh cached Jump List + decoded icons for `group_key`.
    pub fn lookup_cached_jump_list(
        &self,
        group_key: &str,
    ) -> Option<(AppJumpListSnapshot, Vec<(usize, BgraSurface)>)> {
        let key = group_key.trim().to_ascii_lowercase();
        let (ts, snap, icons) = self.jump_list_cache.get(&key)?;
        if ts.elapsed() < JUMP_LIST_CACHE_TTL {
            Some((snap.clone(), icons.clone()))
        } else {
            None
        }
    }

    /// Stores a Jump List snapshot + decoded icons in the bounded 16-entry TTL cache.
    pub fn store_cached_jump_list(
        &mut self,
        group_key: &str,
        snapshot: &AppJumpListSnapshot,
        icons: &[(usize, BgraSurface)],
    ) {
        let key = group_key.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.jump_list_cache
            .retain(|_, (ts, _, _)| ts.elapsed() < JUMP_LIST_CACHE_TTL);
        if !self.jump_list_cache.contains_key(&key) && self.jump_list_cache.len() >= 16 {
            if let Some(oldest) = self
                .jump_list_cache
                .iter()
                .min_by_key(|(_, (ts, _, _))| *ts)
                .map(|(k, _)| k.clone())
            {
                self.jump_list_cache.remove(&oldest);
            }
        }
        self.jump_list_cache
            .insert(key, (Instant::now(), snapshot.clone(), icons.to_vec()));
    }

    /// Registers Jump List items under fresh opaque server IDs (`jl-0`, `jl-1`, ...).
    pub fn populate_jump_list(&mut self, group_key: &str, snapshot: AppJumpListSnapshot) {
        const MAX_ITEMS: usize = 64;
        self.active_jump_list_items.clear();
        self.active_jump_list_group_key = Some(group_key.to_string());
        self.active_jump_list_loading = false;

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

    #[test]
    fn wpn_update_reconciles_focus_clear_never_acks_live_teams_watcher_and_honors_focus_mode() {
        use aurora_core::AppWindowEntry;
        let mut slice = NotificationsSlice::new(Vec::new());
        let teams_group = |active: bool| DockAppGroup {
            group_key: "ms-teams".into(),
            display_name: "Microsoft Teams".into(),
            executable_path: "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            is_pinned: true,
            pin_id: Some("pin-teams".into()),
            has_active: active,
            needs_attention: false,
            progress_percent: None,
            aumid: None,
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows: vec![AppWindowEntry {
                hwnd: 777,
                title: "Sohbet | Microsoft Teams".into(),
                process_name: "ms-teams".into(),
                executable_path: String::new(),
                process_id: 777,
                is_active: active,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                monitor_device_id: "MON1".into(),
                progress_percent: None,
                aumid: Some("MSTeams_8wekyb3d8bbwe!MSTeams".into()),
            }],
        };

        let ft = 9_000_000_000_000i64;
        let toast = SystemToastNotification {
            notification_id: 88,
            app_name: "Microsoft Teams".into(),
            title: "Yeni Mesaj".into(),
            body: "Test".into(),
            arrived_at_utc: "2026-12-29T12:00:00Z".into(),
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            handler_type: "app:immersive".into(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        };
        let mut active_pids = HashSet::new();
        active_pids.insert("msteams_8wekyb3d8bbwe!msteams".into());

        // Focus mode suppresses Island toast pop-in, but still tracks Dock unread toast.
        let upd = WpnPollUpdate {
            new_toasts: vec![(toast, ft)],
            active_toast_primary_ids: active_pids,
            app_badges: vec![AppWpnBadge {
                row_id: -1,
                primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
                count: Some(2),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 100,
            }],
            current_boot_id: 200,
            ..Default::default()
        };
        let persisted = slice.apply_wpn_update(&[teams_group(false)], &[], true, upd, 1_000);
        assert_eq!(persisted.len(), 1);
        assert!(slice.active_island_toast.is_none());
        assert_eq!(
            slice
                .live_toast_unread
                .get("msteams_8wekyb3d8bbwe!msteams")
                .map(Vec::len),
            Some(1)
        );

        // Focusing Teams clears live_toast_unread, and NEVER inserts row_id == -1 into stale ack.
        slice.reconcile_with_dock_groups(&[teams_group(true)], 2_000);
        assert!(slice.live_toast_unread.is_empty());
        assert!(slice.acknowledged_stale_badges.is_empty());

        // Pre-boot stale WPN badge (row_id >= 0, boot_id < current_boot_id) IS acknowledged on focus.
        let stale_upd = WpnPollUpdate {
            app_badges: vec![AppWpnBadge {
                row_id: 42,
                primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
                count: Some(1),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 100,
            }],
            current_boot_id: 200,
            ..Default::default()
        };
        let _ = slice.apply_wpn_update(&[teams_group(false)], &[], false, stale_upd, 2_500);
        slice.reconcile_with_dock_groups(&[teams_group(true)], 3_000);
        assert_eq!(
            slice
                .acknowledged_stale_badges
                .get("msteams_8wekyb3d8bbwe!msteams"),
            Some(&(42, ft, Some(1), false))
        );

        // clear_active_hwnd_holds immediately drops held title badge on foreground focus event.
        slice.title_badge_hold.insert(
            "ms-teams".into(),
            super::super::badges::HeldTitleBadge {
                count: 2,
                is_dot: false,
                last_seen_ms: 3_000,
            },
        );
        assert!(slice.clear_active_hwnd_holds(&[teams_group(false)], 777));
        assert!(!slice.title_badge_hold.contains_key("ms-teams"));
    }

    #[test]
    fn jump_list_loading_clears_stale_app_data_and_cache_respects_group_isolation() {
        let mut slice = NotificationsSlice::new(Vec::new());
        let snap_a = AppJumpListSnapshot {
            app_id: "Chrome".into(),
            categories: vec![aurora_core::JumpListCategory {
                title: "Görevler".into(),
                kind: "tasks".into(),
                items: vec![JumpListItem {
                    id: String::new(),
                    title: "Yeni pencere".into(),
                    target_path: r"C:\Chrome\chrome.exe".into(),
                    ..Default::default()
                }],
            }],
        };
        let icon = BgraSurface::from_premultiplied_bgra(2, 2, vec![255; 16]).unwrap();
        slice.store_cached_jump_list("chrome", &snap_a, &[(0, icon)]);
        slice.populate_jump_list("chrome", snap_a);
        assert!(!slice.active_jump_list_loading);
        assert!(slice.resolve_jump_list_item("chrome", "jl-0").is_some());
        assert!(slice.resolve_jump_list_item("edge", "jl-0").is_none());

        // Switching to Edge clears Chrome's active Jump List immediately.
        slice.begin_jump_list_loading("edge");
        assert!(slice.active_jump_list_loading);
        assert!(slice.active_jump_list.is_none());
        assert_eq!(slice.active_jump_list_group_key.as_deref(), Some("edge"));
        assert!(slice.resolve_jump_list_item("chrome", "jl-0").is_none());
        assert!(slice.lookup_cached_jump_list("chrome").is_some());
        assert!(slice.lookup_cached_jump_list("edge").is_none());
    }
}
