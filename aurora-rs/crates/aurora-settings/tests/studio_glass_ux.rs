//! Unit & GPU visual-diff tests for Settings Studio `Cam, Kontrast & İkon Görünümü`,
//! Live Preview Stage material/blur/Surface1 fidelity, and opaque-to-glass promotion.

use anyhow::Result;
use aurora_core::{Color, ShellRuntimePreferences};
use aurora_design::{MaterialKind, MaterialSpec};
use aurora_render::{render_offscreen_rgba, GpuContext, IconAtlas, RectF, TextLayoutCache};
use aurora_settings::{
    render_studio_frame, ColorSlot, StudioCommand, StudioHitTarget, StudioSection, StudioState,
    ThemesSubTab,
};

#[test]
fn switching_materials_clears_stale_overrides_and_syncs_signature_defaults() {
    let mut state = StudioState::new(ShellRuntimePreferences::default(), "bosphorus-dusk");

    // Apply stale manual blur & opacity overrides first on FrostedMica
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectMaterial(MaterialKind::FrostedMica).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    state.set_blur_sigma(31.0);
    state.set_surface_opacity(0.61);
    assert_eq!(state.prefs.blur_sigma_override, Some(31.0));
    assert_eq!(state.prefs.surface_opacity_override, Some(0.61));
    let _ = state.drain_commands();

    // Switch to OledInk -> clears stale overrides & updates sliders to OledInk signature defaults
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectMaterial(MaterialKind::OledInk).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    let snap_oled = state.resolved_theme();
    let sig_oled = MaterialSpec::resolve(
        MaterialKind::OledInk,
        snap_oled.color_mode,
        snap_oled.surface1,
        snap_oled.border_strong,
        false,
        true,
    );
    assert_eq!(state.active_material, MaterialKind::OledInk);
    assert_eq!(state.prefs.blur_sigma_override, None);
    assert_eq!(state.prefs.surface_opacity_override, None);
    assert_eq!(state.user_overrides.blur_sigma, None);
    assert_eq!(state.user_overrides.colors.surface_opacity, None);
    assert!((state.blur_sigma - sig_oled.blur_sigma).abs() < 0.01);
    assert!((state.surface_opacity - sig_oled.tint_opacity).abs() < 0.01);
    assert_eq!(
        state.drain_commands(),
        vec![StudioCommand::SetMaterial(MaterialKind::OledInk)]
    );

    // Switch to LiquidGlass -> clears overrides & updates sliders to LiquidGlass signature defaults
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectMaterial(MaterialKind::LiquidGlass).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    let snap_lg = state.resolved_theme();
    let sig_lg = MaterialSpec::resolve(
        MaterialKind::LiquidGlass,
        snap_lg.color_mode,
        snap_lg.surface1,
        snap_lg.border_strong,
        false,
        true,
    );
    assert_eq!(state.active_material, MaterialKind::LiquidGlass);
    assert_eq!(state.prefs.blur_sigma_override, None);
    assert_eq!(state.prefs.surface_opacity_override, None);
    assert!((state.blur_sigma - sig_lg.blur_sigma).abs() < 0.01);
    assert!((state.surface_opacity - sig_lg.tint_opacity).abs() < 0.01);
    assert!(state.blur_sigma > 0.5);
    assert!(state.surface_opacity < 0.70);
    assert_eq!(
        state.drain_commands(),
        vec![StudioCommand::SetMaterial(MaterialKind::LiquidGlass)]
    );
}

#[test]
fn dragging_blur_or_opacity_slider_on_opaque_material_promotes_to_clear_crystal() {
    let mut state = StudioState::new(ShellRuntimePreferences::default(), "aurora-glass-dark");

    // Select OledInk (opaque)
    state.select_material(MaterialKind::OledInk);
    assert_eq!(state.active_material, MaterialKind::OledInk);
    assert!((state.blur_sigma - 0.0).abs() < 0.01);
    let _ = state.drain_commands();

    // Drag BlurSlider to 50% (16 DIP) -> MUST promote to ClearCrystal and emit SetMaterial + SetBlurSigma
    assert!(state.apply_hit_action(
        StudioHitTarget::BlurSlider.to_hit_action(),
        50.0,
        10.0,
        RectF::new(0.0, 0.0, 100.0, 20.0),
    ));
    assert_eq!(state.active_material, MaterialKind::ClearCrystal);
    assert!((state.blur_sigma - 16.0).abs() < 0.5);
    assert_eq!(
        state.prefs.material_override.as_deref(),
        Some("clear-crystal")
    );
    assert_eq!(state.prefs.blur_sigma_override, Some(16.0));
    assert!(
        state.surface_opacity < 0.90,
        "promoted ClearCrystal should unlock translucent opacity, got {}",
        state.surface_opacity
    );
    assert_eq!(
        state.drain_commands(),
        vec![
            StudioCommand::SetMaterial(MaterialKind::ClearCrystal),
            StudioCommand::SetBlurSigma(16.0),
        ]
    );

    // Select PorcelainMatte (opaque) -> drag OpacitySlider to 70% (< 0.93) -> MUST promote to ClearCrystal
    state.select_material(MaterialKind::PorcelainMatte);
    assert_eq!(state.active_material, MaterialKind::PorcelainMatte);
    let _ = state.drain_commands();

    assert!(state.apply_hit_action(
        StudioHitTarget::OpacitySlider.to_hit_action(),
        40.0, // 0.50 + 0.40 * 0.50 = 0.70
        10.0,
        RectF::new(0.0, 0.0, 100.0, 20.0),
    ));
    assert_eq!(state.active_material, MaterialKind::ClearCrystal);
    assert!((state.surface_opacity - 0.70).abs() < 0.01);
    assert!(state.blur_sigma > 0.5);
    let cmds = state.drain_commands();
    assert_eq!(cmds.len(), 2);
    assert_eq!(
        cmds[0],
        StudioCommand::SetMaterial(MaterialKind::ClearCrystal)
    );
    assert!(matches!(cmds[1], StudioCommand::SetSurfaceOpacity(op) if (op - 0.70).abs() < 0.01));
}

#[test]
fn custom_surface1_persists_under_canonical_theme_id_and_flows_to_material_tint() {
    let mut state = StudioState::new(ShellRuntimePreferences::default(), "bosphorus-dusk");
    let _ = state.drain_commands();

    // Select ColorSlot::Surface1 and apply warm sand #D3BA92
    assert!(state.apply_hit_action(
        StudioHitTarget::SelectColorSlot(ColorSlot::Surface1).to_hit_action(),
        0.0,
        0.0,
        RectF::default(),
    ));
    state.set_hsv(aurora_settings::HsvColor::from_hex("#D3BA92"));

    assert_eq!(
        state
            .prefs
            .theme_customization("bosphorus-dusk")
            .and_then(|e| e.surface1.as_deref()),
        Some("#D3BA92")
    );

    let snap = state.resolved_theme();
    let expected = Color::from_hex("#D3BA92");
    assert!((snap.surface1.r - expected.r).abs() < 0.02);
    assert!((snap.surface1.g - expected.g).abs() < 0.02);
    assert!((snap.surface1.b - expected.b).abs() < 0.02);
    assert!((snap.material.tint_color.r - expected.r).abs() < 0.02);
    assert!((snap.material.tint_color.g - expected.g).abs() < 0.02);
    assert!((snap.material.tint_color.b - expected.b).abs() < 0.02);

    assert!(state
        .drain_commands()
        .contains(&StudioCommand::UpdateCustomColor {
            slot: ColorSlot::Surface1,
            hex: "#D3BA92".into(),
        }));
}

#[test]
fn preview_stage_and_optics_controls_reflect_surface1_blur_and_custom_contrast() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dev_gen = gpu.device_generation();
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();

    // 1. Live Preview Stage on leica-dial MUST change Dock pixels when Surface1 changes
    let mut base_state = StudioState::new(
        ShellRuntimePreferences {
            shell_architecture: "leica-dial".into(),
            dock_bar_layout: "Unified".into(),
            ..Default::default()
        },
        "aurora-glass-dark",
    );
    base_state.set_section(StudioSection::ThemesAndOptics);
    base_state.select_material(MaterialKind::ClearCrystal);
    base_state.set_blur_sigma(0.0);

    let img_base = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut base_state,
            &mut text_cache,
            &mut atlas,
        );
    })?;

    let mut blurred_state = base_state.clone();
    blurred_state.set_blur_sigma(28.0);
    let img_blurred = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut blurred_state,
            &mut text_cache,
            &mut atlas,
        );
    })?;

    // Check Dock region inside the Live Preview Stage (approx x 280..960, y 180..240)
    let mut blur_diff_px = 0usize;
    for y in 180..240 {
        for x in 280..960 {
            if img_base.get_pixel(x, y) != img_blurred.get_pixel(x, y) {
                blur_diff_px += 1;
            }
        }
    }
    assert!(
        blur_diff_px > 400,
        "dragging Cam Bulanıklığı 0 -> 28 DIP must visibly frost Live Preview Stage Dock (diff={blur_diff_px})"
    );

    // 2. Custom Surface1 (#D3BA92) on leica-dial MUST visibly tint Live Preview Stage Dock
    let mut tinted_state = base_state.clone();
    tinted_state.hsv_slot = ColorSlot::Surface1;
    tinted_state.set_hsv(aurora_settings::HsvColor::from_hex("#D3BA92"));
    let img_tinted = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let _ = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut tinted_state,
            &mut text_cache,
            &mut atlas,
        );
    })?;
    let mut tint_diff_px = 0usize;
    for y in 180..240 {
        for x in 280..960 {
            if img_base.get_pixel(x, y) != img_tinted.get_pixel(x, y) {
                tint_diff_px += 1;
            }
        }
    }
    assert!(
        tint_diff_px > 1500,
        "custom Surface1 on leica-dial must visibly recolor Live Preview Stage Dock (diff={tint_diff_px})"
    );

    // 3. Intermediate Contrast (%33) emits `%33 · Özel` and OledInk emits opaque blur cue cleanly
    let mut optics_state = StudioState::new(ShellRuntimePreferences::default(), "bosphorus-dusk");
    optics_state.set_section(StudioSection::ThemesAndOptics);
    optics_state.set_contrast_boost(0.33);
    optics_state.select_material(MaterialKind::OledInk);
    optics_state.set_themes_sub_tab(ThemesSubTab::GlassAndMaterial);

    let mut contrast_value = None;
    let mut blur_value = None;
    let _ = render_offscreen_rgba(&gpu, 1040, 740, 96.0, |p, dw, dh| {
        let f = render_studio_frame(
            p,
            dw,
            dh,
            1.0,
            dev_gen,
            true,
            &mut optics_state,
            &mut text_cache,
            &mut atlas,
        );
        for n in f.nodes() {
            match StudioHitTarget::from_hit_action(n.action) {
                Some(StudioHitTarget::ContrastSlider) => contrast_value = n.a11y.value.clone(),
                Some(StudioHitTarget::BlurSlider) => blur_value = n.a11y.value.clone(),
                _ => {}
            }
        }
    })?;
    assert_eq!(contrast_value.as_deref(), Some("%33 · Özel"));
    assert!(
        blur_value
            .as_deref()
            .is_some_and(|v| v.contains("Opak — kaydırarak cam aç")),
        "expected opaque blur guidance cue, got {blur_value:?}"
    );

    Ok(())
}
