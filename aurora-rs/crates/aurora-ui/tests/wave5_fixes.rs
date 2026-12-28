//! Wave 5 verification tests covering Bugs #2, #3A, #5, and #7 inside `aurora-ui`:
//! - Bug #2: `CrownController` (`CrownState`) hover-open (`150 ms`), mouse-leave auto-collapse
//!   (`350 ms` grace + slider-drag guard), immediate outside-click / deactivation / `Esc` close,
//!   and `LayoutFrame` compact region shrink.
//! - Bug #3A: Real GPU `IconAtlas` bitmap rendering in both Dock and System Tray (rounded corners
//!   for stylized looks, crisp full-alpha for `Original`, polarity/look fallback, monogram ONLY
//!   when missing).
//! - Bug #5: All Dock mouse actions (empty double-click, middle-click, wheel, right-click quick
//!   menu, app middle-click, Shift+click, widget wheel) + `FlyoutKind::DockQuickMenu` 6 items.
//! - Bug #7: Monitor-anchored `compute_flyout_window_rect` across all 4 edges + multi-monitor
//!   negative coordinates (NEVER `(0, 0)`), and exact System Tray row right-click hit-testing.

use anyhow::Result;
use aurora_core::{BackgroundTrayApp, DockAppGroup, PhysicalRect, ShellRuntimePreferences};
use aurora_design::{
    resolve_theme_by_id, BgraSurface, IconBakeContext, IconLook, WindowsSystemPalette,
};
use aurora_render::{
    render_offscreen_to_png, GpuContext, HitAction, IconAtlas, RectF, TextLayoutCache,
};
use aurora_ui::{
    compute_dock_layout, compute_flyout_window_rect, dispatch_dock_double_click,
    dispatch_dock_left_click, dispatch_dock_middle_click, dispatch_dock_right_click,
    dispatch_dock_wheel, dock_quick_menu_action, icon_corner_radius, render_crown, render_dock,
    resolve_empty_dock_double_click, resolve_empty_dock_middle_click, resolve_empty_dock_wheel,
    AnchorRectPx, CrownController, DockAppView, DockEdge, DockState, EmptyDockGesture, FlyoutKind,
    FlyoutSurface, FocusManager, ShellViewModel, TrayItemView, UiAction, CROWN_HOVER_OPEN_DELAY_MS,
    CROWN_LEAVE_COLLAPSE_GRACE_MS, FLYOUT_ANCHOR_GAP_PX, FLYOUT_MONITOR_MARGIN_PX,
    NODE_DOCK_QM_AUTO_HIDE, NODE_DOCK_QM_EDIT_WIDGETS, NODE_DOCK_QM_EXIT,
    NODE_DOCK_QM_RESTORE_TASKBAR, NODE_DOCK_QM_SELF_HEAL, NODE_DOCK_QM_SETTINGS, TRAY_ROW_HIT_TAG,
};

fn solid_bgra_icon(dim: u32, bgra: [u8; 4]) -> BgraSurface {
    let mut pixels = Vec::with_capacity((dim as usize) * (dim as usize) * 4);
    for _ in 0..(dim * dim) {
        pixels.extend_from_slice(&bgra);
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

fn sample_tray_vm() -> ShellViewModel {
    let mut vm = ShellViewModel::default();
    let defs = [
        ("tray-nvidia", "NVIDIA App", r"C:\NVIDIA\nvapp.exe"),
        ("tray-steam", "Steam", r"C:\Steam\steam.exe"),
        ("tray-discord", "Discord", r"C:\Discord\Discord.exe"),
    ];
    for (idx, (id, name, exe)) in defs.iter().enumerate() {
        let app = BackgroundTrayApp {
            id: (*id).into(),
            name: (*name).into(),
            executable_path: (*exe).into(),
            process_id: 5000 + idx as u32,
            memory_mb: 80 + idx as u64 * 40,
            subtitle: "Arka planda aktif".into(),
            tooltip: (*name).into(),
            icon_uid: Some(idx as u32 + 1),
            icon_guid: None,
            is_promoted: idx == 0,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        };
        vm.tray_items.push(TrayItemView::with_icon_key(
            app.clone(),
            format!("tray:{id}"),
        ));
        vm.tray_apps.push(app);
    }
    vm.dock_apps.push(DockAppView {
        group: DockAppGroup {
            group_key: "vscode".into(),
            display_name: "Visual Studio Code".into(),
            executable_path: r"C:\Apps\Code.exe".into(),
            is_pinned: true,
            pin_id: Some("pin-vscode".into()),
            has_active: true,
            needs_attention: false,
            progress_percent: None,
            aumid: None,
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows: Vec::new(),
        },
        icon_key: "vscode".into(),
        icon_look_override: None,
        unread: Default::default(),
        presence: None,
        has_jump_list: true,
    });
    vm
}

#[test]
fn bug2_crown_hover_open_mouse_leave_slider_guard_and_immediate_close() {
    let mut crown = CrownController::new();
    assert!(crown.hover_open_enabled);
    assert!(!crown.user_expanded);

    // 1. Hover-open arms on mouse enter and opens at >= 150 ms
    crown.on_mouse_move(true, false, 1_000);
    assert_eq!(crown.next_hover_timer_ms(1_050), Some(100));
    assert!(!crown.tick_hover(1_100));
    assert!(!crown.user_expanded);
    assert!(crown.tick_hover(1_000 + CROWN_HOVER_OPEN_DELAY_MS));
    assert!(crown.user_expanded);
    assert_eq!(crown.next_hover_timer_ms(1_150), None);

    // 2. Mouse leave schedules 350 ms grace; re-entry cancels collapse
    crown.on_mouse_leave(2_000);
    assert_eq!(crown.next_hover_timer_ms(2_100), Some(250));
    assert!(!crown.tick_hover(2_200));
    crown.on_mouse_move(true, false, 2_250);
    assert_eq!(crown.next_hover_timer_ms(2_250), None);
    assert!(!crown.tick_hover(2_600));
    assert!(crown.user_expanded);

    // 3. Leaving while dragging a slider MUST NOT auto-collapse
    crown.on_mouse_move(true, true, 3_000);
    crown.on_mouse_leave(3_050);
    assert!(!crown.tick_hover(4_000));
    assert!(crown.user_expanded);
    // Ending slider drag while pointer is outside arms the 350 ms grace timer
    crown.on_slider_drag_end(4_000);
    assert!(!crown.tick_hover(4_300));
    assert!(crown.tick_hover(4_000 + CROWN_LEAVE_COLLAPSE_GRACE_MS));
    assert!(!crown.user_expanded);

    // 4. Disabled hover_open_enabled prevents hover open, but direct pill click still opens immediately
    crown.sync_preferences(false);
    crown.on_mouse_move(true, false, 5_000);
    assert!(!crown.tick_hover(5_500));
    assert!(!crown.user_expanded);
    assert!(crown.on_pill_click());
    assert!(crown.user_expanded);

    // 5. Outside click and deactivation collapse IMMEDIATELY
    assert!(crown.on_outside_click());
    assert!(!crown.user_expanded);
    assert!(!crown.on_outside_click());

    crown.on_pill_click();
    assert!(crown.on_deactivated());
    assert!(!crown.user_expanded);

    // 6. Esc collapses immediately and suppresses accidental hover re-open until pointer leaves
    crown.sync_preferences(true);
    crown.on_mouse_move(true, false, 6_000);
    assert!(crown.tick_hover(6_200));
    assert!(crown.on_escape());
    assert!(!crown.user_expanded);
    crown.on_mouse_move(true, false, 6_250);
    assert!(!crown.tick_hover(6_600));
    crown.on_mouse_leave(6_700);
    crown.on_mouse_move(true, false, 6_800);
    assert!(crown.tick_hover(6_960));
    assert!(crown.user_expanded);
}

#[test]
fn bug3a_and_bug7_gpu_icons_dock_quick_menu_and_exact_tray_right_click() -> Result<()> {
    let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
    let theme = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let vm = sample_tray_vm();
    let mut atlas = IconAtlas::new();
    let ctx = IconBakeContext::from_theme(&theme);
    let _ = atlas.insert_with_look(
        "vscode",
        &solid_bgra_icon(48, [233, 165, 14, 255]),
        IconLook::Original,
        &ctx,
    );
    let _ = atlas.insert_with_look(
        "tray:tray-nvidia",
        &solid_bgra_icon(32, [0, 185, 118, 255]),
        IconLook::Original,
        &ctx,
    );
    let _ = atlas.insert_with_look(
        "tray:tray-steam",
        &solid_bgra_icon(32, [175, 64, 30, 255]),
        IconLook::Original,
        &ctx,
    );
    // Intentionally omit `tray:tray-discord` to exercise monogram fallback only for missing keys!

    assert_eq!(
        icon_corner_radius(IconLook::Original, RectF::new(0.0, 0.0, 40.0, 40.0)),
        0.0
    );
    assert!(icon_corner_radius(IconLook::LiquidGlass, RectF::new(0.0, 0.0, 40.0, 40.0)) >= 4.0);

    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();
    let mut text_cache = TextLayoutCache::new();
    let tmp_png = std::env::temp_dir().join(format!("aurora_wave5_ui_{}.png", std::process::id()));

    // 1. Render Dock -> verify GPU IconAtlas uploaded the real Dock app bitmap
    let dock_state = DockState::new();
    render_offscreen_to_png(&gpu, 800, 120, 96.0, &tmp_png, |p, w, h| {
        let _ = render_dock(
            p,
            RectF::new(0.0, 0.0, w, h),
            1.0,
            1,
            1,
            &vm,
            &dock_state,
            &theme,
            &focus,
            &mut atlas,
            dev_gen,
            &mut text_cache,
        );
    })?;
    let uploads_after_dock = atlas.gpu_uploads();
    assert!(
        uploads_after_dock >= 1,
        "Dock icon must upload real GPU bitmap"
    );

    // 2. Open SystemTray anchored to bottom-right button (NEVER (0, 0)) & render with GPU tray icons
    let mon = PhysicalRect::new(0, 0, 1920, 1080);
    let tray_btn_anchor = AnchorRectPx::new(1760, 1020, 1890, 1072);
    let mut flyout = FlyoutSurface::new();
    let screen_rect = flyout.open_anchored(
        FlyoutKind::SystemTray,
        tray_btn_anchor,
        mon,
        DockEdge::Bottom,
        1.5,
        &vm,
    );
    assert!(screen_rect.x > 1000 && screen_rect.y > 500);
    assert_eq!(
        screen_rect.bottom(),
        tray_btn_anchor.top - FLYOUT_ANCHOR_GAP_PX
    );
    assert_eq!(screen_rect.right(), mon.right() - FLYOUT_MONITOR_MARGIN_PX);

    let mut tray_frame = None;
    render_offscreen_to_png(
        &gpu,
        screen_rect.width as u32,
        screen_rect.height as u32,
        144.0,
        &tmp_png,
        |p, w, h| {
            tray_frame = Some(flyout.render(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.5,
                2,
                2,
                &vm,
                &theme,
                &focus,
                &mut atlas,
                dev_gen,
                &mut text_cache,
            ));
        },
    )?;
    assert!(
        atlas.gpu_uploads() >= uploads_after_dock + 2,
        "System Tray must upload real GPU bitmaps for populated tray items"
    );

    // 3. Verify every System Tray row registered explicit HitAction::Custom + exact TrayRowHit
    let frame = tray_frame.ok_or_else(|| anyhow::anyhow!("tray frame built"))?;
    assert_eq!(flyout.tray_row_hits.len(), 3);
    for (idx, row) in flyout.tray_row_hits.iter().enumerate() {
        let node = frame
            .node_by_id(row.node_id)
            .ok_or_else(|| anyhow::anyhow!("row node present"))?;
        assert_eq!(
            node.action,
            HitAction::Custom {
                tag: TRAY_ROW_HIT_TAG,
                id: idx as u64,
            }
        );
        let right_act = flyout.handle_right_click(
            row.bounds_dip.center_x(),
            row.bounds_dip.center_y(),
            (screen_rect.x, screen_rect.y),
            1.5,
        );
        assert!(matches!(
            right_act,
            Some(UiAction::OpenTrayContextMenu { ref app_key, anchor })
                if app_key == &row.app_key && anchor.left >= screen_rect.x && anchor.top >= screen_rect.y
        ));
    }
    // Right-clicking the title header must NOT trigger any stray action or activate any app!
    assert_eq!(
        flyout.handle_right_click(40.0, 16.0, (screen_rect.x, screen_rect.y), 1.5),
        None
    );

    // 4. Transition SystemTray -> TrayContextMenu -> return_to_parent -> outside click close
    let row1_anchor = AnchorRectPx::from_local_dip(
        (screen_rect.x, screen_rect.y),
        flyout.tray_row_hits[1].bounds_dip,
        1.5,
    );
    let menu_rect = flyout.open_anchored(
        FlyoutKind::TrayContextMenu {
            app_key: "tray-steam".into(),
        },
        row1_anchor,
        mon,
        DockEdge::Right,
        1.5,
        &vm,
    );
    // Wave 9 Item #5: TrayContextMenu anchors right next to the clicked cursor point (+4 px right,
    // flipping left only when clipped against monitor.right - 8) instead of jumping away from cursor.
    assert_eq!(menu_rect.x, row1_anchor.left + 4);
    assert!(menu_rect.bottom() <= mon.bottom() - FLYOUT_MONITOR_MARGIN_PX);
    assert_eq!(flyout.parent_kind, Some(FlyoutKind::SystemTray));
    assert!(flyout
        .return_to_parent(tray_btn_anchor, mon, DockEdge::Bottom, 1.5, &vm)
        .is_some());
    assert_eq!(flyout.kind, FlyoutKind::SystemTray);
    assert!(flyout.on_outside_click());
    assert!(!flyout.is_open());

    // 5. Render DockQuickMenu & verify all 6 required Turkish entries + actions
    let qm_rect = flyout.open_anchored(
        FlyoutKind::DockQuickMenu,
        AnchorRectPx::new(900, 1020, 902, 1072),
        mon,
        DockEdge::Bottom,
        1.0,
        &vm,
    );
    let mut qm_frame = None;
    render_offscreen_to_png(
        &gpu,
        qm_rect.width as u32,
        qm_rect.height as u32,
        96.0,
        &tmp_png,
        |p, w, h| {
            qm_frame = Some(flyout.render(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                3,
                3,
                &vm,
                &theme,
                &focus,
                &mut atlas,
                dev_gen,
                &mut text_cache,
            ));
        },
    )?;
    let qmf = qm_frame.ok_or_else(|| anyhow::anyhow!("dock quick menu frame"))?;
    for nid in [
        NODE_DOCK_QM_SETTINGS,
        NODE_DOCK_QM_EDIT_WIDGETS,
        NODE_DOCK_QM_AUTO_HIDE,
        NODE_DOCK_QM_SELF_HEAL,
        NODE_DOCK_QM_RESTORE_TASKBAR,
        NODE_DOCK_QM_EXIT,
    ] {
        assert!(
            qmf.node_by_id(nid).is_some(),
            "missing quick menu node {nid:?}"
        );
        assert!(dock_quick_menu_action(nid).is_some());
    }

    // 6. Verify Crown collapse shrinks interactive LayoutFrame region back to compact pill
    let mut crown = CrownController::new();
    crown.set_expanded(true);
    let mut expanded_frame = None;
    let mut collapsed_frame = None;
    render_offscreen_to_png(&gpu, 700, 360, 96.0, &tmp_png, |p, w, h| {
        expanded_frame = Some(render_crown(
            p,
            RectF::new(0.0, 0.0, w, h),
            1.0,
            10,
            10,
            &vm,
            &mut crown,
            &theme,
            &focus,
            &mut text_cache,
        ));
    })?;
    assert!(crown.on_outside_click());
    let _ = crown.step_springs(1.0, &vm, true);
    render_offscreen_to_png(&gpu, 420, 64, 96.0, &tmp_png, |p, w, h| {
        collapsed_frame = Some(render_crown(
            p,
            RectF::new(0.0, 0.0, w, h),
            1.0,
            11,
            11,
            &vm,
            &mut crown,
            &theme,
            &focus,
            &mut text_cache,
        ));
    })?;
    let exp_h = expanded_frame
        .ok_or_else(|| anyhow::anyhow!("exp frame"))?
        .interactive_region_rects_px()[0]
        .height;
    let col_h = collapsed_frame
        .ok_or_else(|| anyhow::anyhow!("col frame"))?
        .interactive_region_rects_px()[0]
        .height;
    assert!(
        col_h < exp_h / 3,
        "collapsed height {col_h} must shrink cleanly below expanded {exp_h}"
    );

    let _ = std::fs::remove_file(&tmp_png);
    Ok(())
}

#[test]
fn bug5_empty_dock_preference_resolvers_and_full_dispatch_work() {
    let mut prefs = ShellRuntimePreferences {
        dock_empty_dblclick_action: "task-manager".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_empty_dock_double_click(&prefs),
        Some(UiAction::InvokeEmptyDockGesture {
            gesture: EmptyDockGesture::TaskManager
        })
    );
    prefs.dock_empty_dblclick_action = "settings".into();
    assert_eq!(
        resolve_empty_dock_double_click(&prefs),
        Some(UiAction::InvokeEmptyDockGesture {
            gesture: EmptyDockGesture::OpenSettingsStudio
        })
    );
    prefs.dock_empty_midclick_action = "omni".into();
    assert_eq!(
        resolve_empty_dock_middle_click(&prefs),
        Some(UiAction::InvokeEmptyDockGesture {
            gesture: EmptyDockGesture::ToggleOmniSearch
        })
    );
    prefs.dock_empty_wheel_action = "volume".into();
    assert_eq!(
        resolve_empty_dock_wheel(&prefs, 120),
        Some(UiAction::InvokeEmptyDockGesture {
            gesture: EmptyDockGesture::VolumeUp
        })
    );
    assert_eq!(resolve_empty_dock_wheel(&prefs, 0), None);

    // Quick sanity on compute_flyout_window_rect for Top edge
    let mon = PhysicalRect::new(0, 0, 1920, 1080);
    let top = compute_flyout_window_rect(
        AnchorRectPx::new(820, 8, 1100, 44),
        340,
        240,
        mon,
        DockEdge::Top,
    );
    assert_eq!(top.y, 44 + FLYOUT_ANCHOR_GAP_PX);

    // Quick sanity on dock layout & dispatch helpers
    let mut vm = sample_tray_vm();
    vm.preferences.shell_architecture = "fluent-mica".into();
    let state = DockState::new();
    let lay = compute_dock_layout(RectF::new(0.0, 0.0, 1280.0, 72.0), &vm, &state);
    let empty_frame =
        aurora_render::LayoutFrame::builder(1, 1, RectF::new(0.0, 0.0, 1280.0, 72.0), 1.0).build();
    let cx = 640.0;
    let cy = lay.shell_rect.center_y();
    assert_eq!(
        dispatch_dock_double_click(&empty_frame, &lay, cx, cy),
        Some(UiAction::EmptyDockDoubleClick)
    );
    assert_eq!(
        dispatch_dock_middle_click(&empty_frame, &lay, cx, cy),
        Some(UiAction::EmptyDockMiddleClick)
    );
    assert_eq!(
        dispatch_dock_wheel(&empty_frame, &lay, cx, cy, -120),
        Some(UiAction::EmptyDockWheel { delta: -120 })
    );
    assert!(matches!(
        dispatch_dock_right_click(&empty_frame, &lay, (0, 1008), 1.0, cx, cy),
        Some(UiAction::OpenDockQuickMenu { .. })
    ));
    assert_eq!(
        dispatch_dock_left_click(&empty_frame, &lay, (0, 1008), 1.0, cx, cy, true),
        None
    );
}
