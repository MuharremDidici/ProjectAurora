//! Atomic persistence handler for every [`aurora_settings::StudioCommand`] emitted by
//! `aurora.exe --studio` (zero dropped settings, sanitized backups, and section defaults).

use std::process::{Command, Stdio};

use aurora_core::ShellRuntimePreferences;
use aurora_design::{canonical_theme_id, resolve_theme_by_id, WindowsSystemPalette};
use aurora_settings::{canonical_desktop_widget_skin, ColorSlot, StudioCommand};
use aurora_storage::{
    aurora_data_dir, heal_turkish_mojibake, AuroraDb, AuxiliaryStateStore, GlassCrashGuard,
    PrivacySafeLogger, ShellPreferencesStore, UserPreferencesRecord, WidgetsLayoutStore,
    WidgetsPersistenceDoc,
};
use aurora_widgets::build_desktop_preset;
use aurora_win32::{
    extract_wallpaper_accent_colors, pick_folder_dialog, restore_taskbar_standalone,
};

use super::dock_widget_cmds::{
    move_dock_widget_order_entry, set_dock_widget_variant_entry, set_dock_widget_zone_entry,
    toggle_dock_widget_entry,
};
use super::productivity_cmds::{append_dock_folder_path, remove_dock_folder_path};
use super::studio_backup::{
    apply_pref_toggle, export_studio_backup, import_studio_backup, reset_section_defaults,
};
use super::studio_desktop_widgets::{
    active_desktop_viewport_dip, set_desktop_widget_variant_entry, toggle_desktop_widget_entry,
};
use super::wallpaper_apply;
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
        // Match `StudioState::select_theme`: picking a preset theme resets ad-hoc material/blur/opacity
        // overrides while strictly preserving Dock architecture, bar layout, edge, and contrast boost!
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
            | StudioCommand::DownloadAndInstallUpdate(_)
            | StudioCommand::OpenReleasePage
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
        StudioCommand::SelectTheme(id) => {
            ctx.save_theme_id(id);
            if ctx.prefs.auto_sync_theme_wallpaper {
                wallpaper_apply::handle_studio_apply_theme_wallpaper(ctx, id);
            }
        }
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
        StudioCommand::ApplyThemeWallpaper(id) => {
            wallpaper_apply::handle_studio_apply_theme_wallpaper(ctx, id);
        }
        StudioCommand::RestoreOriginalWallpaper => {
            wallpaper_apply::handle_studio_restore_original_wallpaper(ctx);
        }
        StudioCommand::SetMaterial(mat) => {
            ctx.prefs.material_override = Some(mat.as_str().to_string());
            ctx.prefs.blur_sigma_override = None;
            ctx.prefs.surface_opacity_override = None;
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            if let Some(map) = ctx.prefs.theme_customizations.as_mut() {
                if let Some(entry) = map.get_mut(&tid) {
                    entry.surface_opacity = None;
                }
            }
            ctx.save_prefs();
        }
        StudioCommand::SetBlurSigma(sigma) => {
            let clamped = if sigma.is_finite() {
                sigma.clamp(0.0, 32.0)
            } else {
                0.0
            };
            ctx.prefs.blur_sigma_override = Some(clamped);
            ctx.save_prefs();
        }
        StudioCommand::SetSurfaceOpacity(op) => {
            let clamped = if op.is_finite() {
                op.clamp(0.35, 1.0)
            } else {
                0.85
            };
            ctx.prefs.surface_opacity_override = Some(clamped);
            ctx.save_prefs();
        }
        StudioCommand::SetContrastBoost(boost) => {
            ctx.prefs.theme_contrast_boost = if boost.is_finite() {
                boost.clamp(0.0, 1.0)
            } else {
                0.0
            };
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
        StudioCommand::SetDockIconSize(pct) => {
            ctx.prefs.dock_icon_size_percent = *pct;
            ctx.prefs.normalize();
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
        StudioCommand::SetControlCenterStyle(style) => {
            ctx.prefs.control_center_style = style.clone();
            ctx.prefs.normalize();
            ctx.save_prefs();
        }
        StudioCommand::SetDockStatusStyle(style) => {
            ctx.prefs.dock_status_style = style.clone();
            ctx.prefs.normalize();
            ctx.save_prefs();
        }
        StudioCommand::SetNotificationToastStyle(style) => {
            ctx.prefs.notification_toast_style = style.clone();
            ctx.prefs.normalize();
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
        StudioCommand::ResetSectionDefaults(sec) => reset_section_defaults(ctx, *sec),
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
            ctx.logger.info(
                "STUDIO",
                "UPDATE_CHECK_REQUESTED",
                "Async update check started inside Settings Studio",
            );
            return false;
        }
        StudioCommand::DownloadAndInstallUpdate(manifest) => {
            ctx.logger.info(
                "STUDIO",
                "UPDATE_DOWNLOAD_REQUESTED",
                &format!(
                    "Async verified download started for v{}",
                    manifest.version.trim()
                ),
            );
            return false;
        }
        StudioCommand::OpenReleasePage => {
            ctx.logger.info(
                "STUDIO",
                "UPDATE_RELEASE_PAGE_OPENED",
                "Opened allowlisted official GitHub release page",
            );
            return false;
        }
        StudioCommand::CompleteOnboarding => {
            ctx.prefs.onboarding_completed = true;
            ctx.save_prefs();
        }
        StudioCommand::RunSelfHeal => {
            let _ = std::fs::remove_file(aurora_data_dir().join("boot_sentinel.json"));
            crate::commands::system_cmds::broadcast_self_heal();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::shell::theme_sync::{resolve_effective_material, resolve_live_theme_snapshot};
    use aurora_core::Color;
    use aurora_design::{MaterialKind, MaterialSpec};

    static TEST_NONCE: AtomicU64 = AtomicU64::new(0);

    fn temp_studio_ctx(label: &str) -> (StudioPersistCtx, PathBuf) {
        let nonce = TEST_NONCE.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "aurora_studio_apply_{label}_{}_{}",
            std::process::id(),
            nonce
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp studio test dir");
        let data_dir = dir.join("data");
        std::fs::create_dir_all(&data_dir).expect("create temp studio data dir");
        let prefs_store = ShellPreferencesStore::new(Some(data_dir.join("shell_settings.json")));
        let aurora_db = AuroraDb::open(Some(data_dir.join("aurora.db")));
        let widgets_store = WidgetsLayoutStore::new(Some(data_dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(data_dir));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));
        let prefs = ShellRuntimePreferences::default();
        prefs_store.save(&prefs);
        let user_prefs = aurora_db.load_user_preferences();
        let wdoc = widgets_store.load();
        (
            StudioPersistCtx {
                prefs,
                user_prefs,
                wdoc,
                prefs_store,
                aurora_db,
                widgets_store,
                aux_store,
                logger,
            },
            dir,
        )
    }

    #[test]
    fn set_material_clears_stale_blur_and_opacity_overrides_across_transitions() {
        let (mut ctx, dir) = temp_studio_ctx("mat_reset");
        let pal = WindowsSystemPalette::default();

        // Start with manual blur and opacity overrides on FrostedMica
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetMaterial(MaterialKind::FrostedMica),
        ));
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetBlurSigma(29.0),
        ));
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetSurfaceOpacity(0.60),
        ));
        assert_eq!(ctx.prefs.material_override.as_deref(), Some("frosted-mica"));
        assert_eq!(ctx.prefs.blur_sigma_override, Some(29.0));
        assert_eq!(ctx.prefs.surface_opacity_override, Some(0.60));

        // Switching to OledInk MUST clear stale manual blur & opacity overrides
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetMaterial(MaterialKind::OledInk),
        ));
        assert_eq!(ctx.prefs.material_override.as_deref(), Some("oled-ink"));
        assert_eq!(ctx.prefs.blur_sigma_override, None);
        assert_eq!(ctx.prefs.surface_opacity_override, None);

        let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
        let snap_oled = resolve_live_theme_snapshot(&tid, &ctx.prefs, &pal);
        let mat_oled =
            resolve_effective_material(MaterialKind::ClearCrystal, &snap_oled, &ctx.prefs, true);
        let sig_oled = MaterialSpec::resolve(
            MaterialKind::OledInk,
            snap_oled.color_mode,
            snap_oled.surface1,
            snap_oled.border_strong,
            false,
            true,
        );
        assert_eq!(mat_oled.kind, MaterialKind::OledInk);
        assert!((mat_oled.blur_sigma - sig_oled.blur_sigma).abs() < 0.01);
        assert!((mat_oled.tint_opacity - sig_oled.tint_opacity).abs() < 0.01);

        // Switching to LiquidGlass clears overrides and resolves LiquidGlass's signature values
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetMaterial(MaterialKind::LiquidGlass),
        ));
        assert_eq!(ctx.prefs.material_override.as_deref(), Some("liquid-glass"));
        assert_eq!(ctx.prefs.blur_sigma_override, None);
        assert_eq!(ctx.prefs.surface_opacity_override, None);

        let snap_lg = resolve_live_theme_snapshot(&tid, &ctx.prefs, &pal);
        let mat_lg =
            resolve_effective_material(MaterialKind::ClearCrystal, &snap_lg, &ctx.prefs, true);
        let sig_lg = MaterialSpec::resolve(
            MaterialKind::LiquidGlass,
            snap_lg.color_mode,
            snap_lg.surface1,
            snap_lg.border_strong,
            false,
            true,
        );
        assert_eq!(mat_lg.kind, MaterialKind::LiquidGlass);
        assert!((mat_lg.blur_sigma - sig_lg.blur_sigma).abs() < 0.01);
        assert!((mat_lg.tint_opacity - sig_lg.tint_opacity).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_surface_opacity_clamps_to_035_through_100_cleanly() {
        let (mut ctx, dir) = temp_studio_ctx("opacity_clamp");

        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetSurfaceOpacity(0.10),
        ));
        assert_eq!(ctx.prefs.surface_opacity_override, Some(0.35));

        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetSurfaceOpacity(0.50),
        ));
        assert_eq!(ctx.prefs.surface_opacity_override, Some(0.50));

        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetSurfaceOpacity(1.40),
        ));
        assert_eq!(ctx.prefs.surface_opacity_override, Some(1.0));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_surface1_persists_under_canonical_theme_id_and_reaches_material_tint() {
        let (mut ctx, dir) = temp_studio_ctx("surface1_canon");
        let pal = WindowsSystemPalette::default();

        // Select a legacy/alias or canonical theme and set custom Surface1 (#D3BA92)
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SelectTheme("bosphorus-dusk".into()),
        ));
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::UpdateCustomColor {
                slot: ColorSlot::Surface1,
                hex: "#D3BA92".into(),
            },
        ));
        assert!(apply_studio_command(
            &mut ctx,
            &StudioCommand::SetSurfaceOpacity(0.59),
        ));

        let reloaded = ctx.prefs_store.load();
        assert_eq!(reloaded.active_theme_id.as_deref(), Some("bosphorus-dusk"));
        let custom = reloaded
            .theme_customization("bosphorus-dusk")
            .expect("custom entry under canonical theme ID");
        assert_eq!(custom.surface1.as_deref(), Some("#D3BA92"));

        let snap = resolve_live_theme_snapshot("bosphorus-dusk", &reloaded, &pal);
        let expected = Color::from_hex("#D3BA92");
        assert!((snap.surface1.r - expected.r).abs() < 0.01);
        assert!((snap.surface1.g - expected.g).abs() < 0.01);
        assert!((snap.surface1.b - expected.b).abs() < 0.01);
        assert!((snap.material.tint_color.r - expected.r).abs() < 0.01);
        assert!((snap.material.tint_color.g - expected.g).abs() < 0.01);
        assert!((snap.material.tint_color.b - expected.b).abs() < 0.01);
        assert!((snap.material.tint_opacity - 0.59).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
