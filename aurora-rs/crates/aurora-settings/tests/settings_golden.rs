//! Integration tests & headless high-DPI GPU golden visual showcases for `aurora-settings`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use aurora_core::{Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{
    built_in_theme_packs, ContrastTier, DockStyleSpec, IconLook, IslandStyleSpec, MaterialKind,
};
use aurora_render::glass_guard::{GlassEnvironment, GlassPolicy};
use aurora_render::{
    render_offscreen_rgba, render_offscreen_to_png, GpuContext, IconAtlas, RectF, TextLayoutCache,
};
use aurora_settings::{
    color_to_hsv, handle_studio_char_input, handle_studio_key_event, hsv_to_color,
    normalize_tr_search, render_studio_frame, search_settings, ColorSlot, DockSubTab, HsvColor,
    NavMode, PrefToggleId, StorageGlassPolicy, StudioCommand, StudioHitTarget, StudioLayout,
    StudioSection, StudioState, ThemesSubTab, WcagBadgeSummary, WidgetGalleryFilter,
    DESKTOP_PRESETS, DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};
use aurora_storage::GlassCrashGuard;

fn repo_golden_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // aurora-rs/crates/aurora-settings -> repo root -> .reports/golden
    manifest_dir
        .join("..")
        .join("..")
        .join("..")
        .join(".reports")
        .join("golden")
}

fn read_png_dimensions(path: &Path) -> Result<(u32, u32)> {
    let bytes = std::fs::read(path)?;
    anyhow::ensure!(bytes.len() >= 24, "PNG file too small: {}", path.display());
    anyhow::ensure!(
        &bytes[0..8] == b"\x89PNG\r\n\x1a\n",
        "Invalid PNG header: {}",
        path.display()
    );
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Ok((w, h))
}

#[test]
fn responsive_breakpoints_cover_1040_820_and_680_cleanly() {
    let l_1040 = StudioLayout::compute(1040.0, 740.0);
    assert_eq!(l_1040.nav_mode, NavMode::FullSidebar);
    assert_eq!(l_1040.nav_rect.w, 232.0);
    assert_eq!(l_1040.titlebar.h, 38.0);
    assert_eq!(l_1040.gallery_columns, 3);

    let l_820 = StudioLayout::compute(820.0, 680.0);
    assert_eq!(l_820.nav_mode, NavMode::IconRail);
    assert_eq!(l_820.nav_rect.w, 56.0);
    assert_eq!(l_820.gallery_columns, 3);

    let l_680 = StudioLayout::compute(680.0, 620.0);
    assert_eq!(l_680.nav_mode, NavMode::CompactTopStrip);
    assert_eq!(l_680.nav_rect.h, 42.0);
    assert_eq!(l_680.gallery_columns, 2);

    let (text_col, ctrl_col) = StudioLayout::split_setting_row(RectF::new(0.0, 0.0, 760.0, 48.0));
    assert_eq!(text_col.w, 420.0);
    assert_eq!(ctrl_col.w, 180.0);
}

#[test]
fn turkish_and_english_fuzzy_search_and_keyboard_navigation_work() {
    assert_eq!(
        normalize_tr_search("IŞIK ŞEFFAFLIK İKON"),
        "isik seffaflik ikon"
    );

    let tr_hits = search_settings("bulanıklık");
    assert_eq!(
        tr_hits.first().map(|m| m.entry.setting_id),
        Some("blur-sigma")
    );

    let ascii_tr = search_settings("gorev cubugu");
    assert!(ascii_tr
        .iter()
        .any(|m| m.entry.setting_id == "sys-restore-taskbar"));

    let en_hits = search_settings("wallpaper accent");
    assert_eq!(
        en_hits.first().map(|m| m.entry.section),
        Some(StudioSection::ThemesAndOptics)
    );

    // Keyboard shortcuts: Ctrl+F focuses search, typing filters, Enter deep-jumps, Esc closes cleanly
    let mut state = StudioState::default();
    assert!(!state.search_focused);
    assert!(!handle_studio_key_event(
        &mut state,
        None,
        b'F' as u16,
        true,
        false
    ));
    assert!(state.search_focused);

    for ch in "notch".chars() {
        handle_studio_char_input(&mut state, ch);
    }
    assert_eq!(state.search_query, "notch");
    assert!(!handle_studio_key_event(
        &mut state, None, 0x0D, false, false
    ));
    assert_eq!(state.active_section, StudioSection::DynamicIsland);
    assert_eq!(
        state.highlighted_setting_id.as_deref(),
        Some("island-styles")
    );
    assert!(state.search_query.is_empty());

    // Esc with empty unfocused search requests clean window close (0 MB idle teardown)
    assert!(handle_studio_key_event(
        &mut state, None, 0x1B, false, false
    ));
}

#[test]
fn hsv_roundtrip_custom_color_and_live_wcag_badge_verification() {
    let mut state = StudioState::default();
    assert_eq!(state.hsv_slot, ColorSlot::AccentPrimary);

    // Pick a vibrant cobalt cyan via HSV and verify roundtrip + WCAG report update
    let target_hsv = HsvColor::new(205.0, 0.78, 0.96);
    let col = hsv_to_color(target_hsv);
    let back = color_to_hsv(col);
    assert!((back.h_deg - target_hsv.h_deg).abs() < 1.0);
    assert!((back.s - target_hsv.s).abs() < 0.02);
    assert!((back.v - target_hsv.v).abs() < 0.02);

    state.set_hsv(target_hsv);
    let cmds = state.drain_commands();
    assert!(cmds.iter().any(|c| matches!(
        c,
        StudioCommand::UpdateCustomColor {
            slot: ColorSlot::AccentPrimary,
            ..
        }
    )));

    let theme = state.resolved_theme();
    let badge = WcagBadgeSummary::from_theme(&theme);
    assert_eq!(badge.primary_tier, ContrastTier::Aaa);
    assert!(badge.passes_v9_contract);

    // Verify switching to Porcelain Silk Light flips polarity and maintains AAA >= 16:1
    state.toggle_dark_light();
    let light = state.resolved_theme();
    assert_eq!(light.color_mode, ColorMode::Light);
    let light_badge = WcagBadgeSummary::from_theme(&light);
    assert_eq!(light_badge.primary_tier, ContrastTier::Aaa);
    assert!(light_badge.report.primary_on_surface1 >= 16.0);
}

#[test]
fn storage_glass_policy_bridges_crash_guard_without_duplicate_persistence() {
    let dir = std::env::temp_dir().join(format!("aurora_settings_guard_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let guard = GlassCrashGuard::new(Some(dir.clone()));

    let env_ok = GlassEnvironment {
        is_warp: false,
        is_rdp: false,
        is_high_contrast: false,
        transparency_enabled: true,
    };
    let mut policy = StorageGlassPolicy::from_environment(guard, env_ok);
    assert!(policy.begin_live_glass_trial());
    assert!(policy.is_live_glass_allowed());

    policy.mark_compositor_unavailable();
    assert!(!policy.is_live_glass_allowed());
    assert!(dir.join("glass_guard.json").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn headless_gpu_renders_all_8_sections_and_all_17_themes_without_panic() -> Result<()> {
    let gpu = GpuContext::new()?;
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let dev_gen = gpu.device_generation();

    // Verify all 65+ dock widgets (66) + 23 desktop widgets + 6 presets + 21 architectures + 8 islands
    assert_eq!(DOCK_WIDGET_CATALOG.len(), 66);
    assert!(DOCK_WIDGET_CATALOG.len() >= 65);
    assert_eq!(DESKTOP_WIDGET_CATALOG.len(), 23);
    assert_eq!(DESKTOP_PRESETS.len(), 6);
    assert_eq!(DockStyleSpec::all().len(), 21);
    assert_eq!(IslandStyleSpec::all().len(), 8);

    // Render all 8 sections across all 3 responsive breakpoints (1040, 820, 680)
    for &section in &StudioSection::ALL {
        let mut state = StudioState::default();
        state.set_section(section);
        for &(w, h) in &[(1040.0_f32, 740.0_f32), (820.0, 680.0), (680.0, 620.0)] {
            let mut node_count = 0usize;
            let img = render_offscreen_rgba(&gpu, w as u32, h as u32, 96.0, |p, dw, dh| {
                let frame = render_studio_frame(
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
                node_count = frame.nodes().len();
            })?;
            assert_eq!(img.width(), w as u32);
            assert_eq!(img.height(), h as u32);
            assert!(
                node_count >= 12,
                "section {section:?} at {w}x{h} emitted too few nodes"
            );
        }
    }

    // Zero-panic verification across all 17 curated built-in themes + all 5 materials + 6 icon looks
    let packs = built_in_theme_packs();
    assert_eq!(packs.len(), 17);
    for (idx, pack) in packs.iter().enumerate() {
        let mut state = StudioState::new(ShellRuntimePreferences::default(), &pack.id);
        state.icon_look = IconLook::ALL[idx % IconLook::ALL.len()];
        state.active_material = MaterialKind::ALL[idx % 5];
        state.prefs.shell_architecture = DockStyleSpec::all()[idx % 21].id.to_string();
        state.prefs.island_style = IslandStyleSpec::all()[idx % 8].id.to_string();
        let img = render_offscreen_rgba(&gpu, 520, 370, 96.0, |p, dw, dh| {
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
        assert!(img.as_raw().iter().any(|&b| b > 0));
    }

    // Verify interactive state transitions through StudioHitTarget
    let mut state = StudioState::default();
    assert!(state.apply_hit_action(
        StudioHitTarget::TogglePref(PrefToggleId::ShowClockSeconds).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.prefs.show_clock_seconds);
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectIconLook(IconLook::LiquidGlass).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.icon_look, IconLook::LiquidGlass);
    assert_eq!(Color::from_hex("#38BDF8").to_hex_rgb(), "#38BDF8");
    Ok(())
}

#[test]
fn generate_high_dpi_settings_studio_golden_showcases() -> Result<()> {
    let out_dir = repo_golden_dir();
    std::fs::create_dir_all(&out_dir)?;
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let w_px = (1040.0_f32 * scale).round() as u32;
    let h_px = (740.0_f32 * scale).round() as u32;
    assert_eq!((w_px, h_px), (1560, 1110));

    // Showcase 1: Tahoe Liquid Glass Dark — Wave 7 Dock ve Kabuk -> Tasarım Stili (21)
    // Showcases Live Preview Stage + 3-way Dock Bölme Düzeni bar + unmistakable bespoke architecture cards
    let dark_prefs = ShellRuntimePreferences {
        shell_architecture: "leica-dial".into(),
        dock_bar_layout: "Split3Zone".into(),
        dock_indicator_style: "glow".into(),
        dock_hover_style: "lift".into(),
        dock_edge: "Bottom".into(),
        dock_density: "Standard".into(),
        dock_scale_percent: 100,
        reserve_dock_work_area: Some(true),
        ..Default::default()
    };
    let mut dark_state = StudioState::new(dark_prefs, "aurora-glass-dark");
    dark_state.set_section(StudioSection::DockAndShell);
    dark_state.set_dock_sub_tab(DockSubTab::DesignStyle);
    dark_state.arch_filter = 0; // 6 highly distinct showcase architectures (Tahoe, Tri-Island, Leica, Keycap, Neon Monorail, Origami)
    dark_state.active_material = MaterialKind::ClearCrystal;
    dark_state.blur_sigma = 10.0;
    dark_state.surface_opacity = 0.84;
    dark_state.icon_look = IconLook::Original;
    dark_state.hovered_node = Some(StudioHitTarget::SetDockBarLayout(1).node_id());

    let dark_path = out_dir.join("settings-studio-dark-150dpi.png");
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &dark_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut dark_state,
            &mut text_cache,
            &mut atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&dark_path)?, (1560, 1110));

    // Showcase 2: Porcelain Silk Light — Wave 10 Widget Galerisi -> Masaüstü (23)
    // Showcases 66+23 sidebar badge, Edit Bar, 6 Desktop Skins, 5 pro Media Player styles,
    // Clock/Weather/Cockpit Stil selectors, and the 4 new flagship Desktop Widgets!
    let light_prefs = ShellRuntimePreferences {
        shell_architecture: "tahoe-glass".into(),
        dock_bar_layout: "Unified".into(),
        dock_edge: "Bottom".into(),
        dock_density: "Standard".into(),
        dock_scale_percent: 100,
        reserve_dock_work_area: Some(true),
        widgets_locked: false,
        ..Default::default()
    };

    let mut light_state = StudioState::from_preferences(
        &light_prefs,
        "aurora-glass-light",
        &[
            "clock".into(),
            "media".into(),
            "volume-slider".into(),
            "brightness-slider".into(),
            "weather".into(),
            "ai-quota".into(),
        ],
    )
    .with_desktop_skin("liquid-glass")
    .with_desktop_widget_variants([
        ("daily-brief", "magazine"),
        ("clock", "chronograph"),
        ("media", "vinyl"),
        ("weather", "forecast-grid"),
        ("battery", "power-card"),
        ("system", "braun-meter"),
        ("world-clock-desk", "day-night-band"),
        ("habits-desk", "streak-rings"),
    ])
    .with_dock_widget_zones([
        ("media", "far-left"),
        ("weather", "apps-left"),
        ("volume-slider", "apps-right"),
        ("brightness-slider", "apps-right"),
        ("ai-quota", "apps-right"),
        ("clock", "far-right"),
    ])
    .with_dock_widget_variants([
        ("clock", "seconds"),
        ("media", "stage-glass"),
        ("volume-slider", "pill"),
        ("brightness-slider", "compact"),
        ("ai-quota", "compact"),
    ]);
    light_state.set_section(StudioSection::WidgetsGallery);
    light_state.widget_filter = WidgetGalleryFilter::Desktop19;
    light_state
        .enabled_desktop_widgets
        .insert("world-clock-desk".into());
    light_state
        .enabled_desktop_widgets
        .insert("habits-desk".into());
    light_state.scroll_y = 0.0;
    light_state.active_material = MaterialKind::PorcelainMatte;

    let light_path = out_dir.join("settings-studio-porcelain-light-150dpi.png");
    let mut light_text_cache = TextLayoutCache::new();
    let mut light_atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &light_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut light_state,
            &mut light_text_cache,
            &mut light_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&light_path)?, (1560, 1110));

    // Showcase 2b: Tahoe Liquid Glass Dark — Widget Galerisi -> Masaüstü (23) visual check
    let mut widgets_dark_state = light_state.clone();
    widgets_dark_state.select_theme("aurora-glass-dark");
    widgets_dark_state.active_material = MaterialKind::ClearCrystal;
    widgets_dark_state.set_section(StudioSection::WidgetsGallery);
    widgets_dark_state.widget_filter = WidgetGalleryFilter::Desktop19;
    widgets_dark_state.scroll_y = 140.0;
    let widgets_dark_path = out_dir.join("settings-studio-widgets-dark-150dpi.png");
    let mut wd_text_cache = TextLayoutCache::new();
    let mut wd_atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &widgets_dark_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut widgets_dark_state,
            &mut wd_text_cache,
            &mut wd_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&widgets_dark_path)?, (1560, 1110));

    // Showcase 3: Dock & Shell -> Yerleşim ve Davranış (AppBar WorkArea status + Window Preview Style + Indicator + Hover)
    let mut beh_state = StudioState::new(
        ShellRuntimePreferences {
            dock_hub_style: "cards".into(),
            dock_indicator_style: "glow".into(),
            dock_hover_style: "wave".into(),
            reserve_dock_work_area: Some(true),
            ..Default::default()
        },
        "aurora-glass-dark",
    );
    beh_state.set_section(StudioSection::DockAndShell);
    beh_state.set_dock_sub_tab(DockSubTab::LayoutAndBehavior);
    beh_state.scroll_y = 210.0;

    let beh_path = out_dir.join("settings-studio-dock-behavior-150dpi.png");
    let mut beh_text_cache = TextLayoutCache::new();
    let mut beh_atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &beh_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut beh_state,
            &mut beh_text_cache,
            &mut beh_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&beh_path)?, (1560, 1110));

    // Showcase 4: Maximized 1600x1000 @ 150% DPI (2400x1500 px) — Zero transparent void, 4-col responsive grid
    let max_w_px = (1600.0_f32 * scale).round() as u32;
    let max_h_px = (1000.0_f32 * scale).round() as u32;
    assert_eq!((max_w_px, max_h_px), (2400, 1500));

    let mut max_state = StudioState::new(ShellRuntimePreferences::default(), "braun-atelier-theme");
    max_state.set_section(StudioSection::ThemesAndOptics);
    max_state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
    max_state.is_maximized = true;

    let max_path = out_dir.join("settings-studio-maximized-150dpi.png");
    let mut max_text_cache = TextLayoutCache::new();
    let mut max_atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, max_w_px, max_h_px, dpi, &max_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut max_state,
            &mut max_text_cache,
            &mut max_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&max_path)?, (2400, 1500));

    Ok(())
}
