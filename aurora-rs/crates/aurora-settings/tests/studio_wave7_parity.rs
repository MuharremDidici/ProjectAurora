//! Wave 7 integration & headless GPU tests for `aurora-settings`:
//! - All 7 new/upgraded `StudioCommand` variants (`SetDockBarLayout`, `SetDockHubStyle`,
//!   `SetDockIndicatorStyle`, `SetDockHoverStyle`, `SetDockWidgetZone`,
//!   `ToggleDesktopWidgetsEdit`, `SetWidgetsLocked`)
//! - Full `StudioState::from_preferences` + `hydrate_dock_widget_zones` round-trip (preserving
//!   `"line"` indicator, `"scale"` hover, `"Unified"`/`"FullWidth"` layout, and migrating legacy
//!   `"before-apps"`/`"after-apps"` zones!)
//! - Headless GPU render across ALL 21 Dock architectures, 3 Bar Layouts, AppBar WorkArea
//!   ON/OFF status banner, and 4-Zone Dock Widget pills + Desktop Edit Mode bar
//! - Bilingual Turkish/English search index deep-jump verification.

use anyhow::Result;
use aurora_core::{DesktopWidgetInstance, DockWidgetConfig, ShellRuntimePreferences};
use aurora_design::DockStyleSpec;
use aurora_render::{render_offscreen_rgba, GpuContext, IconAtlas, RectF, TextLayoutCache};
use aurora_settings::{
    desktop_widget_variant_options, render_studio_frame, search_settings, DockSubTab, PrefToggleId,
    StudioCommand, StudioHitTarget, StudioSection, StudioState, WidgetGalleryFilter,
    DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};

#[test]
fn wave7_preferences_and_dock_widget_zones_hydrate_faithfully() {
    let prefs = ShellRuntimePreferences {
        dock_bar_layout: "Unified".into(),
        dock_hub_style: "cards".into(),
        dock_indicator_style: "line".into(),
        dock_hover_style: "scale".into(),
        widgets_locked: true,
        reserve_dock_work_area: Some(false),
        ..Default::default()
    };

    let mut state = StudioState::from_preferences(
        &prefs,
        "aurora-glass-dark",
        &["clock".into(), "media".into(), "weather".into()],
    );
    assert_eq!(state.dock_bar_layout, "Unified");
    assert_eq!(state.prefs.dock_bar_layout, "Unified");
    assert_eq!(state.dock_hub_style, "cards");
    assert_eq!(state.prefs.dock_hub_style, "cards");
    assert_eq!(state.dock_indicator_style, "line");
    assert_eq!(state.prefs.dock_indicator_style, "line");
    assert_eq!(state.dock_hover_style, "scale");
    assert_eq!(state.prefs.dock_hover_style, "scale");
    assert!(state.widgets_locked);
    assert!(state.prefs.widgets_locked);
    assert!(state.pref_value(PrefToggleId::WidgetsLocked));

    // Hydrate persisted DockWidgetConfig entries including legacy before-apps / after-apps zones
    let persisted = vec![
        DockWidgetConfig {
            id: "dw-media".into(),
            kind: "media".into(),
            slot: "left".into(),
            zone: "before-apps".into(),
            order: 0,
            variant: "studio-bar".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
        DockWidgetConfig {
            id: "dw-weather".into(),
            kind: "weather".into(),
            slot: "right".into(),
            zone: "after-apps".into(),
            order: 1,
            variant: "studio".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
        DockWidgetConfig {
            id: "dw-clock".into(),
            kind: "clock".into(),
            slot: "right".into(),
            zone: "far-right".into(),
            order: 0,
            variant: "editorial-2line".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
    ];
    state.hydrate_dock_widget_zones(&persisted);
    assert_eq!(state.dock_widget_zone("media"), "apps-left");
    assert_eq!(state.dock_widget_zone("weather"), "apps-right");
    assert_eq!(state.dock_widget_zone("clock"), "far-right");

    // Verify FullWidth hydration too
    let fw_prefs = ShellRuntimePreferences {
        dock_bar_layout: "FullWidth".into(),
        ..Default::default()
    };
    let fw_state = StudioState::from_preferences(&fw_prefs, "aurora-glass-dark", &[])
        .with_dock_widget_zones([("clock", "far-left")]);
    assert_eq!(fw_state.dock_bar_layout, "FullWidth");
    assert_eq!(fw_state.dock_widget_zone("clock"), "far-left");
}

#[test]
fn wave7_hit_actions_emit_all_new_typed_studio_commands() -> Result<()> {
    let mut state = StudioState::default();
    let _ = state.drain_commands();

    let clock_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|w| w.id == "clock")
        .ok_or_else(|| anyhow::anyhow!("clock missing from catalog"))? as u16;
    let media_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|w| w.id == "media")
        .ok_or_else(|| anyhow::anyhow!("media missing from catalog"))? as u16;

    let targets = [
        StudioHitTarget::SetDockBarLayout(0),
        StudioHitTarget::SetDockBarLayout(1),
        StudioHitTarget::SetDockBarLayout(2),
        StudioHitTarget::SetHubStyle(0),
        StudioHitTarget::SetHubStyle(1),
        StudioHitTarget::SetHubStyle(2),
        StudioHitTarget::SetHubStyle(3),
        StudioHitTarget::SetDockIndicatorStyle(0),
        StudioHitTarget::SetDockIndicatorStyle(1),
        StudioHitTarget::SetDockIndicatorStyle(2),
        StudioHitTarget::SetDockIndicatorStyle(3),
        StudioHitTarget::SetDockHoverStyle(0),
        StudioHitTarget::SetDockHoverStyle(1),
        StudioHitTarget::SetDockHoverStyle(2),
        StudioHitTarget::SetDockHoverStyle(3),
        StudioHitTarget::SetDockWidgetZone {
            widget_idx: clock_idx,
            zone_idx: 0,
        },
        StudioHitTarget::SetDockWidgetZone {
            widget_idx: media_idx,
            zone_idx: 1,
        },
        StudioHitTarget::SetDockWidgetZone {
            widget_idx: media_idx,
            zone_idx: 2,
        },
        StudioHitTarget::SetDockWidgetZone {
            widget_idx: clock_idx,
            zone_idx: 3,
        },
        StudioHitTarget::TogglePref(PrefToggleId::WidgetsLocked),
        StudioHitTarget::ToggleDesktopWidgetsEdit,
        StudioHitTarget::TogglePref(PrefToggleId::WidgetsLocked),
    ];

    for t in targets {
        assert!(
            state.apply_hit_action(t.to_hit_action(), 0.0, 0.0, RectF::default()),
            "hit target {t:?} must be handled"
        );
    }

    let cmds = state.drain_commands();
    assert!(cmds.contains(&StudioCommand::SetDockBarLayout("Split3Zone".into())));
    assert!(cmds.contains(&StudioCommand::SetDockBarLayout("Unified".into())));
    assert!(cmds.contains(&StudioCommand::SetDockBarLayout("FullWidth".into())));

    assert!(cmds.contains(&StudioCommand::SetDockHubStyle("cards".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHubStyle("fan3d".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHubStyle("dendritic".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHubStyle("radial".into())));

    assert!(cmds.contains(&StudioCommand::SetDockIndicatorStyle("glow".into())));
    assert!(cmds.contains(&StudioCommand::SetDockIndicatorStyle("dot".into())));
    assert!(cmds.contains(&StudioCommand::SetDockIndicatorStyle("pill".into())));
    assert!(cmds.contains(&StudioCommand::SetDockIndicatorStyle("line".into())));

    assert!(cmds.contains(&StudioCommand::SetDockHoverStyle("lift".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHoverStyle("wave".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHoverStyle("glow".into())));
    assert!(cmds.contains(&StudioCommand::SetDockHoverStyle("scale".into())));

    assert!(cmds.contains(&StudioCommand::SetDockWidgetZone {
        widget_id: "clock".into(),
        zone: "far-left".into(),
    }));
    assert!(cmds.contains(&StudioCommand::SetDockWidgetZone {
        widget_id: "media".into(),
        zone: "apps-left".into(),
    }));
    assert!(cmds.contains(&StudioCommand::SetDockWidgetZone {
        widget_id: "media".into(),
        zone: "apps-right".into(),
    }));
    assert!(cmds.contains(&StudioCommand::SetDockWidgetZone {
        widget_id: "clock".into(),
        zone: "far-right".into(),
    }));
    assert!(cmds.contains(&StudioCommand::ToggleDesktopWidgetsEdit));
    assert!(cmds.contains(&StudioCommand::SetWidgetsLocked(true)));
    assert_eq!(state.dock_widget_zone("clock"), "far-right");
    assert_eq!(state.dock_widget_zone("media"), "apps-right");
    assert!(state.desktop_widgets_edit_active);
    Ok(())
}

#[test]
fn wave7_search_index_finds_bar_layout_indicators_hover_and_widget_zones() -> Result<()> {
    for (query, expected_id, expected_sec) in [
        ("tek gövde", "dock-bar-layout", StudioSection::DockAndShell),
        ("3 ada", "dock-bar-layout", StudioSection::DockAndShell),
        ("prizma yay", "dock-hub-style", StudioSection::DockAndShell),
        (
            "parıltı",
            "dock-indicator-style",
            StudioSection::DockAndShell,
        ),
        ("yükselme", "dock-hover-style", StudioSection::DockAndShell),
        ("whatsapp", "reserve-workarea", StudioSection::DockAndShell),
        (
            "sürükle",
            "widgets-desktop-edit",
            StudioSection::WidgetsGallery,
        ),
        ("kilitle", "widgets-locked", StudioSection::WidgetsGallery),
        (
            "en sağ",
            "widgets-dock-zones",
            StudioSection::WidgetsGallery,
        ),
    ] {
        let hits = search_settings(query);
        assert!(
            hits.iter().any(|m| m.entry.setting_id == expected_id),
            "query '{query}' did not match '{expected_id}' (got {:?})",
            hits.iter().map(|m| m.entry.setting_id).collect::<Vec<_>>()
        );
        let top = hits
            .iter()
            .find(|m| m.entry.setting_id == expected_id)
            .ok_or_else(|| anyhow::anyhow!("expected search match for {expected_id}"))?;
        assert_eq!(top.entry.section, expected_sec);
    }

    // Verify search jump routes dock-bar-layout to DesignStyle and dock-indicator-style to LayoutAndBehavior
    let mut state = StudioState::default();
    state.set_search_query("bölme düzeni".into());
    assert!(state.apply_hit_action(
        StudioHitTarget::SearchResult(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::DockAndShell);
    assert_eq!(state.dock_sub_tab, DockSubTab::DesignStyle);

    state.set_search_query("parıltı".into());
    assert!(state.apply_hit_action(
        StudioHitTarget::SearchResult(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::DockAndShell);
    assert_eq!(state.dock_sub_tab, DockSubTab::LayoutAndBehavior);
    Ok(())
}

#[test]
fn wave7_headless_gpu_renders_all_21_architectures_3_layouts_and_4zone_widgets() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();

    // 1. Render Dock & Shell DesignStyle with filter=Tümü (21) across all 3 bar layouts
    let mut state = StudioState::default();
    state.set_section(StudioSection::DockAndShell);
    state.set_dock_sub_tab(DockSubTab::DesignStyle);
    state.arch_filter = 1; // Tümü (21)

    for (idx, layout_mode) in ["Split3Zone", "Unified", "FullWidth"].iter().enumerate() {
        state.dock_bar_layout = (*layout_mode).to_string();
        state.prefs.dock_bar_layout = (*layout_mode).to_string();
        state.prefs.shell_architecture = DockStyleSpec::all()[idx * 7].id.to_string();
        let mut nodes = 0usize;
        let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
            let f = render_studio_frame(
                p,
                dw,
                dh,
                1.0,
                dev_gen,
                true,
                &mut state,
                &mut text_cache,
                &mut atlas,
            );
            nodes = f.nodes().len();
        })?;
        // 3 bar layout buttons + 5 filter pills + 21 architecture cards + chrome
        assert!(
            nodes >= 35,
            "bar layout {layout_mode} emitted {nodes} nodes"
        );
    }

    // 2. Render LayoutAndBehavior with ReserveWorkArea ON and OFF
    state.set_dock_sub_tab(DockSubTab::LayoutAndBehavior);
    for reserve in [true, false] {
        state.prefs.reserve_dock_work_area = Some(reserve);
        let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
            let _ = render_studio_frame(
                p,
                dw,
                dh,
                1.0,
                dev_gen,
                true,
                &mut state,
                &mut text_cache,
                &mut atlas,
            );
        })?;
    }

    // 3. Render WidgetsGallery with 4 enabled Dock widgets -> verifies 4-zone pill nodes & edit bar
    state.set_section(StudioSection::WidgetsGallery);
    let mut widget_nodes = 0usize;
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let f = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
        widget_nodes = f.nodes().len();
    })?;
    assert!(
        widget_nodes >= 40,
        "WidgetsGallery emitted too few interactive nodes: {widget_nodes}"
    );
    Ok(())
}

#[test]
fn wave8_desktop_skins_dock_variants_and_reorder_commands_and_hydration_work() -> Result<()> {
    let mut state = StudioState::from_preferences(
        &ShellRuntimePreferences::default(),
        "aurora-glass-dark",
        &[
            "clock".into(),
            "volume-slider".into(),
            "brightness-slider".into(),
            "system".into(),
        ],
    );
    assert_eq!(state.desktop_widget_skin, "clear-crystal");
    assert_eq!(state.dock_widget_variant("clock"), "default");

    // 1. Hydrate desktop skin + dock widget zones & variants cleanly alongside each other
    state.hydrate_desktop_skin("neon-hud");
    assert_eq!(state.desktop_widget_skin, "neon-hud");
    state.hydrate_desktop_skin("braun");
    assert_eq!(state.desktop_widget_skin, "hardware-dial");

    let persisted = vec![
        DockWidgetConfig {
            id: "dw-clock".into(),
            kind: "clock".into(),
            slot: "right".into(),
            zone: "far-right".into(),
            order: 0,
            variant: "seconds".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
        DockWidgetConfig {
            id: "dw-vol".into(),
            kind: "volume-slider".into(),
            slot: "right".into(),
            zone: "after-apps".into(),
            order: 1,
            variant: "pill".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
        DockWidgetConfig {
            id: "dw-sys".into(),
            kind: "system".into(),
            slot: "left".into(),
            zone: "far-left".into(),
            order: 0,
            variant: "sparkline".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
        DockWidgetConfig {
            id: "dw-bright".into(),
            kind: "brightness-slider".into(),
            slot: "right".into(),
            zone: "after-apps".into(),
            order: 2,
            variant: "bar".into(), // legacy default folds to canonical "default"
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        },
    ];
    state.hydrate_dock_widget_zones(&persisted);
    state.hydrate_dock_widget_variants(&persisted);
    assert_eq!(state.dock_widget_zone("volume-slider"), "apps-right");
    assert_eq!(state.dock_widget_variant("clock"), "seconds");
    assert_eq!(state.dock_widget_variant("volume-slider"), "pill");
    assert_eq!(state.dock_widget_variant("system"), "sparkline");
    assert_eq!(state.dock_widget_variant("brightness-slider"), "default");

    // 2. Hit actions emit SetDesktopWidgetSkin (all 6), SetDockWidgetVariant, MoveDockWidgetOrder
    let _ = state.drain_commands();
    let clock_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|w| w.id == "clock")
        .ok_or_else(|| anyhow::anyhow!("clock missing"))? as u16;
    let vol_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|w| w.id == "volume-slider")
        .ok_or_else(|| anyhow::anyhow!("volume-slider missing"))? as u16;

    for skin_idx in 0u8..6 {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetDesktopWidgetSkin(skin_idx).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
    }
    assert!(state.apply_hit_action(
        StudioHitTarget::SetDockWidgetVariant {
            widget_idx: clock_idx,
            variant_idx: 3, // "large"
        }
        .to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.apply_hit_action(
        StudioHitTarget::SetDockWidgetVariant {
            widget_idx: vol_idx,
            variant_idx: 1, // "compact"
        }
        .to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.apply_hit_action(
        StudioHitTarget::MoveDockWidgetOrder {
            widget_idx: vol_idx,
            delta: -1,
        }
        .to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.apply_hit_action(
        StudioHitTarget::MoveDockWidgetOrder {
            widget_idx: clock_idx,
            delta: 1,
        }
        .to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));

    let cmds = state.drain_commands();
    for expected_skin in [
        "clear-crystal",
        "liquid-glass",
        "porcelain-matte",
        "frameless",
        "hardware-dial",
        "neon-hud",
    ] {
        assert!(
            cmds.contains(&StudioCommand::SetDesktopWidgetSkin(expected_skin.into())),
            "missing SetDesktopWidgetSkin({expected_skin})"
        );
    }
    assert!(cmds.contains(&StudioCommand::SetDockWidgetVariant {
        widget_id: "clock".into(),
        variant: "large".into(),
    }));
    assert!(cmds.contains(&StudioCommand::SetDockWidgetVariant {
        widget_id: "volume-slider".into(),
        variant: "compact".into(),
    }));
    assert!(cmds.contains(&StudioCommand::MoveDockWidgetOrder {
        widget_id: "volume-slider".into(),
        delta: -1,
    }));
    assert!(cmds.contains(&StudioCommand::MoveDockWidgetOrder {
        widget_id: "clock".into(),
        delta: 1,
    }));
    assert_eq!(state.desktop_widget_skin, "neon-hud");
    assert_eq!(state.dock_widget_variant("clock"), "large");
    assert_eq!(state.dock_widget_variant("volume-slider"), "compact");

    // 3. Search index resolves Masaüstü Widget Teması, Varyant, Stil, Sırala
    for (query, expected_id) in [
        ("Masaüstü Widget Teması", "widgets-desktop-skin"),
        ("Neon HUD", "widgets-desktop-skin"),
        ("Varyant", "widgets-dock-variants"),
        ("Stil", "widgets-dock-variants"),
        ("Sırala", "widgets-dock-variants"),
    ] {
        let hits = search_settings(query);
        assert!(
            hits.iter().any(|m| m.entry.setting_id == expected_id),
            "query '{query}' did not match '{expected_id}'"
        );
    }

    // 4. Headless GPU render across 1040, 820, and 680 breakpoints verifies 6 skin pills + stil + reorder arrows
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    state.set_section(StudioSection::WidgetsGallery);

    for (w, h) in [(1040.0_f32, 740.0_f32), (820.0, 680.0), (680.0, 620.0)] {
        let mut nodes_len = 0usize;
        let _ = render_offscreen_rgba(&gpu, w as u32, h as u32, 96.0, |p, dw, dh| {
            let f = render_studio_frame(
                p,
                dw,
                dh,
                1.0,
                dev_gen,
                true,
                &mut state,
                &mut text_cache,
                &mut atlas,
            );
            nodes_len = f.nodes().len();
        })?;
        // 6 desktop skin pills + edit/lock + filter pills + 4 enabled widgets * (toggle + 4 zones + stil + 2 arrows)
        assert!(
            nodes_len >= 55,
            "WidgetsGallery at {w}x{h} emitted too few nodes: {nodes_len}"
        );
    }
    Ok(())
}

#[test]
fn wave9_dock_pinned_folders_hydration_commands_and_gpu_layout() -> Result<()> {
    // 1. Hydrates deduplicated folder paths from prefs.dock_folder_paths
    let prefs = ShellRuntimePreferences {
        dock_folder_paths: Some(vec![
            r" C:\Users\Demo\Projeler ".into(),
            "".into(),
            r"c:\users\demo\projeler".into(), // case-insensitive duplicate ignored
            r"D:\Belgeler\İndirilenler".into(),
        ]),
        ..Default::default()
    };
    let mut state = StudioState::from_preferences(&prefs, "aurora-glass-dark", &[]);
    assert_eq!(
        state.dock_folders,
        vec![
            r"C:\Users\Demo\Projeler".to_string(),
            r"D:\Belgeler\İndirilenler".to_string(),
        ]
    );
    assert_eq!(
        state.prefs.dock_folder_paths.as_deref(),
        Some(state.dock_folders.as_slice())
    );

    // 2. Clicking `+ Klasör Ekle...` emits StudioCommand::AddDockFolder
    let _ = state.drain_commands();
    assert!(state.apply_hit_action(
        StudioHitTarget::AddDockFolder.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.drain_commands(), vec![StudioCommand::AddDockFolder]);

    // 3. Headless GPU render in Dock & Shell -> LayoutAndBehavior emits AddDockFolder + RemoveDockFolder(0..2)
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    state.set_section(StudioSection::DockAndShell);
    state.set_dock_sub_tab(DockSubTab::LayoutAndBehavior);

    let mut found_add = false;
    let mut remove_ids = Vec::new();
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let f = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
        for n in f.nodes() {
            match StudioHitTarget::from_hit_action(n.action) {
                Some(StudioHitTarget::AddDockFolder) => found_add = true,
                Some(StudioHitTarget::RemoveDockFolder(i)) => remove_ids.push(i),
                _ => {}
            }
        }
    })?;
    assert!(
        found_add,
        "expected AddDockFolder button node in LayoutAndBehavior"
    );
    assert_eq!(remove_ids, vec![0, 1]);

    // 4. Clicking `Kaldır` on index 0 removes it from state + prefs and emits RemoveDockFolder(path)
    assert!(state.apply_hit_action(
        StudioHitTarget::RemoveDockFolder(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(
        state.drain_commands(),
        vec![StudioCommand::RemoveDockFolder(
            r"C:\Users\Demo\Projeler".into()
        )]
    );
    assert_eq!(
        state.dock_folders,
        vec![r"D:\Belgeler\İndirilenler".to_string()]
    );

    // Removing the last folder clears prefs.dock_folder_paths to None cleanly
    assert!(state.apply_hit_action(
        StudioHitTarget::RemoveDockFolder(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.dock_folders.is_empty());
    assert!(state.prefs.dock_folder_paths.is_none());

    // 5. hydrate_dock_folders replaces folders cleanly and empty state renders without error
    state.hydrate_dock_folders(&[r"E:\Arşiv".into()]);
    assert_eq!(state.dock_folders, vec![r"E:\Arşiv".to_string()]);
    state.hydrate_dock_folders(&[]);
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
    })?;
    Ok(())
}

#[test]
fn wave10_desktop_23_widgets_variants_hydration_search_and_gpu_render() -> Result<()> {
    // 1. Verify all 23 Desktop Widgets (including the 4 new flagship widgets) and filter label
    assert_eq!(DESKTOP_WIDGET_CATALOG.len(), 23);
    assert_eq!(WidgetGalleryFilter::Desktop19.label_tr(), "Masaüstü (23)");
    for kind in [
        "media",
        "clock",
        "weather",
        "system",
        "world-clock-desk",
        "storage-desk",
        "network-desk",
        "habits-desk",
    ] {
        assert!(
            DESKTOP_WIDGET_CATALOG.iter().any(|e| e.id == kind),
            "expected desktop widget `{kind}` in DESKTOP_WIDGET_CATALOG"
        );
    }

    // 2. Verify all 5 pro Media styles + Clock/Weather/System Desktop variants
    let media_opts = desktop_widget_variant_options("media");
    assert_eq!(media_opts.len(), 5);
    assert_eq!(
        media_opts.iter().map(|&(id, _)| id).collect::<Vec<_>>(),
        vec![
            "default",
            "vinyl",
            "artwork-hero",
            "minimal-wave",
            "cassette"
        ]
    );
    assert!(media_opts[0].1.contains("Stüdyo Cam"));
    assert_eq!(media_opts[1].1, "Vinil Pikap");
    assert_eq!(media_opts[2].1, "Albüm Vitrin");
    assert_eq!(media_opts[3].1, "Minimal Dalga");
    assert_eq!(media_opts[4].1, "Braun Kaset");

    // 3. Hydrate DesktopWidgetInstance variants & mounted set (including legacy alias folding)
    let mut state = StudioState::default();
    assert!(state.enabled_desktop_widgets.contains("media"));
    assert!(state.enabled_desktop_widgets.contains("clock"));
    assert!(!state.enabled_desktop_widgets.contains("world-clock-desk"));
    assert_eq!(state.desktop_widget_variant("media"), "default");
    let mk_inst = |id: &str, kind: &str, variant: &str| DesktopWidgetInstance {
        id: id.into(),
        kind: kind.into(),
        variant: variant.into(),
        skin: "clear-crystal".into(),
        size: "M".into(),
        x: 40,
        y: 40,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: None,
        photo_path: None,
        countdown_title: None,
        countdown_date: None,
    };
    state.hydrate_desktop_widget_variants(&[
        mk_inst("w-media", "media", "cassette"),
        mk_inst("w-clock", "clock", "braun-pro"),
        mk_inst("w-weather", "weather", "compact"),
        mk_inst("w-system", "system", "rings"),
        mk_inst("w-world", "world-clock-desk", "digital"),
        mk_inst("w-batt", "battery", "bars"),
    ]);
    assert!(state.enabled_desktop_widgets.contains("media"));
    assert!(state.enabled_desktop_widgets.contains("world-clock-desk"));
    assert!(!state.enabled_desktop_widgets.contains("daily-brief"));
    assert!(!state.enabled_desktop_widgets.contains("storage-desk"));
    assert_eq!(state.desktop_widget_variant("media"), "cassette");
    assert_eq!(state.desktop_widget_variant("clock"), "analog");
    assert_eq!(state.desktop_widget_variant("weather"), "compact");
    assert_eq!(state.desktop_widget_variant("system"), "rings");
    assert_eq!(state.desktop_widget_variant("world-clock-desk"), "digital");
    assert_eq!(state.desktop_widget_variant("battery"), "bars");
    assert_eq!(state.desktop_widget_variant("habits-desk"), "default");
    assert_eq!(state.desktop_widget_variant("calendar"), "today");

    // 3b. Individual Desktop Widget ON/OFF toggles emit StudioCommand::ToggleDesktopWidget
    let _ = state.drain_commands();
    for new_kind in [
        "world-clock-desk",
        "storage-desk",
        "network-desk",
        "habits-desk",
    ] {
        let idx = DESKTOP_WIDGET_CATALOG
            .iter()
            .position(|e| e.id == new_kind)
            .ok_or_else(|| anyhow::anyhow!("{new_kind} missing"))? as u16;
        let was_on = state.enabled_desktop_widgets.contains(new_kind);
        assert!(state.apply_hit_action(
            StudioHitTarget::ToggleDesktopWidget(idx).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
        assert_eq!(state.enabled_desktop_widgets.contains(new_kind), !was_on);
        assert!(state.apply_hit_action(
            StudioHitTarget::ToggleDesktopWidget(idx).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
        assert_eq!(state.enabled_desktop_widgets.contains(new_kind), was_on);
    }
    let toggle_cmds = state.drain_commands();
    for new_kind in [
        "world-clock-desk",
        "storage-desk",
        "network-desk",
        "habits-desk",
    ] {
        assert!(
            toggle_cmds.contains(&StudioCommand::ToggleDesktopWidget {
                widget_id: new_kind.into(),
                enabled: true,
            }),
            "missing ToggleDesktopWidget({new_kind}, true)"
        );
        assert!(
            toggle_cmds.contains(&StudioCommand::ToggleDesktopWidget {
                widget_id: new_kind.into(),
                enabled: false,
            }),
            "missing ToggleDesktopWidget({new_kind}, false)"
        );
    }

    // Setting a variant on an unmounted desktop widget auto-enables it in enabled_desktop_widgets
    assert!(!state.enabled_desktop_widgets.contains("storage-desk"));
    state.set_desktop_widget_variant("storage-desk", "compact");
    assert!(state.enabled_desktop_widgets.contains("storage-desk"));
    assert_eq!(state.desktop_widget_variant("storage-desk"), "compact");

    // 4. Cycling SetDesktopWidgetVariant hit targets emits typed StudioCommand::SetDesktopWidgetVariant
    let _ = state.drain_commands();
    let media_idx = DESKTOP_WIDGET_CATALOG
        .iter()
        .position(|e| e.id == "media")
        .ok_or_else(|| anyhow::anyhow!("media missing"))? as u16;
    let clock_idx = DESKTOP_WIDGET_CATALOG
        .iter()
        .position(|e| e.id == "clock")
        .ok_or_else(|| anyhow::anyhow!("clock missing"))? as u16;

    for v_idx in 0u8..5 {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetDesktopWidgetVariant {
                widget_idx: media_idx,
                variant_idx: v_idx,
            }
            .to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
    }
    assert!(state.apply_hit_action(
        StudioHitTarget::SetDesktopWidgetVariant {
            widget_idx: clock_idx,
            variant_idx: 2, // word-clock
        }
        .to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));

    let cmds = state.drain_commands();
    for expected in [
        "default",
        "vinyl",
        "artwork-hero",
        "minimal-wave",
        "cassette",
    ] {
        assert!(
            cmds.contains(&StudioCommand::SetDesktopWidgetVariant {
                widget_id: "media".into(),
                variant: expected.into(),
            }),
            "missing SetDesktopWidgetVariant(media, {expected})"
        );
    }
    assert!(cmds.contains(&StudioCommand::SetDesktopWidgetVariant {
        widget_id: "clock".into(),
        variant: "word-clock".into(),
    }));
    assert_eq!(state.desktop_widget_variant("media"), "cassette");
    assert_eq!(state.desktop_widget_variant("clock"), "word-clock");

    // 5. Turkish search hits resolve media styles and all 4 new flagship Desktop Widgets
    for (query, expected_id) in [
        ("Vinil", "widgets-desktop-media-styles"),
        ("Kaset", "widgets-desktop-media-styles"),
        ("Dünya Saatleri", "widgets-desktop-world-clock"),
        ("Depolama", "widgets-desktop-storage"),
        ("Alışkanlık", "widgets-desktop-habits"),
    ] {
        let hits = search_settings(query);
        assert!(
            hits.iter().any(|m| m.entry.setting_id == expected_id
                && m.entry.section == StudioSection::WidgetsGallery),
            "query '{query}' did not match '{expected_id}' (got {:?})",
            hits.iter().map(|m| m.entry.setting_id).collect::<Vec<_>>()
        );
    }

    // Search deep-jump switches directly to Widget Galerisi -> Masaüstü (23)
    state.set_search_query("Vinil".into());
    assert!(state.apply_hit_action(
        StudioHitTarget::SearchResult(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::WidgetsGallery);
    assert_eq!(state.widget_filter, WidgetGalleryFilter::Desktop19);

    // 6. Headless GPU render across 1040, 820, and 680 breakpoints emits Desktop Stil pills
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    for (w, h) in [(1040.0_f32, 740.0_f32), (820.0, 680.0), (680.0, 620.0)] {
        let mut desktop_variant_nodes = 0usize;
        let mut desktop_toggle_nodes = 0usize;
        let _ = render_offscreen_rgba(&gpu, w as u32, h as u32, 96.0, |p, dw, dh| {
            let f = render_studio_frame(
                p,
                dw,
                dh,
                1.0,
                dev_gen,
                true,
                &mut state,
                &mut text_cache,
                &mut atlas,
            );
            desktop_variant_nodes = f
                .nodes()
                .iter()
                .filter(|n| {
                    matches!(
                        StudioHitTarget::from_hit_action(n.action),
                        Some(StudioHitTarget::SetDesktopWidgetVariant { .. })
                    )
                })
                .count();
            desktop_toggle_nodes = f
                .nodes()
                .iter()
                .filter(|n| {
                    matches!(
                        StudioHitTarget::from_hit_action(n.action),
                        Some(StudioHitTarget::ToggleDesktopWidget(_))
                    )
                })
                .count();
        })?;
        // All 23 multi-variant Desktop widgets emit Stil cycle buttons
        let expected_multi = DESKTOP_WIDGET_CATALOG
            .iter()
            .filter(|e| desktop_widget_variant_options(e.id).len() > 1)
            .count();
        assert_eq!(expected_multi, 23);
        assert_eq!(
            desktop_variant_nodes, expected_multi,
            "expected {expected_multi} Desktop Stil buttons at {w}x{h}, got {desktop_variant_nodes}"
        );
        assert_eq!(
            desktop_toggle_nodes, 23,
            "expected 23 individual ToggleDesktopWidget switches at {w}x{h}, got {desktop_toggle_nodes}"
        );
    }
    Ok(())
}

#[test]
fn wave11_preset_sync_desktop_toggles_zero_shift_and_6_dock_media_styles() -> Result<()> {
    use aurora_settings::{
        canonical_desktop_widget_variant, dock_widget_variant_options, DESKTOP_PRESETS,
    };
    use std::collections::BTreeSet;

    // 1. Applying every one of the 6 Desktop Presets immediately synchronizes
    //    `enabled_desktop_widgets`, `desktop_widget_variants`, and `prefs.widgets_enabled = true`.
    let mut state = StudioState::default();
    state.prefs.widgets_enabled = false;
    let _ = state.drain_commands();

    for (idx, preset) in DESKTOP_PRESETS.iter().enumerate() {
        assert!(state.apply_hit_action(
            StudioHitTarget::SelectDesktopPreset(idx as u8).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
        assert_eq!(state.active_desktop_preset, preset.id);
        assert!(
            state.prefs.widgets_enabled,
            "applying preset {} must enable desktop widgets",
            preset.id
        );
        let expected_widgets = aurora_widgets::build_desktop_preset(preset.id, 1440, 900);
        let expected_kinds: BTreeSet<String> = expected_widgets
            .iter()
            .map(|w| w.kind.trim().to_ascii_lowercase())
            .collect();
        assert_eq!(
            state.enabled_desktop_widgets, expected_kinds,
            "preset {} enabled_desktop_widgets desync",
            preset.id
        );
        for w in &expected_widgets {
            let kind = w.kind.trim().to_ascii_lowercase();
            let expected_var = canonical_desktop_widget_variant(&kind, &w.variant);
            assert_eq!(
                state.desktop_widget_variant(&kind),
                expected_var,
                "preset {} variant desync for {kind}",
                preset.id
            );
        }
        let cmds = state.drain_commands();
        assert_eq!(
            cmds,
            vec![StudioCommand::ApplyDesktopPreset(preset.id.into())]
        );
    }

    // 2. Cycling all 10 Dock Media styles emits every canonical variant ID verbatim
    let media_dock_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|e| e.id == "media")
        .ok_or_else(|| anyhow::anyhow!("media missing from DOCK_WIDGET_CATALOG"))?
        as u16;
    assert_eq!(dock_widget_variant_options("media").len(), 10);
    for v_idx in 0u8..10 {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetDockWidgetVariant {
                widget_idx: media_dock_idx,
                variant_idx: v_idx,
            }
            .to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
    }
    let dock_cmds = state.drain_commands();
    for expected in [
        "default",
        "vinyl",
        "controls",
        "waveform",
        "cassette",
        "compact",
        "cd-jewel",
        "beo-wheel",
        "vu-analog",
        "stage-glass",
    ] {
        assert!(
            dock_cmds.contains(&StudioCommand::SetDockWidgetVariant {
                widget_id: "media".into(),
                variant: expected.into(),
            }),
            "missing Dock Media variant command `{expected}`"
        );
    }

    // 2b. Cycling all 10 horological Desktop Clock styles emits every canonical variant ID verbatim
    let clock_desk_idx = DESKTOP_WIDGET_CATALOG
        .iter()
        .position(|e| e.id == "clock")
        .ok_or_else(|| anyhow::anyhow!("clock missing from DESKTOP_WIDGET_CATALOG"))?
        as u16;
    assert_eq!(desktop_widget_variant_options("clock").len(), 10);
    for v_idx in 0u8..10 {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetDesktopWidgetVariant {
                widget_idx: clock_desk_idx,
                variant_idx: v_idx,
            }
            .to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
    }
    let clock_cmds = state.drain_commands();
    for expected in [
        "default",
        "analog",
        "word-clock",
        "flip",
        "orbital",
        "swiss-railway",
        "chronograph",
        "nixie-tube",
        "dot-matrix",
        "solar-horizon",
    ] {
        assert!(
            clock_cmds.contains(&StudioCommand::SetDesktopWidgetVariant {
                widget_id: "clock".into(),
                variant: expected.into(),
            }),
            "missing Desktop Clock variant command `{expected}`"
        );
    }

    // 3. Zero-shift Desktop row geometry & non-overlapping hit rects when toggling Desktop widgets
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    state.set_section(StudioSection::WidgetsGallery);
    state.widget_filter = WidgetGalleryFilter::Desktop19;
    state.scroll_y = 120.0;

    let mut before_toggle_rects = Vec::new();
    let mut before_variant_rects = Vec::new();
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let f = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
        for n in f.nodes() {
            match StudioHitTarget::from_hit_action(n.action) {
                Some(StudioHitTarget::ToggleDesktopWidget(i)) => {
                    before_toggle_rects.push((i, n.bounds));
                }
                Some(StudioHitTarget::SetDesktopWidgetVariant { widget_idx, .. }) => {
                    before_variant_rects.push((widget_idx, n.bounds));
                }
                _ => {}
            }
        }
    })?;
    let max_scroll_before = state.max_scroll_y;
    assert_eq!(before_toggle_rects.len(), 23);
    assert_eq!(before_variant_rects.len(), 23);

    // Verify ToggleDesktopWidget and SetDesktopWidgetVariant hit rects never overlap on any card
    for &(idx, tr) in &before_toggle_rects {
        let (_, vr) = before_variant_rects
            .iter()
            .find(|&&(vi, _)| vi == idx)
            .ok_or_else(|| anyhow::anyhow!("missing variant rect for widget_idx {idx}"))?;
        assert!(
            tr.bottom() <= vr.y,
            "toggle rect {tr:?} overlaps variant rect {vr:?} on desktop card {idx}"
        );
    }

    // Toggle several Desktop widgets ON and OFF and confirm `max_scroll_y` & card positions stay identical
    for idx in [0u16, 5, 10, 14, 18, 22] {
        assert!(state.apply_hit_action(
            StudioHitTarget::ToggleDesktopWidget(idx).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
    }
    let mut after_toggle_rects = Vec::new();
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let f = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
        for n in f.nodes() {
            if let Some(StudioHitTarget::ToggleDesktopWidget(i)) =
                StudioHitTarget::from_hit_action(n.action)
            {
                after_toggle_rects.push((i, n.bounds));
            }
        }
    })?;
    assert!(
        (state.max_scroll_y - max_scroll_before).abs() < 0.01,
        "toggling desktop widgets shifted max_scroll_y from {max_scroll_before} to {}",
        state.max_scroll_y
    );
    assert_eq!(before_toggle_rects, after_toggle_rects);

    Ok(())
}
