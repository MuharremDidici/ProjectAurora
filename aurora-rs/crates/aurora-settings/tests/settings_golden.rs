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
    StudioSection, StudioState, ThemeGalleryFilter, ThemesSubTab, WcagBadgeSummary,
    WidgetGalleryFilter, DESKTOP_PRESETS, DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
    QUICK_COLOR_SWATCHES,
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
fn headless_gpu_renders_all_8_sections_and_all_25_themes_without_panic() -> Result<()> {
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

    // Zero-panic verification across all 25 curated built-in themes + all 5 materials + 6 icon looks
    let packs = built_in_theme_packs();
    assert_eq!(packs.len(), 25);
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

    // Showcase 4: Maximized 1600x1000 @ 150% DPI (2400x1500 px) — All 8 Original Project Aurora
    // Signature 16:9 Theme Suites in 4x2 museum grid with Boğaz Şafağı active + 4-Step Modular Flow Bar
    let max_w_px = (1600.0_f32 * scale).round() as u32;
    let max_h_px = (1000.0_f32 * scale).round() as u32;
    assert_eq!((max_w_px, max_h_px), (2400, 1500));

    let max_prefs = ShellRuntimePreferences {
        auto_sync_theme_wallpaper: true,
        sync_theme_to_widgets: true,
        saved_original_wallpaper_path: Some(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into()),
        ..Default::default()
    };
    let mut max_state = StudioState::new(max_prefs, "bosphorus-dusk");
    max_state.set_section(StudioSection::ThemesAndOptics);
    max_state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
    max_state.theme_filter = ThemeGalleryFilter::Signature;
    max_state.wallpaper_status_msg = Some("Duvar kağıdı uygulandı".into());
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

    // Showcase 4b: Maximized 1600x1000 @ 150% DPI (2400x1500 px) — Porselen Gün Light 2-col 7:5 Atelier Studio
    let light_2col_prefs = ShellRuntimePreferences {
        dock_bar_layout: "FullWidth".into(),
        auto_sync_theme_wallpaper: true,
        sync_theme_to_widgets: true,
        saved_original_wallpaper_path: Some(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into()),
        ..Default::default()
    };
    let mut solar_2col_state = StudioState::new(light_2col_prefs, "solar-ceramic");
    solar_2col_state.set_section(StudioSection::ThemesAndOptics);
    solar_2col_state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
    solar_2col_state.theme_filter = ThemeGalleryFilter::Signature;
    solar_2col_state.active_material = MaterialKind::PorcelainMatte;
    solar_2col_state.dock_bar_layout = "FullWidth".into();
    solar_2col_state.wallpaper_status_msg = Some("Duvar kağıdı uygulandı".into());
    solar_2col_state.is_maximized = true;

    let solar_2col_path = out_dir.join("settings-studio-solar-ceramic-2col-150dpi.png");
    let mut solar_text_cache = TextLayoutCache::new();
    let mut solar_atlas = IconAtlas::new();
    render_offscreen_to_png(
        &gpu,
        max_w_px,
        max_h_px,
        dpi,
        &solar_2col_path,
        |p, dw, dh| {
            let _ = render_studio_frame(
                p,
                dw,
                dh,
                scale,
                dev_gen,
                true,
                &mut solar_2col_state,
                &mut solar_text_cache,
                &mut solar_atlas,
            );
        },
    )?;
    assert_eq!(read_png_dimensions(&solar_2col_path)?, (2400, 1500));

    // Showcase 4c: Maximized 1600x1000 @ 150% DPI (2400x1500 px) — Bakır Atölye Dark 2-col 7:5 Atelier Studio
    let dark_2col_prefs = ShellRuntimePreferences {
        dock_bar_layout: "FullWidth".into(),
        auto_sync_theme_wallpaper: true,
        sync_theme_to_widgets: true,
        saved_original_wallpaper_path: Some(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into()),
        ..Default::default()
    };
    let mut amber_2col_state = StudioState::new(dark_2col_prefs, "amber-atelier");
    amber_2col_state.set_section(StudioSection::ThemesAndOptics);
    amber_2col_state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
    amber_2col_state.theme_filter = ThemeGalleryFilter::Signature;
    amber_2col_state.active_material = MaterialKind::ClearCrystal;
    amber_2col_state.dock_bar_layout = "FullWidth".into();
    amber_2col_state.wallpaper_status_msg = Some("Duvar kağıdı uygulandı".into());
    amber_2col_state.is_maximized = true;

    let amber_2col_path = out_dir.join("settings-studio-amber-atelier-2col-150dpi.png");
    let mut amber_text_cache = TextLayoutCache::new();
    let mut amber_atlas = IconAtlas::new();
    render_offscreen_to_png(
        &gpu,
        max_w_px,
        max_h_px,
        dpi,
        &amber_2col_path,
        |p, dw, dh| {
            let _ = render_studio_frame(
                p,
                dw,
                dh,
                scale,
                dev_gen,
                true,
                &mut amber_2col_state,
                &mut amber_text_cache,
                &mut amber_atlas,
            );
        },
    )?;
    assert_eq!(read_png_dimensions(&amber_2col_path)?, (2400, 1500));

    // Showcase 5: Default 1040x740 @ 150% DPI (1560x1110 px) — Temalar ve Optik -> Hazır Temalar (İmza 8)
    let mut themes_state = max_state.clone();
    themes_state.is_maximized = false;
    themes_state.scroll_y = 0.0;
    let themes_path = out_dir.join("settings-themes-dark-150dpi.png");
    let mut th_text_cache = TextLayoutCache::new();
    let mut th_atlas = IconAtlas::new();
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &themes_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut themes_state,
            &mut th_text_cache,
            &mut th_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&themes_path)?, (1560, 1110));

    // Showcase 6: Default 1040x740 @ 150% DPI — Scrolled lower view of unified Tasarım Stüdyosu
    // showing BOTH Bölüm 3 (Bağımsız Renk Özelleştirici: 4 clear Turkish roles, 12 quick swatches,
    // 2D HSV pad, live WCAG readability meter) AND Bölüm 4 (Cam, Kontrast, Opaklık, Bulanıklık, İkon).
    let mut contrast_state = StudioState::new(ShellRuntimePreferences::default(), "bosphorus-dusk");
    contrast_state.set_section(StudioSection::ThemesAndOptics);
    contrast_state.theme_filter = ThemeGalleryFilter::Signature;
    contrast_state.set_contrast_boost(0.5);
    let contrast_path = out_dir.join("settings-contrast-dark-150dpi.png");
    let mut ct_text_cache = TextLayoutCache::new();
    let mut ct_atlas = IconAtlas::new();
    // Pass 1 measures exact Design Studio section anchors at 1040x740, then jumps to Bölüm 3!
    let _ = render_offscreen_rgba(&gpu, w_px, h_px, dpi, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut contrast_state,
            &mut ct_text_cache,
            &mut ct_atlas,
        );
    })?;
    contrast_state.set_themes_sub_tab(ThemesSubTab::CustomColors);
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &contrast_path, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            scale,
            dev_gen,
            true,
            &mut contrast_state,
            &mut ct_text_cache,
            &mut ct_atlas,
        );
    })?;
    assert_eq!(read_png_dimensions(&contrast_path)?, (1560, 1110));

    Ok(())
}

#[test]
fn signature_gallery_modular_ux_contrast_sync_and_search_work() -> Result<()> {
    // 1. Verify unified Design Studio sidebar title, clear ColorSlot copy, and 12 quick swatches
    assert_eq!(
        StudioSection::ThemesAndOptics.title_tr(),
        "Tasarım Stüdyosu"
    );
    assert_eq!(ColorSlot::AccentPrimary.label_tr(), "Butonlar & Seçili Öğe");
    assert_eq!(
        ColorSlot::AccentSecondary.label_tr(),
        "Widget & Rozet Rengi"
    );
    assert_eq!(ColorSlot::Surface1.label_tr(), "Dock & Panel Zemini");
    assert_eq!(ColorSlot::Surface2.label_tr(), "Kart & İkincil Yüzey");
    assert_eq!(QUICK_COLOR_SWATCHES.len(), 12);

    // Verify ThemeGalleryFilter::Signature returns all 8 original Project Aurora Signature themes
    assert_eq!(ThemeGalleryFilter::ALL.len(), 6);
    assert_eq!(ThemeGalleryFilter::ALL[1], ThemeGalleryFilter::Signature);
    assert_eq!(ThemeGalleryFilter::Signature.label_tr(), "İmza (8)");

    let mut state = StudioState::new(ShellRuntimePreferences::default(), "bosphorus-dusk");
    assert_eq!(state.theme_filter, ThemeGalleryFilter::Signature);
    assert!(state.pref_value(PrefToggleId::SyncThemeToWidgets));
    assert!((state.prefs.theme_contrast_boost - 0.0).abs() < 0.001);

    state.set_section(StudioSection::ThemesAndOptics);
    state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
    assert!(state.apply_hit_action(
        StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::Signature).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    let sig_packs = state.visible_theme_packs();
    assert_eq!(sig_packs.len(), 8);
    let ids: Vec<&str> = sig_packs.iter().map(|p| p.id.as_str()).collect();
    for expected in [
        "bosphorus-dusk",
        "obsidian-silk",
        "alpine-fjord",
        "amber-atelier",
        "cobalt-prism",
        "sage-pavilion",
        "solar-ceramic",
        "velvet-nebula",
    ] {
        assert!(ids.contains(&expected), "missing Signature pack {expected}");
    }

    // 2. Verify Strict Independence of Axes: Theme, Dock Shape/Layout, Contrast Boost, Widget Sync
    state.prefs.shell_architecture = "leica-dial".into();
    state.dock_bar_layout = "FullWidth".into();
    state.prefs.dock_bar_layout = "FullWidth".into();
    state.prefs.dock_edge = "Left".into();
    let base_wcag = WcagBadgeSummary::from_theme(&state.resolved_theme());
    assert!(state.apply_hit_action(
        StudioHitTarget::SetContrastPreset(1).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!((state.prefs.theme_contrast_boost - 0.5).abs() < 0.001);
    assert!(state.apply_hit_action(
        StudioHitTarget::SetContrastPreset(2).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!((state.prefs.theme_contrast_boost - 1.0).abs() < 0.001);
    let boosted_wcag = WcagBadgeSummary::from_theme(&state.resolved_theme());
    assert!(boosted_wcag.passes_v9_contract);
    assert!(
        boosted_wcag.report.secondary_on_surface2 >= base_wcag.report.secondary_on_surface2 - 0.01
    );

    // Selecting another theme MUST preserve Dock shape, layout, edge, and Contrast Boost
    state.select_theme("solar-ceramic");
    assert_eq!(state.active_theme_id, "solar-ceramic");
    assert_eq!(state.prefs.shell_architecture, "leica-dial");
    assert_eq!(state.dock_bar_layout, "FullWidth");
    assert_eq!(state.prefs.dock_edge, "Left");
    assert!((state.prefs.theme_contrast_boost - 1.0).abs() < 0.001);

    // Switching Dock layout/arch MUST preserve active_theme_id and Contrast Boost
    assert!(state.apply_hit_action(
        StudioHitTarget::SetDockBarLayout(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_theme_id, "solar-ceramic");
    assert!((state.prefs.theme_contrast_boost - 1.0).abs() < 0.001);

    // Contrast slider + Standart preset
    assert!(state.apply_hit_action(
        StudioHitTarget::ContrastSlider.to_hit_action(),
        50.0,
        10.0,
        RectF::new(0.0, 0.0, 100.0, 20.0),
    ));
    assert!((state.prefs.theme_contrast_boost - 0.5).abs() < 0.02);
    assert!(state.apply_hit_action(
        StudioHitTarget::SetContrastPreset(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!((state.prefs.theme_contrast_boost - 0.0).abs() < 0.001);

    // 3. Verify 4-Step Modular Flow Bar navigation (`JumpConfigStep(0..=3)`)
    assert!(state.apply_hit_action(
        StudioHitTarget::JumpConfigStep(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::DockAndShell);
    assert_eq!(state.dock_sub_tab, DockSubTab::DesignStyle);

    assert!(state.apply_hit_action(
        StudioHitTarget::JumpConfigStep(2).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::ThemesAndOptics);
    assert_eq!(state.themes_sub_tab, ThemesSubTab::GlassAndMaterial);

    assert!(state.apply_hit_action(
        StudioHitTarget::JumpConfigStep(3).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::WidgetsGallery);

    // Explicit skin click disables SyncThemeToWidgets cleanly so user intent is never fought
    assert!(state.pref_value(PrefToggleId::SyncThemeToWidgets));
    let _ = state.drain_commands();
    assert!(state.apply_hit_action(
        StudioHitTarget::SetDesktopWidgetSkin(2).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(!state.pref_value(PrefToggleId::SyncThemeToWidgets));
    let skin_cmds = state.drain_commands();
    assert!(skin_cmds.contains(&StudioCommand::TogglePreference {
        key: "sync_theme_to_widgets".into(),
        enabled: false,
    }));
    assert!(skin_cmds.contains(&StudioCommand::SetDesktopWidgetSkin(
        "porcelain-matte".into()
    )));

    // Re-enable SyncThemeToWidgets and jump back to Step 1 (Renk Teması)
    assert!(state.apply_hit_action(
        StudioHitTarget::TogglePref(PrefToggleId::SyncThemeToWidgets).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.pref_value(PrefToggleId::SyncThemeToWidgets));
    assert!(state.apply_hit_action(
        StudioHitTarget::JumpConfigStep(1).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::ThemesAndOptics);
    assert_eq!(state.themes_sub_tab, ThemesSubTab::PresetThemes);

    // 4. Verify ApplyThemeWallpaper, RestoreOriginalWallpaper, and AutoSyncThemeWallpaper commands
    state.select_theme("bosphorus-dusk");
    let _ = state.drain_commands();
    assert!(!state.pref_value(PrefToggleId::AutoSyncThemeWallpaper));
    assert!(state.apply_hit_action(
        StudioHitTarget::ApplyThemeWallpaper.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(
        state.wallpaper_status_msg.as_deref(),
        Some("Duvar kağıdı uygulanıyor…")
    );
    assert!(state.apply_hit_action(
        StudioHitTarget::RestoreOriginalWallpaper.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(
        state.wallpaper_status_msg.as_deref(),
        Some("Orijinal duvar kağıdı geri yüklendi")
    );
    assert!(state.apply_hit_action(
        StudioHitTarget::TogglePref(PrefToggleId::AutoSyncThemeWallpaper).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.prefs.auto_sync_theme_wallpaper);
    assert!(state.pref_value(PrefToggleId::AutoSyncThemeWallpaper));

    let cmds = state.drain_commands();
    assert_eq!(
        cmds,
        vec![
            StudioCommand::ApplyThemeWallpaper("bosphorus-dusk".into()),
            StudioCommand::RestoreOriginalWallpaper,
            StudioCommand::TogglePreference {
                key: "auto_sync_theme_wallpaper".into(),
                enabled: true,
            },
        ]
    );

    // 5. Verify unified single-screen Tasarım Stüdyosu renders ALL 4 sections in ONE frame:
    //    Bölüm 1 (Dock Şekli & Düzeni + Tüm 21 Stil →), Bölüm 2 (Themes + Wallpaper/Widget Sync),
    //    Bölüm 3 (4 ColorSlot roles + 12 Quick Swatches + 2D HSV + Hue + Extract/Reset),
    //    Bölüm 4 (5 Materials + Contrast presets/slider + Opacity 50-100% + Blur + 6 Icon Looks)
    //    with ZERO redundant 4-subtab bar or 4-step top banner!
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();

    state.prefs.saved_original_wallpaper_path = None;
    let mut has_apply = false;
    let mut has_restore = false;
    let mut has_sync = false;
    let mut has_widget_sync = false;
    let mut has_all_21_jump = false;
    let mut subtab_nodes = 0usize;
    let mut dock_layout_nodes = 0usize;
    let mut dock_quick_shape_nodes = 0usize;
    let mut color_slot_nodes = 0usize;
    let mut quick_swatch_nodes = 0usize;
    let mut material_nodes = 0usize;
    let mut icon_look_nodes = 0usize;
    let mut has_hsv_pad = false;
    let mut has_hsv_hue = false;
    let mut has_opacity = false;
    let mut has_blur = false;
    let mut has_contrast_slider = false;
    let mut contrast_presets = [false; 3];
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
                Some(StudioHitTarget::ApplyThemeWallpaper) => has_apply = true,
                Some(StudioHitTarget::RestoreOriginalWallpaper) => has_restore = true,
                Some(StudioHitTarget::TogglePref(PrefToggleId::AutoSyncThemeWallpaper)) => {
                    has_sync = true;
                }
                Some(StudioHitTarget::TogglePref(PrefToggleId::SyncThemeToWidgets)) => {
                    has_widget_sync = true;
                }
                Some(StudioHitTarget::JumpConfigStep(0)) => has_all_21_jump = true,
                Some(StudioHitTarget::SetThemesSubTab(_)) => subtab_nodes += 1,
                Some(StudioHitTarget::SetDockBarLayout(_)) => dock_layout_nodes += 1,
                Some(StudioHitTarget::SelectDockArch(_)) => dock_quick_shape_nodes += 1,
                Some(StudioHitTarget::SelectColorSlot(_)) => color_slot_nodes += 1,
                Some(StudioHitTarget::PickQuickSwatch(_)) => quick_swatch_nodes += 1,
                Some(StudioHitTarget::HsvSvPad) => has_hsv_pad = true,
                Some(StudioHitTarget::HsvHueBar) => has_hsv_hue = true,
                Some(StudioHitTarget::SelectMaterial(_)) => material_nodes += 1,
                Some(StudioHitTarget::SelectIconLook(_)) => icon_look_nodes += 1,
                Some(StudioHitTarget::OpacitySlider) => has_opacity = true,
                Some(StudioHitTarget::BlurSlider) => has_blur = true,
                Some(StudioHitTarget::ContrastSlider) => has_contrast_slider = true,
                Some(StudioHitTarget::SetContrastPreset(i)) if (i as usize) < 3 => {
                    contrast_presets[i as usize] = true;
                }
                _ => {}
            }
        }
    })?;
    assert!(has_apply && has_sync && has_widget_sync && !has_restore && has_all_21_jump);
    assert_eq!(
        subtab_nodes, 0,
        "4-subtab bar must be removed on unified Design Studio"
    );
    assert_eq!(dock_layout_nodes, 3);
    assert_eq!(dock_quick_shape_nodes, 6);
    assert_eq!(color_slot_nodes, 4);
    assert_eq!(quick_swatch_nodes, 12);
    assert_eq!(material_nodes, 5);
    assert_eq!(icon_look_nodes, 6);
    assert!(has_hsv_pad && has_hsv_hue && has_opacity && has_blur && has_contrast_slider);
    assert_eq!(contrast_presets, [true, true, true]);

    // Verify 12 1-click quick color swatches apply exact hex to the selected ColorSlot
    let _ = state.drain_commands();
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectColorSlot(ColorSlot::AccentSecondary).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.apply_hit_action(
        StudioHitTarget::PickQuickSwatch(2).to_hit_action(), // #10B981 Zümrüt
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(
        state.user_overrides.colors.accent_secondary.as_deref(),
        Some("#10B981")
    );
    assert!(state
        .drain_commands()
        .contains(&StudioCommand::UpdateCustomColor {
            slot: ColorSlot::AccentSecondary,
            hex: "#10B981".into(),
        }));

    // Verify OpacitySlider maps 0..1 cleanly to 50%..100%
    assert!(state.apply_hit_action(
        StudioHitTarget::OpacitySlider.to_hit_action(),
        0.0,
        10.0,
        RectF::new(0.0, 0.0, 100.0, 20.0),
    ));
    assert!((state.surface_opacity - 0.50).abs() < 0.005);

    state.prefs.saved_original_wallpaper_path =
        Some(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into());
    let mut restore_bounds = None;
    let mut apply_bounds = None;
    let mut sync_bounds = None;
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
                Some(StudioHitTarget::ApplyThemeWallpaper) => apply_bounds = Some(n.bounds),
                Some(StudioHitTarget::RestoreOriginalWallpaper) => restore_bounds = Some(n.bounds),
                Some(StudioHitTarget::TogglePref(PrefToggleId::AutoSyncThemeWallpaper)) => {
                    sync_bounds = Some(n.bounds);
                }
                _ => {}
            }
        }
    })?;
    let (ab, rb, sb) = (
        apply_bounds.ok_or_else(|| anyhow::anyhow!("ApplyThemeWallpaper missing"))?,
        restore_bounds.ok_or_else(|| anyhow::anyhow!("RestoreOriginalWallpaper missing"))?,
        sync_bounds.ok_or_else(|| anyhow::anyhow!("AutoSyncThemeWallpaper missing"))?,
    );
    assert!(ab.right() <= rb.x && rb.right() <= sb.x);

    // 6. Verify Turkish search finds all 8 Signature themes, new ColorSlot roles, Contrast & Widget Sync
    for (q, expected_id) in [
        ("Boğaz Şafağı", "theme-bosphorus"),
        ("Obsidyen İpek", "theme-obsidian-silk"),
        ("Kuzey Fiyort", "theme-alpine-fjord"),
        ("Bakır Atölye", "theme-amber-atelier"),
        ("Kobalt Prizma", "theme-cobalt-prism"),
        ("Adaçayı Pavyon", "theme-sage-pavilion"),
        ("Porselen Gün", "theme-solar-ceramic"),
        ("İndigo Ufuk", "theme-velvet-nebula"),
        ("Butonlar & Seçili Öğe", "hsv-color-studio"),
        ("Dock & Panel Zemini", "hsv-color-studio"),
        ("Kontrast Güçlendirme", "theme-contrast-boost"),
        ("Temayı Widget'lara Yedir", "widgets-sync-theme"),
        ("Duvar Kağıdı Eşleme", "theme-wallpaper-sync"),
    ] {
        let hits = search_settings(q);
        assert!(
            hits.iter().any(|m| m.entry.setting_id == expected_id),
            "query '{q}' did not match '{expected_id}'"
        );
    }

    state.theme_filter = ThemeGalleryFilter::All;
    state.set_search_query("Boğaz Şafağı".into());
    assert!(state.apply_hit_action(
        StudioHitTarget::SearchResult(0).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.active_section, StudioSection::ThemesAndOptics);
    assert_eq!(state.themes_sub_tab, ThemesSubTab::PresetThemes);
    assert_eq!(state.theme_filter, ThemeGalleryFilter::Signature);

    Ok(())
}

#[test]
fn system_update_check_transitions_and_renders_clean_150dpi_banner() -> Result<()> {
    use aurora_core::ReleaseManifest;
    use aurora_settings::StudioUpdatePhase;

    let mut state = StudioState::default();
    state.set_section(StudioSection::SystemAndRecovery);
    state.select_theme("solar-ceramic");
    let _ = state.drain_commands();
    assert_eq!(state.update_phase, StudioUpdatePhase::Idle);

    // 1. Clicking CheckUpdates immediately moves to Checking and prevents duplicate clicks
    assert!(state.apply_hit_action(
        StudioHitTarget::CheckUpdates.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert_eq!(state.update_phase, StudioUpdatePhase::Checking);
    assert!(state.preview.update_status_label.contains("denetleniyor"));
    assert_eq!(state.drain_commands(), vec![StudioCommand::CheckForUpdates]);

    assert!(!state.apply_hit_action(
        StudioHitTarget::CheckUpdates.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(state.drain_commands().is_empty());

    // 2. Render UpdateAvailable state at 150% DPI & verify banner + inline action targets
    let man = ReleaseManifest {
        version: "9.2.0".into(),
        published_at_utc: "2026-12-29T16:30:00Z".into(),
        download_url: "https://github.com/MuharremDidici/ProjectAurora/releases/download/v9.2.0/Aurora-Kurulum-v9.2.0-x64.exe".into(),
        sha256: "F".repeat(64),
        release_notes: "Doğrulamalı güncelleme paketi".into(),
    };
    state.update_phase = StudioUpdatePhase::UpdateAvailable {
        manifest: man.clone(),
        checked_at_hhmm: "19:45".into(),
    };
    state.preview.update_status_label =
        "Yeni sürüm hazır: v9.2.0 · SHA-256 doğrulandı (19:45)".into();

    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let out_dir = repo_golden_dir();
    std::fs::create_dir_all(&out_dir)?;
    let out_png = out_dir.join("settings-system-update-150dpi.png");

    let mut install_rects = Vec::new();
    let mut notes_rects = Vec::new();
    let mut check_rects = Vec::new();

    render_offscreen_to_png(&gpu, 1560, 1290, 144.0, &out_png, |p, dw, dh| {
        let frame = render_studio_frame(
            p,
            dw,
            dh,
            1.5,
            dev_gen,
            true,
            &mut state,
            &mut text_cache,
            &mut atlas,
        );
        for n in frame.nodes() {
            match StudioHitTarget::from_hit_action(n.action) {
                Some(StudioHitTarget::InstallUpdate) => install_rects.push(n.bounds),
                Some(StudioHitTarget::OpenReleasePage) => notes_rects.push(n.bounds),
                Some(StudioHitTarget::CheckUpdates) => check_rects.push(n.bounds),
                _ => {}
            }
        }
    })?;

    assert_eq!(read_png_dimensions(&out_png)?, (1560, 1290));
    assert!(
        install_rects.len() >= 2,
        "expected banner + inline InstallUpdate buttons"
    );
    assert_eq!(notes_rects.len(), 1);
    assert_eq!(check_rects.len(), 1);
    // Banner buttons must not overlap
    assert!(install_rects[0].right() <= notes_rects[0].x);

    // 3. Clicking InstallUpdate transitions to Downloading and emits DownloadAndInstallUpdate
    assert!(state.apply_hit_action(
        StudioHitTarget::InstallUpdate.to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    assert!(matches!(
        state.update_phase,
        StudioUpdatePhase::Downloading {
            progress_pct: 0,
            ..
        }
    ));
    assert_eq!(
        state.drain_commands(),
        vec![StudioCommand::DownloadAndInstallUpdate(man)]
    );

    Ok(())
}
