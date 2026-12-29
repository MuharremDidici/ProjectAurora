//! Integration tests for Wave 5 fixes:
//! - Bug #1: `StudioState::from_preferences` full hydration & live command emission
//! - Bug #4: All 4 `Temalar ve Optik` sub-tabs, 3 `Dock ve Kabuk` sub-tabs, and `Dynamic Island`
//! - Bug #5: All Mouse & Gestures configuration controls
//! - Bug #6: Full-viewport resize coverage at `1600x1040` and `2560x1440` (zero transparent void!)

use std::collections::HashMap;

use anyhow::Result;
use aurora_core::{ShellRuntimePreferences, ThemeColorCustomization};
use aurora_design::{IconLook, MaterialKind};
use aurora_render::{render_offscreen_rgba, GpuContext, IconAtlas, RectF, TextLayoutCache};
use aurora_settings::{
    handle_studio_key_event, render_studio_frame, search_settings, DockSubTab, NavMode,
    PrefToggleId, StudioCommand, StudioHitTarget, StudioLayout, StudioSection, StudioState,
    ThemesSubTab,
};

#[test]
fn resize_1600x1040_and_2560x1440_fill_100_percent_without_transparent_void() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();

    for &(w, h, min_cols) in &[(1600u32, 1040u32, 4usize), (2560u32, 1440u32, 5usize)] {
        let layout = StudioLayout::compute(w as f32, h as f32);
        assert_eq!(layout.nav_mode, NavMode::FullSidebar);
        assert_eq!(layout.viewport, RectF::new(0.0, 0.0, w as f32, h as f32));
        assert_eq!(layout.nav_rect.bottom(), h as f32);
        assert_eq!(layout.content_viewport.right(), w as f32);
        assert_eq!(layout.content_viewport.bottom(), h as f32);
        assert!(layout.gallery_columns >= min_cols);

        let mut state = StudioState::default();
        state.is_maximized = true;
        let mut frame_bounds = RectF::default();
        let img = render_offscreen_rgba(&gpu, w, h, 96.0, |p, dw, dh| {
            let frame = render_studio_frame(
                p,
                dw,
                dh,
                1.0,
                dev_gen,
                false,
                &mut state,
                &mut text_cache,
                &mut atlas,
            );
            frame_bounds = frame.viewport_dip;
        })?;

        assert_eq!(frame_bounds, RectF::new(0.0, 0.0, w as f32, h as f32));
        assert_eq!(state.viewport_w_dip, w as f32);
        assert_eq!(state.viewport_h_dip, h as f32);

        // Verify bottom-right, bottom-left, and far-right pixels are OPAQUE (alpha > 180) —
        // zero transparent void beyond the old 1040x740 canvas!
        for &(px, py) in &[
            (w - 16, h - 16),
            (w - 16, 120),
            (120, h - 16),
            (w / 2, h - 16),
        ] {
            let rgba = img.get_pixel(px, py);
            assert!(
                rgba[3] >= 180,
                "transparent void detected at ({px}, {py}) in {w}x{h}: alpha={}",
                rgba[3]
            );
        }
    }
    Ok(())
}

#[test]
fn from_preferences_roundtrip_hydrates_every_v9_field_without_resetting() {
    let mut custom_map = HashMap::new();
    custom_map.insert(
        "braun-atelier-theme".to_string(),
        ThemeColorCustomization {
            accent_primary: Some("#F97316".into()),
            accent_secondary: Some("#EAB308".into()),
            surface1: None,
            surface2: None,
            surface_opacity: Some(0.91),
            ..Default::default()
        },
    );
    let prefs = ShellRuntimePreferences {
        active_theme_id: Some("braun-atelier-theme".into()),
        material_override: Some("liquid-glass".into()),
        blur_sigma_override: Some(18.0),
        surface_opacity_override: Some(0.91),
        icon_look: "squircle".into(),
        shell_architecture: "arc-split".into(),
        dock_edge: "Right".into(),
        dock_density: "Cozy".into(),
        dock_scale_percent: 115,
        reserve_dock_work_area: Some(false),
        per_monitor_window_filter: true,
        island_style: "twin-split".into(),
        island_hover_open: false,
        dock_empty_dblclick_action: "task-manager".into(),
        dock_empty_midclick_action: "omni".into(),
        dock_empty_wheel_action: "brightness".into(),
        app_midclick_action: "close-window".into(),
        dock_scrub_gestures_enabled: false,
        theme_customizations: Some(custom_map),
        ..Default::default()
    };
    let enabled = vec![
        "clock".to_string(),
        "weather".to_string(),
        "ai-quota".to_string(),
    ];

    let state = StudioState::from_preferences(&prefs, "braun-atelier-theme", &enabled);
    assert_eq!(state.active_theme_id, "braun-atelier-theme");
    assert_eq!(state.active_material, MaterialKind::LiquidGlass);
    assert!((state.blur_sigma - 18.0).abs() < 0.01);
    assert!((state.surface_opacity - 0.91).abs() < 0.01);
    assert_eq!(state.icon_look, IconLook::Squircle);
    assert_eq!(state.prefs.shell_architecture, "arc-split");
    assert_eq!(state.prefs.dock_edge, "Right");
    assert_eq!(state.prefs.dock_density, "Cozy");
    assert_eq!(state.prefs.dock_scale_percent, 115);
    assert!(!state.pref_value(PrefToggleId::ReserveWorkArea));
    assert!(state.pref_value(PrefToggleId::PerMonitorFilter));
    assert!(!state.pref_value(PrefToggleId::IslandHoverOpen));
    assert!(!state.pref_value(PrefToggleId::DockScrubGestures));
    assert_eq!(state.prefs.dock_empty_dblclick_action, "task-manager");
    assert_eq!(state.prefs.dock_empty_midclick_action, "omni");
    assert_eq!(state.prefs.dock_empty_wheel_action, "brightness");
    assert_eq!(state.prefs.app_midclick_action, "close-window");
    assert_eq!(state.enabled_dock_widgets.len(), 3);
    assert!(state.enabled_dock_widgets.contains("ai-quota"));
    assert_eq!(
        state.user_overrides.colors.accent_primary.as_deref(),
        Some("#F97316")
    );
}

#[test]
fn all_new_subtabs_mouse_actions_and_hover_toggle_render_and_emit_typed_commands() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let mut state = StudioState::default();

    // Render unified Tasarım Stüdyosu while verifying ThemesSubTab scroll-anchor jumps work cleanly
    state.set_section(StudioSection::ThemesAndOptics);
    for tab in ThemesSubTab::ALL {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetThemesSubTab(tab).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
        assert_eq!(state.themes_sub_tab, tab);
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
        assert!(nodes >= 40, "ThemesSubTab::{tab:?} emitted too few nodes");
        if tab != ThemesSubTab::PresetThemes {
            assert!(
                state.scroll_y > 100.0,
                "ThemesSubTab::{tab:?} must scroll down into its unified section (got {})",
                state.scroll_y
            );
        }
    }

    // Render all 3 Dock ve Kabuk sub-tabs
    state.set_section(StudioSection::DockAndShell);
    for tab in DockSubTab::ALL {
        assert!(state.apply_hit_action(
            StudioHitTarget::SetDockSubTab(tab).to_hit_action(),
            0.0,
            0.0,
            RectF::default(),
        ));
        assert_eq!(state.dock_sub_tab, tab);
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
        assert!(nodes >= 16, "DockSubTab::{tab:?} emitted too few nodes");
    }

    // Exercise EVERY Bug #5 mouse action + Bug #2 hover toggle + Bug #1 commands
    let _ = state.drain_commands();
    let actions = [
        StudioHitTarget::SetEmptyDockDoubleClick(3), // task-manager
        StudioHitTarget::SetEmptyDockMiddleClick(4), // omni
        StudioHitTarget::SetEmptyDockWheel(1),       // brightness
        StudioHitTarget::SetAppMiddleClick(2),       // toggle-minimize
        StudioHitTarget::TogglePref(PrefToggleId::DockScrubGestures),
        StudioHitTarget::TogglePref(PrefToggleId::IslandHoverOpen),
        StudioHitTarget::TogglePref(PrefToggleId::ReserveWorkArea),
        StudioHitTarget::TogglePref(PrefToggleId::PerMonitorFilter),
        StudioHitTarget::ResetCustomColors,
    ];
    for target in actions {
        assert!(state.apply_hit_action(target.to_hit_action(), 0.0, 0.0, RectF::default()));
    }

    let cmds = state.drain_commands();
    assert!(cmds.contains(&StudioCommand::SetEmptyDockDoubleClick(
        "task-manager".into()
    )));
    assert!(cmds.contains(&StudioCommand::SetEmptyDockMiddleClick("omni".into())));
    assert!(cmds.contains(&StudioCommand::SetEmptyDockWheel("brightness".into())));
    assert!(cmds.contains(&StudioCommand::SetAppMiddleClick("toggle-minimize".into())));
    assert!(cmds.contains(&StudioCommand::SetDockScrubEnabled(false)));
    assert!(cmds.contains(&StudioCommand::SetIslandHoverOpen(false)));
    assert!(cmds.contains(&StudioCommand::SetReserveWorkArea(false)));
    assert!(cmds.contains(&StudioCommand::SetPerMonitorFilter(true)));
    assert!(cmds.contains(&StudioCommand::ResetCustomColors));
    assert_eq!(state.live_toast.as_deref(), Some("✓ Canlı Uygulandı"));

    // Verify Turkish search deep-jump switches directly to the matching sub-tab
    let mouse_hits = search_settings("çift tık");
    assert_eq!(
        mouse_hits.first().map(|m| m.entry.setting_id),
        Some("dock-empty-dblclick")
    );
    state.set_search_query("çift tık".into());
    assert!(state.apply_hit_action(
        StudioHitTarget::SearchResult(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::DockAndShell);
    assert_eq!(state.dock_sub_tab, DockSubTab::MouseAndGestures);

    // Verify Left/Right keyboard blur adjustment persists to prefs and emits SetBlurSigma
    state.set_section(StudioSection::ThemesAndOptics);
    state.blur_sigma = 10.0;
    state.live_toast = None;
    let _ = state.drain_commands();
    assert!(!handle_studio_key_event(
        &mut state, None, 0x27, false, false
    )); // VK_RIGHT
    assert_eq!(state.blur_sigma, 12.0);
    assert_eq!(state.prefs.blur_sigma_override, Some(12.0));
    assert_eq!(state.live_toast.as_deref(), Some("✓ Canlı Uygulandı"));
    assert_eq!(
        state.drain_commands(),
        vec![StudioCommand::SetBlurSigma(12.0)]
    );

    Ok(())
}
