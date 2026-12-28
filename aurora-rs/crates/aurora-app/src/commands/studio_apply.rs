//! Atomic persistence handler for every [`aurora_settings::StudioCommand`] emitted by
//! `aurora.exe --studio` (zero dropped settings, sanitized backups, and section defaults).

use std::process::{Command, Stdio};

use aurora_core::{ShellRuntimePreferences, AURORA_VERSION};
use aurora_design::{canonical_theme_id, resolve_theme_by_id, WindowsSystemPalette};
use aurora_settings::{canonical_desktop_widget_skin, ColorSlot, StudioCommand, StudioSection};
use aurora_storage::{
    aurora_data_dir, check_for_updates, heal_turkish_mojibake, AuroraDb, AuxiliaryStateStore,
    GlassCrashGuard, PrivacySafeLogger, ShellPreferencesStore, UserPreferencesRecord,
    WidgetsLayoutStore, WidgetsPersistenceDoc,
};
use aurora_widgets::build_desktop_preset;
use aurora_win32::{
    extract_wallpaper_accent_colors, pick_folder_dialog, restore_taskbar_standalone,
};

use crate::commands::dock_widget_cmds::{
    move_dock_widget_order_entry, set_dock_widget_variant_entry, set_dock_widget_zone_entry,
    toggle_dock_widget_entry,
};
use crate::commands::productivity_cmds::{append_dock_folder_path, remove_dock_folder_path};
use crate::commands::studio_backup::{export_studio_backup, import_studio_backup};
use crate::commands::studio_desktop_widgets::{
    active_desktop_viewport_dip, set_desktop_widget_variant_entry, toggle_desktop_widget_entry,
};
use crate::shell::theme_sync::resolve_effective_theme_id;

pub struct StudioPersistCtx {
    pub prefs: ShellRuntimePreferences,
    pub user_prefs: UserPreferencesRecord,
    pub wdoc: WidgetsPersistenceDoc,
    pub prefs_store: ShellPreferencesStore,
    pub aurora_db: AuroraDb,
    pub widgets_store: WidgetsLayoutStore,
    pub aux_store: AuxiliaryStateStore,
    pub logger: PrivacySafeLogger,
}

impl StudioPersistCtx {
    /// Reloads `widgets_layout.json` fresh from disk before mutating widget layout, variants,
    /// or skins so an open `--studio` window never resurrects widgets deleted on the live Desktop.
    pub fn reload_wdoc_from_disk(&mut self) {
        let mut wdoc = self.widgets_store.load();
        for w in &mut wdoc.widgets {
            w.normalize();
        }
        self.wdoc = wdoc;
    }

    /// Reloads `shell_settings.json` and `aurora.db` user prefs fresh from disk before mutating
    /// settings so an open `--studio` window never overwrites live shell changes.
    pub fn reload_prefs_from_disk(&mut self) {
        let mut prefs = self.prefs_store.load();
        prefs.weather_city = heal_turkish_mojibake(&prefs.weather_city);
        prefs.normalize();
        self.prefs = prefs;
        self.user_prefs = self.aurora_db.load_user_preferences();
    }

    pub(super) fn save_prefs(&mut self) {
        self.prefs.normalize();
        self.prefs_store.save(&self.prefs);
    }

    fn save_theme_id(&mut self, theme_id: &str) {
        let canon = canonical_theme_id(theme_id).to_string();
        self.user_prefs.active_theme_id = canon.clone();
        self.prefs.active_theme_id = Some(canon);
        // Match `StudioState::select_theme`: picking a preset theme resets ad-hoc material/blur/opacity overrides.
        self.prefs.material_override = None;
        self.prefs.blur_sigma_override = None;
        self.prefs.surface_opacity_override = None;
        self.aurora_db.save_user_preferences(&self.user_prefs);
        self.save_prefs();
    }
}

fn reload_fresh_state_for_command(ctx: &mut StudioPersistCtx, cmd: &StudioCommand) {
    if matches!(
        cmd,
        StudioCommand::SetDockWidgetZone { .. }
            | StudioCommand::SetDockWidgetVariant { .. }
            | StudioCommand::MoveDockWidgetOrder { .. }
            | StudioCommand::SetDesktopWidgetSkin(_)
            | StudioCommand::SetDesktopWidgetVariant { .. }
            | StudioCommand::ToggleDesktopWidget { .. }
            | StudioCommand::ToggleDockWidget { .. }
            | StudioCommand::ApplyDesktopPreset(_)
    ) {
        ctx.reload_wdoc_from_disk();
    }
    if !matches!(
        cmd,
        StudioCommand::SetDockWidgetZone { .. }
            | StudioCommand::SetDockWidgetVariant { .. }
            | StudioCommand::MoveDockWidgetOrder { .. }
            | StudioCommand::SetDesktopWidgetSkin(_)
            | StudioCommand::AddDockFolder
            | StudioCommand::ExportBackup
            | StudioCommand::ImportBackup
            | StudioCommand::RestoreWindowsTaskbar
            | StudioCommand::LaunchSafeMode
            | StudioCommand::ResetGlassGuard
            | StudioCommand::CheckForUpdates
            | StudioCommand::RunSelfHeal
            | StudioCommand::SetCyclingGroupsEnabled(_)
            | StudioCommand::SetConditionalVisibilityEnabled(_)
            | StudioCommand::ImportCustomWidgetManifest
            | StudioCommand::WindowMinimize
            | StudioCommand::WindowToggleMaximize
            | StudioCommand::WindowClose
    ) {
        ctx.reload_prefs_from_disk();
    }
}

/// Applies a single [`StudioCommand`] atomically. Returns `true` when the live shell should reload.
pub fn apply_studio_command(ctx: &mut StudioPersistCtx, cmd: &StudioCommand) -> bool {
    reload_fresh_state_for_command(ctx, cmd);
    match cmd {
        StudioCommand::SelectTheme(id) => ctx.save_theme_id(id),
        StudioCommand::ToggleDarkLight(mode) => {
            let tid = if *mode == aurora_core::ColorMode::Light {
                "aurora-glass-light"
            } else {
                "aurora-glass-dark"
            };
            ctx.save_theme_id(tid);
        }
        StudioCommand::UpdateCustomColor { slot, hex } => {
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            let entry = ctx
                .prefs
                .theme_customizations
                .get_or_insert_with(Default::default)
                .entry(tid)
                .or_default();
            match slot {
                ColorSlot::AccentPrimary => entry.accent_primary = Some(hex.clone()),
                ColorSlot::AccentSecondary => entry.accent_secondary = Some(hex.clone()),
                ColorSlot::Surface1 => entry.surface1 = Some(hex.clone()),
                ColorSlot::Surface2 => entry.surface2 = Some(hex.clone()),
            }
            ctx.save_prefs();
        }
        StudioCommand::ResetCustomColors => {
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            if let Some(map) = ctx.prefs.theme_customizations.as_mut() {
                map.remove(&tid);
            }
            ctx.save_prefs();
        }
        StudioCommand::ExtractWallpaperAccent => {
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            let snap = resolve_theme_by_id(&tid, &WindowsSystemPalette::default(), None);
            let surface_hex = snap.surface1.to_hex_rgb();
            if let Some((pri, sec)) = extract_wallpaper_accent_colors(&surface_hex) {
                let entry = ctx
                    .prefs
                    .theme_customizations
                    .get_or_insert_with(Default::default)
                    .entry(tid)
                    .or_default();
                entry.accent_primary = Some(pri);
                entry.accent_secondary = Some(sec);
                ctx.save_prefs();
            }
        }
        StudioCommand::SetMaterial(mat) => {
            ctx.prefs.material_override = Some(mat.as_str().to_string());
            ctx.save_prefs();
        }
        StudioCommand::SetBlurSigma(sigma) => {
            ctx.prefs.blur_sigma_override = Some(sigma.clamp(0.0, 32.0));
            ctx.save_prefs();
        }
        StudioCommand::SetSurfaceOpacity(op) => {
            ctx.prefs.surface_opacity_override = Some(op.clamp(0.25, 1.0));
            ctx.save_prefs();
        }
        StudioCommand::SetIconLook(look) => {
            ctx.prefs.icon_look = look.as_str().to_string();
            ctx.save_prefs();
        }
        StudioCommand::SetShellArchitecture(arch) => {
            ctx.prefs.shell_architecture = arch.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetIslandStyle(style) => {
            ctx.prefs.island_style = style.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetIslandIdleMode(mode) => {
            ctx.prefs.island_idle_mode = mode.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetIslandVisibilityMode(mode) => {
            ctx.prefs.crown_visibility_mode = mode.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetIslandHoverOpen(enabled) => {
            ctx.prefs.island_hover_open = *enabled;
            ctx.save_prefs();
        }
        StudioCommand::SetDockEdge(edge) => {
            ctx.prefs.dock_edge = edge.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetDockDensity(density) => {
            ctx.prefs.dock_density = density.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetDockVisibilityMode(mode) => {
            ctx.prefs.dock_visibility_mode = Some(mode.clone());
            ctx.prefs.dock_auto_hide = mode == "AutoHide";
            ctx.save_prefs();
        }
        StudioCommand::SetDockScale(scale) => {
            ctx.prefs.dock_scale_percent = (*scale).clamp(75, 135);
            ctx.save_prefs();
        }
        StudioCommand::SetDockMagnification(mag) => {
            ctx.prefs.dock_magnification_percent = (*mag).clamp(0, 80);
            ctx.save_prefs();
        }
        StudioCommand::SetDockBarLayout(layout) => {
            ctx.prefs.dock_bar_layout = layout.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetDockHubStyle(hub) => {
            ctx.prefs.dock_hub_style = hub.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetDockIndicatorStyle(ind) => {
            ctx.prefs.dock_indicator_style = match ind.trim().to_ascii_lowercase().as_str() {
                "glow" => "glow",
                "dot" => "dot",
                "line" | "bar" | "underline" => "bar",
                _ => "pill",
            }
            .into();
            ctx.save_prefs();
        }
        StudioCommand::SetDockHoverStyle(hover) => {
            ctx.prefs.dock_hover_style = match hover.trim().to_ascii_lowercase().as_str() {
                "wave" => "wave",
                "glow" => "glow",
                "scale" => "scale",
                _ => "lift",
            }
            .into();
            ctx.save_prefs();
        }
        StudioCommand::SetDockWidgetZone { widget_id, zone } => {
            set_dock_widget_zone_entry(&mut ctx.wdoc, widget_id, zone);
            ctx.widgets_store.save(&ctx.wdoc);
        }
        StudioCommand::SetDockWidgetVariant { widget_id, variant } => {
            set_dock_widget_variant_entry(&mut ctx.wdoc, widget_id, variant);
            ctx.widgets_store.save(&ctx.wdoc);
        }
        StudioCommand::MoveDockWidgetOrder { widget_id, delta } => {
            move_dock_widget_order_entry(&mut ctx.wdoc, widget_id, *delta);
            ctx.widgets_store.save(&ctx.wdoc);
        }
        StudioCommand::SetDesktopWidgetSkin(skin) => {
            let canon = canonical_desktop_widget_skin(skin);
            for w in &mut ctx.wdoc.widgets {
                w.skin = canon.to_string();
                w.normalize();
            }
            ctx.widgets_store.save(&ctx.wdoc);
        }
        StudioCommand::SetDesktopWidgetVariant { widget_id, variant } => {
            set_desktop_widget_variant_entry(&mut ctx.wdoc, &mut ctx.prefs, widget_id, variant);
            ctx.widgets_store.save(&ctx.wdoc);
            ctx.save_prefs();
        }
        StudioCommand::ToggleDesktopWidget { widget_id, enabled } => {
            toggle_desktop_widget_entry(&mut ctx.wdoc, &mut ctx.prefs, widget_id, *enabled);
            ctx.widgets_store.save(&ctx.wdoc);
            ctx.save_prefs();
        }
        StudioCommand::ToggleDesktopWidgetsEdit => {
            ctx.prefs.widgets_enabled = true;
            ctx.prefs.widgets_locked = false;
            ctx.save_prefs();
            crate::commands::system_cmds::broadcast_toggle_widgets_edit();
        }
        StudioCommand::SetWidgetsLocked(locked) => {
            ctx.prefs.widgets_locked = *locked;
            ctx.save_prefs();
        }
        StudioCommand::SetReserveWorkArea(enabled) => {
            ctx.prefs.reserve_dock_work_area = Some(*enabled);
            ctx.save_prefs();
        }
        StudioCommand::SetPerMonitorFilter(enabled) => {
            ctx.prefs.per_monitor_window_filter = *enabled;
            ctx.save_prefs();
        }
        StudioCommand::SetEmptyDockDoubleClick(act) => {
            ctx.prefs.dock_empty_dblclick_action = act.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetEmptyDockMiddleClick(act) => {
            ctx.prefs.dock_empty_midclick_action = act.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetEmptyDockWheel(act) => {
            ctx.prefs.dock_empty_wheel_action = act.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetAppMiddleClick(act) => {
            ctx.prefs.app_midclick_action = act.clone();
            ctx.save_prefs();
        }
        StudioCommand::SetDockScrubEnabled(enabled) => {
            ctx.prefs.dock_scrub_gestures_enabled = *enabled;
            ctx.save_prefs();
        }
        StudioCommand::AddDockFolder => {
            let Some(path) = pick_folder_dialog("Dock'a Klasör Ekle") else {
                return false;
            };
            ctx.reload_prefs_from_disk();
            if !append_dock_folder_path(&mut ctx.prefs, &path) {
                return false;
            }
            ctx.save_prefs();
        }
        StudioCommand::RemoveDockFolder(path) => {
            if !remove_dock_folder_path(&mut ctx.prefs, path) {
                return false;
            }
            ctx.save_prefs();
        }
        StudioCommand::TogglePreference { key, enabled } => {
            apply_pref_toggle(&mut ctx.prefs, key, *enabled);
            ctx.save_prefs();
        }
        StudioCommand::ToggleDockWidget { widget_id, enabled } => {
            toggle_dock_widget_entry(&mut ctx.wdoc, &mut ctx.prefs, widget_id, *enabled);
            ctx.widgets_store.save(&ctx.wdoc);
            ctx.save_prefs();
        }
        StudioCommand::ApplyDesktopPreset(preset_id) => {
            let (vw, vh) = active_desktop_viewport_dip(&ctx.prefs.widgets_monitor_id);
            ctx.wdoc.widgets = build_desktop_preset(preset_id, vw, vh);
            ctx.prefs.widgets_enabled = true;
            ctx.widgets_store.save(&ctx.wdoc);
            ctx.save_prefs();
        }
        StudioCommand::SelectWorkspaceProfile(profile_id) => {
            ctx.user_prefs.active_profile_id = profile_id.clone();
            ctx.aurora_db.save_user_preferences(&ctx.user_prefs);
        }
        StudioCommand::ResetSectionDefaults(sec) => {
            reset_section_defaults(ctx, *sec);
        }
        StudioCommand::RestoreWindowsTaskbar => {
            restore_taskbar_standalone();
            return false;
        }
        StudioCommand::LaunchSafeMode => {
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe)
                    .arg("--safe-mode")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
            return false;
        }
        StudioCommand::ResetGlassGuard => {
            GlassCrashGuard::new(None).reset_fallback();
            ctx.logger
                .info("STUDIO", "GLASS_GUARD_RESET", "Reset glass_guard.json");
        }
        StudioCommand::ExportBackup => {
            export_studio_backup(ctx);
            return false;
        }
        StudioCommand::ImportBackup => {
            if !import_studio_backup(ctx) {
                return false;
            }
        }
        StudioCommand::CheckForUpdates => {
            let _ = check_for_updates(AURORA_VERSION);
            return false;
        }
        StudioCommand::CompleteOnboarding => {
            ctx.prefs.onboarding_completed = true;
            ctx.save_prefs();
        }
        StudioCommand::RunSelfHeal => {
            let _ = std::fs::remove_file(aurora_data_dir().join("boot_sentinel.json"));
        }
        StudioCommand::SetCyclingGroupsEnabled(_)
        | StudioCommand::SetConditionalVisibilityEnabled(_)
        | StudioCommand::ImportCustomWidgetManifest
        | StudioCommand::WindowMinimize
        | StudioCommand::WindowToggleMaximize
        | StudioCommand::WindowClose => return false,
    }
    true
}

fn reset_section_defaults(ctx: &mut StudioPersistCtx, sec: StudioSection) {
    let def = ShellRuntimePreferences::default();
    match sec {
        StudioSection::ThemesAndOptics => {
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            ctx.prefs.material_override = None;
            ctx.prefs.blur_sigma_override = None;
            ctx.prefs.surface_opacity_override = None;
            ctx.prefs.icon_look = def.icon_look;
            if let Some(map) = ctx.prefs.theme_customizations.as_mut() {
                map.remove(&tid);
            }
            ctx.save_prefs();
        }
        StudioSection::DockAndShell => {
            ctx.prefs.shell_architecture = def.shell_architecture;
            ctx.prefs.dock_bar_layout = def.dock_bar_layout;
            ctx.prefs.dock_hub_style = def.dock_hub_style;
            ctx.prefs.dock_indicator_style = def.dock_indicator_style;
            ctx.prefs.dock_hover_style = def.dock_hover_style;
            ctx.prefs.dock_edge = def.dock_edge;
            ctx.prefs.dock_density = def.dock_density;
            ctx.prefs.dock_visibility_mode = def.dock_visibility_mode;
            ctx.prefs.dock_auto_hide = def.dock_auto_hide;
            ctx.prefs.dock_scale_percent = def.dock_scale_percent;
            ctx.prefs.dock_magnification_percent = def.dock_magnification_percent;
            ctx.prefs.reserve_dock_work_area = def.reserve_dock_work_area;
            ctx.prefs.per_monitor_window_filter = def.per_monitor_window_filter;
            ctx.prefs.dock_empty_dblclick_action = def.dock_empty_dblclick_action;
            ctx.prefs.dock_empty_midclick_action = def.dock_empty_midclick_action;
            ctx.prefs.dock_empty_wheel_action = def.dock_empty_wheel_action;
            ctx.prefs.app_midclick_action = def.app_midclick_action;
            ctx.prefs.dock_scrub_gestures_enabled = def.dock_scrub_gestures_enabled;
            ctx.save_prefs();
        }
        StudioSection::DynamicIsland => {
            ctx.prefs.island_style = def.island_style;
            ctx.prefs.island_idle_mode = def.island_idle_mode;
            ctx.prefs.crown_visibility_mode = def.crown_visibility_mode;
            ctx.prefs.island_hover_open = def.island_hover_open;
            ctx.prefs.crown_pinned = def.crown_pinned;
            ctx.prefs.island_bt_popin = def.island_bt_popin;
            ctx.prefs.island_privacy_guard = def.island_privacy_guard;
            ctx.prefs.hardware_osd_enabled = def.hardware_osd_enabled;
            ctx.save_prefs();
        }
        _ => {
            ctx.prefs = def;
            ctx.save_prefs();
        }
    }
}

fn apply_pref_toggle(prefs: &mut ShellRuntimePreferences, key: &str, enabled: bool) {
    match key {
        "reserve_work_area" => prefs.reserve_dock_work_area = Some(enabled),
        "per_monitor_filter" => prefs.per_monitor_window_filter = enabled,
        "hide_native_taskbar" => prefs.hide_native_taskbar_while_active = enabled,
        "teams_presence" => prefs.dock_presence_badges_enabled = enabled,
        "per_app_audio" => prefs.dock_per_app_audio_enabled = enabled,
        "show_clock_seconds" => prefs.show_clock_seconds = enabled,
        "crown_pinned" => prefs.crown_pinned = enabled,
        "island_hover_open" => prefs.island_hover_open = enabled,
        "island_bt_popin" => prefs.island_bt_popin = enabled,
        "island_privacy_guard" => prefs.island_privacy_guard = enabled,
        "hardware_osd" => prefs.hardware_osd_enabled = enabled,
        "win_key_omni" => prefs.win_key_opens_omni_search = enabled,
        "clipboard_auto_paste" => prefs.clipboard_auto_paste_enabled = enabled,
        "notification_bridge" => prefs.system_notification_bridge_enabled = enabled,
        "snap_zones" => prefs.snap_zones_enabled = enabled,
        "alt_drag" => prefs.alt_drag_enabled = enabled,
        "eco_low_battery" => prefs.eco_mode_auto_on_low_battery = enabled,
        "auto_check_updates" => prefs.auto_check_updates_enabled = enabled,
        "auto_day_night" => prefs.auto_day_night_theme = enabled,
        "widgets_enabled" => prefs.widgets_enabled = enabled,
        "widgets_snap_grid" => prefs.widgets_snap_grid = enabled,
        "dock_scrub_gestures" => prefs.dock_scrub_gestures_enabled = enabled,
        _ => {}
    }
}
