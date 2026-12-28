//! Atomic backup export/import helpers for Settings Studio (`ExportBackup` / `ImportBackup`).

use std::path::Path;

use aurora_core::AURORA_VERSION;
use aurora_design::canonical_theme_id;
use aurora_storage::{sanitize_backup_bundle, AuroraBackupBundle, CURRENT_DOCK_WIDGETS_SCHEMA_VER};
use aurora_win32::{pick_file_dialog, save_file_dialog};

use crate::shell::theme_sync::resolve_effective_theme_id;

use super::studio_apply::StudioPersistCtx;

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
