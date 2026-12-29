//! Shared live surface material resolver for Direct2D crystal shells across Dock, Dynamic Island,
//! and pooled Flyout / Context Menu surfaces (Bug #1 live `Material` & `Opacity` Studio sync).

use aurora_core::ShellRuntimePreferences;
use aurora_design::{MaterialKind, MaterialSpec, ThemeSnapshot};

/// Resolves the foreground Direct2D [`MaterialSpec`] for a shell crystal surface, honoring live
/// user overrides persisted by Settings Studio (`material_override`, `blur_sigma_override`, and
/// `surface_opacity_override`) while strictly preserving Windows High Contrast legibility.
pub fn resolve_surface_material(
    default_kind: MaterialKind,
    theme: &ThemeSnapshot,
    prefs: &ShellRuntimePreferences,
) -> MaterialSpec {
    let kind = prefs
        .effective_material_override()
        .map(MaterialKind::from_str_lossy)
        .unwrap_or(default_kind);
    let mut mat = MaterialSpec::resolve(
        kind,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    if !theme.is_high_contrast {
        if let Some(sigma) = prefs.effective_blur_sigma_override() {
            mat.blur_sigma = if mat.kind.is_opaque() {
                0.0
            } else {
                sigma.clamp(0.0, 32.0)
            };
        }
        let explicit_op = prefs
            .effective_surface_opacity_override()
            .map(|op| op.clamp(0.35, 1.0));
        if let Some(op) = explicit_op {
            mat = mat.with_user_opacity(op);
        }
        let theme_boost = ((theme.material.border_width_dip - 1.0) / 0.65).clamp(0.0, 1.0);
        let boost = prefs.effective_theme_contrast_boost().max(theme_boost);
        if boost > 0.01 {
            if explicit_op.is_none() {
                let boosted_op = (mat.tint_opacity + (1.0 - mat.tint_opacity) * boost * 0.35)
                    .clamp(mat.tint_opacity, 1.0);
                mat.tint_opacity = boosted_op;
                mat.tint_color = mat.tint_color.with_alpha(boosted_op);
            }
            mat.border_width_dip = mat
                .border_width_dip
                .max(theme.material.border_width_dip)
                .max(1.0 + boost * 0.65);
            mat.rim.stroke_dip = mat.rim.stroke_dip.max(mat.border_width_dip);
            let key_a = (mat.rim.key_light_color.a + boost * 0.18).min(0.96);
            let exit_a = (mat.rim.exit_light_color.a + boost * 0.22).min(0.92);
            mat.rim.key_light_color = mat.rim.key_light_color.with_alpha(key_a);
            mat.rim.exit_light_color = mat.rim.exit_light_color.with_alpha(exit_a);
        }
    }
    mat
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};

    #[test]
    fn resolve_surface_material_honors_material_blur_and_opacity_overrides() {
        let pal = WindowsSystemPalette::default();
        let theme = resolve_theme_by_id("aurora-glass-dark", &pal, None);
        let default_prefs = ShellRuntimePreferences::default();

        let base = resolve_surface_material(MaterialKind::ClearCrystal, &theme, &default_prefs);
        assert_eq!(base.kind, MaterialKind::ClearCrystal);

        // Switching to OLED Ink visibly switches material kind and drives opacity >= 0.95 (opaque)
        let mut oled_prefs = ShellRuntimePreferences {
            material_override: Some("oled-ink".into()),
            blur_sigma_override: Some(20.0),
            ..Default::default()
        };
        oled_prefs.normalize();
        let oled = resolve_surface_material(MaterialKind::ClearCrystal, &theme, &oled_prefs);
        assert_eq!(oled.kind, MaterialKind::OledInk);
        assert_eq!(oled.blur_sigma, 0.0);
        assert!(oled.tint_opacity >= 0.95);
        assert!(oled.tint_color.a > base.tint_color.a);

        // Adjusting surface_opacity_override visibly changes FrostedMica / ClearCrystal tint alpha
        let mut op_prefs = ShellRuntimePreferences {
            material_override: Some("clear-crystal".into()),
            blur_sigma_override: Some(14.0),
            surface_opacity_override: Some(0.92),
            ..Default::default()
        };
        op_prefs.normalize();
        let dense = resolve_surface_material(MaterialKind::FrostedMica, &theme, &op_prefs);
        assert_eq!(dense.kind, MaterialKind::ClearCrystal);
        assert!((dense.blur_sigma - 14.0).abs() < 0.01);
        assert!((dense.tint_opacity - 0.92).abs() < 0.01);
        assert!((dense.tint_color.a - 0.92).abs() < 0.01);
        assert!((dense.tint_color.a - base.tint_color.a).abs() > 0.15);

        // Windows High Contrast ignores user material & opacity overrides strictly
        let hc_pal = WindowsSystemPalette {
            forced_high_contrast: true,
            ..WindowsSystemPalette::default()
        };
        let hc_theme = resolve_theme_by_id("aurora-glass-dark", &hc_pal, None);
        let hc_mat = resolve_surface_material(MaterialKind::ClearCrystal, &hc_theme, &op_prefs);
        assert_eq!(hc_mat.kind, MaterialKind::ForcedHighContrast);
        assert!((hc_mat.tint_opacity - 1.0).abs() < 0.01);
    }

    #[test]
    fn resolve_surface_material_honors_contrast_border_width_and_low_explicit_opacity() {
        use aurora_design::UserOverrides;

        let pal = WindowsSystemPalette::default();
        let boosted_theme = resolve_theme_by_id(
            "aurora-glass-dark",
            &pal,
            Some(&UserOverrides {
                contrast_boost: 0.5,
                ..Default::default()
            }),
        );
        let mut prefs = ShellRuntimePreferences {
            material_override: Some("frosted-mica".into()),
            surface_opacity_override: Some(0.50),
            theme_contrast_boost: 0.5,
            ..Default::default()
        };
        prefs.normalize();

        let mat = resolve_surface_material(MaterialKind::ClearCrystal, &boosted_theme, &prefs);
        assert_eq!(mat.kind, MaterialKind::FrostedMica);
        assert!(
            (mat.tint_opacity - 0.50).abs() < 1e-4,
            "explicit 0.50 opacity must not be raised by contrast boost or FrostedMica floor"
        );
        assert!((mat.tint_color.a - 0.50).abs() < 1e-4);
        assert!(mat.border_width_dip > 1.30);
        assert!(mat.rim.stroke_dip >= mat.border_width_dip - 1e-4);
    }
}
