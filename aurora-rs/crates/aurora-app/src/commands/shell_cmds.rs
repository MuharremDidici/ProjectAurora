//! Dock app lifecycle, bulletproof launcher with pin self-healing, strict `RunOmniCommand` vs
//! `LaunchApp` isolation, safe external URL opening, IconLook overrides, and empty-dock gestures.

use std::path::Path;

use aurora_core::{DockAppGroup, PinnedShortcut};
use aurora_design::{built_in_theme_packs, IconLook};
use aurora_storage::{is_rejected_launch_path, is_safe_web_url};
use aurora_win32::{
    activate_or_toggle_window, is_windows_apps_sandbox_path, launch_target_with_args,
    lock_workstation, sleep_system,
};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::state::grouping::{normalize_group_key, reorder_running_group};

use super::CommandContext;

/// Activates, toggles, or launches a Dock application group reliably.
pub fn activate_app_group(ctx: &mut CommandContext<'_>, group_key: &str) {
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

    if let Some(first_win) = group.windows.first() {
        let target_hwnd = ctx
            .state
            .shell
            .last_focused_by_group
            .get(&group.group_key)
            .copied()
            .filter(|h| group.windows.iter().any(|w| w.hwnd == *h))
            .unwrap_or(first_win.hwnd);
        activate_or_toggle_window(target_hwnd);
        ctx.state
            .shell
            .last_focused_by_group
            .insert(group.group_key.clone(), target_hwnd);
    } else {
        launch_dock_group_reliably(ctx, &group);
    }
}

/// Launches a fresh window/instance for a Dock app group (Shift+Click or App Middle-Click).
pub fn launch_new_instance_for_group(ctx: &mut CommandContext<'_>, group_key: &str) {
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
    launch_dock_group_reliably(ctx, &group);
}

/// Bulletproof Dock launcher supporting COM `appsfolder:<AUMID>`, saved arguments, and
/// automatic pin path self-healing in `aurora.db`.
pub fn launch_dock_group_reliably(ctx: &mut CommandContext<'_>, g: &DockAppGroup) {
    let saved_args =
        g.pin_id
            .as_deref()
            .and_then(|pid| {
                ctx.state
                    .shell
                    .pinned_shortcuts
                    .iter()
                    .find(|p| p.id == pid)
            })
            .or_else(|| {
                ctx.state.shell.pinned_shortcuts.iter().find(|p| {
                    normalize_group_key(&p.executable_path, &p.display_name) == g.group_key
                })
            })
            .map(|p| p.arguments.clone())
            .unwrap_or_default();

    let primary_target = if (g.executable_path.trim().is_empty()
        || is_windows_apps_sandbox_path(&g.executable_path))
        && g.aumid.as_deref().is_some_and(|a| !a.trim().is_empty())
    {
        format!("appsfolder:{}", g.aumid.as_deref().unwrap_or("").trim())
    } else {
        g.executable_path.trim().to_string()
    };

    if !primary_target.is_empty()
        && !is_rejected_launch_path(&primary_target)
        && launch_target_with_args(&primary_target, &saved_args).is_ok()
    {
        return;
    }

    if let Some(resolved) = ctx.state.shell.resolve_launch_fallback(
        &g.executable_path,
        &g.display_name,
        g.aumid.as_deref(),
    ) {
        if !is_rejected_launch_path(&resolved)
            && launch_target_with_args(&resolved, &saved_args).is_ok()
        {
            let mut dirty = false;
            for p in &mut ctx.state.shell.pinned_shortcuts {
                let matches = g.pin_id.as_deref() == Some(p.id.as_str())
                    || normalize_group_key(&p.executable_path, &p.display_name) == g.group_key;
                if matches && !p.executable_path.eq_ignore_ascii_case(&resolved) {
                    p.executable_path = resolved.clone();
                    dirty = true;
                }
            }
            if dirty {
                ctx.stores
                    .aurora_db
                    .save_pinned_shortcuts(&ctx.state.shell.pinned_shortcuts);
                ctx.stores.logger.info(
                    "LAUNCH",
                    "PIN_HEALED_ON_CLICK",
                    &format!("Repaired pin '{}'", g.display_name),
                );
            }
            return;
        }
    }

    ctx.stores.logger.warn(
        "LAUNCH",
        "LAUNCH_FAILED",
        &format!("Failed to launch '{}'", g.display_name),
    );
    ctx.toast(
        "Uygulama Açılamadı",
        &format!(
            "{} başlatılamadı; kısayolu yeniden sabitleyebilirsiniz.",
            g.display_name
        ),
    );
}

fn normalize_app_target(path: &str, aumid: Option<&str>) -> String {
    if let Some(au) = aumid.map(str::trim).filter(|s| !s.is_empty()) {
        if au.len() >= 11 && au[..11].eq_ignore_ascii_case("appsfolder:") {
            au.to_string()
        } else {
            format!("appsfolder:{au}")
        }
    } else {
        path.trim().to_string()
    }
}

/// Strictly isolated application launcher (`UiAction::LaunchApp`):
/// NEVER executes `cmdrun:` OmniSearch command protocol strings!
pub fn launch_app_isolated(
    ctx: &mut CommandContext<'_>,
    path: &str,
    arguments: &str,
    aumid: Option<&str>,
) {
    let target = normalize_app_target(path, aumid);

    if target.is_empty() || is_rejected_launch_path(&target) {
        ctx.stores.logger.warn(
            "SECURITY",
            "LAUNCH_REJECTED",
            "Blocked disallowed launch target in LaunchApp isolation boundary",
        );
        return;
    }

    if launch_target_with_args(&target, arguments).is_err() {
        if let Some(fallback) = ctx.state.shell.resolve_launch_fallback(&target, "", aumid) {
            if !is_rejected_launch_path(&fallback)
                && launch_target_with_args(&fallback, arguments).is_ok()
            {
                ctx.effects.close_omni = true;
                return;
            }
        }
        ctx.toast("Hedef Açılamadı", "Seçilen uygulama başlatılamadı.");
    } else {
        ctx.effects.close_omni = true;
    }
}

/// Opens a validated `http://` / `https://` URL using `aurora_storage::is_safe_web_url`.
pub fn open_safe_web_url_cmd(ctx: &mut CommandContext<'_>, raw_url: &str) {
    let trimmed = raw_url.trim();
    if !is_safe_web_url(trimmed) {
        ctx.stores.logger.warn(
            "SECURITY",
            "UNSAFE_URL_BLOCKED",
            "Rejected non-HTTP(S) or malformed web URL",
        );
        return;
    }
    let w_url = HSTRING::from(trimmed);
    // SAFETY: `w_url` is a valid NUL-terminated UTF-16 `HSTRING` verified as safe HTTP(S).
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &w_url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) > 32 {
        ctx.effects.close_omni = true;
    }
}

/// Strictly isolated OmniSearch command executor (`UiAction::RunOmniCommand`).
pub fn run_omni_command(ctx: &mut CommandContext<'_>, command: &str) {
    let cmd = command.trim();
    match parse_omni_command(cmd) {
        OmniCommandKind::Lock => {
            ctx.effects.close_omni = true;
            lock_workstation();
        }
        OmniCommandKind::Sleep => {
            ctx.effects.close_omni = true;
            sleep_system();
        }
        OmniCommandKind::ToggleFocus => {
            ctx.state.media_audio.focus_mode_enabled = !ctx.state.media_audio.focus_mode_enabled;
            ctx.save_user_prefs();
            ctx.state.bump_crown();
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::CycleTheme(explicit) => {
            let packs = built_in_theme_packs();
            let next_id = if let Some(id) = explicit {
                id
            } else {
                let idx = packs
                    .iter()
                    .position(|p| p.id == ctx.state.shell.theme_id)
                    .map(|i| (i + 1) % packs.len().max(1))
                    .unwrap_or(0);
                packs
                    .get(idx)
                    .map(|p| p.id.clone())
                    .unwrap_or_else(|| "aurora-glass-dark".into())
            };
            ctx.state.shell.theme_id = next_id;
            ctx.save_user_prefs();
            ctx.effects.needs_theme_sync = true;
            ctx.state.bump_all();
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::StartTimerMins(mins) => {
            let secs = mins.clamp(1, 180) * 60;
            ctx.state.widgets.pomodoro.total_secs = secs;
            ctx.state.widgets.pomodoro.remaining_secs = secs;
            ctx.state.widgets.pomodoro.running = true;
            ctx.state.widgets.pomodoro.is_break = false;
            ctx.state.bump_all();
            ctx.toast(
                "Pomodoro Başlatıldı",
                &format!("{mins} dk odak zamanlayıcısı aktif."),
            );
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::OpenStudio => {
            ctx.effects.close_omni = true;
            let _ = crate::watchdog::spawn_settings_studio_process(None);
        }
        OmniCommandKind::Unknown => {
            ctx.stores.logger.warn(
                "OMNI",
                "UNKNOWN_COMMAND",
                "Ignored unrecognized OmniSearch command",
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniCommandKind {
    Lock,
    Sleep,
    ToggleFocus,
    CycleTheme(Option<String>),
    StartTimerMins(u32),
    OpenStudio,
    Unknown,
}

pub fn parse_omni_command(raw: &str) -> OmniCommandKind {
    let low = raw.trim().to_ascii_lowercase();
    if low == "aurora:lock" {
        return OmniCommandKind::Lock;
    }
    if low == "aurora:sleep" {
        return OmniCommandKind::Sleep;
    }
    if low == "aurora:focus" {
        return OmniCommandKind::ToggleFocus;
    }
    if low == "aurora:studio" {
        return OmniCommandKind::OpenStudio;
    }
    if low == "aurora:theme" {
        return OmniCommandKind::CycleTheme(None);
    }
    if let Some(rest) = low.strip_prefix("aurora:theme:") {
        let trimmed = rest.trim();
        if !trimmed.is_empty() {
            return OmniCommandKind::CycleTheme(Some(trimmed.to_string()));
        }
    }
    if let Some(rest) = low.strip_prefix("aurora:timer:") {
        if let Ok(mins) = rest.trim().parse::<u32>() {
            return OmniCommandKind::StartTimerMins(mins.clamp(1, 180));
        }
    }
    OmniCommandKind::Unknown
}

pub fn toggle_pin_app(ctx: &mut CommandContext<'_>, group_key: &str, pin: bool) {
    if pin {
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
        let target = if let Some(au) = group.aumid.as_deref().filter(|a| !a.trim().is_empty()) {
            format!("appsfolder:{au}")
        } else {
            group.executable_path.clone()
        };
        if target.is_empty() || is_rejected_launch_path(&target) {
            return;
        }
        let already =
            ctx.state.shell.pinned_shortcuts.iter().any(|p| {
                normalize_group_key(&p.executable_path, &p.display_name) == group.group_key
            });
        if !already {
            ctx.state.shell.pinned_shortcuts.push(PinnedShortcut {
                id: format!("pin-{}-{}", group.group_key, ctx.now_ms),
                display_name: group.display_name,
                executable_path: target,
                arguments: String::new(),
                icon_key: None,
            });
        }
    } else {
        ctx.state.shell.pinned_shortcuts.retain(|p| {
            normalize_group_key(&p.executable_path, &p.display_name)
                != group_key.trim().to_ascii_lowercase()
        });
    }
    ctx.stores
        .aurora_db
        .save_pinned_shortcuts(&ctx.state.shell.pinned_shortcuts);
    ctx.state.rebuild_dock_groups();
    ctx.state.bump_flyout();
}

/// Pins or unpins an installed application directly from OmniSearch without closing OmniSearch.
pub fn toggle_pin_installed_app(
    ctx: &mut CommandContext<'_>,
    display_name: &str,
    launch_path: &str,
    aumid: Option<&str>,
    pin: bool,
) {
    let target = normalize_app_target(launch_path, aumid);
    let low = target.to_ascii_lowercase();
    let blocked =
        low.starts_with("javascript:") || low.starts_with("vbscript:") || low.starts_with("data:");
    if target.is_empty() || is_rejected_launch_path(&target) || blocked {
        ctx.stores
            .logger
            .warn("SECURITY", "PIN_REJECTED", "Blocked pin target");
        return;
    }
    let key = normalize_group_key(&target, display_name);
    let matches_pin = |p: &PinnedShortcut| {
        p.executable_path.eq_ignore_ascii_case(&target)
            || normalize_group_key(&p.executable_path, &p.display_name) == key
    };
    if pin {
        if !ctx.state.shell.pinned_shortcuts.iter().any(matches_pin) {
            let trimmed = display_name.trim();
            let name = if trimmed.is_empty() { &key } else { trimmed };
            ctx.state.shell.pinned_shortcuts.push(PinnedShortcut {
                id: format!("pin-omni-{key}-{}", ctx.now_ms),
                display_name: name.into(),
                executable_path: target,
                arguments: String::new(),
                icon_key: None,
            });
        }
    } else {
        ctx.state.shell.pinned_shortcuts.retain(|p| !matches_pin(p));
    }
    ctx.stores
        .aurora_db
        .save_pinned_shortcuts(&ctx.state.shell.pinned_shortcuts);
    ctx.state.rebuild_dock_groups();
    ctx.state.bump_dock();
    ctx.state.bump_flyout();
}

pub fn reorder_dock_app(ctx: &mut CommandContext<'_>, from_index: usize, to_index: usize) {
    let pinned_len = ctx.state.shell.pinned_shortcuts.len();
    if from_index < pinned_len && to_index < pinned_len {
        let item = ctx.state.shell.pinned_shortcuts.remove(from_index);
        let dst = to_index.min(ctx.state.shell.pinned_shortcuts.len());
        ctx.state.shell.pinned_shortcuts.insert(dst, item);
        ctx.stores
            .aurora_db
            .save_pinned_shortcuts(&ctx.state.shell.pinned_shortcuts);
    } else if let Some(group) = ctx.state.shell.dock_groups.get(from_index).cloned() {
        let run_idx = to_index.saturating_sub(pinned_len);
        let _ = reorder_running_group(
            &mut ctx.state.shell.running_group_order,
            &group.group_key,
            run_idx,
        );
    }
    ctx.state.rebuild_dock_groups();
}

pub fn drop_pin_paths(ctx: &mut CommandContext<'_>, insert_index: usize, paths: Vec<String>) {
    let (mut added_pins, mut added_folders) = (false, false);
    for raw in paths {
        let t = raw.trim();
        let p = Path::new(t);
        if t.is_empty() || is_rejected_launch_path(t) || t.starts_with(r"\\") || !p.exists() {
            continue;
        }
        if p.is_dir() {
            added_folders |=
                super::productivity_cmds::append_dock_folder_path(&mut ctx.state.shell.prefs, t);
            continue;
        }
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Kısayol")
            .into();
        let dst = insert_index.min(ctx.state.shell.pinned_shortcuts.len());
        ctx.state.shell.pinned_shortcuts.insert(
            dst,
            PinnedShortcut {
                id: format!("pin-drop-{}", ctx.now_ms),
                display_name: name,
                executable_path: t.into(),
                arguments: String::new(),
                icon_key: None,
            },
        );
        added_pins = true;
    }
    if added_folders {
        ctx.save_prefs();
        super::system_cmds::broadcast_prefs_reloaded();
        ctx.state.bump_dock();
    }
    if added_pins {
        ctx.stores
            .aurora_db
            .save_pinned_shortcuts(&ctx.state.shell.pinned_shortcuts);
        ctx.state.rebuild_dock_groups();
    }
}

pub fn set_app_icon_look(ctx: &mut CommandContext<'_>, app_key: &str, look: Option<IconLook>) {
    let map = &mut ctx.state.shell.icon_look_overrides;
    if let Some(l) = look {
        map.insert(app_key.to_string(), l);
    } else {
        map.remove(app_key);
    }
    ctx.state.bump_dock();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omni_command_parser_is_strict_and_isolated_from_launch_app() {
        assert_eq!(parse_omni_command("aurora:lock"), OmniCommandKind::Lock);
        assert_eq!(parse_omni_command("aurora:sleep"), OmniCommandKind::Sleep);
        assert_eq!(
            parse_omni_command("aurora:focus"),
            OmniCommandKind::ToggleFocus
        );
        assert_eq!(
            parse_omni_command("aurora:studio"),
            OmniCommandKind::OpenStudio
        );
        assert_eq!(
            parse_omni_command("aurora:timer:25"),
            OmniCommandKind::StartTimerMins(25)
        );
        assert_eq!(
            parse_omni_command("aurora:theme:oled-obsidian-dark"),
            OmniCommandKind::CycleTheme(Some("oled-obsidian-dark".into()))
        );
        assert_eq!(
            parse_omni_command("cmdrun:calc.exe"),
            OmniCommandKind::Unknown
        );
        assert!(is_rejected_launch_path("cmdrun:calc.exe"));
        assert!(!is_safe_web_url("javascript:alert(1)"));
        assert!(is_safe_web_url(
            "https://github.com/MuharremDidici/ProjectAurora"
        ));
    }

    #[test]
    fn toggle_pin_installed_app_pins_persists_unpins_and_blocks_unsafe_targets() {
        use crate::commands::{dispatch_ui_action, CommandStores};
        use crate::state::AppState;
        use crate::workers::BgSender;
        use aurora_core::ShellRuntimePreferences;
        use aurora_storage::{
            AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger,
            ShellPreferencesStore, WidgetsLayoutStore,
        };
        use aurora_ui::UiAction;
        use aurora_win32::{CoreAudioController, LanQrShareServer};
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("aurora_omni_pin_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.join("clip.db")));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));
        let mut state = AppState::in_memory_default(ShellRuntimePreferences::default());
        let mut audio = CoreAudioController::new();
        let mut qr_server = LanQrShareServer::new();
        let (tx, _rx) = crossbeam_channel::unbounded();
        let bg_tx = BgSender {
            fast: tx.clone(),
            slow: tx.clone(),
            search: tx,
        };
        let mut dwm_preview = None;
        let pending_tray_probes = Arc::new(AtomicUsize::new(0));
        let stores = CommandStores {
            prefs: &prefs_store,
            widgets: &widgets_store,
            aurora_db: &aurora_db,
            clip_db: &clip_db,
            aux: &aux_store,
            logger: &logger,
        };
        let mut ctx = CommandContext {
            state: &mut state,
            stores,
            audio: &mut audio,
            qr_server: &mut qr_server,
            dwm_preview: &mut dwm_preview,
            bg_tx: &bg_tx,
            pending_tray_probes: &pending_tray_probes,
            now_ms: 1_234,
            effects: Default::default(),
        };

        let base_count = ctx.stores.aurora_db.load_pinned_shortcuts().len();

        // Pin installed app -> persisted & reflected in dock_groups without closing OmniSearch
        dispatch_ui_action(
            &mut ctx,
            UiAction::TogglePinInstalledApp {
                display_name: "Visual Studio Code".into(),
                launch_path: r"C:\Apps\Code.exe".into(),
                aumid: None,
                pin: true,
            },
        );
        assert!(!ctx.effects.close_omni);
        assert_eq!(
            ctx.stores.aurora_db.load_pinned_shortcuts().len(),
            base_count + 1
        );
        assert!(ctx
            .state
            .shell
            .dock_groups
            .iter()
            .any(|g| g.is_pinned && g.executable_path == r"C:\Apps\Code.exe"));

        // Reject unsafe targets cleanly
        for bad in ["cmdrun:calc.exe", "javascript:alert(1)"] {
            dispatch_ui_action(
                &mut ctx,
                UiAction::TogglePinInstalledApp {
                    display_name: "Bad".into(),
                    launch_path: bad.into(),
                    aumid: None,
                    pin: true,
                },
            );
        }
        assert_eq!(
            ctx.stores.aurora_db.load_pinned_shortcuts().len(),
            base_count + 1
        );

        // Unpin -> removed from DB and dock_groups without closing OmniSearch
        dispatch_ui_action(
            &mut ctx,
            UiAction::TogglePinInstalledApp {
                display_name: "Visual Studio Code".into(),
                launch_path: r"C:\Apps\Code.exe".into(),
                aumid: None,
                pin: false,
            },
        );
        assert!(!ctx.effects.close_omni);
        assert_eq!(
            ctx.stores.aurora_db.load_pinned_shortcuts().len(),
            base_count
        );
        assert!(!ctx
            .state
            .shell
            .dock_groups
            .iter()
            .any(|g| g.is_pinned && g.executable_path == r"C:\Apps\Code.exe"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
