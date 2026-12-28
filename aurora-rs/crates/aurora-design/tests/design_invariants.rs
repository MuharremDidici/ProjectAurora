//! Cross-module integration tests verifying all Aurora Crystal v9 design system invariants.

use std::collections::HashSet;

use aurora_core::models::{compute_dock_reserved_work_area_for_arch, PhysicalRect};
use aurora_design::{
    bake_icon_look, built_in_theme_packs, canonical_theme_id, concentric_radius,
    contrast_ratio_colors, resolve_theme_by_id, theme_pack_by_id, BgraSurface, Color, ColorMode,
    DockStyleSpec, IconBakeContext, IconLook, InteractionState, InteractionStyle, IslandStyleSpec,
    MaterialKind, RadiusProfile, SurfaceKind, SurfaceRadii, ThemeColorCustomization, ThemeSnapshot,
    ThemeTransition, TypeRole, UserOverrides, WindowsSystemPalette, WCAG_AAA_NORMAL,
    WCAG_AA_NORMAL,
};

#[test]
fn every_curated_theme_passes_wcag_aa_aaa_and_adaptive_material_legibility() {
    let packs = built_in_theme_packs();
    assert_eq!(
        packs.len(),
        17,
        "expected 14 v8.4.9 + 3 v9.0 flagship themes"
    );

    let mut seen_ids = HashSet::new();
    let mut seen_names = HashSet::new();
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
    ];
    for (alias, canonical) in aliases {
        assert_eq!(canonical_theme_id(alias), canonical);
        assert_eq!(resolve_theme_by_id(alias, &win, None).id, canonical);
    }
    assert_eq!(
        resolve_theme_by_id("unknown-pack", &win, None).id,
        "aurora-glass-dark"
    );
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
