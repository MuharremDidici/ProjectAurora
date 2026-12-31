//! Window lifecycle commands, Jump List lookup/execution, safe local executable path
//! resolution, and Shift+Drag Snap Zone positioning.

use aurora_core::{DockAppGroup, PhysicalRect};
use aurora_storage::{is_rejected_launch_path, looks_like_uri_or_unc};
use aurora_win32::{
    close_window, focus_window, is_windows_apps_sandbox_path, minimize_window,
    repair_corrupted_windows_path,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    IsZoomed, SetWindowPos, ShowWindowAsync, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_MAXIMIZE, SW_RESTORE,
};

use crate::state::shell::ShellSlice;
use crate::workers::BgCommand;

use super::CommandContext;

pub fn focus_window_cmd(ctx: &mut CommandContext<'_>, hwnd: isize) {
    if let Some(prev) = ctx.dwm_preview.as_mut() {
        prev.hide();
    }
    if let Some(gk) = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.windows.iter().any(|w| w.hwnd == hwnd))
        .map(|g| g.group_key.clone())
    {
        ctx.state.shell.last_focused_by_group.insert(gk, hwnd);
    }
    focus_window(hwnd);
    ctx.effects.close_overlay = true;
    ctx.effects.close_omni = true;
}

pub fn minimize_window_cmd(_ctx: &mut CommandContext<'_>, hwnd: isize) {
    minimize_window(hwnd);
}

pub fn toggle_maximize_window_cmd(_ctx: &mut CommandContext<'_>, hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: Non-blocking `ShowWindowAsync` toggles Maximize/Restore on a live top-level HWND.
    unsafe {
        let cmd = if IsZoomed(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        };
        let _ = ShowWindowAsync(hwnd, cmd);
    }
}

pub fn close_window_cmd(_ctx: &mut CommandContext<'_>, hwnd: isize) {
    close_window(hwnd);
}

pub fn close_all_app_windows(ctx: &mut CommandContext<'_>, group_key: &str) {
    let hwnds: Vec<isize> = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .map(|g| g.windows.iter().map(|w| w.hwnd).collect())
        .unwrap_or_default();
    for hwnd in hwnds {
        close_window(hwnd);
    }
    ctx.effects.close_overlay = true;
}

/// Closes the most recently focused (or first) window of a Dock application group.
pub fn close_latest_app_window(ctx: &mut CommandContext<'_>, group_key: &str) {
    let target = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .and_then(|g| {
            ctx.state
                .shell
                .last_focused_by_group
                .get(&g.group_key)
                .copied()
                .filter(|h| g.windows.iter().any(|w| w.hwnd == *h))
                .or_else(|| g.windows.first().map(|w| w.hwnd))
        });
    if let Some(hwnd) = target {
        close_window(hwnd);
    }
}

/// Minimizes or restores the most recently focused window of a Dock application group.
pub fn toggle_minimize_app_group(ctx: &mut CommandContext<'_>, group_key: &str) {
    let target = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .and_then(|g| {
            ctx.state
                .shell
                .last_focused_by_group
                .get(&g.group_key)
                .copied()
                .filter(|h| g.windows.iter().any(|w| w.hwnd == *h))
                .or_else(|| g.windows.first().map(|w| w.hwnd))
        });
    if let Some(hwnd) = target {
        let _ = aurora_win32::activate_or_toggle_window(hwnd);
    }
}

/// Queues background Win32 Jump List resolution for a Dock application group, using the short
/// TTL cache when fresh and clearing any stale cross-app Jump List while loading.
pub fn request_app_jump_list(ctx: &mut CommandContext<'_>, group_key: &str) {
    let Some(group) = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .cloned()
    else {
        return;
    };
    if let Some((snap, icons)) = ctx
        .state
        .notifications
        .lookup_cached_jump_list(&group.group_key)
    {
        ctx.state
            .notifications
            .populate_jump_list(&group.group_key, snap);
        ctx.effects.jump_list_icons = Some(icons);
        ctx.state.bump_flyout();
        return;
    }

    ctx.state
        .notifications
        .begin_jump_list_loading(&group.group_key);

    let mut hwnds: Vec<isize> = Vec::with_capacity(group.windows.len());
    for w in &group.windows {
        if w.is_active && w.hwnd != 0 && !hwnds.contains(&w.hwnd) {
            hwnds.push(w.hwnd);
        }
    }
    for w in &group.windows {
        if w.hwnd != 0 && !hwnds.contains(&w.hwnd) {
            hwnds.push(w.hwnd);
        }
    }

    let exe_path = if !group.executable_path.trim().is_empty() {
        group.executable_path.clone()
    } else {
        group
            .windows
            .iter()
            .find(|w| !w.executable_path.trim().is_empty())
            .map(|w| w.executable_path.clone())
            .unwrap_or_default()
    };

    let aumid = group
        .aumid
        .clone()
        .or_else(|| group.windows.iter().find_map(|w| w.aumid.clone()))
        .or_else(|| {
            let name_low = group.display_name.trim().to_ascii_lowercase();
            ctx.state
                .shell
                .installed_apps
                .iter()
                .find(|a| {
                    a.name.trim().to_ascii_lowercase() == name_low
                        && a.launch_path
                            .to_ascii_lowercase()
                            .starts_with("appsfolder:")
                })
                .and_then(|a| {
                    a.launch_path
                        .strip_prefix("appsfolder:")
                        .or_else(|| a.launch_path.strip_prefix("APPSFOLDER:"))
                        .map(|s| s.trim().to_string())
                })
        });

    let process_name = group
        .windows
        .first()
        .map(|w| w.process_name.clone())
        .unwrap_or_else(|| group.display_name.clone());

    let _ = ctx.bg_tx.try_send(BgCommand::LoadAppJumpList {
        group_key: group.group_key,
        hwnds,
        exe_path,
        aumid,
        process_name,
        display_name: group.display_name,
    });
}

/// Launches a Dock application group elevated (`"runas"`) if it has a valid local executable.
pub fn run_app_as_admin_cmd(ctx: &mut CommandContext<'_>, group_key: &str) {
    let Some(group) = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .cloned()
    else {
        return;
    };
    if let Some(exe) = resolve_group_local_exe_path(&ctx.state.shell, &group) {
        let _ = ctx.bg_tx.try_send(BgCommand::LaunchAppAsAdmin {
            target: exe,
            app_name: group.display_name,
        });
        ctx.effects.close_overlay = true;
    } else {
        ctx.toast(
            "Yönetici Başlatılamadı",
            "Bu uygulama yerel yönetici başlatmayı desteklemiyor.",
        );
    }
}

/// Reveals a Dock application group's executable in File Explorer.
pub fn open_app_file_location_cmd(ctx: &mut CommandContext<'_>, group_key: &str) {
    let Some(group) = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .cloned()
    else {
        return;
    };
    if let Some(exe) = resolve_group_local_exe_path(&ctx.state.shell, &group) {
        let _ = ctx.bg_tx.try_send(BgCommand::RevealLocalPath {
            path: exe,
            app_name: group.display_name,
        });
        ctx.effects.close_overlay = true;
    } else {
        ctx.toast(
            "Konum Açılamadı",
            "Bu uygulama için yerel dosya konumu bulunamadı.",
        );
    }
}

/// Opens the native Windows File Properties dialog for a Dock application group's executable.
pub fn open_app_properties_cmd(ctx: &mut CommandContext<'_>, group_key: &str) {
    let Some(group) = ctx
        .state
        .shell
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .cloned()
    else {
        return;
    };
    if let Some(exe) = resolve_group_local_exe_path(&ctx.state.shell, &group) {
        let _ = ctx.bg_tx.try_send(BgCommand::OpenFileProperties {
            path: exe,
            app_name: group.display_name,
        });
        ctx.effects.close_overlay = true;
    } else {
        ctx.toast(
            "Özellikler Açılamadı",
            "Bu uygulama için dosya özellikleri gösterilemiyor.",
        );
    }
}

/// Executes a server-side resolved Jump List item by opaque server ID (`jl-*`).
pub fn invoke_jump_list_item(ctx: &mut CommandContext<'_>, group_key: &str, item_id: &str) {
    if let Some(item) = ctx
        .state
        .notifications
        .resolve_jump_list_item(group_key, item_id)
    {
        let _ = ctx.bg_tx.try_send(BgCommand::ExecuteJumpListItem(item));
        ctx.effects.close_overlay = true;
    }
}

pub fn sanitize_local_exe_candidate(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || is_rejected_launch_path(trimmed)
        || looks_like_uri_or_unc(trimmed)
    {
        return None;
    }
    let repaired = repair_corrupted_windows_path(trimmed).unwrap_or_else(|| trimmed.to_string());
    let resolved = if !std::path::Path::new(&repaired).exists() {
        aurora_win32::resolve_local_non_sandbox_exe(&repaired).unwrap_or(repaired)
    } else {
        repaired
    };
    if is_rejected_launch_path(&resolved)
        || looks_like_uri_or_unc(&resolved)
        || is_windows_apps_sandbox_path(&resolved)
    {
        return None;
    }
    Some(resolved)
}

/// Resolves a non-sandboxed local executable path for admin launch or Explorer reveal.
pub fn resolve_group_local_exe_path(shell: &ShellSlice, g: &DockAppGroup) -> Option<String> {
    let raw = g.executable_path.trim().trim_matches('"');
    if !raw.is_empty() {
        if raw.contains('\0')
            || is_rejected_launch_path(raw)
            || looks_like_uri_or_unc(raw)
            || is_windows_apps_sandbox_path(raw)
        {
            return None;
        }
        if let Some(p) = sanitize_local_exe_candidate(raw) {
            return Some(p);
        }
    }
    for w in &g.windows {
        if let Some(p) = sanitize_local_exe_candidate(&w.executable_path) {
            return Some(p);
        }
    }
    if g.aumid.as_deref().is_some_and(|a| !a.trim().is_empty()) {
        return None;
    }
    shell
        .resolve_launch_fallback(&g.executable_path, &g.display_name, g.aumid.as_deref())
        .and_then(|f| sanitize_local_exe_candidate(&f))
}

/// Positions a top-level window into a Shift+Drag Snap Zone rectangle safely.
pub fn snap_window_to_rect(hwnd_raw: isize, z: PhysicalRect) {
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: `hwnd` is a valid non-null Win32 top-level window; `SWP_ASYNCWINDOWPOS` ensures
    // cross-process repositioning never blocks the shell UI thread.
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            z.x,
            z.y,
            z.width.max(120),
            z.height.max(120),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::AppWindowEntry;

    fn mk_group(exe: &str, aumid: Option<&str>, win_exe: Option<&str>) -> DockAppGroup {
        let windows = win_exe
            .map(|w| {
                vec![AppWindowEntry {
                    hwnd: 10,
                    title: "App".into(),
                    process_name: "app".into(),
                    executable_path: w.into(),
                    process_id: 10,
                    is_active: false,
                    is_minimized: false,
                    is_top_most: false,
                    needs_attention: false,
                    monitor_device_id: "MON1".into(),
                    progress_percent: None,
                    aumid: None,
                }]
            })
            .unwrap_or_default();
        DockAppGroup {
            group_key: "app".into(),
            display_name: "App".into(),
            executable_path: exe.into(),
            is_pinned: true,
            pin_id: None,
            has_active: false,
            needs_attention: false,
            progress_percent: None,
            aumid: aumid.map(str::to_string),
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows,
        }
    }

    #[test]
    fn sanitize_local_exe_candidate_blocks_unsafe_uris_unc_nul_and_windowsapps() {
        assert!(sanitize_local_exe_candidate("").is_none());
        assert!(sanitize_local_exe_candidate("   ").is_none());
        assert!(sanitize_local_exe_candidate("C:\\App\\a.exe\0evil").is_none());
        assert!(sanitize_local_exe_candidate("cmdrun:calc").is_none());
        assert!(sanitize_local_exe_candidate("https://example.com/app.exe").is_none());
        assert!(sanitize_local_exe_candidate(r"\\evil-server\share\app.exe").is_none());
        assert!(sanitize_local_exe_candidate(
            r"C:\Program Files\WindowsApps\MSTeams_1.0_x64__8wekyb3d8bbwe\ms-teams.exe"
        )
        .is_none());
        assert_eq!(
            sanitize_local_exe_candidate(r#" "C:\Windows\System32\notepad.exe" "#).as_deref(),
            Some(r"C:\Windows\System32\notepad.exe")
        );
    }

    #[test]
    fn resolve_group_local_exe_path_rejects_uwp_and_falls_back_to_window_exe() {
        let shell = ShellSlice::new(
            aurora_storage::UserPreferencesRecord::default(),
            aurora_core::ShellRuntimePreferences::default(),
            Vec::new(),
            Vec::new(),
            std::collections::HashMap::new(),
        );
        let uwp_group = mk_group(
            "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
            Some("MSTeams_8wekyb3d8bbwe!MSTeams"),
            None,
        );
        assert!(resolve_group_local_exe_path(&shell, &uwp_group).is_none());

        let fallback_group = mk_group("", None, Some(r"C:\Tools\editor.exe"));
        assert_eq!(
            resolve_group_local_exe_path(&shell, &fallback_group).as_deref(),
            Some(r"C:\Tools\editor.exe")
        );

        let bare_resolved = sanitize_local_exe_candidate("notepad.exe")
            .expect("bare notepad.exe must resolve cleanly");
        assert!(bare_resolved.to_ascii_lowercase().ends_with("notepad.exe"));
    }
}
