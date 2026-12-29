//! Event-driven Win32 hook & callback drains (`CoreAudio`, `MediaSessionWatcher`, `PrivacyWatcher`,
//! `LowLevelKeyboardHook`, `ShellEventHooks`) plus the shared-GPU transient overlay driver.

use std::time::{Duration, Instant};

use aurora_core::{HardwareOsdEvent, PhysicalRect};
use aurora_ui::UiAction;
use aurora_win32::{
    compute_next_volume_step, compute_snap_zones, is_point_inside_window_or_owned,
    is_tray_probe_active, is_window_owned_by, try_suppress_win11_shell_overlay, AudioNotifyEvent,
    LowLevelKeyEvent, ShellHookEvent,
};
use crossbeam_channel::Receiver;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
};

use crate::commands::window_cmds::snap_window_to_rect;
use crate::state::media_audio::{media_meaningfully_changed, media_track_artwork_key};
use crate::workers::BgCommand;

use super::event_loop::LoopContext;
use super::topology::monitor_at_point;
pub use super::transient_overlay::drive_transient_overlay;
use super::widgets_input::{
    clear_widgets_text_focus_and_commit, is_point_inside_focused_desktop_widget,
};

pub struct SnapState {
    pub mon_bounds: PhysicalRect,
    pub mon_scale: f32,
    pub work_area: PhysicalRect,
}

impl SnapState {
    pub fn from_monitors(monitors: &[aurora_win32::LiveMonitorHandle]) -> Self {
        monitors
            .first()
            .map(|m| Self {
                mon_bounds: m.descriptor.bounds,
                mon_scale: m.descriptor.scale_factor() as f32,
                work_area: m.descriptor.work_area,
            })
            .unwrap_or_else(|| {
                let b = PhysicalRect::new(0, 0, 1920, 1080);
                Self {
                    mon_bounds: b,
                    mon_scale: 1.0,
                    work_area: b,
                }
            })
    }
}

fn emit_hook_osd(
    ctx: &mut LoopContext<'_>,
    kind: &str,
    label: &str,
    val: String,
    percent: Option<u8>,
    active: bool,
    duration_ms: u32,
) {
    let ev = HardwareOsdEvent {
        kind: kind.into(),
        label: label.into(),
        value_text: val,
        percent,
        active,
        duration_ms,
    };
    ctx.state
        .media_audio
        .set_osd(ctx.state.shell.prefs.hardware_osd_enabled, ev);
    if let (Some(e), Some(m)) = (
        ctx.state.media_audio.active_osd.take(),
        ctx.monitors.first(),
    ) {
        ctx.surfaces.trigger_osd(&e, m);
    }
}

/// Drains CoreAudio callbacks, event-driven `MediaSessionWatcher`, and `PrivacyWatcher`.
pub fn drain_audio_media_privacy(
    ctx: &mut LoopContext<'_>,
    audio_ev_rx: &Receiver<AudioNotifyEvent>,
    pending_audio_device_sync_at: &mut Option<Instant>,
) {
    while let Ok(ev) = audio_ev_rx.try_recv() {
        match ev {
            AudioNotifyEvent::VolumeChanged { percent, muted } => {
                let changed = ctx.state.media_audio.audio.master_volume_percent != percent
                    || ctx.state.media_audio.audio.is_master_muted != muted;
                ctx.state.media_audio.audio.master_volume_percent = percent;
                ctx.state.media_audio.audio.is_master_muted = muted;
                if changed {
                    let (k, lbl, val) = if muted {
                        ("mute", "Sessiz", "KAPALI".into())
                    } else {
                        ("volume", "Ses", format!("{percent}%"))
                    };
                    emit_hook_osd(ctx, k, lbl, val, Some(percent), !muted, 1400);
                    ctx.state.bump_all();
                }
            }
            AudioNotifyEvent::MicChanged {
                percent,
                muted,
                external,
            } => {
                let mute_changed = ctx.state.media_audio.audio.is_mic_muted != muted;
                let a = &mut ctx.state.media_audio.audio;
                (a.is_mic_muted, a.mic_volume_percent) = (muted, percent);
                (a.mic_supported, a.mic_bt_hfp_guarded) = (true, false);
                if external && mute_changed {
                    let val = if muted { "KAPALI" } else { "AÇIK" }.into();
                    emit_hook_osd(ctx, "mic", "Mikrofon", val, None, !muted, 1400);
                }
                ctx.state.bump_all();
            }
            AudioNotifyEvent::DevicesChanged => {
                *pending_audio_device_sync_at = Some(Instant::now() + Duration::from_millis(250));
            }
        }
    }

    while let Ok(mev) = ctx.workers.media_rx.try_recv() {
        let ma = &mut ctx.state.media_audio;
        let next_key = media_track_artwork_key(&mev.snapshot);
        let key_changed = next_key != ma.media_artwork_track_key;
        let thumb = mev
            .snapshot
            .thumbnail_bytes
            .as_deref()
            .filter(|b| !b.is_empty());
        let art_arrived = !ma.media_artwork_loaded && thumb.is_some();
        if media_meaningfully_changed(&ma.media, &mev.snapshot) || art_arrived {
            if key_changed || art_arrived {
                ma.media_artwork_track_key = next_key.clone();
                if key_changed || thumb.is_none() {
                    ma.media_artwork_loaded = false;
                }
                if let Some(b) = thumb {
                    let _ = ctx.workers.bg_tx.try_send(BgCommand::DecodeMediaArtwork {
                        track_key: next_key,
                        bytes: b.to_vec(),
                    });
                }
            }
            ma.apply_media_snapshot(mev.snapshot, Instant::now());
            ctx.state.bump_all();
        }
    }

    while let Ok(priv_snap) = ctx.workers.privacy_rx.try_recv() {
        if ctx.state.media_audio.privacy != priv_snap {
            let mic_changed = ctx.state.media_audio.privacy.mic_active != priv_snap.mic_active;
            ctx.state.media_audio.privacy = priv_snap;
            if mic_changed {
                ctx.audio
                    .rebind_audio_callbacks(ctx.state.media_audio.privacy.mic_active);
            }
            ctx.state.bump_all();
        }
    }
}

/// Drains `WH_KEYBOARD_LL` hardware volume/lock/Win-tap events.
pub fn drain_low_level_keys(
    ctx: &mut LoopContext<'_>,
    key_rx: &Receiver<LowLevelKeyEvent>,
    ui_actions: &mut Vec<UiAction>,
) {
    while let Ok(kev) = key_rx.try_recv() {
        match kev {
            LowLevelKeyEvent::VolumeKey(0xAD) => ui_actions.push(UiAction::ToggleMasterMute),
            LowLevelKeyEvent::VolumeKey(vk) => {
                let vol = ctx.state.media_audio.audio.master_volume_percent;
                ui_actions.push(UiAction::SetMasterVolume(compute_next_volume_step(
                    vol,
                    vk == 0xAF,
                )));
            }
            LowLevelKeyEvent::ToggleIndicatorKey { vk, next_on } => {
                let (k, l) = if vk == 0x14 {
                    ("capslock", "Caps Lock")
                } else {
                    ("numlock", "Num Lock")
                };
                emit_hook_osd(
                    ctx,
                    k,
                    l,
                    if next_on { "AÇIK" } else { "KAPALI" }.into(),
                    None,
                    next_on,
                    1300,
                );
            }
            LowLevelKeyEvent::SingleWinKeyTapped | LowLevelKeyEvent::OmniHotkeyTapped => {
                ui_actions.push(UiAction::ToggleStartLauncher);
            }
        }
    }
}

/// Drains WinEvent + dynamic mouse hooks (taskbar lockdown, Shift+Drag Snap, Left-Alt drag, click-outside).
#[allow(clippy::too_many_arguments)]
pub fn drain_shell_hooks(
    ctx: &mut LoopContext<'_>,
    hook_rx: &Receiver<ShellHookEvent>,
    peek_tray_until_ms: u64,
    now_ms: u64,
    tray_guard_active: bool,
    snap: &mut SnapState,
    catalog_changed: &mut bool,
    needs_demand_sync: &mut bool,
) {
    while let Ok(hev) = hook_rx.try_recv() {
        match hev {
            ShellHookEvent::ObjectShown { hwnd } => {
                let peek_active = peek_tray_until_ms > now_ms;
                if !is_tray_probe_active() {
                    if ctx.state.shell.effective_native_taskbar_hidden() && !peek_active {
                        ctx.appbar.enforce_native_taskbar_suppressed(Some(HWND(
                            hwnd as *mut std::ffi::c_void,
                        )));
                    }
                    let mon_rects: Vec<PhysicalRect> =
                        ctx.monitors.iter().map(|m| m.descriptor.bounds).collect();
                    let suppress_sys_notif = ctx.state.shell.prefs.effective_notification_mode()
                        == "aurora-mirror"
                        && ctx.state.shell.prefs.system_notification_bridge_enabled;
                    let _ = try_suppress_win11_shell_overlay(
                        HWND(hwnd as *mut std::ffi::c_void),
                        &mon_rects,
                        ctx.state.shell.prefs.hardware_osd_enabled,
                        suppress_sys_notif,
                    );
                }
            }
            ShellHookEvent::WindowCatalogChanged { foreground_hwnd } => {
                *catalog_changed = true;
                let own = ctx.surfaces.collect_own_hwnds();
                let is_own = own.contains(&foreground_hwnd)
                    || is_window_owned_by(foreground_hwnd, ctx.surfaces.crown.window.hwnd);
                if !is_own
                    && foreground_hwnd != 0
                    && ctx
                        .state
                        .notifications
                        .clear_active_hwnd_holds(&ctx.state.shell.dock_groups, foreground_hwnd)
                {
                    ctx.state.bump_dock();
                }
                if !is_own && foreground_hwnd != 0 && !tray_guard_active {
                    ctx.state.shell.last_external_hwnd = foreground_hwnd;
                    ctx.surfaces.close_flyout(ctx.state);
                    if ctx.surfaces.crown.state.user_expanded
                        && !ctx.state.shell.prefs.crown_pinned
                        && ctx.surfaces.crown.state.on_outside_click()
                    {
                        ctx.state.crown_expanded = false;
                        ctx.state.bump_crown();
                        *needs_demand_sync = true;
                    }
                    if ctx.surfaces.omni.open
                        || ctx.surfaces.omni_win.as_ref().is_some_and(|w| w.visible)
                    {
                        ctx.surfaces.close_omni(ctx.state);
                    }
                    if ctx.state.widgets.canvas.has_text_focus() {
                        let _ = clear_widgets_text_focus_and_commit(
                            ctx.surfaces,
                            ctx.state,
                            &ctx.stores,
                            ctx.audio,
                        );
                    }
                    if let Some(prev) = ctx.dwm_preview.as_mut() {
                        prev.hide();
                    }
                }
            }
            ShellHookEvent::ShiftDragMoved { hwnd, px, py } => {
                if ctx.state.shell.prefs.snap_zones_enabled {
                    ctx.state.shell.snap_overlay_active = true;
                    ctx.state.shell.active_snap_hwnd = hwnd;
                    if let Some(mon) =
                        monitor_at_point(ctx.monitors, px, py).or_else(|| ctx.monitors.first())
                    {
                        snap.mon_bounds = mon.descriptor.bounds;
                        snap.mon_scale = mon.descriptor.scale_factor() as f32;
                        snap.work_area = mon.descriptor.work_area;
                        let zones = compute_snap_zones(
                            snap.work_area,
                            ctx.state.shell.prefs.effective_snap_preset(),
                            10,
                        );
                        ctx.state.shell.snap_hover_idx = zones.iter().position(|(_, z)| {
                            px >= z.x && px <= z.right() && py >= z.y && py <= z.bottom()
                        });
                    }
                }
            }
            ShellHookEvent::ShiftDragDropped { hwnd, px, py } => {
                if ctx.state.shell.snap_overlay_active {
                    let wa = monitor_at_point(ctx.monitors, px, py)
                        .map(|m| m.descriptor.work_area)
                        .unwrap_or(snap.work_area);
                    let zones =
                        compute_snap_zones(wa, ctx.state.shell.prefs.effective_snap_preset(), 10);
                    if let Some((_, z)) = zones.iter().find(|(_, z)| {
                        px >= z.x && px <= z.right() && py >= z.y && py <= z.bottom()
                    }) {
                        snap_window_to_rect(hwnd, *z);
                        *catalog_changed = true;
                    }
                    ctx.state.shell.snap_overlay_active = false;
                    ctx.state.shell.snap_hover_idx = None;
                    ctx.state.shell.active_snap_hwnd = 0;
                }
            }
            ShellHookEvent::MoveSizeEnded { .. } => {
                ctx.state.shell.snap_overlay_active = false;
                ctx.state.shell.snap_hover_idx = None;
                ctx.state.shell.active_snap_hwnd = 0;
                *catalog_changed = true;
            }
            ShellHookEvent::AltDragMove { hwnd, x, y, w, h } => {
                if hwnd != 0 {
                    // SAFETY: Non-blocking cross-process reposition for Left-Alt drag (excludes AltGr).
                    unsafe {
                        let _ = SetWindowPos(
                            HWND(hwnd as *mut std::ffi::c_void),
                            None,
                            x,
                            y,
                            w.max(240),
                            h.max(160),
                            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                        );
                    }
                }
            }
            ShellHookEvent::ExternalMouseClick { px, py } => {
                if !tray_guard_active {
                    let inside_flyout = ctx.surfaces.flyout_win.as_ref().is_some_and(|w| {
                        w.visible
                            && (w.screen_rect_px().contains(px, py)
                                || is_point_inside_window_or_owned(px, py, w.hwnd))
                    });
                    let inside_dock = ctx.surfaces.docks.iter().any(|d| {
                        d.window.visible
                            && (d.window.screen_rect_px().contains(px, py)
                                || is_point_inside_window_or_owned(px, py, d.window.hwnd))
                    });
                    let is_window_hub = matches!(
                        ctx.surfaces.flyout.kind,
                        aurora_ui::FlyoutKind::WindowHub { .. }
                    );
                    if should_close_flyout_on_external_click(
                        ctx.surfaces.flyout.is_open(),
                        inside_flyout,
                        inside_dock,
                        is_window_hub,
                    ) && ctx.surfaces.flyout.on_outside_click()
                    {
                        if let Some(prev) = ctx.dwm_preview.as_mut() {
                            prev.hide();
                        }
                        ctx.surfaces.close_flyout(ctx.state);
                    }
                    let inside_crown =
                        is_point_in_overlay_opaque(&ctx.surfaces.crown.window, px, py);
                    if ctx.surfaces.crown.state.user_expanded
                        && !ctx.state.shell.prefs.crown_pinned
                        && !inside_crown
                        && ctx.surfaces.crown.state.on_outside_click()
                    {
                        ctx.state.crown_expanded = false;
                        ctx.state.bump_crown();
                        *needs_demand_sync = true;
                    }
                    let inside_omni = ctx
                        .surfaces
                        .omni_win
                        .as_ref()
                        .is_some_and(|w| is_point_in_overlay_opaque(w, px, py));
                    let omni_visible = ctx.surfaces.omni_win.as_ref().is_some_and(|w| w.visible);
                    if (ctx.surfaces.omni.open || omni_visible) && !inside_omni {
                        ctx.surfaces.close_omni(ctx.state);
                    }
                    if ctx.state.widgets.canvas.has_text_focus()
                        && !is_point_inside_focused_desktop_widget(ctx.surfaces, ctx.state, px, py)
                    {
                        let _ = clear_widgets_text_focus_and_commit(
                            ctx.surfaces,
                            ctx.state,
                            &ctx.stores,
                            ctx.audio,
                        );
                    }
                }
            }
            ShellHookEvent::MoveSizeStarted { .. } => {}
        }
    }
}

/// Returns `true` when an outside-click hook event should synchronously dismiss the active
/// flyout. Keeps `WindowHub` intact when clicking on the Dock so Dock app-icon Click #1 never
/// races with synchronous `ShowWindow(SW_HIDE)` before the Dock receives `LeftDown`/`LeftUp`.
#[inline]
pub(crate) fn should_close_flyout_on_external_click(
    flyout_open: bool,
    inside_flyout: bool,
    inside_dock: bool,
    is_window_hub: bool,
) -> bool {
    flyout_open && !inside_flyout && !(inside_dock && is_window_hub)
}

/// Returns `true` only when physical screen point `(px, py)` lands inside the overlay's
/// visible opaque panel (so clicking transparent margins around an expanded Island still
/// dismisses it immediately on click #1 without swallowing the user's click).
fn is_point_in_overlay_opaque(win: &aurora_ui::ShellOverlayWindow, px: i32, py: i32) -> bool {
    if !is_point_inside_window_or_owned(px, py, win.hwnd) {
        return false;
    }
    let sr = win.screen_rect_px();
    let s = win.dpi_scale.max(1.0);
    let x_dip = (px - sr.x) as f32 / s;
    let y_dip = (py - sr.y) as f32 / s;
    let frame = win.current_frame();
    if frame.opaque_shells().is_empty() {
        return true;
    }
    frame
        .opaque_shells()
        .iter()
        .any(|r| r.contains(x_dip, y_dip))
        || frame.hit_test(x_dip, y_dip).is_some()
}

#[cfg(test)]
mod tests {
    use super::should_close_flyout_on_external_click;

    #[test]
    fn external_click_preserves_window_hub_during_dock_click_but_dismisses_outside() {
        // Clicking a Dock icon while Hover Preview (WindowHub) is open must NOT close flyout_win
        // synchronously inside ExternalMouseClick before Dock LeftDown/LeftUp runs.
        assert!(!should_close_flyout_on_external_click(
            true, false, true, true
        ));
        // Clicking outside both WindowHub and Dock dismisses WindowHub on click #1.
        assert!(should_close_flyout_on_external_click(
            true, false, false, true
        ));
        // Clicking inside WindowHub itself never dismisses it.
        assert!(!should_close_flyout_on_external_click(
            true, true, false, true
        ));
        // Non-WindowHub flyouts dismiss when clicked outside (including on Dock).
        assert!(should_close_flyout_on_external_click(
            true, false, true, false
        ));
        assert!(!should_close_flyout_on_external_click(
            false, false, false, false
        ));
    }
}
