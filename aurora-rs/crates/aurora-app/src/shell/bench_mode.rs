//! Non-disruptive Pure Native GPU self-check (`--smoke-test`) and live Windows 11
//! performance benchmark modes (`--bench-mode` and `--bench-66-widgets`).
//!
//! Uses an isolated temp directory and NEVER hides `Shell_TrayWnd`, NEVER touches AppBar
//! reservations, and NEVER mutates `%LOCALAPPDATA%\ProjectAurora\data\`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use aurora_core::{HardwareOsdEvent, ShellRuntimePreferences};
use aurora_design::{InteractionState, ThemeSnapshot};
use aurora_render::{Painter, RectF, TextLayoutCache};
use aurora_ui::{
    render_omnisearch, render_osd_hud, A11yCommand, DockEdge, FlyoutKind, WindowEvent,
};
use aurora_widgets::ChipRenderContext;
use aurora_win32::{enumerate_monitors, DemandTracker};
use crossbeam_channel::unbounded;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG,
    MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT,
};

use crate::state::AppState;
use crate::workers::WorkerRuntime;

use super::host::WakeBusHwnd;
use super::surfaces::ShellSurfaces;

/// RAII temp directory removed automatically on drop so smoke/bench runs stay 100% spotless.
struct TempBenchDir(PathBuf);

impl TempBenchDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aurora_v9_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for TempBenchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Deterministic, non-disruptive Pure Native GPU startup/render/teardown self-test (`--smoke-test`).
/// Exercises the REAL `GpuContext`, `IconAtlas`, `TextLayoutCache`, `WidgetRegistry` (66 Dock +
/// 23 Desktop), `DesktopCanvas`, `ShellOverlayWindow` Dock + Dynamic Island + Desktop Canvas +
/// pooled Flyout + OmniSearch + Hardware OSD, then tears down cleanly and exits 0.
pub fn run_smoke_test() -> Result<()> {
    let temp = TempBenchDir::new("smoke");
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        bail!("Smoke test requires at least one display");
    }

    let prefs = ShellRuntimePreferences {
        hide_native_taskbar_while_active: false,
        reserve_dock_work_area: Some(false),
        widgets_enabled: true,
        ..Default::default()
    };

    let mut state = AppState::in_memory_default(prefs);
    let primary = &monitors[0];
    let scale = primary.descriptor.scale_factor().max(1.0) as f32;
    let vp_w = primary.descriptor.work_area.width as f32 / scale;
    let vp_h = primary.descriptor.work_area.height as f32 / scale;
    state
        .widgets
        .enable_all_66_dock_and_23_desktop_widgets(vp_w, vp_h);
    state.rebuild_dock_groups();

    if state.widgets.registry.dock_widget_count() < 66 {
        bail!(
            "Expected >= 66 Dock widgets, found {}",
            state.widgets.registry.dock_widget_count()
        );
    }
    if state.widgets.registry.desktop_widget_count() != 23 {
        bail!(
            "Expected 23 Desktop widgets, found {}",
            state.widgets.registry.desktop_widget_count()
        );
    }

    let (win_tx, _win_rx) = unbounded::<WindowEvent>();
    let (a11y_tx, _a11y_rx) = unbounded::<A11yCommand>();
    let mut surfaces = ShellSurfaces::create(
        std::slice::from_ref(primary),
        &mut state,
        false,
        Some(temp.0.clone()),
        true,
        win_tx,
        a11y_tx,
    )?;

    // Render Dock (with all 66 widget chips) + Dynamic Island + 23-widget Desktop Canvas
    let now = Instant::now();
    surfaces.render_all(std::slice::from_ref(primary), &mut state, now, 0, true);

    // Exercise live fullscreen suppression hide/restore + bench_mode bypass cleanly
    state
        .shell
        .fullscreen_monitors
        .insert(primary.descriptor.device_id.clone());
    let bench_skip = surfaces.sync_fullscreen_visibility(&state, true);
    if bench_skip.crown_hidden || bench_skip.any_dock_hidden {
        bail!("bench_mode must skip fullscreen visibility suppression");
    }
    let fs_hide = surfaces.sync_fullscreen_visibility(&state, false);
    if !fs_hide.crown_hidden || surfaces.crown.window.visible {
        bail!("Crown must hide immediately on fullscreen monitor");
    }
    if surfaces.docks.iter().any(|d| d.window.visible) {
        bail!("Dock must hide immediately on fullscreen monitor");
    }
    state.shell.fullscreen_monitors.clear();
    let fs_show = surfaces.sync_fullscreen_visibility(&state, false);
    if !fs_show.crown_shown || !surfaces.crown.window.visible {
        bail!("Crown must restore cleanly after exiting fullscreen");
    }
    if surfaces.docks.iter().any(|d| !d.window.visible) {
        bail!("Dock must restore cleanly after exiting fullscreen");
    }

    // Exercise pooled Flyout, OmniSearch, and Hardware OSD render paths
    let anchor = surfaces.default_dock_anchor_px(std::slice::from_ref(primary));
    surfaces.open_flyout_anchored(
        FlyoutKind::SystemTray,
        anchor,
        DockEdge::Bottom,
        std::slice::from_ref(primary),
        &mut state,
    );
    surfaces.open_or_toggle_omni(primary, &mut state, false);
    surfaces.trigger_osd(
        &HardwareOsdEvent {
            kind: "volume".into(),
            label: "Ses".into(),
            value_text: "64%".into(),
            percent: Some(64),
            active: true,
            duration_ms: 1200,
        },
        primary,
    );
    state.bump_all();
    surfaces.render_all(
        std::slice::from_ref(primary),
        &mut state,
        Instant::now(),
        0,
        true,
    );

    // Also validate OmniSearch and OSD direct render helpers cleanly
    if let Some(ref mut ow) = surfaces.omni_win {
        let vm = state.project_shell_view_model(&primary.descriptor.device_id);
        let _ = surfaces.omni.evaluate(&vm, 0);
        let theme = surfaces.theme.clone();
        let dpi = ow.dpi_scale;
        let dev_gen = surfaces.gpu.device_generation();
        let _ = ow.render_frame(
            &mut surfaces.gpu,
            &mut surfaces.glass_policy,
            99,
            |p, w, h| {
                render_omnisearch(
                    p,
                    aurora_render::RectF::new(0.0, 0.0, w, h),
                    dpi,
                    99,
                    99,
                    &mut surfaces.omni,
                    &theme,
                    &surfaces.omni_focus,
                    &mut surfaces.atlas,
                    dev_gen,
                    &mut surfaces.text_cache,
                )
            },
        );
    }
    if let Some(ref mut osdw) = surfaces.osd_win {
        let theme = surfaces.theme.clone();
        let dpi = osdw.dpi_scale;
        let _ = osdw.render_frame(
            &mut surfaces.gpu,
            &mut surfaces.glass_policy,
            99,
            |p, w, h| {
                render_osd_hud(
                    p,
                    aurora_render::RectF::new(0.0, 0.0, w, h),
                    dpi,
                    99,
                    99,
                    &surfaces.osd,
                    &theme,
                    &mut surfaces.text_cache,
                )
            },
        );
    }

    surfaces.close_flyout(&mut state);
    surfaces.open_or_toggle_omni(primary, &mut state, true);
    surfaces.mark_clean_shutdown();
    Ok(())
}

/// Safe, non-disruptive live Windows 11 benchmark mode (`--bench-mode` / `--bench-66-widgets`).
///
/// Initializes the REAL Pure Native GPU pipeline (`GpuContext`, `IconAtlas`, `TextLayoutCache`,
/// `ShellOverlayWindow` Dock + Dynamic Island + Desktop Widget Canvas + pooled `FlyoutSurface`,
/// live `DemandTracker`, `MediaSessionWatcher`, and `MetricsSampler`) WITHOUT hiding
/// `Shell_TrayWnd` or modifying AppBar, then settles into zero-idle-frame `MsgWaitForMultipleObjectsEx`
/// sleep so `aurora-xtask bench` measures authentic live Windows 11 WorkingSet RAM, Private Bytes,
/// idle CPU %, handle count, and launch-to-first-frame latency!
pub fn run_bench_mode(enable_66_widgets: bool, exit_after_secs: Option<u64>) -> Result<()> {
    let temp = TempBenchDir::new(if enable_66_widgets {
        "bench66"
    } else {
        "bench"
    });
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        bail!("Benchmark mode requires at least one display");
    }
    let primary = monitors[0].clone();
    let scale = primary.descriptor.scale_factor().max(1.0) as f32;
    let vp_w = (primary.descriptor.work_area.width as f32 / scale).max(640.0);
    let vp_h = (primary.descriptor.work_area.height as f32 / scale).max(480.0);

    let prefs = ShellRuntimePreferences {
        hide_native_taskbar_while_active: false,
        reserve_dock_work_area: Some(false),
        show_clock_seconds: false,
        widgets_enabled: enable_66_widgets,
        ..Default::default()
    };

    let mut state = AppState::in_memory_default(prefs);
    state.shell.monitors = vec![primary.descriptor.clone()];
    if enable_66_widgets {
        state
            .widgets
            .enable_all_66_dock_and_23_desktop_widgets(vp_w, vp_h);
    } else {
        // Standard shell: lean Dock + Dynamic Island + 1 clean desktop clock canvas in memory
        state.widgets.canvas.set_viewport(vp_w, vp_h);
    }
    state.rebuild_dock_groups();

    let wake_bus = WakeBusHwnd::create()?;
    let wake_hwnd = wake_bus.raw();
    let (win_tx, win_rx) = unbounded::<WindowEvent>();
    let (a11y_tx, _a11y_rx) = unbounded::<A11yCommand>();

    let mut surfaces = ShellSurfaces::create(
        std::slice::from_ref(&primary),
        &mut state,
        false,
        Some(temp.0.clone()),
        enable_66_widgets,
        win_tx,
        a11y_tx,
    )?;

    // Present Frame 1 IMMEDIATELY before starting workers for minimal launch-to-first-frame latency!
    let now = Instant::now();
    surfaces.render_all(
        std::slice::from_ref(&primary),
        &mut state,
        now,
        0,
        enable_66_widgets,
    );
    // Return temporary DXGI/D3D11 first-frame driver staging buffers promptly.
    surfaces.trim_gpu_driver_memory();

    // Start live demand-gated workers (`DemandTracker` + `MediaSessionWatcher` + `MetricsSampler`).
    let initial_demand = state.compute_active_demand(true);
    let demand_tracker = DemandTracker::with_initial(initial_demand);
    let mut workers = WorkerRuntime::start(
        wake_hwnd,
        demand_tracker,
        ("Istanbul".into(), 41.0082, 28.9784),
        true,
    );

    let started = Instant::now();
    let mut last_tick = Instant::now();
    let mut last_clock_min = chrono::Local::now().timestamp() / 60;

    loop {
        if let Some(secs) = exit_after_secs {
            if started.elapsed() >= Duration::from_secs(secs) {
                break;
            }
        }

        // SAFETY: Standard Win32 STA message pump.
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        while let Ok(wev) = win_rx.try_recv() {
            if let WindowEvent::DisplayPowerChanged { is_display_off, .. } = wev {
                workers.demand.set_display_awake(!is_display_off);
                if is_display_off {
                    surfaces.trim_gpu_driver_memory();
                }
            }
        }
        while let Ok(mev) = workers.media_rx.try_recv() {
            if crate::state::media_audio::media_meaningfully_changed(
                &state.media_audio.media,
                &mev.snapshot,
            ) {
                state
                    .media_audio
                    .apply_media_snapshot(mev.snapshot, Instant::now());
                state.bump_crown();
            }
        }
        while let Ok(reply) = workers.reply_rx.try_recv() {
            if let crate::workers::BgReply::Metrics(m) = reply {
                state.telemetry.record_metrics(m);
                if enable_66_widgets {
                    state.bump_dock();
                    state.bump_widgets();
                }
            }
        }

        let cur_min = chrono::Local::now().timestamp() / 60;
        if cur_min != last_clock_min {
            last_clock_min = cur_min;
            state.bump_dock();
            state.bump_widgets();
        }

        let tick_now = Instant::now();
        let tick_ms = started.elapsed().as_millis() as u64;
        let dt = last_tick.elapsed().as_secs_f32().clamp(0.001, 0.05);
        last_tick = tick_now;
        let _ = surfaces.step_springs(dt, &state, tick_now);
        surfaces.render_all(
            std::slice::from_ref(&primary),
            &mut state,
            tick_now,
            tick_ms,
            enable_66_widgets,
        );

        let wait_ms = surfaces
            .next_frame_wait_ms(Instant::now())
            .unwrap_or(5_000)
            .min(5_000);
        // SAFETY: Parks kernel-side at 0% idle CPU until a message or timer arrives.
        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }

    workers.shutdown();
    surfaces.mark_clean_shutdown();
    Ok(())
}

/// Paints all 66 active `aurora_widgets::DockWidget` chips cleanly across compact upper strip
/// rows during `--bench-66-widgets` so all 66 chips exercise GPU text shaping & rendering live.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_bench_66_widget_strip(
    painter: &Painter<'_>,
    viewport_dip: RectF,
    dpi_scale: f32,
    registry: &aurora_widgets::WidgetRegistry,
    ids: &[&str],
    data: &aurora_widgets::WidgetDataSnapshot,
    theme: &ThemeSnapshot,
    text_cache: &mut TextLayoutCache,
) {
    let mut x = 12.0_f32;
    let mut y = 6.0_f32;
    let chip_h = 26.0_f32;
    let max_x = (viewport_dip.w - 12.0).max(120.0);
    for id in ids {
        let Some(w) = registry.dock_widget(id) else {
            continue;
        };
        let cw = w.meta().min_width_dip.clamp(56.0, 96.0);
        if x + cw > max_x {
            x = 12.0;
            y += chip_h + 4.0;
            if y + chip_h > viewport_dip.h - 56.0 {
                y = 6.0;
            }
        }
        let ctx = ChipRenderContext {
            bounds: RectF::new(x, y, cw, chip_h),
            variant: w.meta().default_variant,
            compact: true,
            expanded: false,
            state: InteractionState::Default,
            glass_override: None,
            theme,
            dpi_scale,
            locale_tr: true,
        };
        w.paint_chip(painter, text_cache, &ctx, data);
        x += cw + 4.0;
    }
}
