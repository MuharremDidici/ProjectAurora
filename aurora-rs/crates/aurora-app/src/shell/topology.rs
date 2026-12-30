//! Display topology change detection, 1500 ms dock-recreation debounce, monitor selection,
//! and tight Pure Native DXGI swapchain bounds math for Dock, Crown, Desktop Canvas, OmniSearch, and OSD.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use aurora_core::{DesktopWidgetInstance, MonitorDescriptor, PhysicalRect};
use aurora_widgets::estimate_card_size_dip;
use aurora_win32::LiveMonitorHandle;

/// Debounce duration absorbing transient monitor drops during display wake (`1500 ms`).
pub const DOCK_RECREATE_DEBOUNCE: Duration = Duration::from_millis(1500);
/// Post-wake settle window preventing premature taskbar lockdown loops (`2500 ms`).
pub const DISPLAY_WAKE_SETTLE: Duration = Duration::from_millis(2500);
/// Work-area transition grace window preventing zoomed-window fullscreen false positives (`1500 ms`).
pub const WORK_AREA_GRACE: Duration = Duration::from_millis(1500);

/// Tracks `shell_settings.json` and `widgets_layout.json` modification timestamps as a
/// zero-overhead safety fallback behind Win32 `"AuroraV9SettingsReload"` live broadcasts.
#[derive(Debug, Clone, Default)]
pub struct ConfigMtimeTracker {
    prefs_mtime: Option<SystemTime>,
    widgets_mtime: Option<SystemTime>,
}

impl ConfigMtimeTracker {
    pub fn snapshot(prefs_path: &Path, widgets_path: &Path) -> Self {
        Self {
            prefs_mtime: file_mtime(prefs_path),
            widgets_mtime: file_mtime(widgets_path),
        }
    }

    /// Returns `true` and advances stored timestamps if either file changed on disk.
    pub fn check_changed(&mut self, prefs_path: &Path, widgets_path: &Path) -> bool {
        let next_p = file_mtime(prefs_path);
        let next_w = file_mtime(widgets_path);
        let changed = next_p != self.prefs_mtime || next_w != self.widgets_mtime;
        if changed {
            self.prefs_mtime = next_p;
            self.widgets_mtime = next_w;
        }
        changed
    }

    /// Synchronizes stored timestamps after in-process saves so we never self-reload redundantly.
    pub fn mark_synced(&mut self, prefs_path: &Path, widgets_path: &Path) {
        self.prefs_mtime = file_mtime(prefs_path);
        self.widgets_mtime = file_mtime(widgets_path);
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// Compares display topology strictly by `(device_id, bounds, scale_factor)` — intentionally
/// ignoring `work_area` diffs so AppBar `SPI_SETWORKAREA` updates never re-trigger repair loops.
pub fn display_topology_changed(prev: &[MonitorDescriptor], next: &[MonitorDescriptor]) -> bool {
    prev.len() != next.len()
        || prev.iter().zip(next.iter()).any(|(a, b)| {
            !a.device_id.eq_ignore_ascii_case(&b.device_id)
                || a.bounds != b.bounds
                || (a.scale_factor() - b.scale_factor()).abs() >= 0.01
        })
}

/// Debounces dock surface recreation across transient monitor count drops during wake.
/// Returns `true` only once `docks_len != monitors_len` persists for `debounce`.
pub fn update_dock_recreate_deadline(
    deadline: &mut Option<Instant>,
    docks_len: usize,
    monitors_len: usize,
    now: Instant,
    debounce: Duration,
) -> bool {
    if monitors_len == 0 || docks_len == monitors_len {
        *deadline = None;
        return false;
    }
    let due = *deadline.get_or_insert(now + debounce);
    if now >= due {
        *deadline = None;
        true
    } else {
        false
    }
}

/// Selects the target monitor for the Desktop Widgets Canvas (falling back to primary).
pub fn select_widgets_monitor<'a>(
    monitors: &'a [LiveMonitorHandle],
    widgets_monitor_id: &str,
) -> Option<&'a LiveMonitorHandle> {
    let target = widgets_monitor_id.trim();
    if !target.is_empty() {
        if let Some(found) = monitors
            .iter()
            .find(|m| m.descriptor.device_id.eq_ignore_ascii_case(target))
        {
            return Some(found);
        }
    }
    monitors.first()
}

/// Finds the monitor containing physical screen point `(px, py)`.
pub fn monitor_at_point(
    monitors: &[LiveMonitorHandle],
    px: i32,
    py: i32,
) -> Option<&LiveMonitorHandle> {
    monitors.iter().find(|m| {
        let b = m.descriptor.bounds;
        px >= b.x && px < b.right() && py >= b.y && py < b.bottom()
    })
}

/// Computes tight physical DXGI swapchain bounds for a monitor's Pure Native Dock strip.
/// Uses tight strip thickness (`~96 DIP` instead of legacy `660 DIP` WebView2), slashing VRAM 7x!
///
/// Always anchors strictly to the physical monitor edge (`mon.descriptor.bounds`), NEVER to
/// `work_area` — otherwise the Dock would float ABOVE Aurora's own reserved AppBar strip and
/// overlap maximized applications (WhatsApp, browsers, editors).
pub fn compute_dock_bounds_tight(
    mon: &LiveMonitorHandle,
    edge: &str,
    _native_tb_hidden: bool,
    dock_scale_percent: i32,
    expanded_widget_strip: bool,
) -> PhysicalRect {
    let b = mon.descriptor.bounds;
    let scale = mon.descriptor.scale_factor().max(1.0);
    let user_mul = (dock_scale_percent.clamp(75, 135) as f64) / 100.0;
    let base_dip = if expanded_widget_strip { 142.0 } else { 96.0 };
    let thick_px = ((base_dip * user_mul * scale).round() as i32).clamp(56, 280);

    match edge {
        "Left" => PhysicalRect::new(b.x, b.y, thick_px.min(b.width / 2), b.height.max(320)),
        "Right" => {
            let w = thick_px.min(b.width / 2);
            PhysicalRect::new(b.right() - w, b.y, w, b.height.max(320))
        }
        _ => {
            let h = thick_px.min(b.height / 2);
            PhysicalRect::new(b.x, b.bottom() - h, b.width.max(320), h)
        }
    }
}

/// Computes tight physical DXGI swapchain bounds for the Dynamic Island / Aurora Crown.
/// Stays compact (`448 x 78 DIP`) while collapsed and dynamically expands ONLY when opened.
pub fn compute_crown_bounds_tight(
    mon: &LiveMonitorHandle,
    expanded: bool,
    maximized: bool,
) -> PhysicalRect {
    let b = mon.descriptor.bounds;
    let scale = mon.descriptor.scale_factor().max(1.0);
    let (w_dip, h_dip) = if maximized {
        (716.0, 520.0)
    } else if expanded {
        (652.0, 452.0)
    } else {
        (456.0, 80.0)
    };
    let w = ((w_dip * scale).round() as i32).min(b.width - 12).max(240);
    let h = ((h_dip * scale).round() as i32).min(b.height - 12).max(48);
    let x = b.x + (b.width - w) / 2;
    PhysicalRect::new(x, b.y, w, h)
}

/// Computes tight physical bounds for the `HWND_BOTTOM` Desktop Widgets Canvas.
/// When not in Edit Mode, shrinks tightly around the active widget bounding box to minimize VRAM.
pub fn compute_desktop_canvas_bounds(
    mon: &LiveMonitorHandle,
    widgets: &[DesktopWidgetInstance],
    edit_mode: bool,
) -> (PhysicalRect, f32, f32) {
    let wa = mon.descriptor.work_area;
    let scale = mon.descriptor.scale_factor().max(1.0) as f32;
    let wa_w_dip = (wa.width as f32 / scale).max(640.0);
    let wa_h_dip = (wa.height as f32 / scale).max(480.0);

    if edit_mode || widgets.is_empty() {
        return (wa, 0.0, 0.0);
    }

    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = 0.0_f32;
    let mut max_y = 0.0_f32;
    for w in widgets {
        let (cw, ch) = estimate_card_size_dip(w);
        let raw_x = if w.x < 0 {
            wa_w_dip + w.x as f32
        } else {
            w.x as f32
        };
        let x0 = raw_x.clamp(12.0, (wa_w_dip - cw - 12.0).max(12.0));
        let y0 = (w.y as f32).clamp(12.0, (wa_h_dip - ch - 12.0).max(12.0));
        min_x = min_x.min((x0 - 16.0).max(0.0));
        min_y = min_y.min((y0 - 16.0).max(0.0));
        max_x = max_x.max((x0 + cw + 16.0).min(wa_w_dip));
        max_y = max_y.max((y0 + ch + 16.0).min(wa_h_dip));
    }
    if min_x >= max_x || min_y >= max_y {
        return (wa, 0.0, 0.0);
    }

    let px_x = wa.x + (min_x * scale).floor() as i32;
    let px_y = wa.y + (min_y * scale).floor() as i32;
    let px_w = (((max_x - min_x) * scale).ceil() as i32).clamp(64, wa.width.max(64));
    let px_h = (((max_y - min_y) * scale).ceil() as i32).clamp(64, wa.height.max(64));
    (PhysicalRect::new(px_x, px_y, px_w, px_h), min_x, min_y)
}

/// Centered bounds for the on-demand Pure Native OmniSearch modal (`640 x 560 DIP`).
pub fn compute_omni_bounds(mon: &LiveMonitorHandle) -> PhysicalRect {
    let wa = mon.descriptor.work_area;
    let scale = mon.descriptor.scale_factor().max(1.0);
    let w = ((640.0 * scale).round() as i32).min(wa.width - 24).max(320);
    let h = ((560.0 * scale).round() as i32)
        .min(wa.height - 24)
        .max(300);
    let x = wa.x + (wa.width - w) / 2;
    let y = wa.y + ((wa.height - h) / 3).max(24);
    PhysicalRect::new(x, y, w, h)
}

/// Bottom-center tight bounds for the on-demand Hardware OSD HUD (`296 x 76 DIP`).
pub fn compute_osd_bounds(mon: &LiveMonitorHandle) -> PhysicalRect {
    let wa = mon.descriptor.work_area;
    let scale = mon.descriptor.scale_factor().max(1.0);
    let w = ((296.0 * scale).round() as i32).min(wa.width - 16).max(180);
    let h = ((76.0 * scale).round() as i32).min(wa.height - 16).max(52);
    let x = wa.x + (wa.width - w) / 2;
    let y = wa.bottom() - h - ((72.0 * scale).round() as i32);
    PhysicalRect::new(x, y.max(wa.y + 8), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_mon(id: &str, w: i32, h: i32, dpi: u32) -> LiveMonitorHandle {
        LiveMonitorHandle {
            hmonitor: windows::Win32::Graphics::Gdi::HMONITOR::default(),
            descriptor: MonitorDescriptor {
                device_id: id.into(),
                friendly_name: "Primary".into(),
                is_primary: true,
                effective_dpi: dpi,
                bounds: PhysicalRect::new(0, 0, w, h),
                work_area: PhysicalRect::new(0, 0, w, h - 48),
            },
        }
    }

    #[test]
    fn display_topology_changed_ignores_work_area_only_diffs() {
        let m1 = mk_mon(r"\\.\DISPLAY3", 2560, 1440, 96).descriptor;
        let m1_reserved = MonitorDescriptor {
            work_area: PhysicalRect::new(0, 0, 2560, 1384),
            ..m1.clone()
        };
        assert!(!display_topology_changed(
            std::slice::from_ref(&m1),
            &[m1_reserved]
        ));

        let m1_dpi = MonitorDescriptor {
            effective_dpi: 120,
            ..m1.clone()
        };
        assert!(display_topology_changed(
            std::slice::from_ref(&m1),
            &[m1_dpi]
        ));

        let m1_resized = MonitorDescriptor {
            bounds: PhysicalRect::new(0, 0, 1920, 1080),
            ..m1.clone()
        };
        assert!(display_topology_changed(
            std::slice::from_ref(&m1),
            &[m1_resized]
        ));

        let m1_renamed = MonitorDescriptor {
            device_id: r"\\.\DISPLAY1".into(),
            ..m1.clone()
        };
        assert!(display_topology_changed(&[m1], &[m1_renamed]));
    }

    #[test]
    fn dock_recreate_debounce_absorbs_transient_drop_and_fires_when_sustained() {
        let t0 = Instant::now();
        let mut deadline = None;

        assert!(!update_dock_recreate_deadline(
            &mut deadline,
            3,
            3,
            t0,
            DOCK_RECREATE_DEBOUNCE
        ));
        assert!(deadline.is_none());

        // Transient 3 -> 1 monitor drop during display wake
        assert!(!update_dock_recreate_deadline(
            &mut deadline,
            3,
            1,
            t0,
            DOCK_RECREATE_DEBOUNCE
        ));
        assert_eq!(deadline, Some(t0 + DOCK_RECREATE_DEBOUNCE));

        // Monitor returns within debounce -> cancels cleanly
        assert!(!update_dock_recreate_deadline(
            &mut deadline,
            3,
            3,
            t0 + Duration::from_millis(900),
            DOCK_RECREATE_DEBOUNCE
        ));
        assert!(deadline.is_none());

        // Sustained 3 -> 2 change fires at 1500 ms
        assert!(!update_dock_recreate_deadline(
            &mut deadline,
            3,
            2,
            t0,
            DOCK_RECREATE_DEBOUNCE
        ));
        assert!(!update_dock_recreate_deadline(
            &mut deadline,
            3,
            2,
            t0 + Duration::from_millis(1499),
            DOCK_RECREATE_DEBOUNCE
        ));
        assert!(update_dock_recreate_deadline(
            &mut deadline,
            3,
            2,
            t0 + Duration::from_millis(1500),
            DOCK_RECREATE_DEBOUNCE
        ));
        assert!(deadline.is_none());
    }

    #[test]
    fn tight_swapchain_bounds_minimize_vram_while_expanding_crown_on_demand() {
        let mon = mk_mon(r"\\.\DISPLAY1", 2560, 1440, 144); // 150% DPI
        let dock_r = compute_dock_bounds_tight(&mon, "Bottom", true, 100, false);
        assert_eq!(dock_r.width, 2560);
        assert_eq!(dock_r.bottom(), mon.descriptor.bounds.bottom());
        assert!(
            dock_r.height <= 160,
            "dock height must stay tight, got {}",
            dock_r.height
        );

        // Even when work_area is inset (or native_tb_hidden=false), Bottom/Left/Right Docks
        // MUST anchor to physical monitor `bounds` (NEVER float above `work_area`).
        let dock_b_false = compute_dock_bounds_tight(&mon, "Bottom", false, 100, false);
        assert_eq!(dock_b_false.bottom(), mon.descriptor.bounds.bottom());
        let dock_left = compute_dock_bounds_tight(&mon, "Left", true, 100, false);
        assert_eq!(dock_left.x, mon.descriptor.bounds.x);
        assert_eq!(dock_left.bottom(), mon.descriptor.bounds.bottom());
        let dock_right = compute_dock_bounds_tight(&mon, "Right", true, 100, false);
        assert_eq!(dock_right.right(), mon.descriptor.bounds.right());
        assert_eq!(dock_right.bottom(), mon.descriptor.bounds.bottom());

        let crown_idle = compute_crown_bounds_tight(&mon, false, false);
        let crown_open = compute_crown_bounds_tight(&mon, true, false);
        assert_eq!(crown_idle.y, mon.descriptor.bounds.y);
        assert!(crown_idle.height < 140);
        assert!(crown_open.height > crown_idle.height * 4);
        assert!(crown_open.width > crown_idle.width);

        // Item #3: stealth-horizon collapsed Crown sits flush at top edge (y = bounds.y) and
        // strictly encloses the 188x14 DIP top-edge hover target across 100%, 125%, and 150% DPI.
        for dpi in [96u32, 120, 144] {
            let m = mk_mon(r"\\.\DISPLAY1", 1920, 1080, dpi);
            let scale = m.descriptor.scale_factor();
            let cb = compute_crown_bounds_tight(&m, false, false);
            assert_eq!(cb.y, m.descriptor.bounds.y);
            assert!(cb.width as f64 >= aurora_ui::STEALTH_HOVER_WIDTH_DIP as f64 * scale);
            assert!(cb.height as f64 >= aurora_ui::STEALTH_HOVER_HEIGHT_DIP as f64 * scale);
        }
    }

    #[test]
    fn desktop_canvas_bounds_shrink_tightly_around_widgets_and_select_monitor_falls_back() {
        let mon1 = mk_mon(r"\\.\DISPLAY1", 1920, 1080, 96);
        let mon2 = mk_mon(r"\\.\DISPLAY2", 2560, 1440, 120);
        let mons = [mon1.clone(), mon2];

        assert_eq!(
            select_widgets_monitor(&mons, r"\\.\display2").map(|m| m.descriptor.device_id.as_str()),
            Some(r"\\.\DISPLAY2")
        );
        assert_eq!(
            select_widgets_monitor(&mons, r"\\.\MISSING").map(|m| m.descriptor.device_id.as_str()),
            Some(r"\\.\DISPLAY1")
        );

        let single_widget = vec![DesktopWidgetInstance {
            id: "w1".into(),
            kind: "clock".into(),
            variant: "default".into(),
            skin: "clear-crystal".into(),
            size: "S".into(),
            x: 100,
            y: 80,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        }];
        let (tight_rect, ox, oy) = compute_desktop_canvas_bounds(&mon1, &single_widget, false);
        assert!(tight_rect.width < mon1.descriptor.work_area.width);
        assert!(tight_rect.height < mon1.descriptor.work_area.height);
        assert!(ox > 0.0 && oy > 0.0);

        let (edit_rect, eox, eoy) = compute_desktop_canvas_bounds(&mon1, &single_widget, true);
        assert_eq!(edit_rect, mon1.descriptor.work_area);
        assert_eq!((eox, eoy), (0.0, 0.0));
    }

    #[test]
    fn dock_painted_shell_matches_reserved_work_area_flush_across_all_21_styles_and_dpis() {
        use aurora_core::ShellRuntimePreferences;
        use aurora_design::DockStyleSpec;
        use aurora_render::RectF;
        use aurora_ui::{compute_dock_layout, DockState, ShellViewModel};
        use aurora_win32::{compute_effective_dock_work_area, DOCK_WORK_AREA_BREATHING_PX};

        for dpi in [96u32, 120, 144] {
            let mon = mk_mon(r"\\.\DISPLAY1", 2560, 1440, dpi);
            let scale = mon.descriptor.scale_factor();
            for style in DockStyleSpec::all() {
                for density in ["Compact", "Standard", "Cozy"] {
                    for bar_layout in ["FullWidth", "Unified", "Split3Zone"] {
                        for scale_pct in [75, 100, 111, 135] {
                            let wa = compute_effective_dock_work_area(
                                mon.descriptor.bounds,
                                scale,
                                "Bottom",
                                scale_pct,
                                true,
                                density,
                                style.id,
                                bar_layout,
                            );
                            let dock_win =
                                compute_dock_bounds_tight(&mon, "Bottom", true, scale_pct, false);
                            let vp = RectF::new(
                                0.0,
                                0.0,
                                dock_win.width as f32 / scale as f32,
                                dock_win.height as f32 / scale as f32,
                            );
                            let vm = ShellViewModel {
                                preferences: ShellRuntimePreferences {
                                    shell_architecture: style.id.into(),
                                    dock_density: density.into(),
                                    dock_scale_percent: scale_pct,
                                    dock_bar_layout: bar_layout.into(),
                                    dock_edge: "Bottom".into(),
                                    ..Default::default()
                                },
                                ..ShellViewModel::default()
                            };
                            let lay = compute_dock_layout(vp, &vm, &DockState::new());
                            let dock_shell_top_px =
                                dock_win.y + (lay.shell_rect.y * scale as f32).round() as i32;
                            let expected_gap = if bar_layout == "FullWidth" {
                                0
                            } else {
                                DOCK_WORK_AREA_BREATHING_PX
                            };
                            let actual_gap = dock_shell_top_px - wa.bottom();
                            assert!(
                                actual_gap >= expected_gap && actual_gap <= expected_gap + 1,
                                "WorkArea flush parity failed for arch={} density={} scale={scale_pct}% layout={bar_layout} dpi={dpi}: dock_shell_top_px={dock_shell_top_px} wa.bottom()={} expected_gap={expected_gap} actual_gap={actual_gap}",
                                style.id,
                                density,
                                wa.bottom(),
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn dock_painted_shell_matches_reserved_work_area_flush_across_all_icon_sizes() {
        use aurora_core::ShellRuntimePreferences;
        use aurora_design::DockStyleSpec;
        use aurora_render::RectF;
        use aurora_ui::{compute_dock_layout, DockState, ShellViewModel};
        use aurora_win32::{compute_effective_dock_work_area, DOCK_WORK_AREA_BREATHING_PX};

        for dpi in [96u32, 120, 144] {
            let mon = mk_mon(r"\\.\DISPLAY1", 2560, 1440, dpi);
            let scale = mon.descriptor.scale_factor();
            for style in DockStyleSpec::all() {
                let expected_h = style.height_for_density("Standard");
                for bar_layout in ["FullWidth", "Unified", "Split3Zone"] {
                    let wa = compute_effective_dock_work_area(
                        mon.descriptor.bounds,
                        scale,
                        "Bottom",
                        100,
                        true,
                        "Standard",
                        style.id,
                        bar_layout,
                    );
                    let dock_win = compute_dock_bounds_tight(&mon, "Bottom", true, 100, false);
                    let vp = RectF::new(
                        0.0,
                        0.0,
                        dock_win.width as f32 / scale as f32,
                        dock_win.height as f32 / scale as f32,
                    );
                    for icon_pct in [0, 44, 50, 66, 78, 90, 92] {
                        let vm = ShellViewModel {
                            preferences: ShellRuntimePreferences {
                                shell_architecture: style.id.into(),
                                dock_density: "Standard".into(),
                                dock_scale_percent: 100,
                                dock_icon_size_percent: icon_pct,
                                dock_bar_layout: bar_layout.into(),
                                dock_edge: "Bottom".into(),
                                ..Default::default()
                            },
                            ..ShellViewModel::default()
                        };
                        let lay = compute_dock_layout(vp, &vm, &DockState::new());
                        assert!(
                            (lay.shell_rect.h - expected_h).abs() < 0.01,
                            "shell height drifted for arch={} icon_pct={icon_pct}: {} != {expected_h}",
                            style.id,
                            lay.shell_rect.h
                        );
                        assert!(
                            lay.start_rect.w <= lay.shell_rect.h - 4.0 + 0.01,
                            "icon overflowed bar for arch={} icon_pct={icon_pct}: {} > {}",
                            style.id,
                            lay.start_rect.w,
                            lay.shell_rect.h - 4.0
                        );
                        let dock_shell_top_px =
                            dock_win.y + (lay.shell_rect.y * scale as f32).round() as i32;
                        let expected_gap = if bar_layout == "FullWidth" {
                            0
                        } else {
                            DOCK_WORK_AREA_BREATHING_PX
                        };
                        let actual_gap = dock_shell_top_px - wa.bottom();
                        assert!(
                            actual_gap >= expected_gap && actual_gap <= expected_gap + 1,
                            "Icon-size WorkArea flush parity failed for arch={} icon_pct={icon_pct} layout={bar_layout} dpi={dpi}: dock_shell_top_px={dock_shell_top_px} wa.bottom()={} expected_gap={expected_gap} actual_gap={actual_gap}",
                            style.id,
                            wa.bottom(),
                        );
                    }
                }
            }
        }
    }
}
