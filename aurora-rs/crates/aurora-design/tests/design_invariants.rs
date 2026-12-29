//! Cross-module integration tests verifying all Aurora Crystal v9 design system invariants.

use std::collections::HashSet;

use aurora_core::models::{compute_dock_reserved_work_area_for_arch, PhysicalRect};
use aurora_design::{
    bake_icon_look, built_in_theme_packs, canonical_theme_id, concentric_radius,
    contrast_ratio_colors, pick_readable_ink_color, resolve_theme_by_id, scene_for_theme,
    scene_subtitle_en, scene_subtitle_tr, theme_pack_by_id, AuroraSceneId, BgraSurface, Color,
    ColorMode, DockStyleSpec, IconBakeContext, IconLook, InteractionState, InteractionStyle,
    IslandStyleSpec, MaterialKind, RadiusProfile, SurfaceKind, SurfaceRadii, ThemeCategory,
    ThemeColorCustomization, ThemeSnapshot, ThemeTransition, TypeRole, UserOverrides,
    WindowsSystemPalette, SIGNATURE_THEME_IDS, WCAG_AAA_NORMAL, WCAG_AA_NORMAL,
};

#[test]
fn every_curated_theme_passes_wcag_aa_aaa_and_adaptive_material_legibility() {
    let packs = built_in_theme_packs();
    assert_eq!(
        packs.len(),
        25,
        "expected 14 v8.4.9 + 3 v9.0 flagship + 8 original Signature suite themes"
    );

    let signature_count = packs
        .iter()
        .filter(|p| p.category == ThemeCategory::Signature)
        .count();
    assert_eq!(signature_count, 8);

    let mut seen_ids = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut seen_scenes = HashSet::new();
    let win = WindowsSystemPalette::default();

    for pack in &packs {
        assert!(
            seen_ids.insert(pack.id.as_str()),
            "duplicate theme id: {}",
            pack.id
        );
        assert!(
            seen_names.insert(pack.display_name.as_str()),
            "duplicate theme name: {}",
            pack.display_name
        );

        let scene = scene_for_theme(&pack.id);
        seen_scenes.insert(scene);
        assert!(
            !scene_subtitle_tr(scene).is_empty() && !scene_subtitle_en(scene).is_empty(),
            "missing scene subtitles for {} ({scene:?})",
            pack.id
        );
        if pack.category == ThemeCategory::Signature {
            assert!(
                scene.is_signature_suite(),
                "signature theme {} must map to a signature scene (got {scene:?})",
                pack.id
            );
            assert!(
                SIGNATURE_THEME_IDS.contains(&pack.id.as_str()),
                "signature theme {} missing from SIGNATURE_THEME_IDS",
                pack.id
            );
        }

        let snap = ThemeSnapshot::resolve(pack, &win, None);
        let report = snap.contrast_report();
        assert!(
            report.passes_v9_contract(),
            "theme {} ({}) failed WCAG contract: {:?}",
            pack.display_name,
            pack.id,
            report
        );

        // Verify worst-case wallpaper legibility through the Adaptive Luminance Limiter
        let worst_wallpaper = match snap.color_mode {
            ColorMode::Dark => Color::WHITE,
            ColorMode::Light => Color::BLACK,
        };
        let eff_bg = snap.material.effective_backdrop_over(worst_wallpaper);
        let primary_over_worst = contrast_ratio_colors(snap.text_primary, eff_bg);
        let secondary_over_worst = contrast_ratio_colors(snap.text_secondary, eff_bg);
        assert!(
            primary_over_worst >= WCAG_AAA_NORMAL,
            "theme {} primary contrast over extreme wallpaper: {primary_over_worst:.2}",
            pack.id
        );
        assert!(
            secondary_over_worst >= WCAG_AA_NORMAL,
            "theme {} secondary contrast over extreme wallpaper: {secondary_over_worst:.2}",
            pack.id
        );
    }

    for scene in AuroraSceneId::ALL {
        assert!(
            seen_scenes.contains(&scene),
            "AuroraSceneId::{scene:?} is unmapped by built_in_theme_packs()"
        );
    }
}

#[test]
fn contrast_boost_monotonically_improves_or_preserves_contrast_across_all_25_themes() {
    let packs = built_in_theme_packs();
    let win = WindowsSystemPalette::default();

    for pack in &packs {
        let base = ThemeSnapshot::resolve(pack, &win, None);
        let mid = ThemeSnapshot::resolve(
            pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: 0.5,
                ..Default::default()
            }),
        );
        let max = ThemeSnapshot::resolve(
            pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: 1.0,
                ..Default::default()
            }),
        );

        let r0 = base.contrast_report();
        let r5 = mid.contrast_report();
        let r10 = max.contrast_report();

        assert!(
            r5.passes_v9_contract(),
            "theme {} failed WCAG at contrast_boost=0.5: {r5:?}",
            pack.id
        );
        assert!(
            r10.passes_v9_contract(),
            "theme {} failed WCAG at contrast_boost=1.0: {r10:?}",
            pack.id
        );

        assert!(
            r5.primary_on_surface1 + 1e-6 >= r0.primary_on_surface1
                && r10.primary_on_surface1 + 1e-6 >= r5.primary_on_surface1,
            "primary contrast not monotonic for {}: {:.2} -> {:.2} -> {:.2}",
            pack.id,
            r0.primary_on_surface1,
            r5.primary_on_surface1,
            r10.primary_on_surface1
        );
        assert!(
            r5.secondary_on_surface2 + 1e-6 >= r0.secondary_on_surface2
                && r10.secondary_on_surface2 + 1e-6 >= r5.secondary_on_surface2,
            "secondary contrast not monotonic for {}: {:.2} -> {:.2} -> {:.2}",
            pack.id,
            r0.secondary_on_surface2,
            r5.secondary_on_surface2,
            r10.secondary_on_surface2
        );

        let bsub0 = contrast_ratio_colors(base.border_subtle, base.surface1);
        let bsub5 = contrast_ratio_colors(mid.border_subtle, mid.surface1);
        let bsub10 = contrast_ratio_colors(max.border_subtle, max.surface1);
        assert!(
            bsub5 + 1e-6 >= bsub0 && bsub10 + 1e-6 >= bsub5,
            "border_subtle contrast not monotonic for {}: {bsub0:.2} -> {bsub5:.2} -> {bsub10:.2}",
            pack.id
        );

        let bstr0 = contrast_ratio_colors(base.border_strong, base.surface1);
        let bstr5 = contrast_ratio_colors(mid.border_strong, mid.surface1);
        let bstr10 = contrast_ratio_colors(max.border_strong, max.surface1);
        assert!(
            bstr5 + 1e-6 >= bstr0 && bstr10 + 1e-6 >= bstr5,
            "border_strong contrast not monotonic for {}: {bstr0:.2} -> {bstr5:.2} -> {bstr10:.2}",
            pack.id
        );

        assert_eq!(mid.accent_ink, pick_readable_ink_color(mid.accent_primary));
        assert_eq!(max.accent_ink, pick_readable_ink_color(max.accent_primary));

        // Worst-case wallpaper contrast also holds under contrast boost
        let worst_wallpaper = match max.color_mode {
            ColorMode::Dark => Color::WHITE,
            ColorMode::Light => Color::BLACK,
        };
        let eff_max = max.material.effective_backdrop_over(worst_wallpaper);
        assert!(
            contrast_ratio_colors(max.text_primary, eff_max) >= WCAG_AAA_NORMAL,
            "theme {} primary contrast over extreme wallpaper failed at boost=1.0",
            pack.id
        );
        assert!(
            contrast_ratio_colors(max.text_secondary, eff_max) >= WCAG_AA_NORMAL,
            "theme {} secondary contrast over extreme wallpaper failed at boost=1.0",
            pack.id
        );
    }

    // Verify strict measurable improvement on both dark & light signature themes and clamping of invalid boosts
    for id in ["bosphorus-dusk", "solar-ceramic"] {
        let pack = theme_pack_by_id(id);
        let base = ThemeSnapshot::resolve(&pack, &win, None);
        let clamped_nan = ThemeSnapshot::resolve(
            &pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: f32::NAN,
                ..Default::default()
            }),
        );
        let clamped_neg = ThemeSnapshot::resolve(
            &pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: -1.0,
                ..Default::default()
            }),
        );
        let max = ThemeSnapshot::resolve(
            &pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: 1.0,
                ..Default::default()
            }),
        );
        let clamped_high = ThemeSnapshot::resolve(
            &pack,
            &win,
            Some(&UserOverrides {
                contrast_boost: 2.5,
                ..Default::default()
            }),
        );
        assert_eq!(clamped_nan, base);
        assert_eq!(clamped_neg, base);
        assert_eq!(clamped_high, max);
        assert!(
            max.contrast_report().secondary_on_surface2
                > base.contrast_report().secondary_on_surface2
        );
        assert!(
            contrast_ratio_colors(max.border_strong, max.surface1)
                > contrast_ratio_colors(base.border_strong, base.surface1)
        );
    }
}

#[test]
fn all_legacy_and_flagship_theme_aliases_resolve_losslessly() {
    let win = WindowsSystemPalette::default();
    let aliases = [
        ("oled-carbon", "oled-obsidian-dark"),
        ("kyoto-paper", "warm-latte-light"),
        ("nordic-frost", "aurora-glass-dark"),
        ("rose-velvet", "sunset-kyoto-dark"),
        ("rose-velvet-dark", "sunset-kyoto-dark"),
        ("emerald-studio", "midnight-emerald-dark"),
        ("crystal-sapphire-dark", "aurora-glass-dark"),
        ("aurora-borealis-dark", "aurora-glass-dark"),
        ("matcha-paper-light", "warm-latte-light"),
        ("graphite-studio-dark", "obsidian-pro-dark"),
        ("tokyo-rain-dark", "sunset-kyoto-dark"),
        ("desert-dune-dark", "obsidian-pro-dark"),
        ("tahoe-liquid-glass", "aurora-glass-dark"),
        ("porcelain-silk", "aurora-glass-light"),
        ("midnight-obsidian", "obsidian-pro-dark"),
        ("velvet-burgundy", "sunset-kyoto-dark"),
        ("arctic-night", "arctic-night-dark"),
        ("braun-atelier", "braun-atelier-theme"),
        ("leica-dial", "leica-dial-theme"),
        ("high-contrast", "aurora-high-contrast"),
        ("bosphorus", "bosphorus-dusk"),
        ("obsidian-silk", "obsidian-silk"),
        ("fjord", "alpine-fjord"),
        ("atelier", "amber-atelier"),
        ("prism", "cobalt-prism"),
        ("pavilion", "sage-pavilion"),
        ("ceramic", "solar-ceramic"),
        ("nebula", "velvet-nebula"),
    ];
    for (alias, canonical) in aliases {
        assert_eq!(canonical_theme_id(alias), canonical);
        assert_eq!(resolve_theme_by_id(alias, &win, None).id, canonical);
    }
    assert_eq!(
        resolve_theme_by_id("unknown-pack", &win, None).id,
        "aurora-glass-dark"
    );
    assert_eq!(scene_for_theme("unknown-pack"), AuroraSceneId::TahoeCrystal);
}

#[test]
fn four_layer_cascade_transition_and_high_contrast_override() {
    let win = WindowsSystemPalette {
        system_accent: Some(Color::from_hex("#22D3EE")),
        use_system_accent: true,
        ..Default::default()
    };
    let pack = theme_pack_by_id("aurora-glass-dark");
    let overrides = UserOverrides {
        colors: ThemeColorCustomization {
            accent_primary: Some("#F97316".into()),
            surface1: Some("#F7F5F0".into()),
            surface_opacity: Some(0.92),
            ..Default::default()
        },
        material: Some(MaterialKind::PorcelainMatte),
        blur_sigma: Some(12.0),
        radius_profile: Some(RadiusProfile::Capsule),
        contrast_boost: 0.0,
    };
    let resolved = ThemeSnapshot::resolve(&pack, &win, Some(&overrides));
    assert_eq!(resolved.color_mode, ColorMode::Light);
    assert_eq!(resolved.accent_primary, Color::from_hex("#F97316"));
    assert_eq!(resolved.material.kind, MaterialKind::PorcelainMatte);
    assert!(resolved.contrast_report().primary_on_surface1 >= WCAG_AAA_NORMAL);

    let hc = ThemeSnapshot::resolve(
        &pack,
        &WindowsSystemPalette {
            forced_high_contrast: true,
            ..Default::default()
        },
        Some(&overrides),
    );
    assert!(hc.is_high_contrast);
    assert_eq!(hc.material.kind, MaterialKind::ForcedHighContrast);
    assert_eq!(hc.material.blur_sigma, 0.0);
    assert_eq!(hc.material.border_width_dip, 2.0);

    let dark = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let light = resolve_theme_by_id("aurora-glass-light", &WindowsSystemPalette::default(), None);
    let tr = ThemeTransition::new(dark.clone(), light.clone(), false);
    assert!(tr.is_active(0.0) && tr.is_active(110.0) && !tr.is_active(220.0));
    assert!(!tr.should_rebuild_backdrop_graph(140.0) && tr.should_rebuild_backdrop_graph(150.0));
    let mid = tr.evaluate(110.0);
    assert!(mid.surface1.r > dark.surface1.r && mid.surface1.r < light.surface1.r);
    assert_eq!(tr.evaluate(220.0), light);

    let instant = ThemeTransition::new(dark, light.clone(), true);
    assert!(!instant.is_active(0.0) && instant.evaluate(0.0) == light);
}

#[test]
fn surface_radii_dock_styles_island_styles_typography_and_icon_looks_integrate() {
    let mon = PhysicalRect::new(0, 0, 2560, 1440);
    assert_eq!(DockStyleSpec::all().len(), 21);
    for dock in DockStyleSpec::all() {
        let h = dock.height_for_density("Standard");
        let r = dock.radii_for_height(h);
        if dock.radius_profile != RadiusProfile::Sharp {
            assert!((r.card - concentric_radius(r.outer, r.inset)).abs() < 1e-5);
        }
        let wa = compute_dock_reserved_work_area_for_arch(
            mon, 1.0, "Bottom", 100, true, "Standard", dock.id,
        );
        assert_eq!(mon.bottom() - wa.bottom(), h as i32);
    }

    assert_eq!(IslandStyleSpec::all().len(), 8);
    for isl in IslandStyleSpec::all() {
        let r = isl.radii(true);
        assert_eq!(r.card, concentric_radius(r.outer, r.inset));
    }

    let s = SurfaceRadii::for_surface(SurfaceKind::OmniSearch, 52.0, RadiusProfile::Squircle);
    assert_eq!((s.outer, s.card, s.control), (16.0, 10.0, 8.0));

    assert_eq!(TypeRole::ALL.len(), 14);
    for role in TypeRole::ALL {
        let m = role.scaled(1.5, 1.25);
        assert!(m.line_height_dip > m.size_dip && m.min_control_height_dip >= 30.0);
    }

    let dark = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let light = resolve_theme_by_id("aurora-glass-light", &WindowsSystemPalette::default(), None);
    for theme in [&dark, &light] {
        for state in InteractionState::ALL {
            let st = InteractionStyle::resolve(state, true, theme);
            assert!(st.opacity > 0.0 && st.scale > 0.0);
        }
        let icon_opt = BgraSurface::new_transparent(32, 32);
        assert!(icon_opt.is_some());
        if let Some(mut icon) = icon_opt {
            for chunk in icon.pixels.as_chunks_mut::<4>().0 {
                chunk[0] = 240;
                chunk[1] = 160;
                chunk[2] = 48;
                chunk[3] = 255;
            }
            let ctx = IconBakeContext::from_theme(theme);
            for look in IconLook::ALL {
                let baked = bake_icon_look(&icon, look, &ctx);
                assert!(baked.is_valid());
            }
        }
    }
}
