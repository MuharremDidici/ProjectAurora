//! Media transport, CoreAudio master/mic/per-app mixer, DDC/CI & WMI brightness,
//! and Dynamic Island Quick Control Center toggle commands.

use std::time::Instant;

use aurora_ui::QuickControlKind;
use aurora_win32::{seek_media_position_secs, send_media_command, set_awake_keep_alive};

use crate::watchdog::spawn_settings_studio_process;
use crate::workers::BgCommand;

use super::CommandContext;

pub fn media_cmd(ctx: &mut CommandContext<'_>, cmd: &str) {
    send_media_command(cmd);
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
}

pub fn media_seek_ratio(ctx: &mut CommandContext<'_>, ratio: f32) {
    let dur = ctx.state.media_audio.media.duration_secs;
    if dur > 0 {
        let target = ((dur as f32) * ratio.clamp(0.0, 1.0)).round() as u32;
        seek_media_position_secs(target);
        ctx.state
            .media_audio
            .apply_media_seek(target, Instant::now());
        ctx.state.bump_all();
    }
}

pub fn set_master_volume(ctx: &mut CommandContext<'_>, pct: u8) {
    let clamped = pct.min(100);
    ctx.audio.set_master_volume(clamped);
    ctx.state.media_audio.audio.master_volume_percent = clamped;
    ctx.state.media_audio.audio.is_master_muted = false;
    ctx.osd(
        "volume",
        "Ses",
        format!("{clamped}%"),
        Some(clamped),
        true,
        1400,
    );
    ctx.state.bump_all();
}

pub fn toggle_master_mute(ctx: &mut CommandContext<'_>) {
    let muted = ctx.audio.toggle_master_mute();
    ctx.state.media_audio.audio.is_master_muted = muted;
    let pct = ctx.state.media_audio.audio.master_volume_percent;
    ctx.osd(
        if muted { "mute" } else { "volume" },
        if muted { "Sessiz" } else { "Ses" },
        if muted {
            "KAPALI".into()
        } else {
            format!("{pct}%")
        },
        Some(pct),
        !muted,
        1400,
    );
    ctx.state.bump_all();
}

pub fn set_mic_volume(ctx: &mut CommandContext<'_>, pct: u8) {
    let clamped = pct.min(100);
    let allow_hfp = ctx.state.media_audio.privacy.mic_active;
    if let Some((vol, muted)) = ctx.audio.set_mic_volume(clamped, allow_hfp) {
        ctx.state.media_audio.audio.mic_volume_percent = vol;
        ctx.state.media_audio.audio.is_mic_muted = muted;
    } else {
        ctx.state.media_audio.audio.mic_volume_percent = clamped;
    }
    ctx.osd(
        "mic",
        "Mikrofon",
        format!("{clamped}%"),
        Some(clamped),
        !ctx.state.media_audio.audio.is_mic_muted,
        1400,
    );
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
}

pub fn toggle_mic_mute(ctx: &mut CommandContext<'_>) {
    let allow_hfp = ctx.state.media_audio.privacy.mic_active;
    let muted = ctx
        .audio
        .toggle_mic_mute(allow_hfp)
        .unwrap_or(!ctx.state.media_audio.audio.is_mic_muted);
    ctx.state.media_audio.audio.is_mic_muted = muted;
    ctx.osd(
        "mic",
        "Mikrofon",
        if muted {
            "KAPALI".into()
        } else {
            "AÇIK".into()
        },
        None,
        !muted,
        1400,
    );
    ctx.state.bump_all();
}

pub fn select_audio_output(ctx: &mut CommandContext<'_>, device_id: &str) {
    if ctx.audio.set_default_output_device(device_id) {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
            include_sessions: true,
            allow_bt_hfp_mic: ctx.state.media_audio.privacy.mic_active,
        });
    }
}

pub fn select_audio_input(ctx: &mut CommandContext<'_>, device_id: &str) {
    if ctx.audio.set_default_input_device(device_id) {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
            include_sessions: true,
            allow_bt_hfp_mic: ctx.state.media_audio.privacy.mic_active,
        });
    }
}

pub fn set_app_audio_volume(ctx: &mut CommandContext<'_>, pid: u32, pct: u8) {
    let clamped = pct.min(100);
    ctx.audio.set_app_volume(pid, clamped);
    for sess in &mut ctx.state.media_audio.audio.app_sessions {
        if sess.process_id == pid {
            sess.volume_percent = clamped;
        }
    }
    ctx.state.rebuild_dock_groups();
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
}

pub fn toggle_app_audio_mute(ctx: &mut CommandContext<'_>, pid: u32) {
    let muted = ctx.audio.toggle_app_mute(pid).unwrap_or(false);
    for sess in &mut ctx.state.media_audio.audio.app_sessions {
        if sess.process_id == pid {
            sess.is_muted = muted;
        }
    }
    ctx.state.rebuild_dock_groups();
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
}

pub fn set_monitor_brightness(ctx: &mut CommandContext<'_>, monitor_id: &str, pct: u8) {
    let clamped = pct.min(100);
    ctx.state.media_audio.fallback_brightness_percent = clamped;
    let mut updated_any = false;
    for m in &mut ctx.state.media_audio.monitors_brightness {
        if m.id == monitor_id || monitor_id == "internal" || monitor_id.is_empty() {
            m.brightness_percent = clamped;
            updated_any = true;
        }
    }
    if !updated_any {
        if let Some(first) = ctx.state.media_audio.monitors_brightness.first_mut() {
            first.brightness_percent = clamped;
        }
    }
    let _ = ctx.bg_tx.try_send(BgCommand::SetMonitorBrightness {
        id: monitor_id.to_string(),
        pct: clamped,
    });
    ctx.osd(
        "brightness",
        "Parlaklık",
        format!("{clamped}%"),
        Some(clamped),
        true,
        1400,
    );
    ctx.state.bump_all();
}

pub fn toggle_quick_control(ctx: &mut CommandContext<'_>, kind: QuickControlKind) {
    match kind {
        QuickControlKind::Wifi => {
            ctx.state.media_audio.wifi_enabled = !ctx.state.media_audio.wifi_enabled;
            let _ = aurora_win32::launch_target("ms-settings:network-wifi");
        }
        QuickControlKind::Bluetooth => {
            ctx.state.media_audio.bluetooth_enabled = !ctx.state.media_audio.bluetooth_enabled;
            let _ = aurora_win32::launch_target("ms-settings:bluetooth");
        }
        QuickControlKind::FocusMode => {
            ctx.state.media_audio.focus_mode_enabled = !ctx.state.media_audio.focus_mode_enabled;
            ctx.save_user_prefs();
        }
        QuickControlKind::KeepAwake => {
            let next = if ctx.state.media_audio.keep_awake_active() {
                "off"
            } else {
                "indefinite"
            };
            apply_awake_mode(ctx, next);
        }
        QuickControlKind::NightLight => {
            ctx.state.media_audio.night_light_enabled = !ctx.state.media_audio.night_light_enabled;
            let _ = aurora_win32::launch_target("ms-settings:nightlight");
        }
        QuickControlKind::EcoMode => {
            ctx.state.shell.prefs.eco_mode_auto_on_low_battery =
                !ctx.state.shell.prefs.eco_mode_auto_on_low_battery;
            ctx.save_prefs();
        }
        QuickControlKind::NotificationsBridge => {
            ctx.state.shell.prefs.system_notification_bridge_enabled =
                !ctx.state.shell.prefs.system_notification_bridge_enabled;
            ctx.save_prefs();
            ctx.effects.needs_demand_sync = true;
        }
        QuickControlKind::SettingsStudio => {
            let _ = spawn_settings_studio_process(None);
        }
    }
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
}

pub fn apply_awake_mode(ctx: &mut CommandContext<'_>, mode: &str) {
    match mode {
        "indefinite" => {
            ctx.state.media_audio.awake_mode = "indefinite".into();
            ctx.state.media_audio.awake_until_ms = None;
            set_awake_keep_alive(true);
        }
        "30m" => {
            ctx.state.media_audio.awake_mode = "30m".into();
            ctx.state.media_audio.awake_until_ms = Some(ctx.now_ms + 30 * 60_000);
            set_awake_keep_alive(true);
        }
        "60m" | "1h" => {
            ctx.state.media_audio.awake_mode = "60m".into();
            ctx.state.media_audio.awake_until_ms = Some(ctx.now_ms + 60 * 60_000);
            set_awake_keep_alive(true);
        }
        _ => {
            ctx.state.media_audio.awake_mode = "off".into();
            ctx.state.media_audio.awake_until_ms = None;
            set_awake_keep_alive(false);
        }
    }
    ctx.state.bump_all();
}
