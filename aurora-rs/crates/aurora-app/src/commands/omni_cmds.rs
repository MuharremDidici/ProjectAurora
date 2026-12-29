//! Strictly isolated OmniSearch command parser and executor (`UiAction::RunOmniCommand`).
//! Covers all 26 built-in Studio, Tool, Focus, Media, Shell, and Power commands while keeping
//! `LaunchApp` strictly isolated (`cmdrun:` is always rejected).

use aurora_core::{SnipMode, AURORA_VERSION};
use aurora_design::built_in_theme_packs;
use aurora_ui::{FlyoutTarget, QuickControlKind};
use aurora_win32::{lock_workstation, sleep_system};

use crate::workers::BgCommand;

use super::{media_cmds, productivity_cmds, widget_cmds, CommandContext};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniCommandKind {
    Lock,
    Sleep,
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
        assert!(cmds.len() >= 25);
        for c in &cmds {
            assert_ne!(
                parse_omni_command(&c.command),
                OmniCommandKind::Unknown,
                "command '{}' failed to parse",
                c.command
            );
        }
        assert_eq!(
            parse_omni_command("cmdrun:calc.exe"),
            OmniCommandKind::Unknown
        );
    }
}
