//! System tray activation, live tray context menu probing/caching (`tm-*` / `tjl-*`),
//! tray footer operations, and WPN notification history/muting commands.

use std::path::Path;
use std::sync::atomic::Ordering;

use aurora_core::{BackgroundTrayApp, TrayAppMenuSnapshot};
use aurora_storage::{is_rejected_launch_path, looks_like_uri_or_unc};
use aurora_ui::{AnchorRectPx, TrayAppOperation};
use aurora_win32::{
    activate_notification, activate_tray_icon_direct, focus_window, is_windows_apps_sandbox_path,
    launch_target, reveal_local_path, terminate_user_process_with_path,
};

use crate::state::grouping::normalize_group_key;
use crate::state::notifications::ResolvedTrayMenuAction;
use crate::workers::BgCommand;

use super::window_cmds::sanitize_local_exe_candidate;
use super::CommandContext;

/// Resolves a non-sandboxed local executable path for a tray app (admin launch / Explorer reveal).
pub fn resolve_tray_local_exe_path(app: &BackgroundTrayApp) -> Option<String> {
    let raw = app.executable_path.trim().trim_matches('"');
    if raw.is_empty()
        || raw.contains('\0')
        || is_rejected_launch_path(raw)
        || looks_like_uri_or_unc(raw)
        || is_windows_apps_sandbox_path(raw)
    {
        return None;
    }
    sanitize_local_exe_candidate(raw)
}

pub fn activate_tray_app(ctx: &mut CommandContext<'_>, app_id: &str) {
    let Some(app) = ctx
        .state
        .notifications
        .tray_apps
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(app_id))
        .cloned()
    else {
        return;
    };

    let stem = Path::new(&app.executable_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let app_low = app.name.to_ascii_lowercase();

    if let Some(win) = ctx.state.shell.open_windows.iter().find(|w| {
        w.process_id == app.process_id
            || (!stem.is_empty() && w.process_name.eq_ignore_ascii_case(&stem))
            || (!app_low.is_empty() && w.title.to_ascii_lowercase().contains(&app_low))
    }) {
        focus_window(win.hwnd);
        ctx.effects.close_overlay = true;
        return;
    }

    if activate_tray_icon_direct(&app) {
        ctx.effects.close_overlay = true;
        return;
    }

    if !app.executable_path.is_empty() && is_windows_apps_sandbox_path(&app.executable_path) {
        if let Some(inst) = ctx.state.shell.installed_apps.iter().find(|a| {
            let lt = a.launch_path.to_ascii_lowercase();
            lt.starts_with("appsfolder:")
                && (a.name.eq_ignore_ascii_case(&app.name)
                    || (!stem.is_empty() && lt.contains(&stem)))
        }) {
            let _ = launch_target(&inst.launch_path);
            ctx.effects.close_overlay = true;
            return;
        }
    }

    if !app.executable_path.is_empty() && !is_rejected_launch_path(&app.executable_path) {
        let _ = launch_target(&app.executable_path);
        ctx.effects.close_overlay = true;
    }
}

pub fn open_tray_context_menu(ctx: &mut CommandContext<'_>, app_id: &str, anchor: AnchorRectPx) {
    let req_id = app_id.trim();
    if req_id.is_empty() {
        return;
    }
    let Some(app) = ctx
        .state
        .notifications
        .tray_apps
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(req_id))
        .cloned()
    else {
        return;
    };

    if let Some((snap, jump)) = ctx.state.notifications.lookup_cached_tray_menu(&app, false) {
        ctx.state
            .notifications
            .populate_tray_menu(&app, snap, jump.as_ref());
        ctx.effects.open_tray_context = Some((app.id, anchor));
        ctx.state.bump_flyout();
        return;
    }

    // Seed a clean app-scoped placeholder immediately so a stale menu from a previous tray app
    // is NEVER displayed or clicked while the live probe runs strictly for this exact `app`.
    let placeholder = TrayAppMenuSnapshot {
        key: app.id.clone(),
        app_name: app.name.clone(),
        subtitle: app.subtitle.clone(),
        tooltip: app.tooltip.clone(),
        process_id: app.process_id,
        source: "fallback".into(),
        has_native_popup: app.has_native_tray_icon,
        items: Vec::new(),
    };
    ctx.state
        .notifications
        .populate_tray_menu(&app, placeholder, None);

    // Only invoke live tray context menu probing when this exact app owns a live tray icon;
    // NEVER click arbitrary screen coordinates or launch unrelated windows/Settings!
    if app.has_native_tray_icon {
        ctx.pending_tray_probes.fetch_add(1, Ordering::AcqRel);
        let _ = ctx.bg_tx.try_send(BgCommand::LoadTrayAppMenu {
            app: Box::new(app.clone()),
            force_refresh: false,
        });
    }
    ctx.effects.open_tray_context = Some((app.id, anchor));
    ctx.state.bump_flyout();
}

pub fn invoke_tray_menu_item(ctx: &mut CommandContext<'_>, app_key: &str, item_id: &str) {
    let Some(resolved) = ctx
        .state
        .notifications
        .resolve_tray_menu_action(app_key, item_id)
    else {
        return;
    };
    let Some(app) = ctx
        .state
        .notifications
        .tray_apps
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(app_key))
        .cloned()
    else {
        return;
    };

    match resolved {
        ResolvedTrayMenuAction::NativeItem { item, source } => {
            ctx.pending_tray_probes.fetch_add(1, Ordering::AcqRel);
            let _ = ctx.bg_tx.try_send(BgCommand::ExecuteTrayMenuItem {
                app: Box::new(app),
                item,
                source,
            });
        }
        ResolvedTrayMenuAction::JumpListItem(item) => {
            let _ = ctx.bg_tx.try_send(BgCommand::ExecuteJumpListItem(item));
        }
    }
    ctx.effects.close_overlay = true;
}

pub fn handle_tray_app_operation(ctx: &mut CommandContext<'_>, app_id: &str, op: TrayAppOperation) {
    let Some(app) = ctx
        .state
        .notifications
        .tray_apps
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(app_id))
        .cloned()
    else {
        return;
    };

    match op {
        TrayAppOperation::TogglePromote => {
            let id_low = app.id.to_ascii_lowercase();
            let list = &mut ctx.state.notifications.promoted_tray_apps;
            if let Some(pos) = list.iter().position(|x| x.eq_ignore_ascii_case(&id_low)) {
                list.remove(pos);
            } else {
                list.push(id_low);
            }
            for t in &mut ctx.state.notifications.tray_apps {
                if t.id.eq_ignore_ascii_case(&app.id) {
                    t.is_promoted = !t.is_promoted;
                }
            }
            ctx.state.bump_flyout();
        }
        TrayAppOperation::ToggleMute => {
            let mute_key = normalize_group_key(&app.executable_path, &app.name);
            toggle_notification_app_mute(ctx, &mute_key);
        }
        TrayAppOperation::RevealInExplorer => {
            if let Some(exe) = resolve_tray_local_exe_path(&app) {
                let _ = reveal_local_path(&exe);
                ctx.effects.close_overlay = true;
            }
        }
        TrayAppOperation::RunAsAdmin => {
            if let Some(exe) = resolve_tray_local_exe_path(&app) {
                let _ = ctx.bg_tx.try_send(BgCommand::LaunchAppAsAdmin {
                    target: exe,
                    app_name: app.name,
                });
                ctx.effects.close_overlay = true;
            }
        }
        TrayAppOperation::QuitApp => {
            let ok =
                terminate_user_process_with_path(&app.name, &app.executable_path, app.process_id);
            if ok {
                ctx.state
                    .notifications
                    .tray_apps
                    .retain(|t| t.process_id != app.process_id);
                ctx.effects.close_overlay = true;
                ctx.state.bump_flyout();
            } else {
                ctx.toast(
                    "Kapatılamadı",
                    "Sistem veya korunan süreç sonlandırılamadı.",
                );
            }
        }
    }
}

pub fn activate_notification_cmd(ctx: &mut CommandContext<'_>, notification_id: i64) {
    if let Some(toast) = ctx
        .state
        .notifications
        .notification_history
        .iter()
        .find(|n| n.notification_id == notification_id)
        .cloned()
    {
        let _ = activate_notification(&toast, &ctx.state.shell.open_windows);
        ctx.effects.close_overlay = true;
    }
}

pub fn dismiss_notification_cmd(ctx: &mut CommandContext<'_>, notification_id: i64) {
    ctx.state
        .notifications
        .notification_history
        .retain(|n| n.notification_id != notification_id);
    if ctx
        .state
        .notifications
        .active_island_toast
        .as_ref()
        .is_some_and(|t| t.notification_id == notification_id)
    {
        ctx.state.notifications.active_island_toast = None;
        ctx.state.bump_crown();
    }
    ctx.state.bump_flyout();
}

pub fn clear_all_notifications(ctx: &mut CommandContext<'_>) {
    ctx.state.notifications.notification_history.clear();
    ctx.state.notifications.live_toast_unread.clear();
    ctx.state.notifications.active_island_toast = None;
    ctx.stores.aurora_db.clear_notification_history();
    ctx.state.bump_all();
}

pub fn toggle_notification_app_mute(ctx: &mut CommandContext<'_>, app_name: &str) {
    let key = app_name.trim().to_ascii_lowercase();
    if key.is_empty() {
        return;
    }
    let list = &mut ctx.state.shell.prefs.muted_notification_apps;
    if let Some(pos) = list.iter().position(|m| m.eq_ignore_ascii_case(&key)) {
        list.remove(pos);
    } else {
        list.push(key);
    }
    ctx.save_prefs();
    ctx.state.bump_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_tray(exe: &str) -> BackgroundTrayApp {
        BackgroundTrayApp {
            id: "tray-1".into(),
            name: "Tool".into(),
            subtitle: "Tool".into(),
            executable_path: exe.into(),
            process_id: 100,
            memory_mb: 12,
            tooltip: "Tool".into(),
            is_promoted: false,
            has_native_tray_icon: true,
            icon_guid: None,
            icon_uid: Some(1),
            tray_icon_b64: None,
        }
    }

    #[test]
    fn resolve_tray_local_exe_path_enforces_local_non_sandbox_boundaries() {
        assert!(resolve_tray_local_exe_path(&mk_tray("")).is_none());
        assert!(resolve_tray_local_exe_path(&mk_tray("cmdrun:whoami")).is_none());
        assert!(resolve_tray_local_exe_path(&mk_tray(r"\\attacker\share\tool.exe")).is_none());
        assert!(resolve_tray_local_exe_path(&mk_tray(
            r"C:\Program Files\WindowsApps\Vendor.App_1.0\tool.exe"
        ))
        .is_none());
        assert_eq!(
            resolve_tray_local_exe_path(&mk_tray(r"C:\Program Files\App\tool.exe")).as_deref(),
            Some(r"C:\Program Files\App\tool.exe")
        );
    }
}
