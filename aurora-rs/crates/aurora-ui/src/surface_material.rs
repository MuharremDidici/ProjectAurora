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
        if let Some(op) = prefs.effective_surface_opacity_override() {
            mat = mat.with_user_opacity(op);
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
}
