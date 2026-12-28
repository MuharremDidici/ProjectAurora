//! Complete Dock pointer/wheel gesture execution (Bug #5):
//! empty-dock double-click, middle-click, wheel, app-icon middle-click, widget wheel scrubbing,
//! and Win-key shell chord helpers.

use aurora_core::SnipMode;
use aurora_ui::{AnchorRectPx, EmptyDockGesture, FlyoutTarget};
use aurora_win32::{
    cycle_keyboard_layout_delta, launch_target, lock_workstation, switch_virtual_desktop_to_index,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN,
    VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::watchdog::spawn_settings_studio_process;

use super::{media_cmds, shell_cmds, widget_cmds, window_cmds, CommandContext};

/// Executes an empty-dock wheel, double-click, or middle-click gesture against real Win32 APIs.
pub fn handle_empty_dock_gesture(ctx: &mut CommandContext<'_>, gesture: EmptyDockGesture) {
    match gesture {
        EmptyDockGesture::VolumeUp => step_master_volume(ctx, 4),
        EmptyDockGesture::VolumeDown => step_master_volume(ctx, -4),
        EmptyDockGesture::BrightnessUp => step_brightness(ctx, 5),
        EmptyDockGesture::BrightnessDown => step_brightness(ctx, -5),
        EmptyDockGesture::NextDesktop => step_virtual_desktop(ctx, true),
        EmptyDockGesture::PrevDesktop => step_virtual_desktop(ctx, false),
        EmptyDockGesture::MediaNext => media_cmds::media_cmd(ctx, "next"),
        EmptyDockGesture::MediaPrev => media_cmds::media_cmd(ctx, "prev"),
        EmptyDockGesture::MediaPlayPause => media_cmds::media_cmd(ctx, "play_pause"),
        EmptyDockGesture::ShowDesktop => ctx.effects.toggle_show_desktop = true,
        EmptyDockGesture::TaskView => send_win_chord(VK_TAB),
        EmptyDockGesture::TaskManager => {
            let _ = launch_target("taskmgr.exe");
        }
        EmptyDockGesture::OpenSettingsStudio => {
            let _ = spawn_settings_studio_process(None);
        }
        EmptyDockGesture::QuickWheel => {
            ctx.effects.open_flyout = Some((FlyoutTarget::QuickWheel, cursor_anchor_px()));
        }
        EmptyDockGesture::LockWorkstation => lock_workstation(),
        EmptyDockGesture::ToggleOmniSearch => ctx.effects.toggle_omni = true,
        EmptyDockGesture::ToggleAwake => {
            let next = if ctx.state.media_audio.keep_awake_active() {
                "off"
            } else {
                "indefinite"
            };
            media_cmds::apply_awake_mode(ctx, next);
        }
        EmptyDockGesture::ToggleMasterMute => media_cmds::toggle_master_mute(ctx),
        EmptyDockGesture::ToggleMicMute => media_cmds::toggle_mic_mute(ctx),
        EmptyDockGesture::StartOcrSnip => widget_cmds::start_snip_tool(ctx, SnipMode::Ocr),
    }
}

/// Executes a middle-click on a Dock app icon using `ShellRuntimePreferences::app_midclick_action`.
pub fn handle_app_middle_click(ctx: &mut CommandContext<'_>, group_key: &str) {
    match ctx.state.shell.prefs.effective_app_midclick_action() {
        "new-window" => shell_cmds::launch_new_instance_for_group(ctx, group_key),
        "close-window" => window_cmds::close_latest_app_window(ctx, group_key),
        "toggle-minimize" => window_cmds::toggle_minimize_app_group(ctx, group_key),
        _ => {}
    }
}

/// Executes a mouse-wheel scrub over a Dock widget chip.
/// Volume & Brightness sliders ALWAYS respond to mouse-wheel scrolling with live OSD feedback;
/// other scrubbable chips honor `dock_scrub_gestures_enabled`.
pub fn handle_widget_wheel(ctx: &mut CommandContext<'_>, widget_id: &str, delta: i32) {
    if delta == 0 {
        return;
    }
    let up = delta > 0;
    let resolved_kind = ctx
        .state
        .widgets
        .dock_widgets
        .iter()
        .find(|w| w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id))
        .map(|w| w.kind.as_str())
        .unwrap_or(widget_id);
    let id = resolved_kind.trim().to_ascii_lowercase();
    if id.contains("volume") || id.contains("audio") || id.contains("sound") {
        step_master_volume(ctx, if up { 4 } else { -4 });
        return;
    }
    if id.contains("bright") || id.contains("display") {
        step_brightness(ctx, if up { 5 } else { -5 });
        return;
    }
    if !ctx.state.shell.prefs.dock_scrub_gestures_enabled {
        return;
    }
    if id.contains("media") || id.contains("music") || id.contains("spotify") {
        media_cmds::media_cmd(ctx, if up { "next" } else { "prev" });
    } else if id.contains("desktop") || id.contains("workspace") {
        step_virtual_desktop(ctx, up);
    } else if id.contains("keyboard") || id.contains("kbd") || id.contains("lang") {
        let info = cycle_keyboard_layout_delta(
            ctx.state.shell.last_external_hwnd,
            if up { -1 } else { 1 },
        );
        ctx.state.telemetry.keyboard_layout = info;
        ctx.state.bump_dock();
        ctx.state.bump_widgets();
    } else if id.contains("pomodoro") || id.contains("timer") {
        let cur_mins = (ctx.state.widgets.pomodoro.total_secs / 60).clamp(5, 120);
        let next_mins = if up {
            (cur_mins + 5).min(120)
        } else {
            cur_mins.saturating_sub(5).max(5)
        };
        ctx.state.widgets.pomodoro.total_secs = next_mins * 60;
        if !ctx.state.widgets.pomodoro.running {
            ctx.state.widgets.pomodoro.remaining_secs = next_mins * 60;
        }
        ctx.state.bump_dock();
        ctx.state.bump_widgets();
    } else if let Some(aurora_ui::UiAction::InvokeEmptyDockGesture { gesture }) =
        aurora_ui::resolve_empty_dock_wheel(&ctx.state.shell.prefs, delta)
    {
        handle_empty_dock_gesture(ctx, gesture);
    }
}

fn step_master_volume(ctx: &mut CommandContext<'_>, step: i16) {
    let cur = i16::from(ctx.state.media_audio.audio.master_volume_percent);
    let next = (cur + step).clamp(0, 100) as u8;
    media_cmds::set_master_volume(ctx, next);
}

fn step_brightness(ctx: &mut CommandContext<'_>, step: i16) {
    let cur = i16::from(ctx.state.media_audio.primary_brightness_percent());
    let next = (cur + step).clamp(0, 100) as u8;
    let id = first_monitor_id(ctx);
    media_cmds::set_monitor_brightness(ctx, &id, next);
}

fn step_virtual_desktop(ctx: &mut CommandContext<'_>, forward: bool) {
    let cur = u32::from(ctx.state.telemetry.virtual_desktop_index.max(1));
    let cnt = u32::from(ctx.state.telemetry.virtual_desktop_count.max(1));
    let next = if forward {
        (cur % cnt) + 1
    } else if cur <= 1 {
        cnt
    } else {
        cur - 1
    };
    switch_virtual_desktop_to_index(cur, next);
    ctx.state.telemetry.virtual_desktop_index = next as u8;
    ctx.state.bump_dock();
}

fn cursor_anchor_px() -> Option<AnchorRectPx> {
    let mut pt = POINT::default();
    // SAFETY: `GetCursorPos` writes physical screen pointer coordinates into stack `POINT`.
    unsafe { GetCursorPos(&mut pt) }
        .ok()
        .map(|()| AnchorRectPx::from_point_px(pt.x, pt.y))
}

fn first_monitor_id(ctx: &CommandContext<'_>) -> String {
    ctx.state
        .media_audio
        .monitors_brightness
        .first()
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "internal".into())
}

fn send_win_chord(vk: VIRTUAL_KEY) {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    };
    let seq = [
        key(VK_LWIN, false),
        key(vk, false),
        key(vk, true),
        key(VK_LWIN, true),
    ];
    // SAFETY: `seq` is a stack-owned `[INPUT; 4]` with exact element size `size_of::<INPUT>()`.
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}
