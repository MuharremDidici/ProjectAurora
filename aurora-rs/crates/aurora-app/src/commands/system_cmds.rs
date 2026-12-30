//! On-demand Settings Studio runner (`--studio`), live cross-process reload signaling
//! (`AuroraV9SettingsReload`), and instant `< 16 ms` disk hot-reload for the running shell.

use std::collections::BTreeSet;

use anyhow::Result;
use aurora_core::AURORA_VERSION;
use aurora_settings::{run_settings_studio, StudioSection, StudioState, StudioWindowOptions};
use aurora_storage::{
    heal_turkish_mojibake, AuroraDb, AuxiliaryStateStore, PrivacySafeLogger, ShellPreferencesStore,
    WidgetsLayoutStore,
};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, PostMessageW, RegisterWindowMessageW, HWND_BROADCAST, HWND_MESSAGE,
};

use crate::shell::theme_sync::{
    resolve_effective_icon_look, resolve_effective_theme_id, ReloadDiff,
};
use crate::state::AppState;

use super::studio_apply::{apply_studio_command, StudioPersistCtx};
use super::studio_desktop_widgets::{active_desktop_viewport_dip, viewport_dip_from_monitors};

/// Returns the OS-registered live-reload message ID (`AuroraV9SettingsReload`).
pub fn reload_prefs_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("AuroraV9SettingsReload")) }
}

/// Legacy v9.0 pre-polish broadcast ID retained for backward-compatible live-reload listening.
pub fn legacy_reload_prefs_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("ProjectAuroraReloadPrefsV9")) }
}

/// Returns the OS-registered message ID toggling live Desktop Widgets Edit Mode from `--studio`.
pub fn toggle_widgets_edit_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("AuroraV9ToggleWidgetsEdit")) }
}

/// Returns the OS-registered message ID requesting a graceful Layer-1 shell shutdown (`--quit`).
pub fn graceful_exit_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("AuroraV9GracefulExit")) }
}

/// Returns the OS-registered message ID requesting a live shell self-heal (`AuroraV9SelfHeal`).
pub fn self_heal_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("AuroraV9SelfHeal")) }
}

/// Returns the OS-registered live-sync message ID (`AuroraV9WidgetsChanged`) broadcast by the
/// live `aurora.exe` shell whenever desktop or dock widgets change on disk so open `--studio`
/// windows refresh their toggles, variants, zones, and skins immediately.
pub fn widgets_changed_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID.
    unsafe { RegisterWindowMessageW(w!("AuroraV9WidgetsChanged")) }
}

/// Broadcasts `"AuroraV9WidgetsChanged"` to any open `aurora.exe --studio` top-level windows.
pub fn broadcast_widgets_changed() {
    let msg = widgets_changed_message_id();
    if msg == 0 {
        return;
    }
    // SAFETY: Non-blocking `PostMessageW` of an OS-registered message ID to top-level windows.
    unsafe {
        let _ = PostMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
    }
}

fn post_to_shell_wake_bus(msg: u32) {
    if msg == 0 {
        return;
    }
    // SAFETY: Queries existing window handles read-only and posts non-blocking registered message.
    unsafe {
        let mut posted_direct = false;
        if let Ok(msg_hwnd) = FindWindowExW(
            HWND_MESSAGE,
            None,
            w!("AuroraV9WakeBus"),
            w!("AuroraV9WakeBus"),
        ) {
            if !msg_hwnd.0.is_null() {
                posted_direct |= PostMessageW(msg_hwnd, msg, WPARAM(0), LPARAM(0)).is_ok();
            }
        }
        if !posted_direct {
            if let Ok(top_hwnd) = FindWindowW(w!("AuroraV9WakeBus"), None) {
                if !top_hwnd.0.is_null() {
                    let _ = PostMessageW(top_hwnd, msg, WPARAM(0), LPARAM(0));
                }
            }
        }
        let _ = PostMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
    }
}

/// Immediately wakes the running `aurora.exe` shell wake bus (`AuroraV9WakeBus`) via direct
/// `PostMessageW`, with an `HWND_BROADCAST` fallback so live reloads land in `< 16 ms`.
pub fn broadcast_prefs_reloaded() {
    post_to_shell_wake_bus(reload_prefs_message_id());
}

/// Signals the running `aurora.exe` shell to toggle interactive Desktop Widgets Edit Mode live.
pub fn broadcast_toggle_widgets_edit() {
    post_to_shell_wake_bus(toggle_widgets_edit_message_id());
}

/// Signals the running `aurora.exe` shell to exit gracefully via Layer-1 teardown.
pub fn broadcast_graceful_exit() {
    post_to_shell_wake_bus(graceful_exit_message_id());
}

/// Signals the running `aurora.exe` shell to execute `UiAction::SelfHealShell` live.
pub fn broadcast_self_heal() {
    post_to_shell_wake_bus(self_heal_message_id());
}

/// Runs the dedicated Pure Native On-Demand Settings & Theme Studio (`aurora.exe --studio`).
/// Hydrates directly from persisted `ShellRuntimePreferences` + `aurora.db` + `widgets_layout.json`,
/// persists every [`aurora_settings::StudioCommand`] atomically, broadcasts `"AuroraV9SettingsReload"`,
/// and exits cleanly with `0 MB` resident shell footprint once closed.
pub fn run_studio_mode(initial_section: Option<String>) -> Result<()> {
    let prefs_store = ShellPreferencesStore::new(None);
    let aurora_db = AuroraDb::open(None);
    let widgets_store = WidgetsLayoutStore::new(None);
    let aux_store = AuxiliaryStateStore::new(None);
    let logger = PrivacySafeLogger::new(None);

    let mut prefs = prefs_store.load();
    prefs.weather_city = heal_turkish_mojibake(&prefs.weather_city);
    prefs.normalize();
    let user_prefs = aurora_db.load_user_preferences();
    let wdoc = widgets_store.load();
    let active_theme = resolve_effective_theme_id(&prefs, &user_prefs.active_theme_id);
    let enabled_widgets: Vec<String> = prefs
        .effective_enabled_dock_widget_ids()
        .map(|ids| ids.to_vec())
        .unwrap_or_else(|| {
            wdoc.dock_widgets
                .iter()
                .filter(|w| w.enabled)
                .map(|w| w.kind.clone())
                .collect()
        });

    let mut studio = StudioState::from_preferences(&prefs, &active_theme, &enabled_widgets);
    studio.hydrate_dock_widget_zones(&wdoc.dock_widgets);
    studio.hydrate_dock_widget_variants(&wdoc.dock_widgets);
    studio.hydrate_desktop_widget_variants(&wdoc.widgets);
    let active_skin = wdoc
        .widgets
        .first()
        .map(|w| w.skin.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("clear-crystal");
    studio.hydrate_desktop_skin(active_skin);
    studio.active_profile_id = user_prefs.active_profile_id.clone();
    if let Some(sec_name) = initial_section.as_deref() {
        studio.active_section = parse_studio_section(sec_name);
    }

    let sync_prefs_store = ShellPreferencesStore::new(None);
    let sync_widgets_store = WidgetsLayoutStore::new(None);
    let mut persist_ctx = StudioPersistCtx {
        prefs,
        user_prefs,
        wdoc,
        prefs_store,
        aurora_db,
        widgets_store,
        aux_store,
        logger,
    };

    let opts = StudioWindowOptions {
        title: format!("Project Aurora v{AURORA_VERSION} — Settings Studio"),
        custom_glass_guard_dir: None,
        on_command: Some(Box::new(move |cmd| {
            if apply_studio_command(&mut persist_ctx, cmd) {
                broadcast_prefs_reloaded();
            }
        })),
        on_external_sync: Some(Box::new(move |studio| {
            sync_studio_state_from_disk(studio, &sync_prefs_store, &sync_widgets_store)
        })),
    };

    let _ = run_settings_studio(&mut studio, opts)?;
    Ok(())
}

/// Reloads `widgets_layout.json` and `shell_settings.json` from disk into an open [`StudioState`]
/// when the live `aurora.exe` shell broadcasts `"AuroraV9WidgetsChanged"` or Studio re-activates.
/// Returns `true` strictly when at least one visible Studio field changed.
pub fn sync_studio_state_from_disk(
    studio: &mut StudioState,
    prefs_store: &ShellPreferencesStore,
    widgets_store: &WidgetsLayoutStore,
) -> bool {
    let mut prefs = prefs_store.load();
    prefs.weather_city = heal_turkish_mojibake(&prefs.weather_city);
    prefs.normalize();
    let mut wdoc = widgets_store.load();
    for w in &mut wdoc.widgets {
        w.normalize();
    }

    let prev_rev = studio.revision;
    let prev_enabled_desktop = studio.enabled_desktop_widgets.clone();
    let prev_desktop_variants = studio.desktop_widget_variants.clone();
    let prev_enabled_dock = studio.enabled_dock_widgets.clone();
    let prev_dock_zones = studio.dock_widget_zones.clone();
    let prev_dock_variants = studio.dock_widget_variants.clone();
    let prev_skin = studio.desktop_widget_skin.clone();
    let prev_locked = studio.widgets_locked;
    let prev_widgets_enabled = studio.prefs.widgets_enabled;
    let prev_widgets_snap = studio.prefs.widgets_snap_grid;
    let prev_sync_widgets = studio.prefs.sync_theme_to_widgets;
    let prev_folders = studio.dock_folders.clone();

    let next_enabled_dock: BTreeSet<String> = prefs
        .effective_enabled_dock_widget_ids()
        .map(|ids| ids.iter().cloned().collect())
        .unwrap_or_else(|| {
            wdoc.dock_widgets
                .iter()
                .filter(|w| w.enabled)
                .map(|w| w.kind.clone())
                .collect()
        });
    studio.enabled_dock_widgets = next_enabled_dock;
    studio.hydrate_dock_widget_zones(&wdoc.dock_widgets);
    studio.hydrate_dock_widget_variants(&wdoc.dock_widgets);
    studio.hydrate_desktop_widget_variants(&wdoc.widgets);
    if let Some(active_skin) = wdoc
        .widgets
        .first()
        .map(|w| w.skin.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        studio.hydrate_desktop_skin(active_skin);
    }
    studio.widgets_locked = prefs.widgets_locked;
    studio.prefs.widgets_locked = prefs.widgets_locked;
    studio.prefs.widgets_enabled = prefs.widgets_enabled;
    studio.prefs.widgets_snap_grid = prefs.widgets_snap_grid;
    studio.prefs.sync_theme_to_widgets = prefs.sync_theme_to_widgets;
    studio.hydrate_dock_folders(prefs.dock_folder_paths.as_deref().unwrap_or(&[]));

    let changed = studio.enabled_desktop_widgets != prev_enabled_desktop
        || studio.desktop_widget_variants != prev_desktop_variants
        || studio.enabled_dock_widgets != prev_enabled_dock
        || studio.dock_widget_zones != prev_dock_zones
        || studio.dock_widget_variants != prev_dock_variants
        || studio.desktop_widget_skin != prev_skin
        || studio.widgets_locked != prev_locked
        || studio.prefs.widgets_enabled != prev_widgets_enabled
        || studio.prefs.widgets_snap_grid != prev_widgets_snap
        || studio.prefs.sync_theme_to_widgets != prev_sync_widgets
        || studio.dock_folders != prev_folders;
    if !changed {
        studio.revision = prev_rev;
    }
    changed
}

fn parse_studio_section(raw: &str) -> StudioSection {
    match raw.trim().to_ascii_lowercase().as_str() {
        "overview" => StudioSection::Overview,
        "themes" | "appearance" | "optics" => StudioSection::ThemesAndOptics,
        "dock" | "shell" => StudioSection::DockAndShell,
        "island" | "crown" => StudioSection::DynamicIsland,
        "widgets" | "gallery" => StudioSection::WidgetsGallery,
        "tools" | "privacy" => StudioSection::ToolsAndPrivacy,
        "system" | "recovery" => StudioSection::SystemAndRecovery,
        "onboarding" | "tour" => StudioSection::Onboarding,
        _ => StudioSection::ThemesAndOptics,
    }
}

/// Reloads persisted preferences/theme/widgets on live shell after `aurora.exe --studio` saves
/// and returns a structured [`ReloadDiff`] driving instant `< 16 ms` zero-lag surface updates.
pub fn hot_reload_from_disk(
    state: &mut AppState,
    prefs_store: &ShellPreferencesStore,
    aurora_db: &AuroraDb,
    widgets_store: &WidgetsLayoutStore,
) -> ReloadDiff {
    let prev_prefs = state.shell.prefs.clone();
    let prev_theme_id = state.shell.theme_id.clone();
    let prev_icon_look = state.shell.global_icon_look;

    let mut prefs = prefs_store.load();
    prefs.weather_city = heal_turkish_mojibake(&prefs.weather_city);
    prefs.normalize();
    let user_prefs = aurora_db.load_user_preferences();
    let mut wdoc = widgets_store.load();
    for w in &mut wdoc.widgets {
        w.normalize();
    }

    let next_theme_id = resolve_effective_theme_id(&prefs, &user_prefs.active_theme_id);
    let next_icon_look = resolve_effective_icon_look(&prefs);
    let mut diff = ReloadDiff::from_transitions(
        &prev_prefs,
        &prefs,
        &prev_theme_id,
        &next_theme_id,
        prev_icon_look,
        next_icon_look,
    );
    diff.widgets_changed |= state.widgets.canvas.widgets != wdoc.widgets
        || state.widgets.dock_widgets != wdoc.dock_widgets;

    let (real_w_dip, real_h_dip) =
        viewport_dip_from_monitors(&state.shell.monitors, &prefs.widgets_monitor_id)
            .unwrap_or_else(|| active_desktop_viewport_dip(&prefs.widgets_monitor_id));

    state.shell.theme_id = next_theme_id;
    state.shell.global_icon_look = next_icon_look;
    state.shell.active_profile_id = user_prefs.active_profile_id;
    state.media_audio.focus_mode_enabled = user_prefs.focus_mode_enabled;
    state.reduced_motion = user_prefs.reduced_motion;
    state.widgets.canvas.widgets = wdoc.widgets;
    state.widgets.canvas.set_locked(prefs.widgets_locked);
    state.widgets.canvas.snap_enabled = prefs.widgets_snap_grid;
    state
        .widgets
        .canvas
        .set_sync_theme_to_widgets(prefs.sync_theme_to_widgets);
    state
        .widgets
        .canvas
        .set_viewport(real_w_dip as f32, real_h_dip as f32);
    state.widgets.canvas.clamp_all();
    state.widgets.dock_widgets = wdoc.dock_widgets;
    if let Some(enabled_ids) = prefs.effective_enabled_dock_widget_ids() {
        for dw in &mut state.widgets.dock_widgets {
            dw.enabled = enabled_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&dw.kind));
        }
    }
    state.widgets.todos = wdoc.todos;
    state.widgets.countdown = wdoc.countdown;
    state.widgets.ai_configs = wdoc.ai_configs;
    state.shell.prefs = prefs;
    state.bump_all();
    diff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_section_parser_maps_all_canonical_sections() {
        assert_eq!(parse_studio_section("overview"), StudioSection::Overview);
        assert_eq!(
            parse_studio_section("themes"),
            StudioSection::ThemesAndOptics
        );
        assert_eq!(parse_studio_section("dock"), StudioSection::DockAndShell);
        assert_eq!(parse_studio_section("island"), StudioSection::DynamicIsland);
        assert_eq!(
            parse_studio_section("widgets"),
            StudioSection::WidgetsGallery
        );
        assert_eq!(
            parse_studio_section("tools"),
            StudioSection::ToolsAndPrivacy
        );
        assert_eq!(
            parse_studio_section("system"),
            StudioSection::SystemAndRecovery
        );
        assert_eq!(
            parse_studio_section("onboarding"),
            StudioSection::Onboarding
        );
    }

    #[test]
    fn reload_message_id_is_registered_non_zero() {
        assert_ne!(reload_prefs_message_id(), 0);
    }

    #[test]
    fn studio_commands_persist_all_v9_fields_and_hot_reload_into_live_app_state() {
        use aurora_design::{IconLook, MaterialKind};
        use aurora_settings::StudioCommand;

        let dir =
            std::env::temp_dir().join(format!("aurora_v9_studio_sync_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let mut pctx = StudioPersistCtx {
            prefs: prefs_store.load(),
            user_prefs: aurora_db.load_user_preferences(),
            wdoc: widgets_store.load(),
            prefs_store: ShellPreferencesStore::new(Some(dir.join("shell_settings.json"))),
            aurora_db: AuroraDb::open(Some(dir.join("aurora.db"))),
            widgets_store: WidgetsLayoutStore::new(Some(dir.clone())),
            aux_store,
            logger,
        };

        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SelectTheme("braun-atelier".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetMaterial(MaterialKind::OledInk)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetBlurSigma(14.5)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetSurfaceOpacity(0.72)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetContrastBoost(0.65)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::TogglePreference {
                key: "sync_theme_to_widgets".into(),
                enabled: false,
            }
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetIconLook(IconLook::Frosted)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetIslandHoverOpen(false)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetEmptyDockDoubleClick("task-manager".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetEmptyDockMiddleClick("omni".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetAppMiddleClick("close-window".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockEdge("Left".into())
        ));

        let mut live = AppState::in_memory_default(aurora_core::ShellRuntimePreferences::default());
        let diff = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff.theme_or_material_changed);
        assert!(diff.icon_look_changed);
        assert!(diff.appbar_or_dock_changed);
        assert_eq!(live.shell.theme_id, "braun-atelier-theme");
        assert_eq!(live.shell.global_icon_look, IconLook::Frosted);
        assert_eq!(
            live.shell.prefs.effective_material_override(),
            Some("oled-ink")
        );
        assert_eq!(live.shell.prefs.effective_blur_sigma_override(), Some(14.5));
        assert_eq!(
            live.shell.prefs.effective_surface_opacity_override(),
            Some(0.72)
        );
        assert!((live.shell.prefs.effective_theme_contrast_boost() - 0.65).abs() < 0.01);
        assert!(!live.shell.prefs.sync_theme_to_widgets);
        assert!(!live.widgets.canvas.is_sync_theme_to_widgets());
        assert!(!live.shell.prefs.island_hover_open);
        assert_eq!(
            live.shell.prefs.effective_empty_dblclick_action(),
            "task-manager"
        );
        assert_eq!(live.shell.prefs.effective_empty_midclick_action(), "omni");
        assert_eq!(
            live.shell.prefs.effective_app_midclick_action(),
            "close-window"
        );
        assert_eq!(live.shell.prefs.effective_dock_edge(), "Left");

        // Wave 7: Dock Bar Layout, Indicator, Hover, 4-Zone Widget Placement, Widgets Lock, Mojibake
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockBarLayout("Unified".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockHubStyle("cards".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetControlCenterStyle("macos-bento".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockIndicatorStyle("line".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockHoverStyle("scale".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockWidgetZone {
                widget_id: "media".into(),
                zone: "apps-left".into(),
            }
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetWidgetsLocked(true)
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetReserveWorkArea(true)
        ));
        pctx.prefs.weather_city = "Ä°stanbul".into();
        pctx.prefs_store.save(&pctx.prefs);

        let diff_w7 = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_w7.appbar_or_dock_changed);
        assert!(diff_w7.widgets_changed);
        assert_eq!(live.shell.prefs.dock_bar_layout, "Unified");
        assert_eq!(live.shell.prefs.dock_hub_style, "cards");
        assert_eq!(live.shell.prefs.control_center_style, "macos-bento");
        assert_eq!(live.shell.prefs.dock_indicator_style, "bar");
        assert_eq!(live.shell.prefs.dock_hover_style, "scale");
        assert!(live.shell.prefs.widgets_locked);
        assert!(live.widgets.canvas.is_locked());
        assert_eq!(live.shell.prefs.weather_city, "İstanbul");
        assert_eq!(
            live.widgets
                .dock_widgets
                .iter()
                .find(|w| w.kind == "media")
                .map(|w| w.effective_zone()),
            Some("before-apps")
        );

        // Selecting a new preset theme clears ad-hoc material/blur/opacity overrides cleanly
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SelectTheme("aurora-glass-light".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::TogglePreference {
                key: "dock_scrub_gestures".into(),
                enabled: false,
            }
        ));
        let diff2 = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff2.theme_or_material_changed);
        assert_eq!(live.shell.theme_id, "aurora-glass-light");
        assert_eq!(live.shell.prefs.effective_material_override(), None);
        assert_eq!(live.shell.prefs.effective_blur_sigma_override(), None);
        assert_eq!(live.shell.prefs.effective_surface_opacity_override(), None);
        assert!(!live.shell.prefs.dock_scrub_gestures_enabled);

        // Wave 8: Desktop Widget 6 Skins + Dock Widget Variants & Order round-trip
        pctx.wdoc.widgets = aurora_core::default_starter_widgets();
        pctx.widgets_store.save(&pctx.wdoc);
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDesktopWidgetSkin("hardware-dial".into())
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockWidgetVariant {
                widget_id: "clock".into(),
                variant: "seconds".into(),
            }
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::MoveDockWidgetOrder {
                widget_id: "clock".into(),
                delta: -1,
            }
        ));
        let diff_w8 = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_w8.widgets_changed);
        assert!(live
            .widgets
            .canvas
            .widgets
            .iter()
            .all(|w| w.skin == "hardware-dial"));
        assert_eq!(
            live.widgets
                .dock_widgets
                .iter()
                .find(|w| w.kind == "clock")
                .map(|w| w.variant.as_str()),
            Some("seconds")
        );

        // Wave 10: Desktop widget variant round-trip (`media` -> `vinyl`)
        if let Some(m) = pctx.wdoc.widgets.iter_mut().find(|w| w.kind == "media") {
            m.variant = "default".into();
        } else {
            pctx.wdoc.widgets.push(aurora_core::DesktopWidgetInstance {
                id: "w-media-test".into(),
                kind: "media".into(),
                variant: "default".into(),
                skin: "clear-crystal".into(),
                size: "M".into(),
                x: 40,
                y: 40,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            });
        }
        pctx.widgets_store.save(&pctx.wdoc);
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDesktopWidgetVariant {
                widget_id: "media".into(),
                variant: "vinyl".into(),
            }
        ));
        let diff_w10 = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_w10.widgets_changed);
        assert_eq!(
            live.widgets
                .canvas
                .widgets
                .iter()
                .find(|w| w.kind == "media")
                .map(|w| w.variant.as_str()),
            Some("vinyl")
        );

        // Wave 10 P1 fix: ToggleDesktopWidget ON/OFF + auto-mount on SetDesktopWidgetVariant
        pctx.prefs.widgets_enabled = false;
        pctx.prefs_store.save(&pctx.prefs);
        pctx.wdoc
            .widgets
            .retain(|w| w.kind != "world-clock-desk" && w.kind != "storage-desk");
        pctx.widgets_store.save(&pctx.wdoc);
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::ToggleDesktopWidget {
                widget_id: "world-clock-desk".into(),
                enabled: true,
            }
        ));
        assert!(pctx.prefs.widgets_enabled);
        let mounted_wc = pctx
            .wdoc
            .widgets
            .iter()
            .find(|w| w.kind == "world-clock-desk")
            .expect("world-clock-desk must be mounted");
        assert_eq!(mounted_wc.skin, "hardware-dial");
        let diff_on = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_on.widgets_changed);
        assert!(live
            .widgets
            .canvas
            .widgets
            .iter()
            .any(|w| w.kind == "world-clock-desk"));

        // Auto-mount unmounted widget when selecting a Desktop widget variant
        pctx.prefs.widgets_enabled = false;
        pctx.prefs_store.save(&pctx.prefs);
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDesktopWidgetVariant {
                widget_id: "storage-desk".into(),
                variant: "compact".into(),
            }
        ));
        assert!(pctx.prefs.widgets_enabled);
        let diff_auto = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_auto.widgets_changed);
        assert_eq!(
            live.widgets
                .canvas
                .widgets
                .iter()
                .find(|w| w.kind == "storage-desk")
                .map(|w| w.variant.as_str()),
            Some("compact")
        );

        // Unmount individual Desktop widget cleanly without disabling other widgets
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::ToggleDesktopWidget {
                widget_id: "world-clock-desk".into(),
                enabled: false,
            }
        ));
        let diff_off = hot_reload_from_disk(&mut live, &prefs_store, &aurora_db, &widgets_store);
        assert!(diff_off.widgets_changed);
        assert!(!live
            .widgets
            .canvas
            .widgets
            .iter()
            .any(|w| w.kind == "world-clock-desk"));
        assert!(live
            .widgets
            .canvas
            .widgets
            .iter()
            .any(|w| w.kind == "storage-desk"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn widgets_changed_message_id_is_registered_non_zero() {
        assert_ne!(widgets_changed_message_id(), 0);
    }

    #[test]
    fn deleted_desktop_widget_never_resurrects_across_live_shell_and_open_studio() {
        use aurora_core::DesktopWidgetInstance;
        use aurora_settings::StudioCommand;

        let dir =
            std::env::temp_dir().join(format!("aurora_v9_no_resurrection_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let make_widget = |id: &str, kind: &str, x: i32| DesktopWidgetInstance {
            id: id.into(),
            kind: kind.into(),
            variant: "default".into(),
            skin: "clear-crystal".into(),
            size: "M".into(),
            x,
            y: 40,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        };

        // 1. Desktop starts with [clock, weather, media] persisted on disk.
        let mut initial_doc = widgets_store.load();
        initial_doc.widgets = vec![
            make_widget("w-clock", "clock", 24),
            make_widget("w-weather", "weather", 340),
            make_widget("w-media", "media", 660),
        ];
        widgets_store.save(&initial_doc);

        // 2. Studio opens and caches [clock, weather, media] in memory.
        let mut pctx = StudioPersistCtx {
            prefs: prefs_store.load(),
            user_prefs: aurora_db.load_user_preferences(),
            wdoc: widgets_store.load(),
            prefs_store: ShellPreferencesStore::new(Some(dir.join("shell_settings.json"))),
            aurora_db: AuroraDb::open(Some(dir.join("aurora.db"))),
            widgets_store: WidgetsLayoutStore::new(Some(dir.clone())),
            aux_store,
            logger,
        };
        assert_eq!(pctx.wdoc.widgets.len(), 3);

        // 3. Live shell deletes `weather` on the Desktop and persists [clock, media] to disk.
        let mut live_doc = widgets_store.load();
        live_doc.widgets.retain(|w| w.kind != "weather");
        widgets_store.save(&live_doc);
        assert_eq!(widgets_store.load().widgets.len(), 2);

        // 4. Already-open Studio (with stale in-memory `wdoc` still containing `weather`)
        //    toggles `notes` ON!
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::ToggleDesktopWidget {
                widget_id: "notes".into(),
                enabled: true,
            }
        ));

        // 5. Disk must contain clock, media, notes — and STRICTLY NOT `weather`!
        let after_add = widgets_store.load();
        let kinds: Vec<&str> = after_add.widgets.iter().map(|w| w.kind.as_str()).collect();
        assert!(kinds.contains(&"clock"), "clock must remain: {kinds:?}");
        assert!(kinds.contains(&"media"), "media must remain: {kinds:?}");
        assert!(kinds.contains(&"notes"), "notes must be mounted: {kinds:?}");
        assert!(
            !kinds.contains(&"weather"),
            "deleted weather widget must NEVER resurrect: {kinds:?}"
        );

        // Also verify changing a Dock widget zone in open Studio does NOT resurrect `weather`.
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SetDockWidgetZone {
                widget_id: "clock".into(),
                zone: "far-right".into(),
            }
        ));
        assert!(
            !widgets_store
                .load()
                .widgets
                .iter()
                .any(|w| w.kind == "weather"),
            "Dock widget edits must never resurrect deleted desktop widgets"
        );

        // 6. Delete `media` IN Studio, then add `pomodoro` -> `media` must stay deleted!
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::ToggleDesktopWidget {
                widget_id: "media".into(),
                enabled: false,
            }
        ));
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::ToggleDesktopWidget {
                widget_id: "pomodoro".into(),
                enabled: true,
            }
        ));
        let final_doc = widgets_store.load();
        let final_kinds: Vec<&str> = final_doc.widgets.iter().map(|w| w.kind.as_str()).collect();
        assert!(final_kinds.contains(&"clock"));
        assert!(final_kinds.contains(&"notes"));
        assert!(final_kinds.contains(&"pomodoro"));
        assert!(!final_kinds.contains(&"weather"));
        assert!(
            !final_kinds.contains(&"media"),
            "Studio-deleted media widget must NEVER resurrect: {final_kinds:?}"
        );

        // 7. Reverse live sync (`on_external_sync`): Studio state refreshes from disk cleanly.
        let mut studio = StudioState::from_preferences(&pctx.prefs, "aurora-glass-dark", &[]);
        assert!(sync_studio_state_from_disk(
            &mut studio,
            &prefs_store,
            &widgets_store
        ));
        assert!(studio.enabled_desktop_widgets.contains("clock"));
        assert!(studio.enabled_desktop_widgets.contains("notes"));
        assert!(!studio.enabled_desktop_widgets.contains("weather"));
        assert!(!studio.enabled_desktop_widgets.contains("media"));
        // Calling again with no disk changes returns false without bumping revision
        let rev_before = studio.revision;
        assert!(!sync_studio_state_from_disk(
            &mut studio,
            &prefs_store,
            &widgets_store
        ));
        assert_eq!(studio.revision, rev_before);

        // Live shell deletes `notes`, sets `clock` to `swiss-railway` + `neon-hud`, locks widgets
        let mut ext_doc = widgets_store.load();
        ext_doc.widgets.retain(|w| w.kind != "notes");
        for w in &mut ext_doc.widgets {
            w.skin = "neon-hud".into();
            if w.kind == "clock" {
                w.variant = "swiss-railway".into();
            }
        }
        widgets_store.save(&ext_doc);
        let mut ext_prefs = prefs_store.load();
        ext_prefs.widgets_locked = true;
        prefs_store.save(&ext_prefs);

        assert!(sync_studio_state_from_disk(
            &mut studio,
            &prefs_store,
            &widgets_store
        ));
        assert!(!studio.enabled_desktop_widgets.contains("notes"));
        assert_eq!(studio.desktop_widget_variant("clock"), "swiss-railway");
        assert_eq!(studio.desktop_widget_skin, "neon-hud");
        assert!(studio.widgets_locked);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
