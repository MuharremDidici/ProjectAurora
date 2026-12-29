//! Shell state slice: persisted preferences, active theme/icon-look, monitors, pinned apps,
//! live window catalog, Dock groups, installed apps metadata, drop shelf, QR share, and pin self-healing.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use aurora_core::{
    theme_by_id, AppWindowEntry, DockAppGroup, InstalledAppEntry, LanQrShareInfo,
    MonitorDescriptor, PinnedShortcut, ShellRuntimePreferences, SnipMode, AURORA_VERSION,
};
use aurora_design::IconLook;
use aurora_storage::{heal_turkish_mojibake, is_rejected_launch_path, UserPreferencesRecord};
use aurora_ui::{DropShelfItemView, FolderStackView, OmniFileEntry};
use aurora_win32::{format_size, is_windows_apps_sandbox_path, repair_corrupted_windows_path};

use crate::shell::theme_sync::{resolve_effective_icon_look, resolve_effective_theme_id};

use super::grouping::normalize_group_key;

#[derive(Debug, Clone)]
pub struct ShelfFileMeta {
    pub exists: bool,
    pub name: String,
    pub size_label: String,
}

/// Core shell state slice (preferences, monitors, apps, windows, shortcuts, drop shelf, diagnostics).
pub struct ShellSlice {
    pub prefs: ShellRuntimePreferences,
    pub theme_id: String,
    pub active_profile_id: String,
    pub global_icon_look: IconLook,
    pub icon_look_overrides: HashMap<String, IconLook>,
    pub monitors: Vec<MonitorDescriptor>,
    pub pinned_shortcuts: Vec<PinnedShortcut>,
    pub open_windows: Vec<AppWindowEntry>,
    pub dock_groups: Vec<DockAppGroup>,
    pub running_group_order: Vec<String>,
    pub window_seen_order: Vec<isize>,
    pub installed_apps: Vec<InstalledAppEntry>,
    pub icon_loaded: HashSet<String>,
    pub icon_request_sigs: HashMap<String, String>,
    pub tray_icon_loaded: HashSet<String>,
    pub tray_icon_request_sigs: HashMap<String, String>,
    pub folder_stacks: Vec<FolderStackView>,
    pub omni_files: Vec<OmniFileEntry>,
    pub omni_search_seq: u64,
    pub frecency: HashMap<String, u32>,
    pub drop_shelf_paths: Vec<String>,
    pub pending_drop_paths: Vec<String>,
    pub cached_shelf_meta: HashMap<String, ShelfFileMeta>,
    pub qr_share: Option<LanQrShareInfo>,
    pub qr_temp_zip_path: Option<PathBuf>,
    pub qr_download_counter: Arc<AtomicUsize>,
    pub attention_procs: HashSet<String>,
    pub fullscreen_monitors: HashSet<String>,
    pub overlapped_monitors: HashSet<String>,
    pub last_external_hwnd: isize,
    pub last_focused_by_group: HashMap<String, isize>,
    pub show_desktop_minimized_hwnds: Vec<isize>,
    pub active_snip_mode: Option<SnipMode>,
    pub snap_overlay_active: bool,
    pub snap_hover_idx: Option<usize>,
    pub active_snap_hwnd: isize,
    pub gif_recording: bool,
    pub gif_elapsed_secs: u32,
    pub latest_update: Option<aurora_core::ReleaseManifest>,
    pub update_status: String,
    pub manual_update_check_pending: bool,
    pub diag_safe_mode: bool,
    pub diag_db_recovery: bool,
    pub diag_kbd_hook_ok: bool,
    pub diag_mouse_hook_ok: bool,
    pub diag_hotkeys: Vec<(String, bool)>,
    pub diag_logs_path: String,
    pub cached_startup_enabled: bool,
}

impl ShellSlice {
    pub fn new(
        user_prefs: UserPreferencesRecord,
        mut prefs: ShellRuntimePreferences,
        pinned_shortcuts: Vec<PinnedShortcut>,
        drop_shelf_paths: Vec<String>,
        frecency: HashMap<String, u32>,
    ) -> Self {
        prefs.weather_city = heal_turkish_mojibake(&prefs.weather_city);
        prefs.normalize();
        let theme_id = resolve_effective_theme_id(&prefs, &user_prefs.active_theme_id);
        let global_icon_look = resolve_effective_icon_look(&prefs);
        let mut s = Self {
            prefs,
            theme_id,
            active_profile_id: user_prefs.active_profile_id,
            global_icon_look,
            icon_look_overrides: HashMap::new(),
            monitors: Vec::new(),
            pinned_shortcuts,
            open_windows: Vec::new(),
            dock_groups: Vec::new(),
            running_group_order: Vec::new(),
            window_seen_order: Vec::new(),
            installed_apps: Vec::new(),
            icon_loaded: HashSet::new(),
            icon_request_sigs: HashMap::new(),
            tray_icon_loaded: HashSet::new(),
            tray_icon_request_sigs: HashMap::new(),
            folder_stacks: Vec::new(),
            omni_files: Vec::new(),
            omni_search_seq: 0,
            frecency,
            drop_shelf_paths,
            pending_drop_paths: Vec::new(),
            cached_shelf_meta: HashMap::new(),
            qr_share: None,
            qr_temp_zip_path: None,
            qr_download_counter: Arc::new(AtomicUsize::new(0)),
            attention_procs: HashSet::new(),
            fullscreen_monitors: HashSet::new(),
            overlapped_monitors: HashSet::new(),
            last_external_hwnd: 0,
            last_focused_by_group: HashMap::new(),
            show_desktop_minimized_hwnds: Vec::new(),
            active_snip_mode: None,
            snap_overlay_active: false,
            snap_hover_idx: None,
            active_snap_hwnd: 0,
            gif_recording: false,
            gif_elapsed_secs: 0,
            latest_update: None,
            update_status: format!("Güncel (v{AURORA_VERSION})"),
            manual_update_check_pending: false,
            diag_safe_mode: false,
            diag_db_recovery: false,
            diag_kbd_hook_ok: false,
            diag_mouse_hook_ok: false,
            diag_hotkeys: Vec::new(),
            diag_logs_path: String::new(),
            cached_startup_enabled: false,
        };
        s.refresh_shelf_meta();
        s
    }

    pub fn effective_native_taskbar_hidden(&self) -> bool {
        self.prefs.hide_native_taskbar_while_active && !self.diag_safe_mode
    }

    pub fn effective_reserve_dock_work_area_runtime(&self) -> bool {
        self.prefs.effective_reserve_dock_work_area() && !self.diag_safe_mode
    }

    pub fn resolve_day_night_theme_for_hour(&self, hour: u32) -> String {
        let tid = if (7..19).contains(&hour) {
            &self.prefs.day_theme_id
        } else {
            &self.prefs.night_theme_id
        };
        theme_by_id(tid).id
    }

    pub fn refresh_shelf_meta(&mut self) {
        let mut next = HashMap::with_capacity(self.drop_shelf_paths.len());
        for p in &self.drop_shelf_paths {
            let path = Path::new(p);
            let exists = path.exists();
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(p)
                .to_string();
            let size_label = if exists {
                std::fs::metadata(path)
                    .map(|m| {
                        if m.is_dir() {
                            "Klasör".into()
                        } else {
                            format_size(m.len())
                        }
                    })
                    .unwrap_or_else(|_| "Dosya".into())
            } else {
                "Bulunamadı".into()
            };
            next.insert(
                p.clone(),
                ShelfFileMeta {
                    exists,
                    name,
                    size_label,
                },
            );
        }
        self.cached_shelf_meta = next;
    }

    pub fn cleanup_qr_temp_zip(&mut self) {
        if let Some(p) = self.qr_temp_zip_path.take() {
            let _ = std::fs::remove_file(p);
        }
    }

    pub fn qr_share_vm_fields(&self) -> (bool, String, String, Vec<bool>, usize) {
        match self.qr_share.as_ref() {
            Some(q) => (
                true,
                q.url.clone(),
                q.file_name.clone(),
                q.modules.clone(),
                q.matrix_size,
            ),
            None => (false, String::new(), String::new(), Vec::new(), 0),
        }
    }

    pub fn drop_shelf_views(&self) -> Vec<DropShelfItemView> {
        self.drop_shelf_paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let meta = self.cached_shelf_meta.get(p);
                DropShelfItemView {
                    id: format!("shelf-{i}"),
                    file_name: meta.map(|m| m.name.clone()).unwrap_or_else(|| p.clone()),
                    path: p.clone(),
                    size_label: meta
                        .map(|m| {
                            if m.exists {
                                m.size_label.clone()
                            } else {
                                "Eksik".into()
                            }
                        })
                        .unwrap_or_else(|| "Dosya".into()),
                }
            })
            .collect()
    }

    /// Resolves a broken, stale, or WindowsApps-sandboxed shortcut path via AUMID, filesystem
    /// backslash-reconstruction, and the installed applications catalog.
    pub fn resolve_launch_fallback(
        &self,
        raw_path: &str,
        display_name: &str,
        aumid: Option<&str>,
    ) -> Option<String> {
        let trimmed = raw_path.trim();
        let is_sandbox = is_windows_apps_sandbox_path(trimmed);

        if let Some(au) = aumid.map(str::trim).filter(|s| !s.is_empty()) {
            if trimmed.is_empty() || is_sandbox {
                return Some(format!("appsfolder:{au}"));
            }
        }
        if !trimmed.is_empty() && !is_sandbox {
            if let Some(repaired) = repair_corrupted_windows_path(trimmed) {
                if !is_windows_apps_sandbox_path(&repaired) {
                    return Some(repaired);
                }
            }
        }

        let norm_key = normalize_group_key(trimmed, display_name);
        let disp_low = display_name.trim().to_ascii_lowercase();
        let stripped_raw = trimmed.replace(['\\', '/'], "").to_ascii_lowercase();

        let mut best: Option<(u8, String)> = None;
        for app in &self.installed_apps {
            let lp = app.launch_path.trim();
            if lp.is_empty() || is_windows_apps_sandbox_path(lp) {
                continue;
            }
            let an = app.name.trim().to_ascii_lowercase();
            let lp_low = lp.to_ascii_lowercase();
            let lp_stripped = lp.replace(['\\', '/'], "").to_ascii_lowercase();

            let mut score = 0u8;
            if !stripped_raw.is_empty() && stripped_raw.len() >= 10 && lp_stripped == stripped_raw {
                score = 100;
            } else if !disp_low.is_empty() && an == disp_low {
                score = if lp_low.starts_with("appsfolder:") {
                    96
                } else {
                    94
                };
            } else if !norm_key.is_empty() && norm_key.len() >= 3 {
                let app_key = normalize_group_key(lp, &app.name);
                if app_key == norm_key {
                    score = if lp_low.starts_with("appsfolder:") {
                        88
                    } else {
                        85
                    };
                } else if an.contains(&norm_key) || (!disp_low.is_empty() && an.contains(&disp_low))
                {
                    score = 72;
                }
            }
            if score > 0 && best.as_ref().is_none_or(|(bs, _)| score > *bs) {
                best = Some((score, lp.to_string()));
            }
        }
        best.map(|(_, path)| path)
    }

    /// Startup self-healer for `PinnedShortcuts` in `aurora.db`.
    pub fn heal_pinned_shortcuts(&mut self) -> Vec<(String, String, String)> {
        let mut repaired = Vec::new();
        let snapshot = self.pinned_shortcuts.clone();
        for (idx, pin) in snapshot.iter().enumerate() {
            let cur = pin.executable_path.trim();
            let is_protocol = cur.starts_with("appsfolder:")
                || cur.starts_with("APPSFOLDER:")
                || cur.starts_with("reveal:")
                || cur.starts_with("shell:")
                || cur.starts_with("ms-")
                || cur.starts_with("http://")
                || cur.starts_with("https://");
            if is_protocol || is_rejected_launch_path(cur) {
                continue;
            }
            let is_bare_cmd =
                !cur.is_empty() && !cur.contains(':') && !cur.contains('\\') && !cur.contains('/');
            if is_bare_cmd {
                continue;
            }
            let exe_part = cur.split('|').next().unwrap_or(cur).trim();
            let needs_heal = exe_part.is_empty()
                || is_windows_apps_sandbox_path(exe_part)
                || !Path::new(exe_part).exists();
            if !needs_heal {
                continue;
            }
            if let Some(fixed) = self.resolve_launch_fallback(exe_part, &pin.display_name, None) {
                if !fixed.eq_ignore_ascii_case(cur) {
                    repaired.push((pin.display_name.clone(), cur.to_string(), fixed.clone()));
                    if let Some(slot) = self.pinned_shortcuts.get_mut(idx) {
                        slot.executable_path = fixed;
                    }
                }
            }
        }
        repaired
    }
}
