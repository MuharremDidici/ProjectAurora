//! Atomic Desktop Widget mounting, unmounting, real-monitor DIP viewport detection, and
//! variant-application helpers for Settings Studio (`ToggleDesktopWidget` & `SetDesktopWidgetVariant`).

use aurora_core::{DesktopWidgetInstance, MonitorDescriptor, ShellRuntimePreferences};
use aurora_settings::canonical_desktop_widget_variant;
use aurora_storage::WidgetsPersistenceDoc;
use aurora_widgets::place_new_desktop_widget_without_moving_existing;
use aurora_win32::{enumerate_monitors, is_real_valid_monitor};

const FALLBACK_STUDIO_VP_W: i32 = 1440;
const FALLBACK_STUDIO_VP_H: i32 = 900;

/// Computes the logical DIP work-area dimensions of `widgets_monitor_id` (falling back to the
/// primary monitor) from an already-enumerated [`MonitorDescriptor`] slice.
pub fn viewport_dip_from_monitors(
    monitors: &[MonitorDescriptor],
    widgets_monitor_id: &str,
) -> Option<(i32, i32)> {
    let target = widgets_monitor_id.trim();
    let mon = (!target.is_empty())
        .then(|| {
            monitors
                .iter()
                .find(|m| m.device_id.eq_ignore_ascii_case(target))
        })
        .flatten()
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first())?;
    if !is_real_valid_monitor(mon) {
        return None;
    }
    let scale = mon.scale_factor().max(1.0);
    let w_dip = ((mon.work_area.width as f64 / scale).round() as i32).max(640);
    let h_dip = ((mon.work_area.height as f64 / scale).round() as i32).max(480);
    Some((w_dip, h_dip))
}

/// Queries the real active/primary monitor work-area in logical DIPs via Win32 `enumerate_monitors()`,
/// falling back to `(1440, 900)` only when running headless or with no valid display.
pub fn active_desktop_viewport_dip(widgets_monitor_id: &str) -> (i32, i32) {
    let live = enumerate_monitors();
    let descs: Vec<MonitorDescriptor> = live.into_iter().map(|m| m.descriptor).collect();
    viewport_dip_from_monitors(&descs, widgets_monitor_id)
        .unwrap_or((FALLBACK_STUDIO_VP_W, FALLBACK_STUDIO_VP_H))
}

/// Mounts or unmounts an individual Desktop Widget by `widget_id` (`kind` or instance `id`),
/// preserving the active Desktop skin, placing newly mounted cards cleanly with zero shift
/// against the real monitor work-area DIP, and enabling `prefs.widgets_enabled` when turned ON.
pub fn toggle_desktop_widget_entry(
    wdoc: &mut WidgetsPersistenceDoc,
    prefs: &mut ShellRuntimePreferences,
    widget_id: &str,
    enabled: bool,
) {
    let (vp_w, vp_h) = active_desktop_viewport_dip(&prefs.widgets_monitor_id);
    toggle_desktop_widget_entry_in_viewport(wdoc, prefs, widget_id, enabled, vp_w, vp_h);
}

/// Deterministic testable core of [`toggle_desktop_widget_entry`] for an explicit DIP viewport.
pub fn toggle_desktop_widget_entry_in_viewport(
    wdoc: &mut WidgetsPersistenceDoc,
    prefs: &mut ShellRuntimePreferences,
    widget_id: &str,
    enabled: bool,
    vp_w: i32,
    vp_h: i32,
) {
    let kind = widget_id.trim().to_ascii_lowercase();
    if kind.is_empty() {
        return;
    }

    if !enabled {
        wdoc.widgets
            .retain(|w| !w.kind.eq_ignore_ascii_case(&kind) && !w.id.eq_ignore_ascii_case(&kind));
        return;
    }

    prefs.widgets_enabled = true;
    let already_mounted = wdoc
        .widgets
        .iter()
        .any(|w| w.kind.eq_ignore_ascii_case(&kind) || w.id.eq_ignore_ascii_case(&kind));
    if already_mounted {
        return;
    }

    let active_skin = wdoc
        .widgets
        .first()
        .map(|w| w.skin.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("clear-crystal")
        .to_string();
    let variant = canonical_desktop_widget_variant(&kind, "default").to_string();
    let mut seq = wdoc.widgets.len() + 1;
    let id = loop {
        let cand = format!("desk-{kind}-{seq}");
        if !wdoc.widgets.iter().any(|w| w.id == cand) {
            break cand;
        }
        seq = seq.saturating_add(1);
    };

    let mut inst = DesktopWidgetInstance {
        id,
        kind: kind.clone(),
        variant,
        skin: active_skin,
        size: "M".into(),
        x: 24,
        y: 36,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes")
            .then(|| "Bugünkü odak notları: Aurora v9.0 GPU mimarisi.".into()),
        photo_path: None,
        countdown_title: (kind == "countdown").then(|| "v9.0 Lansman".into()),
        countdown_date: (kind == "countdown").then(|| "2027-01-15".into()),
    };
    inst.normalize();
    place_new_desktop_widget_without_moving_existing(&wdoc.widgets, &mut inst, vp_w, vp_h);
    wdoc.widgets.push(inst);
}

/// Applies a canonical Desktop Widget visual variant; if no widget with matching `kind` or `id`
/// is currently mounted, auto-mounts it cleanly with zero shift against the real monitor work area.
pub fn set_desktop_widget_variant_entry(
    wdoc: &mut WidgetsPersistenceDoc,
    prefs: &mut ShellRuntimePreferences,
    widget_id: &str,
    variant: &str,
) {
    let (vp_w, vp_h) = active_desktop_viewport_dip(&prefs.widgets_monitor_id);
    set_desktop_widget_variant_entry_in_viewport(wdoc, prefs, widget_id, variant, vp_w, vp_h);
}

/// Deterministic testable core of [`set_desktop_widget_variant_entry`] for an explicit DIP viewport.
pub fn set_desktop_widget_variant_entry_in_viewport(
    wdoc: &mut WidgetsPersistenceDoc,
    prefs: &mut ShellRuntimePreferences,
    widget_id: &str,
    variant: &str,
    vp_w: i32,
    vp_h: i32,
) {
    let kind = widget_id.trim().to_ascii_lowercase();
    if kind.is_empty() {
        return;
    }
    let canon = canonical_desktop_widget_variant(&kind, variant);
    let mut matched = false;
    for w in &mut wdoc.widgets {
        if w.id.eq_ignore_ascii_case(&kind) || w.kind.eq_ignore_ascii_case(&kind) {
            w.variant = canon.to_string();
            w.normalize();
            matched = true;
        }
    }
    if !matched {
        toggle_desktop_widget_entry_in_viewport(wdoc, prefs, &kind, true, vp_w, vp_h);
        for w in &mut wdoc.widgets {
            if w.id.eq_ignore_ascii_case(&kind) || w.kind.eq_ignore_ascii_case(&kind) {
                w.variant = canon.to_string();
                w.normalize();
            }
        }
    } else {
        prefs.widgets_enabled = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::PhysicalRect;

    #[test]
    fn viewport_dip_from_monitors_respects_target_monitor_and_dpi() {
        let mons = vec![
            MonitorDescriptor {
                device_id: r"\\.\DISPLAY1".into(),
                friendly_name: "Primary".into(),
                is_primary: true,
                effective_dpi: 144, // 150%
                bounds: PhysicalRect::new(0, 0, 2560, 1440),
                work_area: PhysicalRect::new(0, 0, 2560, 1380),
            },
            MonitorDescriptor {
                device_id: r"\\.\DISPLAY2".into(),
                friendly_name: "Side".into(),
                is_primary: false,
                effective_dpi: 96, // 100%
                bounds: PhysicalRect::new(2560, 0, 1920, 1080),
                work_area: PhysicalRect::new(2560, 0, 1920, 1040),
            },
        ];
        assert_eq!(viewport_dip_from_monitors(&mons, ""), Some((1707, 920)));
        assert_eq!(
            viewport_dip_from_monitors(&mons, r"\\.\display2"),
            Some((1920, 1040))
        );
    }

    #[test]
    fn toggling_new_desktop_widgets_never_moves_existing_user_placed_widgets() {
        let mut wdoc = WidgetsPersistenceDoc {
            widgets: vec![DesktopWidgetInstance {
                id: "user-clock".into(),
                kind: "clock".into(),
                variant: "default".into(),
                skin: "clear-crystal".into(),
                size: "M".into(),
                x: 1520,
                y: 420,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            }],
            ..Default::default()
        };
        let mut prefs = ShellRuntimePreferences::default();

        toggle_desktop_widget_entry_in_viewport(&mut wdoc, &mut prefs, "weather", true, 1920, 1040);
        toggle_desktop_widget_entry_in_viewport(&mut wdoc, &mut prefs, "system", true, 1920, 1040);
        set_desktop_widget_variant_entry_in_viewport(
            &mut wdoc,
            &mut prefs,
            "storage-desk",
            "compact",
            1920,
            1040,
        );

        assert_eq!(wdoc.widgets.len(), 4);
        assert_eq!((wdoc.widgets[0].x, wdoc.widgets[0].y), (1520, 420));
        // Newly added widgets must not pile on top of each other at (12, 36)
        assert_ne!(
            (wdoc.widgets[1].x, wdoc.widgets[1].y),
            (wdoc.widgets[2].x, wdoc.widgets[2].y)
        );
        assert_ne!(
            (wdoc.widgets[2].x, wdoc.widgets[2].y),
            (wdoc.widgets[3].x, wdoc.widgets[3].y)
        );
    }
}
