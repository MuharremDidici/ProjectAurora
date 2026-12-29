//! Single-authority immutable `ThemeSnapshot` and strict 4-layer token cascade.
//!
//! Cascade order (`DESIGN_SYSTEM.md` §2.1):
//! `BasePalette < WindowsSystemPalette < ThemePack < UserOverrides`
//! Concrete semantic slots resolve layer-first; derived aliases resolve alias-second.

use aurora_core::tokens::{is_valid_hex_color, Color, ColorMode, VisualStyle};

use crate::contrast::{
    contrast_ratio_colors, ensure_min_contrast, pick_readable_ink_color, relative_luminance_color,
    ContrastReport, LIGHT_SURFACE_LUMINANCE_THRESHOLD, WCAG_AA_NON_TEXT,
};
use crate::geometry::RadiusProfile;
use crate::material::{MaterialKind, MaterialSpec};
use crate::theme_catalog::{theme_pack_by_id, ThemeCategory, ThemePack};
pub use crate::theme_transition::{
    BasePalette, ThemeTransition, UserOverrides, WindowsSystemPalette, THEME_CROSSFADE_DURATION_MS,
};

/// Single-authority immutable pre-resolved theme snapshot consumed directly by GPU renderers.
/// Zero hex parsing and zero heap allocations occur during frame rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSnapshot {
    pub id: String,
    pub display_name: String,
    pub category: ThemeCategory,
    pub color_mode: ColorMode,
    pub visual_style: VisualStyle,
    pub is_high_contrast: bool,

    // Canvas & Elevation
    pub canvas: Color,
    pub surface1: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub surface_elevated: Color,
    pub surface_recessed: Color,
    pub scrim_overlay: Color,

    // Typography Ink
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    pub accent_ink: Color,

    // Borders & Optical Rims
    pub border_subtle: Color,
    pub border_strong: Color,
    pub hairline_divider: Color,
    pub rim_key_light: Color,
    pub rim_exit_light: Color,
    pub sheen_top: Color,

    // Interactive & Focus
    pub control_rest: Color,
    pub control_hover: Color,
    pub control_pressed: Color,
    pub selection_fill: Color,
    pub focus_indicator: Color,

    // Brand & Semantic Status
    pub accent_primary: Color,
    pub accent_secondary: Color,
    pub accent_soft: Color,
    pub accent_tint: Color,
    pub accent_ring: Color,
    pub state_success: Color,
    pub state_warning: Color,
    pub state_danger: Color,
    pub state_info: Color,

    // Material & Geometry
    pub material: MaterialSpec,
    pub surface_opacity: f32,
    pub radius_profile: RadiusProfile,
    pub shadow_intensity: f32,
}

impl ThemeSnapshot {
    /// Resolves an immutable [`ThemeSnapshot`] through the strict 4-layer cascade:
    /// `BasePalette < WindowsSystemPalette < ThemePack < UserOverrides`.
    pub fn resolve(
        pack: &ThemePack,
        windows: &WindowsSystemPalette,
        overrides: Option<&UserOverrides>,
    ) -> Self {
        let mut p = BasePalette::for_mode(pack.color_mode);
        apply_pack_layer(&mut p, pack);

        if windows.use_system_accent
            && !windows.forced_high_contrast
            && pack.default_material != MaterialKind::ForcedHighContrast
        {
            if let Some(sys_acc) = windows.system_accent {
                p.accent_primary = ensure_min_contrast(sys_acc, p.surface1, 4.5);
            }
        }

        let mut surface_opacity = pack.surface_opacity.clamp(0.35, 1.0);
        let mut material_kind = pack.default_material;
        let mut radius_profile = pack.radius_profile;
        let mut user_blur = None;
        let mut contrast_boost = 0.0_f32;
        let mut has_custom_surface1 = false;
        let mut has_explicit_opacity = false;

        if let Some(ov) = overrides {
            (has_custom_surface1, has_explicit_opacity) = apply_user_overrides(
                &mut p,
                ov,
                &mut surface_opacity,
                &mut material_kind,
                &mut radius_profile,
                &mut user_blur,
            );
            if ov.contrast_boost.is_finite() {
                contrast_boost = ov.contrast_boost.clamp(0.0, 1.0);
            }
        }

        let is_hc = windows.forced_high_contrast
            || pack.default_material == MaterialKind::ForcedHighContrast;
        if contrast_boost > 0.01 && !windows.forced_high_contrast {
            apply_contrast_boost(
                &mut p,
                contrast_boost,
                &mut surface_opacity,
                has_custom_surface1,
                has_explicit_opacity,
            );
        }
        if windows.forced_high_contrast {
            apply_forced_high_contrast(&mut p, windows);
            surface_opacity = 1.0;
            material_kind = MaterialKind::ForcedHighContrast;
        }

        // Alias-second derivation from finalized concrete slots
        let is_light = p.color_mode == ColorMode::Light;
        let accent_ink = if windows.forced_high_contrast {
            windows.hc_highlight_text
        } else {
            pick_readable_ink_color(p.accent_primary)
        };
        let focus_on_s1 = ensure_min_contrast(p.accent_primary, p.surface1, WCAG_AA_NON_TEXT);
        let focus_indicator =
            if contrast_ratio_colors(focus_on_s1, p.surface_elevated) >= WCAG_AA_NON_TEXT {
                focus_on_s1
            } else {
                ensure_min_contrast(focus_on_s1, p.surface_elevated, WCAG_AA_NON_TEXT)
            };

        let mut material = MaterialSpec::resolve(
            material_kind,
            p.color_mode,
            p.surface1,
            p.border_strong,
            is_hc,
            windows.transparency_enabled,
        );
        if let Some(sigma) = user_blur {
            material = material.with_user_blur(sigma);
        }
        if has_explicit_opacity {
            material = material.with_user_opacity(surface_opacity);
        }
        if contrast_boost > 0.01 && !is_hc {
            if !has_explicit_opacity {
                let boosted_op = (material.tint_opacity
                    + (1.0 - material.tint_opacity) * contrast_boost * 0.35)
                    .clamp(material.tint_opacity, 1.0);
                material.tint_opacity = boosted_op;
                material.tint_color = material.tint_color.with_alpha(boosted_op);
            }
            material.border_width_dip = 1.0 + contrast_boost * 0.65;
            material.rim.stroke_dip = material.rim.stroke_dip.max(material.border_width_dip);
            let key_a = (material.rim.key_light_color.a + contrast_boost * 0.18).min(0.96);
            let exit_a = (material.rim.exit_light_color.a + contrast_boost * 0.22).min(0.92);
            material.rim.key_light_color = material.rim.key_light_color.with_alpha(key_a);
            material.rim.exit_light_color = material.rim.exit_light_color.with_alpha(exit_a);
        }

        let hairline_divider = if is_hc {
            p.border_strong
        } else if is_light {
            Color::rgba(15, 23, 42, 0.10 + contrast_boost * 0.14)
        } else {
            Color::rgba(255, 255, 255, 0.10 + contrast_boost * 0.14)
        };

        Self {
            id: pack.id.clone(),
            display_name: pack.display_name.clone(),
            category: pack.category,
            color_mode: p.color_mode,
            visual_style: if is_hc {
                VisualStyle::HighContrast
            } else {
                pack.visual_style
            },
            is_high_contrast: is_hc,
            canvas: p.canvas,
            surface1: p.surface1,
            surface2: p.surface2,
            surface3: p.surface3,
            surface_elevated: p.surface_elevated,
            surface_recessed: if is_light {
                p.surface2.lerp(Color::BLACK, 0.04)
            } else {
                p.surface1.lerp(Color::BLACK, 0.25)
            },
            scrim_overlay: material.tint_color,
            text_primary: p.text_primary,
            text_secondary: p.text_secondary,
            text_muted: p.text_secondary.lerp(p.text_disabled, 0.45),
            text_disabled: p.text_disabled,
            accent_ink,
            border_subtle: p.border_subtle,
            border_strong: p.border_strong,
            hairline_divider,
            rim_key_light: material.rim.key_light_color,
            rim_exit_light: material.rim.exit_light_color,
            sheen_top: material.sheen.top_color,
            control_rest: if is_light {
                Color::rgba(15, 23, 42, 0.04 + contrast_boost * 0.03)
            } else {
                Color::rgba(255, 255, 255, 0.05 + contrast_boost * 0.03)
            },
            control_hover: if is_light {
                Color::rgba(15, 23, 42, 0.08 + contrast_boost * 0.05)
            } else {
                Color::rgba(255, 255, 255, 0.10 + contrast_boost * 0.05)
            },
            control_pressed: if is_light {
                Color::rgba(15, 23, 42, 0.13 + contrast_boost * 0.06)
            } else {
                Color::rgba(255, 255, 255, 0.16 + contrast_boost * 0.06)
            },
            selection_fill: p
                .accent_primary
                .with_alpha(if is_light { 0.14 } else { 0.18 }),
            focus_indicator,
            accent_primary: p.accent_primary,
            accent_secondary: p.accent_secondary,
            accent_soft: p
                .accent_primary
                .with_alpha(if is_light { 0.12 } else { 0.15 }),
            accent_tint: p
                .accent_primary
                .with_alpha(if is_light { 0.20 } else { 0.24 }),
            accent_ring: p.accent_primary.with_alpha(0.50),
            state_success: p.state_success,
            state_warning: p.state_warning,
            state_danger: p.state_danger,
            state_info: p.state_info,
            material,
            surface_opacity,
            radius_profile,
            shadow_intensity: if is_hc { 0.0 } else { pack.shadow_intensity },
        }
    }

    /// Computes a full WCAG 2.1 contrast audit report for this snapshot.
    pub fn contrast_report(&self) -> ContrastReport {
        ContrastReport {
            primary_on_surface1: contrast_ratio_colors(self.text_primary, self.surface1),
            secondary_on_surface2: contrast_ratio_colors(self.text_secondary, self.surface2),
            accent_on_surface1: contrast_ratio_colors(self.accent_primary, self.surface1),
            accent_ink_on_accent: contrast_ratio_colors(self.accent_ink, self.accent_primary),
            focus_on_surface1: contrast_ratio_colors(self.focus_indicator, self.surface1),
            focus_on_elevated: contrast_ratio_colors(self.focus_indicator, self.surface_elevated),
            accent_secondary_on_surface1: contrast_ratio_colors(
                self.accent_secondary,
                self.surface1,
            ),
            disabled_on_surface1: contrast_ratio_colors(self.text_disabled, self.surface1),
        }
    }

    /// Smoothly interpolates paint tokens between `self` and `other` at `t` in `[0.0, 1.0]`.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return self.clone();
        }
        if t >= 1.0 {
            return other.clone();
        }
        let meta = if t < 0.5 { self } else { other };
        Self {
            id: meta.id.clone(),
            display_name: meta.display_name.clone(),
            category: meta.category,
            color_mode: meta.color_mode,
            visual_style: meta.visual_style,
            is_high_contrast: meta.is_high_contrast,
            canvas: self.canvas.lerp(other.canvas, t),
            surface1: self.surface1.lerp(other.surface1, t),
            surface2: self.surface2.lerp(other.surface2, t),
            surface3: self.surface3.lerp(other.surface3, t),
            surface_elevated: self.surface_elevated.lerp(other.surface_elevated, t),
            surface_recessed: self.surface_recessed.lerp(other.surface_recessed, t),
            scrim_overlay: self.scrim_overlay.lerp(other.scrim_overlay, t),
            text_primary: self.text_primary.lerp(other.text_primary, t),
            text_secondary: self.text_secondary.lerp(other.text_secondary, t),
            text_muted: self.text_muted.lerp(other.text_muted, t),
            text_disabled: self.text_disabled.lerp(other.text_disabled, t),
            accent_ink: self.accent_ink.lerp(other.accent_ink, t),
            border_subtle: self.border_subtle.lerp(other.border_subtle, t),
            border_strong: self.border_strong.lerp(other.border_strong, t),
            hairline_divider: self.hairline_divider.lerp(other.hairline_divider, t),
            rim_key_light: self.rim_key_light.lerp(other.rim_key_light, t),
            rim_exit_light: self.rim_exit_light.lerp(other.rim_exit_light, t),
            sheen_top: self.sheen_top.lerp(other.sheen_top, t),
            control_rest: self.control_rest.lerp(other.control_rest, t),
            control_hover: self.control_hover.lerp(other.control_hover, t),
            control_pressed: self.control_pressed.lerp(other.control_pressed, t),
            selection_fill: self.selection_fill.lerp(other.selection_fill, t),
            focus_indicator: self.focus_indicator.lerp(other.focus_indicator, t),
            accent_primary: self.accent_primary.lerp(other.accent_primary, t),
            accent_secondary: self.accent_secondary.lerp(other.accent_secondary, t),
            accent_soft: self.accent_soft.lerp(other.accent_soft, t),
            accent_tint: self.accent_tint.lerp(other.accent_tint, t),
            accent_ring: self.accent_ring.lerp(other.accent_ring, t),
            state_success: self.state_success.lerp(other.state_success, t),
            state_warning: self.state_warning.lerp(other.state_warning, t),
            state_danger: self.state_danger.lerp(other.state_danger, t),
            state_info: self.state_info.lerp(other.state_info, t),
            material: self.material.lerp(other.material, t),
            surface_opacity: self.surface_opacity
                + (other.surface_opacity - self.surface_opacity) * t,
            radius_profile: meta.radius_profile,
            shadow_intensity: self.shadow_intensity
                + (other.shadow_intensity - self.shadow_intensity) * t,
        }
    }
}

fn apply_hex(slot: &mut Color, hex: &str) {
    if is_valid_hex_color(hex) {
        *slot = Color::from_hex(hex);
    }
}

fn apply_pack_layer(p: &mut BasePalette, pack: &ThemePack) {
    apply_hex(&mut p.canvas, &pack.colors.canvas);
    apply_hex(&mut p.surface1, &pack.colors.surface1);
    apply_hex(&mut p.surface2, &pack.colors.surface2);
    apply_hex(&mut p.surface3, &pack.colors.surface3);
    apply_hex(&mut p.surface_elevated, &pack.colors.surface_elevated);
    apply_hex(&mut p.text_primary, &pack.colors.text_primary);
    apply_hex(&mut p.text_secondary, &pack.colors.text_secondary);
    apply_hex(&mut p.text_disabled, &pack.colors.text_disabled);
    apply_hex(&mut p.border_subtle, &pack.colors.border_subtle);
    apply_hex(&mut p.border_strong, &pack.colors.border_strong);
    apply_hex(&mut p.accent_primary, &pack.colors.accent_primary);
    apply_hex(&mut p.accent_secondary, &pack.colors.accent_secondary);
    apply_hex(&mut p.state_success, &pack.colors.state_success);
    apply_hex(&mut p.state_warning, &pack.colors.state_warning);
    apply_hex(&mut p.state_danger, &pack.colors.state_danger);
    apply_hex(&mut p.state_info, &pack.colors.state_info);
}

fn apply_user_overrides(
    p: &mut BasePalette,
    ov: &UserOverrides,
    surface_opacity: &mut f32,
    material_kind: &mut MaterialKind,
    radius_profile: &mut RadiusProfile,
    user_blur: &mut Option<f32>,
) -> (bool, bool) {
    let c = &ov.colors;
    let mut surface1_changed = false;
    let mut explicit_opacity = false;
    if let Some(hex) = c
        .accent_primary
        .as_deref()
        .filter(|s| is_valid_hex_color(s))
    {
        p.accent_primary = Color::from_hex(hex);
    }
    if let Some(hex) = c
        .accent_secondary
        .as_deref()
        .filter(|s| is_valid_hex_color(s))
    {
        p.accent_secondary = Color::from_hex(hex);
    }
    if let Some(hex) = c.surface1.as_deref().filter(|s| is_valid_hex_color(s)) {
        p.surface1 = Color::from_hex(hex);
        surface1_changed = true;
        p.color_mode = if relative_luminance_color(p.surface1) > LIGHT_SURFACE_LUMINANCE_THRESHOLD {
            ColorMode::Light
        } else {
            ColorMode::Dark
        };
    }
    if let Some(hex) = c.surface2.as_deref().filter(|s| is_valid_hex_color(s)) {
        p.surface2 = Color::from_hex(hex);
    }
    if let Some(hex) = c.text_primary.as_deref().filter(|s| is_valid_hex_color(s)) {
        p.text_primary = Color::from_hex(hex);
    } else if surface1_changed {
        let base = BasePalette::for_mode(p.color_mode);
        p.text_primary = base.text_primary;
        p.text_secondary = base.text_secondary;
        p.text_disabled = base.text_disabled;
    }
    if let Some(op) = c.surface_opacity.filter(|v| v.is_finite()) {
        *surface_opacity = (op as f32).clamp(0.35, 1.0);
        explicit_opacity = true;
    }
    if let Some(m) = ov.material {
        *material_kind = m;
    }
    if let Some(rp) = ov.radius_profile {
        *radius_profile = rp;
    }
    *user_blur = ov.blur_sigma;
    (surface1_changed, explicit_opacity)
}

fn apply_contrast_boost(
    p: &mut BasePalette,
    boost: f32,
    surface_opacity: &mut f32,
    has_custom_surface1: bool,
    has_explicit_opacity: bool,
) {
    let b = boost.clamp(0.0, 1.0);
    let is_light = p.color_mode == ColorMode::Light;
    let (surf_tgt, ink_tgt) = if is_light {
        (Color::WHITE, Color::BLACK)
    } else {
        (Color::BLACK, Color::WHITE)
    };
    let (c_k, s1_k, s2_k, s3_k, ev_k) = if is_light {
        (0.45, 0.65, 0.45, 0.35, 0.80)
    } else {
        (0.55, 0.55, 0.45, 0.40, 0.40)
    };
    let (t_k, sec_k, bs_k, bg_k) = match (is_light, has_custom_surface1) {
        (true, true) => (0.55, 0.65, 0.42, 0.60),
        (true, false) => (0.35, 0.55, 0.30, 0.45),
        (false, true) => (0.45, 0.65, 0.40, 0.58),
        (false, false) => (0.25, 0.55, 0.28, 0.42),
    };
    p.canvas = p.canvas.lerp(surf_tgt, b * c_k);
    if !has_custom_surface1 {
        p.surface1 = p.surface1.lerp(surf_tgt, b * s1_k);
    }
    p.surface2 = p.surface2.lerp(surf_tgt, b * s2_k);
    p.surface3 = p.surface3.lerp(surf_tgt, b * s3_k);
    p.surface_elevated = p.surface_elevated.lerp(surf_tgt, b * ev_k);
    p.text_primary = p.text_primary.lerp(ink_tgt, b * t_k);
    p.text_secondary = p.text_secondary.lerp(p.text_primary, b * sec_k);
    p.text_disabled = p.text_disabled.lerp(p.text_secondary, b * 0.28);
    p.border_subtle = p.border_subtle.lerp(ink_tgt, b * bs_k);
    p.border_strong = p.border_strong.lerp(ink_tgt, b * bg_k);
    if !has_explicit_opacity {
        *surface_opacity =
            (*surface_opacity + (1.0 - *surface_opacity) * b * 0.30).clamp(0.35, 1.0);
    }
}

fn apply_forced_high_contrast(p: &mut BasePalette, windows: &WindowsSystemPalette) {
    p.canvas = windows.hc_window;
    p.surface1 = windows.hc_window;
    p.surface2 = windows.hc_window;
    p.surface3 = windows.hc_window;
    p.surface_elevated = windows.hc_window;
    p.text_primary = windows.hc_window_text;
    p.text_secondary = windows.hc_window_text;
    p.border_subtle = windows.hc_window_text;
    p.border_strong = windows.hc_window_text;
    p.accent_primary = windows.hc_highlight;
    p.color_mode = if relative_luminance_color(p.surface1) > LIGHT_SURFACE_LUMINANCE_THRESHOLD {
        ColorMode::Light
    } else {
        ColorMode::Dark
    };
}

/// Resolves a curated built-in theme by canonical or legacy ID.
pub fn resolve_theme_by_id(
    id: &str,
    windows: &WindowsSystemPalette,
    overrides: Option<&UserOverrides>,
) -> ThemeSnapshot {
    ThemeSnapshot::resolve(&theme_pack_by_id(id), windows, overrides)
}

/// Resolves the default Aurora Crystal v9 theme (`aurora-glass-dark` / Tahoe Liquid Glass).
pub fn resolve_default_theme() -> ThemeSnapshot {
    resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None)
}

#[cfg(test)]
mod tests {
    use aurora_core::tokens::ThemeColorCustomization;

    use super::*;

    #[test]
    fn contrast_boost_preserves_custom_surface1_and_explicit_opacity_on_dark_and_light() {
        let win = WindowsSystemPalette::default();
        for (theme_id, custom_hex, expected_mode) in [
            ("aurora-glass-light", "#D3BA92", ColorMode::Light),
            ("aurora-glass-dark", "#1E293B", ColorMode::Dark),
        ] {
            let expected_s1 = Color::from_hex(custom_hex);
            let base = resolve_theme_by_id(
                theme_id,
                &win,
                Some(&UserOverrides {
                    colors: ThemeColorCustomization {
                        surface1: Some(custom_hex.into()),
                        surface_opacity: Some(0.50),
                        ..Default::default()
                    },
                    material: Some(MaterialKind::ClearCrystal),
                    contrast_boost: 0.0,
                    ..Default::default()
                }),
            );
            let boosted = resolve_theme_by_id(
                theme_id,
                &win,
                Some(&UserOverrides {
                    colors: ThemeColorCustomization {
                        surface1: Some(custom_hex.into()),
                        surface_opacity: Some(0.50),
                        ..Default::default()
                    },
                    material: Some(MaterialKind::ClearCrystal),
                    contrast_boost: 0.5,
                    ..Default::default()
                }),
            );

            assert_eq!(boosted.color_mode, expected_mode);
            assert_eq!(
                boosted.surface1, expected_s1,
                "custom surface1 must stay intact under contrast_boost ({theme_id})"
            );
            assert!(
                (boosted.surface_opacity - 0.50).abs() < 1e-4,
                "explicit surface_opacity 0.50 must stay exact ({theme_id}): {}",
                boosted.surface_opacity
            );
            assert!(
                (boosted.material.tint_opacity - 0.50).abs() < 1e-4,
                "explicit material.tint_opacity 0.50 must not be raised by contrast_boost ({theme_id}): {}",
                boosted.material.tint_opacity
            );
            assert!(
                (boosted.material.tint_color.a - 0.50).abs() < 1e-4,
                "material.tint_color alpha must stay 0.50 ({theme_id})"
            );
            assert!(
                boosted.material.border_width_dip > base.material.border_width_dip + 0.25,
                "border_width_dip must thicken under contrast_boost ({theme_id}): {} -> {}",
                base.material.border_width_dip,
                boosted.material.border_width_dip
            );
            assert!(
                boosted.material.rim.stroke_dip >= boosted.material.border_width_dip - 1e-4,
                "rim.stroke_dip must track contrast_boost border width ({theme_id})"
            );
            assert!(
                contrast_ratio_colors(boosted.text_primary, boosted.surface1)
                    > contrast_ratio_colors(base.text_primary, base.surface1),
                "text_primary contrast must increase ({theme_id})"
            );
            assert!(
                contrast_ratio_colors(boosted.text_secondary, boosted.surface1)
                    > contrast_ratio_colors(base.text_secondary, base.surface1),
                "text_secondary contrast must increase ({theme_id})"
            );
            assert!(
                contrast_ratio_colors(boosted.border_strong, boosted.surface1)
                    > contrast_ratio_colors(base.border_strong, base.surface1),
                "border_strong contrast must increase ({theme_id})"
            );
        }
    }
}
