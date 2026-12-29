//! Strictly isolated OmniSearch command parser and executor (`UiAction::RunOmniCommand`).
//! Covers all 30 built-in Studio, Tool, Focus, Media, Shell, and Power/Session commands while
//! keeping `LaunchApp` strictly isolated (`cmdrun:` is always rejected).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use aurora_core::{SnipMode, AURORA_VERSION};
use aurora_design::built_in_theme_packs;
use aurora_storage::PrivacySafeLogger;
use aurora_ui::{FlyoutTarget, QuickControlKind};
use aurora_win32::{lock_workstation, sleep_system};

use crate::workers::BgCommand;

use super::{media_cmds, productivity_cmds, widget_cmds, CommandContext};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Deferred Windows Power/Session action executed after OmniSearch closes and (for terminal
/// session transitions) after Aurora cleanly restores the native Windows taskbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingPowerAction {
    Shutdown,
    Restart,
    Hibernate,
    SignOut,
}

impl PendingPowerAction {
    /// Returns `true` when Aurora must restore the native Windows taskbar and write clean-exit
    /// state before invoking Windows so the next session never starts with a hidden taskbar.
    pub const fn requires_taskbar_restore(self) -> bool {
        matches!(self, Self::Shutdown | Self::Restart | Self::SignOut)
    }

    pub const fn shutdown_exe_args(self) -> &'static [&'static str] {
        match self {
            Self::Shutdown => &["/s", "/t", "0"],
            Self::Restart => &["/r", "/t", "0"],
            Self::Hibernate => &["/h"],
            Self::SignOut => &["/l"],
        }
    }

    pub const fn log_tag(self) -> &'static str {
        match self {
            Self::Shutdown => "shutdown",
            Self::Restart => "restart",
            Self::Hibernate => "hibernate",
            Self::SignOut => "signout",
        }
    }
}

/// Resolves the canonical `%SystemRoot%\System32\shutdown.exe` binary path safely (zero PATH lookup).
pub fn system32_shutdown_exe() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("shutdown.exe")
}

/// Launches `System32\shutdown.exe` directly with `CREATE_NO_WINDOW` (zero shell, zero UAC).
pub fn execute_windows_power_action(action: PendingPowerAction, logger: &PrivacySafeLogger) {
    let exe = system32_shutdown_exe();
    let args = action.shutdown_exe_args();
    logger.info(
        "POWER",
        "OMNI_POWER_ACTION",
        &format!("Executing Windows power action={}", action.log_tag()),
    );
    if Command::new(&exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_err()
    {
        logger.warn(
            "POWER",
            "OMNI_POWER_ACTION_FAILED",
            &format!(
                "Failed spawning shutdown.exe for action={}",
                action.log_tag()
            ),
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniCommandKind {
    Lock,
    Sleep,
    PowerShutdown,
    PowerRestart,
    PowerHibernate,
    PowerSignOut,
    ToggleFocus,
    ToggleKeepAwake,
    ToggleMasterMute,
    ToggleMicMute,
    CycleTheme(Option<String>),
    StartTimerMins(u32),
    OpenStudio(Option<String>),
    ToggleWidgetsEdit,
    StartSnip(SnipMode),
    OpenClipboard,
    OpenCalendar,
    OpenNotifications,
    QrSharePickFile,
    SelfHeal,
    ToggleDockAutoHide,
    CheckUpdates,
    Unknown,
}

/// Parses an isolated `aurora:*` command string into its typed [`OmniCommandKind`].
pub fn parse_omni_command(raw: &str) -> OmniCommandKind {
    let low = raw.trim().to_ascii_lowercase();
    match low.as_str() {
        "aurora:lock" => OmniCommandKind::Lock,
        "aurora:sleep" => OmniCommandKind::Sleep,
        "aurora:power:shutdown" => OmniCommandKind::PowerShutdown,
        "aurora:power:restart" => OmniCommandKind::PowerRestart,
        "aurora:power:hibernate" => OmniCommandKind::PowerHibernate,
        "aurora:power:signout" => OmniCommandKind::PowerSignOut,
        "aurora:focus" => OmniCommandKind::ToggleFocus,
        "aurora:keep-awake" => OmniCommandKind::ToggleKeepAwake,
        "aurora:toggle-mute" => OmniCommandKind::ToggleMasterMute,
        "aurora:toggle-mic" => OmniCommandKind::ToggleMicMute,
        "aurora:studio" => OmniCommandKind::OpenStudio(None),
        "aurora:theme" => OmniCommandKind::CycleTheme(None),
        "aurora:widgets-edit" => OmniCommandKind::ToggleWidgetsEdit,
        "aurora:ocr" => OmniCommandKind::StartSnip(SnipMode::Ocr),
        "aurora:eyedropper" => OmniCommandKind::StartSnip(SnipMode::Eyedropper),
        "aurora:gif" => OmniCommandKind::StartSnip(SnipMode::GifRegion),
        "aurora:clipboard" => OmniCommandKind::OpenClipboard,
        "aurora:calendar" => OmniCommandKind::OpenCalendar,
        "aurora:notifications" => OmniCommandKind::OpenNotifications,
        "aurora:qr-share" => OmniCommandKind::QrSharePickFile,
        "aurora:self-heal" => OmniCommandKind::SelfHeal,
        "aurora:dock-autohide" => OmniCommandKind::ToggleDockAutoHide,
        "aurora:check-updates" => OmniCommandKind::CheckUpdates,
        _ => {
            if let Some(rest) = low.strip_prefix("aurora:studio:") {
                let sec = rest.trim();
                return if sec.is_empty() {
                    OmniCommandKind::OpenStudio(None)
                } else {
                    OmniCommandKind::OpenStudio(Some(sec.to_string()))
                };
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
    }
}

/// Strictly isolated OmniSearch command executor (`UiAction::RunOmniCommand`).
pub fn run_omni_command(ctx: &mut CommandContext<'_>, command: &str) {
    match parse_omni_command(command) {
        OmniCommandKind::Lock => {
            ctx.effects.close_omni = true;
            lock_workstation();
        }
        OmniCommandKind::Sleep => {
            ctx.effects.close_omni = true;
            sleep_system();
        }
        OmniCommandKind::PowerShutdown => {
            ctx.effects.close_omni = true;
            ctx.effects.pending_power_action = Some(PendingPowerAction::Shutdown);
        }
        OmniCommandKind::PowerRestart => {
            ctx.effects.close_omni = true;
            ctx.effects.pending_power_action = Some(PendingPowerAction::Restart);
        }
        OmniCommandKind::PowerHibernate => {
            ctx.effects.close_omni = true;
            ctx.effects.pending_power_action = Some(PendingPowerAction::Hibernate);
        }
        OmniCommandKind::PowerSignOut => {
            ctx.effects.close_omni = true;
            ctx.effects.pending_power_action = Some(PendingPowerAction::SignOut);
        }
        OmniCommandKind::ToggleFocus => {
            media_cmds::toggle_quick_control(ctx, QuickControlKind::FocusMode);
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::ToggleKeepAwake => {
            media_cmds::toggle_quick_control(ctx, QuickControlKind::KeepAwake);
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::ToggleMasterMute => {
            media_cmds::toggle_master_mute(ctx);
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::ToggleMicMute => {
            media_cmds::toggle_mic_mute(ctx);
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
        OmniCommandKind::OpenStudio(section) => {
            ctx.effects.close_omni = true;
            let _ = crate::watchdog::spawn_settings_studio_process(section.as_deref());
        }
        OmniCommandKind::ToggleWidgetsEdit => {
            crate::shell::widgets_input::toggle_desktop_widgets_edit_mode(ctx.state, &ctx.stores);
            ctx.effects.needs_widgets_sync = true;
            ctx.effects.close_omni = true;
        }
        OmniCommandKind::StartSnip(mode) => {
            ctx.effects.close_omni = true;
            widget_cmds::start_snip_tool(ctx, mode);
        }
        OmniCommandKind::OpenClipboard => {
            ctx.effects.close_omni = true;
            ctx.effects.open_flyout = Some((FlyoutTarget::ClipboardVault, None));
        }
        OmniCommandKind::OpenCalendar => {
            ctx.effects.close_omni = true;
            ctx.effects.open_flyout = Some((FlyoutTarget::CalendarAgenda, None));
        }
        OmniCommandKind::OpenNotifications => {
            ctx.effects.close_omni = true;
            ctx.effects.open_flyout = Some((FlyoutTarget::Notifications, None));
        }
        OmniCommandKind::QrSharePickFile => {
            ctx.effects.close_omni = true;
            productivity_cmds::request_pick_qr_share_file(ctx);
        }
        OmniCommandKind::SelfHeal => {
            ctx.effects.close_omni = true;
            ctx.effects.needs_taskbar_sync = true;
            ctx.effects.force_appbar_reapply = true;
            ctx.effects.needs_bounds_sync = true;
            ctx.effects.needs_theme_sync = true;
            ctx.effects.rebake_icons = true;
            ctx.toast(
                "Kabuk Yenilendi",
                "Görev çubuğu, AppBar ve tema katmanları tazelendi.",
            );
        }
        OmniCommandKind::ToggleDockAutoHide => {
            let next_auto = ctx.state.shell.prefs.effective_dock_mode() != "AutoHide";
            ctx.state.shell.prefs.dock_auto_hide = next_auto;
            ctx.state.shell.prefs.dock_visibility_mode = Some(if next_auto {
                "AutoHide".into()
            } else {
                "AlwaysVisible".into()
            });
            ctx.save_prefs();
            ctx.effects.needs_taskbar_sync = true;
            ctx.effects.force_appbar_reapply = true;
            ctx.effects.needs_bounds_sync = true;
            ctx.effects.close_omni = true;
            ctx.state.bump_dock();
        }
        OmniCommandKind::CheckUpdates => {
            ctx.effects.close_omni = true;
            let _ = ctx
                .bg_tx
                .try_send(BgCommand::CheckUpdates(AURORA_VERSION.into()));
            ctx.toast("Güncellemeler", "Yeni sürüm kontrol ediliyor...");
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

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_ui::ShellViewModel;

    #[test]
    fn all_default_omni_commands_parse_and_cmdrun_remains_rejected() {
        let cmds = ShellViewModel::default_omni_commands();
        assert!(cmds.len() >= 29);
        for c in &cmds {
            assert_ne!(
                parse_omni_command(&c.command),
                OmniCommandKind::Unknown,
                "command '{}' failed to parse",
                c.command
            );
        }
        assert_eq!(
            parse_omni_command("aurora:power:shutdown"),
            OmniCommandKind::PowerShutdown
        );
        assert_eq!(
            parse_omni_command("aurora:power:restart"),
            OmniCommandKind::PowerRestart
        );
        assert_eq!(
            parse_omni_command("aurora:power:hibernate"),
            OmniCommandKind::PowerHibernate
        );
        assert_eq!(
            parse_omni_command("aurora:power:signout"),
            OmniCommandKind::PowerSignOut
        );
        assert_eq!(
            parse_omni_command("cmdrun:calc.exe"),
            OmniCommandKind::Unknown
        );
        assert_eq!(
            parse_omni_command("cmdrun:shutdown /s /t 0"),
            OmniCommandKind::Unknown
        );

        assert!(PendingPowerAction::Shutdown.requires_taskbar_restore());
        assert!(PendingPowerAction::Restart.requires_taskbar_restore());
        assert!(PendingPowerAction::SignOut.requires_taskbar_restore());
        assert!(!PendingPowerAction::Hibernate.requires_taskbar_restore());
        assert_eq!(
            PendingPowerAction::Shutdown.shutdown_exe_args(),
            &["/s", "/t", "0"]
        );
        assert_eq!(
            PendingPowerAction::Restart.shutdown_exe_args(),
            &["/r", "/t", "0"]
        );
        assert_eq!(PendingPowerAction::Hibernate.shutdown_exe_args(), &["/h"]);
        assert_eq!(PendingPowerAction::SignOut.shutdown_exe_args(), &["/l"]);
        let exe = system32_shutdown_exe();
        assert!(exe
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(r"system32\shutdown.exe"));
    }
}
