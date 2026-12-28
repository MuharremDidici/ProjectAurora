//! Comprehensive tests for BUG #4 (Interactive `DesktopCanvas` drag/resize/edit/live controls)
//! and BUG #5 (`preferred_dock_widget_width_dip` & `render_dock_widget_in_slot` across all 66 kinds).

use anyhow::Result;
use aurora_core::DesktopWidgetInstance;
use aurora_design::{resolve_default_theme, resolve_theme_by_id, WindowsSystemPalette};
use aurora_render::{GpuContext, RectF, TextLayoutCache};
use aurora_widgets::{
    all_dock_widget_catalog_ids, canonical_dock_widget_kind, dock_widget_flyout_spec,
    dock_widget_on_click, dock_widget_on_scroll, preferred_dock_widget_width_dip,
    render_dock_widget_in_slot, DesktopCanvas, DesktopCanvasEvent, DesktopWidgetAction,
    WidgetAction, WidgetDataSnapshot, WidgetRegistry, MAX_WIDGET_H_DIP, MAX_WIDGET_W_DIP,
    MIN_WIDGET_H_DIP, MIN_WIDGET_W_DIP,
};

fn mk_widget(id: &str, kind: &str, x: i32, y: i32) -> DesktopWidgetInstance {
    let mut w = DesktopWidgetInstance {
        id: id.into(),
        kind: kind.into(),
        variant: "default".into(),
        skin: "clear-crystal".into(),
        size: "M".into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: None,
        photo_path: None,
        countdown_title: None,
        countdown_date: None,
    };
    w.normalize();
    w
}

#[test]
fn desktop_canvas_drag_snap_clamp_undo_redo_and_layout_committed() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.widgets = vec![mk_widget("w-clock", "clock", 64, 80)];
    canvas.set_edit_mode(true);

    let orig = canvas.resolve_widget_rect(&canvas.widgets[0]);
    assert_eq!(orig.x, 64.0);
    assert_eq!(orig.y, 80.0);

    // Grab center of widget body and drag to unaligned target (snaps to 16 DIP grid)
    let gx = orig.center_x();
    let gy = orig.center_y();
    assert_eq!(
        canvas.handle_mouse_down(gx, gy, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert!(canvas.is_dragging_or_resizing());

    // Move by (+53, +39) -> raw (117, 119) -> snaps to 16-DIP multiples (112, 112) or (128, 128)
    assert_eq!(
        canvas.handle_mouse_move(gx + 53.0, gy + 39.0, vp),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.widgets[0].x % 16, 0);
    assert_eq!(canvas.widgets[0].y % 16, 0);

    // Drag far off-screen -> clamped inside viewport with 12 DIP margin
    let _ = canvas.handle_mouse_move(gx + 5000.0, gy + 5000.0, vp);
    let clamped = canvas.resolve_widget_rect(&canvas.widgets[0]);
    assert!(clamped.right() <= vp.w - 11.5);
    assert!(clamped.bottom() <= vp.h - 11.5);

    // Release -> emits LayoutCommitted once!
    assert_eq!(
        canvas.handle_mouse_up(gx + 5000.0, gy + 5000.0, vp),
        DesktopCanvasEvent::LayoutCommitted
    );
    assert!(!canvas.is_dragging_or_resizing());
    assert!(canvas.can_undo());

    // Undo restores original (64, 80) in a single step; Redo re-applies clamped position
    let moved_pos = (canvas.widgets[0].x, canvas.widgets[0].y);
    assert!(canvas.undo());
    assert_eq!((canvas.widgets[0].x, canvas.widgets[0].y), (64, 80));
    assert!(canvas.can_redo());
    assert!(canvas.redo());
    assert_eq!((canvas.widgets[0].x, canvas.widgets[0].y), moved_pos);
}

#[test]
fn desktop_canvas_resize_grip_clamps_bounds_and_supports_undo_redo() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.widgets = vec![mk_widget("w-sys", "system", 80, 96)];
    canvas.set_edit_mode(true);

    let r0 = canvas.resolve_widget_rect(&canvas.widgets[0]);
    // Click inside bottom-right 20x20 resize grip
    let rx = r0.right() - 8.0;
    let ry = r0.bottom() - 8.0;
    assert_eq!(
        canvas.handle_mouse_down(rx, ry, vp, false),
        DesktopCanvasEvent::Redraw
    );

    // Expand generously beyond max -> clamped strictly to 640 x 520 DIP
    let _ = canvas.handle_mouse_move(rx + 600.0, ry + 600.0, vp);
    let (w_max, h_max) = canvas.widget_size_dip(&canvas.widgets[0]);
    assert!((600.0..=MAX_WIDGET_W_DIP).contains(&w_max));
    assert!((500.0..=MAX_WIDGET_H_DIP).contains(&h_max));
    assert_eq!(canvas.widgets[0].size, "L");

    // Shrink far below min -> clamped strictly to 160 x 100 DIP
    let _ = canvas.handle_mouse_move(rx - 500.0, ry - 500.0, vp);
    let (w_min, h_min) = canvas.widget_size_dip(&canvas.widgets[0]);
    assert!((w_min - MIN_WIDGET_W_DIP).abs() < 0.5);
    assert!((h_min - MIN_WIDGET_H_DIP).abs() < 0.5);
    assert_eq!(canvas.widgets[0].size, "S");

    assert_eq!(
        canvas.handle_mouse_up(rx - 500.0, ry - 500.0, vp),
        DesktopCanvasEvent::LayoutCommitted
    );

    // Undo restores exact original dimensions
    assert!(canvas.undo());
    let r_restored = canvas.resolve_widget_rect(&canvas.widgets[0]);
    assert!((r_restored.w - r0.w).abs() < 0.5);
    assert!((r_restored.h - r0.h).abs() < 0.5);
}

#[test]
fn desktop_canvas_edit_banner_buttons_card_controls_and_lock_guard() {
    let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.widgets = vec![
        mk_widget("w-1", "clock", 80, 100),
        mk_widget("w-2", "weather", 480, 100),
    ];
    canvas.set_edit_mode(true);

    let banner = canvas.edit_banner_rect();
    let by = banner.center_y();
    // Banner buttons from right edge (matches compute_edit_banner_layout):
    // Done (68), Lock (64), Redo (56), Undo (60), Grid (58), Theme (88), Add (62) with 6 DIP gaps
    let done_x = banner.right() - 10.0 - 34.0;
    let lock_x = banner.right() - 10.0 - 68.0 - 6.0 - 32.0;
    let redo_x = banner.right() - 10.0 - 68.0 - 6.0 - 64.0 - 6.0 - 28.0;
    let undo_x = redo_x - 28.0 - 6.0 - 30.0;
    let grid_x = undo_x - 30.0 - 6.0 - 29.0;
    let theme_x = grid_x - 29.0 - 6.0 - 44.0;
    let add_x = theme_x - 44.0 - 6.0 - 31.0;

    // 1. `+ Ekle` -> RequestAddWidget
    assert_eq!(
        canvas.handle_mouse_down(add_x, by, vp, false),
        DesktopCanvasEvent::RequestAddWidget
    );

    // 1b. Global `Tema` banner button cycles ALL widgets' skin simultaneously
    let prev_global = canvas.widgets[0].skin.clone();
    assert!(matches!(
        canvas.handle_mouse_down(theme_x, by, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SetAllWidgetsSkin(ref s)) if s != &prev_global
    ));
    assert_eq!(canvas.widgets[0].skin, canvas.widgets[1].skin);

    // 2. `Izgara` -> toggles snap_enabled
    assert!(canvas.snap_enabled);
    assert_eq!(
        canvas.handle_mouse_down(grid_x, by, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert!(!canvas.snap_enabled);
    let _ = canvas.handle_mouse_down(grid_x, by, vp, false);
    assert!(canvas.snap_enabled);

    // 3. Per-card `Tema` (skin) & `Stil` (variant) buttons
    let r1 = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let skin_x = r1.right() - 28.0 - 4.0 - 22.0;
    let var_x = r1.right() - 28.0 - 4.0 - 44.0 - 4.0 - 19.0;
    let ctrl_y = r1.y + 6.0 + 11.0;
    let prev_skin = canvas.widgets[0].skin.clone();
    assert!(matches!(
        canvas.handle_mouse_down(skin_x, ctrl_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SetWidgetSkin { ref widget_id, ref skin })
            if widget_id == "w-1" && skin != &prev_skin
    ));
    assert_ne!(canvas.widgets[0].skin, prev_skin);

    let prev_var = canvas.widgets[0].variant.clone();
    assert!(matches!(
        canvas.handle_mouse_down(var_x, ctrl_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SetWidgetVariant { ref widget_id, ref variant })
            if widget_id == "w-1" && variant != &prev_var
    ));
    assert_ne!(canvas.widgets[0].variant, prev_var);

    // 4. Card delete `×` button removes widget and pushes Undo
    let r2 = canvas.resolve_widget_rect(&canvas.widgets[1]);
    let del_x = r2.right() - 6.0 - 11.0;
    let del_y = r2.y + 6.0 + 11.0;
    assert_eq!(
        canvas.handle_mouse_down(del_x, del_y, vp, false),
        DesktopCanvasEvent::LayoutCommitted
    );
    assert_eq!(canvas.widgets.len(), 1);

    // 5. `Geri Al` restores deleted widget; `Yinele` removes it again
    assert_eq!(
        canvas.handle_mouse_down(undo_x, by, vp, false),
        DesktopCanvasEvent::LayoutCommitted
    );
    assert_eq!(canvas.widgets.len(), 2);
    assert_eq!(
        canvas.handle_mouse_down(redo_x, by, vp, false),
        DesktopCanvasEvent::LayoutCommitted
    );
    assert_eq!(canvas.widgets.len(), 1);

    // 6. `Kilitle/Aç` locks layout so drag & delete are ignored
    assert_eq!(
        canvas.handle_mouse_down(lock_x, by, vp, false),
        DesktopCanvasEvent::ToggleLocked
    );
    assert!(canvas.is_locked());
    let _ = canvas.handle_mouse_down(r1.center_x(), r1.center_y(), vp, false);
    assert!(!canvas.is_dragging_or_resizing());

    // Unlock again
    assert_eq!(
        canvas.handle_mouse_down(lock_x, by, vp, false),
        DesktopCanvasEvent::ToggleLocked
    );
    assert!(!canvas.is_locked());

    // 7. `✓ Bitti` exits Edit Mode and emits LayoutCommitted
    assert_eq!(
        canvas.handle_mouse_down(done_x, by, vp, false),
        DesktopCanvasEvent::LayoutCommitted
    );
    assert!(!canvas.edit_mode);
}

#[test]
fn desktop_canvas_normal_mode_live_controls_and_right_click_edit_toggle() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.sync_interactive_data(&data);
    canvas.widgets = vec![
        mk_widget("w-media", "media", 40, 40),
        mk_widget("w-pomo", "pomodoro", 440, 40),
        mk_widget("w-todo", "todo", 840, 40),
        mk_widget("w-cal", "calendar", 40, 300),
        mk_widget("w-launch", "launcher", 440, 300),
        mk_widget("w-mixer", "audio-mixer", 840, 300),
    ];

    // Media Prev / Play / Next / Seek
    let rm = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let im = rm.inset(14.0, 12.0);
    let btn_y = im.y + 20.0;
    assert_eq!(
        canvas.handle_mouse_down(im.right() - 12.0, btn_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::MediaNext)
    );
    assert_eq!(
        canvas.handle_mouse_down(im.right() - 42.0, btn_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::MediaTogglePlay)
    );
    assert_eq!(
        canvas.handle_mouse_down(im.right() - 72.0, btn_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::MediaPrev)
    );
    assert!(matches!(
        canvas.handle_mouse_down(im.x + im.w * 0.5, im.bottom() - 16.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::MediaSeek(r)) if (r - 0.5).abs() < 0.05
    ));

    // Pomodoro Toggle + Reset
    let rp = canvas.resolve_widget_rect(&canvas.widgets[1]);
    let ip = rp.inset(14.0, 12.0);
    assert_eq!(
        canvas.handle_mouse_down(ip.x + 24.0, ip.center_y(), vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::PomodoroToggle)
    );
    assert_eq!(
        canvas.handle_mouse_down(ip.right() - 16.0, ip.bottom() - 12.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::PomodoroReset)
    );

    // Todo row click emits exact synced Todo ID
    let rt = canvas.resolve_widget_rect(&canvas.widgets[2]);
    let it = rt.inset(14.0, 12.0);
    let expected_todo_id = data.todos[0].id.clone();
    assert_eq!(
        canvas.handle_mouse_down(it.x + 40.0, it.y + 30.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::TodoToggle(expected_todo_id))
    );

    // Calendar prev/next month arrows + wheel
    let rc = canvas.resolve_widget_rect(&canvas.widgets[3]);
    let ic = rc.inset(14.0, 12.0);
    assert_eq!(
        canvas.handle_mouse_down(ic.right() - 36.0, ic.y + 8.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarPrevMonth)
    );
    assert_eq!(
        canvas.handle_mouse_down(ic.right() - 10.0, ic.y + 8.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarNextMonth)
    );
    assert_eq!(
        canvas.handle_wheel(rc.center_x(), rc.center_y(), -120),
        DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarNextMonth)
    );

    // Launcher tile click emits exact synced shortcut name
    let rl = canvas.resolve_widget_rect(&canvas.widgets[4]);
    let il = rl.inset(14.0, 12.0);
    let expected_app = data.launcher_apps[0].clone();
    assert_eq!(
        canvas.handle_mouse_down(il.x + 20.0, il.y + 36.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::LaunchShortcut(expected_app))
    );

    // Audio mixer slider click emits exact synced PID & normalized volume
    let ra = canvas.resolve_widget_rect(&canvas.widgets[5]);
    let ia = ra.inset(14.0, 12.0);
    let expected_pid = data.audio.app_sessions[0].process_id;
    assert!(matches!(
        canvas.handle_mouse_down(ia.x + ia.w * 0.5, ia.y + 42.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::AudioSetAppVolume { pid, vol })
            if pid == expected_pid && (vol - 0.5).abs() < 0.05
    ));

    // Right-clicking any widget enters Edit Mode cleanly
    assert_eq!(
        canvas.handle_mouse_down(rm.center_x(), rm.center_y(), vp, true),
        DesktopCanvasEvent::ToggleEditMode
    );
    assert!(canvas.edit_mode);
}

#[test]
fn desktop_canvas_edit_mode_click_through_shells_and_gpu_paint() -> Result<()> {
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let theme = resolve_default_theme();
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();

    let mut canvas = DesktopCanvas::new(1280.0, 720.0);
    canvas.widgets = vec![
        mk_widget("w-a", "clock", 48, 96),
        mk_widget("w-b", "media", 448, 96),
    ];
    canvas.set_edit_mode(true);

    let mut frame_holder = None;
    let img = aurora_render::render_offscreen_rgba(&gpu, 1280, 720, 96.0, |p, _, _| {
        frame_holder = Some(
            canvas.paint_at_origin(0.0, 0.0, p, &mut tc, &reg, &theme, 1.0, &data, 2, 11, true),
        );
    })?;

    let frame = frame_holder.ok_or_else(|| anyhow::anyhow!("paint_at_origin returned no frame"))?;
    // Exactly 2 widget cards + 1 Edit Banner = 3 opaque shells (empty desktop = 0!)
    assert_eq!(frame.opaque_shells().len(), 3);
    assert!(frame.hit_test(100.0, 140.0).is_some());
    assert!(frame.hit_test(640.0, 32.0).is_some()); // Edit Banner
    assert!(
        frame.hit_test(1100.0, 620.0).is_none(),
        "empty desktop space must remain 100% click-through even in Edit Mode"
    );
    let lit = img
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 200)
        .count();
    assert!(
        lit > 10_000,
        "Edit Mode canvas should render visible chrome"
    );
    Ok(())
}

#[test]
fn dock_slot_renderer_covers_all_66_kinds_aliases_and_compact_heights() -> Result<()> {
    let ids = all_dock_widget_catalog_ids();
    assert_eq!(ids.len(), 66, "expected exactly 66 registered Dock widgets");

    let data = WidgetDataSnapshot::sample_showcase();
    for id in ids {
        let w = preferred_dock_widget_width_dip(id, &data);
        assert!(
            (64.0..=180.0).contains(&w),
            "widget {id} returned out-of-range preferred width {w}"
        );
        assert!(
            dock_widget_flyout_spec(id, &data, true).is_some(),
            "widget {id} missing flyout spec"
        );
    }

    // Legacy aliases resolve to canonical catalog kinds
    assert_eq!(canonical_dock_widget_kind("volume"), "volume-slider");
    assert_eq!(canonical_dock_widget_kind("mic"), "mic-privacy");
    assert_eq!(canonical_dock_widget_kind("keyboard"), "keyboard-layout");
    assert_eq!(canonical_dock_widget_kind("ai"), "ai-quota");
    assert_eq!(
        dock_widget_on_click("media", &data),
        Some(WidgetAction::TogglePlayPause)
    );
    assert_eq!(
        dock_widget_on_scroll("volume-slider", 1, &data),
        Some(WidgetAction::AdjustVolume(2))
    );

    // Render ALL 66 kinds + unknown fallback on GPU offscreen target across Dark & Light + slim height
    let gpu = GpuContext::new()?;
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light = resolve_theme_by_id("aurora-glass-light", &win, None);
    let mut tc = TextLayoutCache::new();

    let img = aurora_render::render_offscreen_rgba(&gpu, 1440, 640, 144.0, |p, _, _| {
        let mut x = 8.0_f32;
        let mut y = 8.0_f32;
        for (idx, id) in ids.iter().enumerate() {
            let w = preferred_dock_widget_width_dip(id, &data);
            let h = if idx % 5 == 0 { 30.0 } else { 44.0 }; // exercises compact + 2-line modes
            if x + w > 952.0 {
                x = 8.0;
                y += 48.0;
            }
            let theme = if idx % 2 == 0 { &dark } else { &light };
            render_dock_widget_in_slot(p, RectF::new(x, y, w, h), id, &data, theme, 1.5, &mut tc);
            x += w + 6.0;
        }
        // Fallback unknown kind & degenerate rect must never panic
        render_dock_widget_in_slot(
            p,
            RectF::new(8.0, 390.0, 108.0, 40.0),
            "custom-unknown-kind",
            &data,
            &dark,
            1.5,
            &mut tc,
        );
        render_dock_widget_in_slot(
            p,
            RectF::new(0.0, 0.0, 4.0, 4.0),
            "clock",
            &data,
            &dark,
            1.5,
            &mut tc,
        );
    })?;

    let lit = img
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 60)
        .count();
    assert!(
        lit > 25_000,
        "all 66 live Dock widget slots must paint crisp visible pixels (got {lit})"
    );
    Ok(())
}
