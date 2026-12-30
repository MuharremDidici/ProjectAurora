//! Integration tests & 150% DPI GPU proof-sheet renders for v9.1.4 features:
//! 1. System Tray popover showing ALL 17+ apps in 4-col Icon Grid + List toggle + smooth scroll.
//! 2. All 5 Top Notification Toast styles (`NotificationToastStyle`) in Light & Dark themes.
//! 3. All 5 Dock Status / Control Center trigger styles (`DockStatusStyle`) in Light & Dark themes.

use std::path::PathBuf;

use anyhow::Result;
use aurora_core::{
    BackgroundTrayApp, Color, ColorMode, PhysicalRect, ShellRuntimePreferences,
    SystemToastNotification,
};
use aurora_design::{resolve_theme_by_id, IslandStyleSpec, TypeRole, WindowsSystemPalette};
use aurora_render::{
    render_offscreen_to_png, GpuContext, IconAtlas, RectF, TextAlign, TextLayoutCache,
};
use aurora_ui::{
    anchor::AnchorRectPx,
    crown_toast_styles::{
        draw_toast_content_styled, draw_toast_shell_styled, NotificationToastStyle,
    },
    preferred_size_for_kind, render_crown, render_dock, CrownState, DockEdge, DockState,
    DockStatusStyle, FlyoutKind, FlyoutSurface, FocusManager, IslandToastView, ShellViewModel,
    TrayItemView, NODE_TRAY_VIEW_GRID, NODE_TRAY_VIEW_LIST,
};

fn proof_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join(".reports")
        .join("verify_v914");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn make_tray_apps(count: usize) -> Vec<TrayItemView> {
    let names = [
        "Asus DriverHub",
        "Blitz",
        "ChatGPT",
        "ChatGPT Classic",
        "Discord",
        "Microsoft Teams",
        "MuMuPlayer",
        "Steam",
        "Spotify",
        "OBS Studio",
        "PowerToys",
        "Tailscale",
        "Cloudflare WARP",
        "OneDrive",
        "NVIDIA App",
        "Logi Options+",
        "Bitwarden",
        "Telegram",
        "WhatsApp",
        "Slack",
        "Docker Desktop",
        "Postman",
        "Notion",
        "Figma",
        "VLC",
    ];
    (0..count)
        .map(|i| {
            let name = names.get(i).copied().unwrap_or("Uygulama").to_string();
            let app = BackgroundTrayApp {
                id: format!("tray-{i}"),
                name: name.clone(),
                executable_path: format!("C:\\Apps\\app{i}.exe"),
                process_id: 1000 + i as u32,
                memory_mb: 40 + (i as u64) * 12,
                subtitle: if i % 3 == 0 {
                    "Tepside Aktif".into()
                } else {
                    "Arka Plan".into()
                },
                tooltip: name,
                icon_uid: None,
                icon_guid: None,
                is_promoted: i == 1 || i == 4 || i == 5,
                has_native_tray_icon: true,
                tray_icon_b64: None,
            };
            TrayItemView::from_background_app(app)
        })
        .collect()
}

fn sample_toast() -> IslandToastView {
    IslandToastView {
        notification_id: 42,
        app_name: "Microsoft Teams".into(),
        title: "Yeni Mesaj · Tasarım Ekibi".into(),
        body: "Aurora v9.1.4 sürüm önizlemesi incelemeye hazır.".into(),
    }
}

fn sample_notif(id: i64, app: &str) -> SystemToastNotification {
    SystemToastNotification {
        notification_id: id,
        app_name: app.into(),
        title: "Test".into(),
        body: "Test".into(),
        arrived_at_utc: "2026-12-30T12:00:00Z".into(),
        primary_id: String::new(),
        handler_type: String::new(),
        launch_arguments: String::new(),
        activation_type: String::new(),
    }
}

#[test]
fn system_tray_shows_all_17_apps_in_grid_toggles_to_list_and_scrolls_cleanly() -> Result<()> {
    let gpu = GpuContext::new_warp()?;
    let mut atlas = IconAtlas::new();
    let mut tc = TextLayoutCache::new();
    let focus = FocusManager::default();
    let theme_light = resolve_theme_by_id("solar-ceramic", &WindowsSystemPalette::default(), None);
    let theme_dark =
        resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);

    let mut vm = ShellViewModel {
        tray_items: make_tray_apps(17),
        ..Default::default()
    };
    let mon = PhysicalRect::new(0, 0, 1920, 1080);
    let anchor = AnchorRectPx::new(1760, 1020, 1890, 1072);

    let mut flyout = FlyoutSurface::new();
    let (w, h) = preferred_size_for_kind(&FlyoutKind::SystemTray, &vm);
    assert!(
        w >= 360.0 && h >= 420.0,
        "17 apps need 5-row grid height, got {w}x{h}"
    );
    let _ = flyout.open_anchored(
        FlyoutKind::SystemTray,
        anchor,
        mon,
        DockEdge::Bottom,
        1.5,
        &vm,
    );

    let out = proof_dir();
    let mut frame_light = None;
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("tray_17_grid_light_150dpi.png"),
        |p, vw, vh| {
            frame_light = Some(flyout.render(
                p,
                RectF::new(0.0, 0.0, vw, vh),
                1.5,
                1,
                1,
                &vm,
                &theme_light,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            ));
        },
    )?;
    assert_eq!(
        flyout.tray_row_hits.len(),
        17,
        "All 17 tray apps must be rendered in Grid!"
    );
    assert!(
        flyout.tray_max_scroll_dip <= 0.5,
        "17 apps must fit without scrolling in Grid mode, max_scroll={}",
        flyout.tray_max_scroll_dip
    );
    let fl = frame_light.ok_or_else(|| anyhow::anyhow!("grid frame"))?;
    assert!(fl.node_by_id(NODE_TRAY_VIEW_GRID).is_some());
    assert!(fl.node_by_id(NODE_TRAY_VIEW_LIST).is_some());

    // Dark Grid proof
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("tray_17_grid_dark_150dpi.png"),
        |p, vw, vh| {
            let _ = flyout.render(
                p,
                RectF::new(0.0, 0.0, vw, vh),
                1.5,
                2,
                2,
                &vm,
                &theme_dark,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            );
        },
    )?;

    // Switch to List mode -> verify scroll reveals item 17 cleanly
    let _ = flyout.resolve_panel_action(NODE_TRAY_VIEW_LIST, &vm, (0, 0), 1.5);
    assert!(flyout.tray_list_mode);
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("tray_17_list_top_150dpi.png"),
        |p, vw, vh| {
            let _ = flyout.render(
                p,
                RectF::new(0.0, 0.0, vw, vh),
                1.5,
                3,
                3,
                &vm,
                &theme_light,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            );
        },
    )?;
    assert!(
        flyout.tray_max_scroll_dip > 100.0,
        "List view must be scrollable for 17 apps"
    );
    assert!(flyout.handle_wheel(-1200));
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("tray_17_list_scrolled_150dpi.png"),
        |p, vw, vh| {
            let _ = flyout.render(
                p,
                RectF::new(0.0, 0.0, vw, vh),
                1.5,
                4,
                4,
                &vm,
                &theme_light,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            );
        },
    )?;
    assert!(
        flyout.tray_row_hits.iter().any(|r| r.app_key == "tray-16"),
        "Scrolling List view to bottom must reveal 17th item (tray-16)"
    );

    // 25 items in Grid mode must also scroll cleanly
    let _ = flyout.resolve_panel_action(NODE_TRAY_VIEW_GRID, &vm, (0, 0), 1.5);
    vm.tray_items = make_tray_apps(25);
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("tray_25_grid_scroll_150dpi.png"),
        |p, vw, vh| {
            let _ = flyout.render(
                p,
                RectF::new(0.0, 0.0, vw, vh),
                1.5,
                5,
                5,
                &vm,
                &theme_dark,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            );
        },
    )?;
    assert!(
        flyout.tray_max_scroll_dip > 40.0,
        "25 items in Grid must scroll"
    );
    Ok(())
}

#[test]
fn all_five_notification_toast_styles_render_and_fit_crown_bounds() -> Result<()> {
    let gpu = GpuContext::new_warp()?;
    let mut tc = TextLayoutCache::new();
    let focus = FocusManager::default();
    let spec = IslandStyleSpec::by_id("liquid-pill");
    let toast = sample_toast();
    let out = proof_dir();

    for (theme_id, fname) in [
        ("aurora-glass-dark", "toasts_5styles_dark_150dpi.png"),
        ("solar-ceramic", "toasts_5styles_light_150dpi.png"),
    ] {
        let theme = resolve_theme_by_id(theme_id, &WindowsSystemPalette::default(), None);
        let sheet_w = 500.0_f32;
        let sheet_h = 520.0_f32;
        render_offscreen_to_png(
            &gpu,
            (sheet_w * 1.5).round() as u32,
            (sheet_h * 1.5).round() as u32,
            144.0,
            &out.join(fname),
            |p, vw, vh| {
                let bg = if theme.color_mode == ColorMode::Light {
                    Color::from_hex("#EBE3DC")
                } else {
                    Color::from_hex("#0D121D")
                };
                p.fill_rounded_rect(RectF::new(0.0, 0.0, vw, vh), 0.0, bg);
                let mut y = 20.0_f32;
                for style in NotificationToastStyle::ALL {
                    let (sw, sh) = style.size_dip();
                    assert!(
                        sw <= 452.0 && sh <= 72.0,
                        "style {style:?} exceeds Crown bounds: {sw}x{sh}"
                    );
                    let prefs = ShellRuntimePreferences {
                        notification_toast_style: style.as_str().into(),
                        ..Default::default()
                    };
                    p.draw_text_role(
                        style.display_name_tr(),
                        RectF::new(28.0, y, 360.0, 16.0),
                        TypeRole::Caption,
                        theme.text_secondary,
                        TextAlign::Left,
                        true,
                        false,
                        1.5,
                        &mut tc,
                    );
                    y += 18.0;
                    let r = RectF::new((vw - sw) * 0.5, y, sw, sh);
                    let mut fb = aurora_render::LayoutFrame::builder(
                        1,
                        1,
                        RectF::new(0.0, 0.0, vw, vh),
                        1.5,
                    );
                    draw_toast_shell_styled(p, r, spec, &prefs, &theme, &mut fb);
                    draw_toast_content_styled(p, r, &toast, &prefs, &theme, 1.5, &mut tc);
                    y += sh + 16.0;
                }
            },
        )?;

        for style in NotificationToastStyle::ALL {
            let mut vm = ShellViewModel::default();
            vm.preferences.notification_toast_style = style.as_str().into();
            vm.active_island_toast = Some(toast.clone());
            let mut crown = CrownState::new();
            let _ = crown.step_springs(1.0, &vm, true);
            let mut got_shell = None;
            render_offscreen_to_png(
                &gpu,
                456,
                80,
                96.0,
                &out.join("_tmp_crown_check.png"),
                |p, w, h| {
                    let f = render_crown(
                        p,
                        RectF::new(0.0, 0.0, w, h),
                        1.0,
                        1,
                        1,
                        &vm,
                        &mut crown,
                        &theme,
                        &focus,
                        &mut tc,
                    );
                    got_shell = f.opaque_shells().first().copied();
                },
            )?;
            let sh = got_shell.ok_or_else(|| anyhow::anyhow!("crown toast shell missing"))?;
            assert!(
                sh.y >= 8.0 && sh.bottom() <= 80.0,
                "style {style:?} clipped: {sh:?}"
            );
        }
    }
    let _ = std::fs::remove_file(out.join("_tmp_crown_check.png"));
    Ok(())
}

#[test]
fn all_five_dock_status_styles_render_with_charging_battery_and_unread() -> Result<()> {
    let gpu = GpuContext::new_warp()?;
    let mut atlas = IconAtlas::new();
    let mut tc = TextLayoutCache::new();
    let focus = FocusManager::default();
    let out = proof_dir();

    for (theme_id, fname) in [
        ("aurora-glass-dark", "dock_status_5styles_dark_150dpi.png"),
        ("solar-ceramic", "dock_status_5styles_light_150dpi.png"),
    ] {
        let theme = resolve_theme_by_id(theme_id, &WindowsSystemPalette::default(), None);
        let sheet_w = 420.0_f32;
        let sheet_h = 460.0_f32;
        render_offscreen_to_png(
            &gpu,
            (sheet_w * 1.5).round() as u32,
            (sheet_h * 1.5).round() as u32,
            144.0,
            &out.join(fname),
            |p, vw, vh| {
                let bg = if theme.color_mode == ColorMode::Light {
                    Color::from_hex("#EBE3DC")
                } else {
                    Color::from_hex("#0D121D")
                };
                p.fill_rounded_rect(RectF::new(0.0, 0.0, vw, vh), 0.0, bg);
                let mut y = 16.0_f32;
                for style in DockStatusStyle::ALL {
                    let mut vm = ShellViewModel::default();
                    vm.preferences.dock_status_style = style.as_str().into();
                    vm.preferences.dock_bar_layout = "FullWidth".into();
                    vm.quick_controls.wifi_connected = true;
                    vm.quick_controls.wifi_enabled = true;
                    vm.metrics.battery_present = true;
                    vm.metrics.battery_percent = 78;
                    vm.metrics.is_charging = true;
                    vm.notifications.push(sample_notif(1, "Teams"));
                    vm.notifications.push(sample_notif(2, "Mail"));
                    vm.notifications.push(sample_notif(3, "Discord"));
                    p.draw_text_role(
                        style.display_name_tr(),
                        RectF::new(16.0, y, 300.0, 16.0),
                        TypeRole::Caption,
                        theme.text_secondary,
                        TextAlign::Left,
                        true,
                        false,
                        1.5,
                        &mut tc,
                    );
                    y += 18.0;
                    let dock_vp = RectF::new(12.0, y, 396.0, 56.0);
                    let dstate = DockState::new();
                    let _ = render_dock(
                        p,
                        dock_vp,
                        1.5,
                        1,
                        1,
                        &vm,
                        &dstate,
                        &theme,
                        &focus,
                        &mut atlas,
                        gpu.device_generation(),
                        &mut tc,
                    );
                    y += 68.0;
                }
            },
        )?;
    }
    Ok(())
}
