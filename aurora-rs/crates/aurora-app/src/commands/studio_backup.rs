//! Atomic backup export/import helpers for Settings Studio (`ExportBackup` / `ImportBackup`).

use std::path::Path;

use aurora_core::{ShellRuntimePreferences, AURORA_VERSION};
use aurora_design::canonical_theme_id;
use aurora_settings::StudioSection;
use aurora_storage::{sanitize_backup_bundle, AuroraBackupBundle, CURRENT_DOCK_WIDGETS_SCHEMA_VER};
use aurora_win32::{pick_file_dialog, save_file_dialog};

use crate::shell::theme_sync::resolve_effective_theme_id;

use super::studio_apply::StudioPersistCtx;

pub(super) fn reset_section_defaults(ctx: &mut StudioPersistCtx, sec: StudioSection) {
    let def = ShellRuntimePreferences::default();
    match sec {
        StudioSection::ThemesAndOptics => {
            let tid = resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id);
            ctx.prefs.material_override = None;
            ctx.prefs.blur_sigma_override = None;
            ctx.prefs.surface_opacity_override = None;
            ctx.prefs.theme_contrast_boost = def.theme_contrast_boost;
            ctx.prefs.sync_theme_to_widgets = def.sync_theme_to_widgets;
            ctx.prefs.icon_look = def.icon_look;
            if let Some(map) = ctx.prefs.theme_customizations.as_mut() {
                map.remove(&tid);
            }
        }
        StudioSection::DockAndShell => {
            ctx.prefs.shell_architecture = def.shell_architecture;
            ctx.prefs.dock_bar_layout = def.dock_bar_layout;
            ctx.prefs.dock_hub_style = def.dock_hub_style;
            ctx.prefs.control_center_style = def.control_center_style;
            ctx.prefs.dock_status_style = def.dock_status_style;
            ctx.prefs.dock_indicator_style = def.dock_indicator_style;
            ctx.prefs.dock_hover_style = def.dock_hover_style;
            ctx.prefs.dock_edge = def.dock_edge;
            ctx.prefs.dock_density = def.dock_density;
            ctx.prefs.dock_visibility_mode = def.dock_visibility_mode;
            ctx.prefs.dock_auto_hide = def.dock_auto_hide;
            ctx.prefs.dock_scale_percent = def.dock_scale_percent;
            ctx.prefs.dock_icon_size_percent = def.dock_icon_size_percent;
            ctx.prefs.dock_magnification_percent = def.dock_magnification_percent;
            ctx.prefs.reserve_dock_work_area = def.reserve_dock_work_area;
            ctx.prefs.per_monitor_window_filter = def.per_monitor_window_filter;
            ctx.prefs.dock_empty_dblclick_action = def.dock_empty_dblclick_action;
            ctx.prefs.dock_empty_midclick_action = def.dock_empty_midclick_action;
            ctx.prefs.dock_empty_wheel_action = def.dock_empty_wheel_action;
            ctx.prefs.app_midclick_action = def.app_midclick_action;
            ctx.prefs.dock_scrub_gestures_enabled = def.dock_scrub_gestures_enabled;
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
            ctx.prefs.notification_toast_style = def.notification_toast_style;
        }
        _ => ctx.prefs = def,
    }
    ctx.save_prefs();
}

pub(super) fn apply_pref_toggle(prefs: &mut ShellRuntimePreferences, key: &str, enabled: bool) {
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
        "auto_sync_theme_wallpaper" => prefs.auto_sync_theme_wallpaper = enabled,
        "sync_theme_to_widgets" => prefs.sync_theme_to_widgets = enabled,
        _ => {}
    }
}

pub(super) fn export_studio_backup(ctx: &mut StudioPersistCtx) {
    ctx.reload_wdoc_from_disk();
    ctx.reload_prefs_from_disk();
    let aux = ctx.aux_store.load();
    let bundle = AuroraBackupBundle {
        exported_at_utc: chrono::Utc::now().to_rfc3339(),
        aurora_version: AURORA_VERSION.into(),
        active_theme_id: resolve_effective_theme_id(&ctx.prefs, &ctx.user_prefs.active_theme_id),
        active_profile_id: ctx.user_prefs.active_profile_id.clone(),
        shell_preferences: ctx.prefs.clone(),
        pinned_shortcuts: ctx.aurora_db.load_pinned_shortcuts(),
        agenda_notes: aux.agenda_notes,
        scratchpad_text: aux.scratchpad_text,
        widgets: ctx.wdoc.widgets.clone(),
        dock_widgets: ctx.wdoc.dock_widgets.clone(),
        profiles: ctx.aurora_db.load_workspace_profiles(),
        todos: ctx.wdoc.todos.clone(),
        countdown: Some(ctx.wdoc.countdown.clone()),
        ai_configs: ctx.wdoc.ai_configs.clone(),
        drop_shelf_paths: aux.drop_shelf_paths,
        search_frecency: aux.search_frecency,
        dock_widgets_schema_ver: Some(u32::from(CURRENT_DOCK_WIDGETS_SCHEMA_VER)),
    };
    if let Some(dest) = save_file_dialog(
        "Aurora Yedeğini Dışa Aktar",
        "ProjectAurora-Yedek.json",
        "Aurora Yedeği (*.json)",
        "*.json",
    ) {
        let _ = bundle.export_to_file(Path::new(&dest));
    }
}

pub(super) fn import_studio_backup(ctx: &mut StudioPersistCtx) -> bool {
    let Some(src) = pick_file_dialog("Aurora Yedeği Seçin (.json)") else {
        return false;
    };
    let Some(mut bundle) = AuroraBackupBundle::import_from_file(Path::new(&src)) else {
        return false;
    };
    ctx.reload_prefs_from_disk();
    ctx.reload_wdoc_from_disk();
    sanitize_backup_bundle(&mut bundle, &ctx.prefs.update_manifest_url);
    ctx.prefs = bundle.shell_preferences;
    let canon_tid = canonical_theme_id(&bundle.active_theme_id).to_string();
    ctx.user_prefs.active_theme_id = canon_tid.clone();
    ctx.prefs.active_theme_id = Some(canon_tid);
    ctx.user_prefs.active_profile_id = bundle.active_profile_id;
    ctx.wdoc.widgets = bundle.widgets;
    if !bundle.dock_widgets.is_empty() {
        ctx.wdoc.dock_widgets = bundle.dock_widgets;
    }
    ctx.save_prefs();
    ctx.aurora_db.save_user_preferences(&ctx.user_prefs);
    ctx.aurora_db
        .save_pinned_shortcuts(&bundle.pinned_shortcuts);
    ctx.widgets_store.save(&ctx.wdoc);
    ctx.aux_store.save_agenda(&bundle.agenda_notes);
    ctx.aux_store.save_scratchpad(&bundle.scratchpad_text);
    ctx.aux_store.save_drop_shelf(&bundle.drop_shelf_paths);
    ctx.aux_store.save_frecency(&bundle.search_frecency);
    true
}
