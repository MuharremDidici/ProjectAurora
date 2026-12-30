//! Shared live surface material resolver and macOS Sequoia / visionOS popover chrome tokens
//! for Direct2D crystal shells across Dock, Dynamic Island, Flyouts, and Context Menus.

use aurora_core::{Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{
    crisp_hairline_dip, InteractionState, MaterialKind, MaterialSpec, ShadowLayerSpec,
    ThemeSnapshot,
};
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF};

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

/// Resolves the unified macOS Sequoia / visionOS popover/menu shell material without altering
/// custom Dock architecture `surface1` hues.
///
/// - **Light Mode:** lifts `surface1` cleanly toward crisp alabaster `#FAFAFC` (at most 6% theme
///   tint), with a specular top catchlight and whisper `rgba(15, 23, 42, 0.09)` outer hairline.
/// - **Dark Mode:** deep obsidian crystal glass with a `rgba(255, 255, 255, 0.11)` outer rim.
/// - **High Contrast:** untouched (`ForcedHighContrast`).
pub(crate) fn resolve_popover_material(
    theme: &ThemeSnapshot,
    prefs: &ShellRuntimePreferences,
) -> MaterialSpec {
    let mut mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    if theme.is_high_contrast || mat.kind == MaterialKind::ForcedHighContrast {
        return mat;
    }

    let explicit_op = prefs
        .effective_surface_opacity_override()
        .map(|op| op.clamp(0.35, 1.0));
    let theme_boost = ((theme.material.border_width_dip - 1.0) / 0.65).clamp(0.0, 1.0);
    let boost = prefs.effective_theme_contrast_boost().max(theme_boost);

    if theme.color_mode == ColorMode::Light {
        if mat.kind != MaterialKind::OledInk {
            let alabaster = Color::from_hex("#FAFAFC");
            let lifted = alabaster.lerp(theme.surface1, 0.06);
            if explicit_op.is_none() && mat.kind == MaterialKind::FrostedMica && boost <= 0.01 {
                mat.tint_opacity = 0.88;
            }
            mat.tint_color = lifted.with_alpha(mat.tint_opacity);
            mat.rim.key_light_color = Color::rgba(255, 255, 255, 0.94);
            mat.rim.exit_light_color = Color::rgba(15, 23, 42, 0.09);
            mat.contact_shadow = ShadowLayerSpec {
                offset_y_dip: 2.0,
                blur_dip: 8.0,
                color: Color::rgba(15, 23, 42, 0.08),
            };
            mat.lift_shadow = ShadowLayerSpec {
                offset_y_dip: 10.0,
                blur_dip: 28.0,
                color: Color::rgba(15, 23, 42, 0.11),
            };
        }
    } else if mat.kind == MaterialKind::FrostedMica {
        let obsidian = Color::from_hex("#0E1017");
        let depth = obsidian.lerp(theme.surface1, 0.28);
        mat.tint_color = depth.with_alpha(mat.tint_opacity);
        mat.rim.key_light_color = Color::rgba(255, 255, 255, 0.20);
        mat.rim.exit_light_color = Color::rgba(255, 255, 255, 0.11);
    }

    if boost > 0.01 {
        let key_a = (mat.rim.key_light_color.a + boost * 0.18).min(0.96);
        let exit_a = (mat.rim.exit_light_color.a + boost * 0.22).min(0.92);
        mat.rim.key_light_color = mat.rim.key_light_color.with_alpha(key_a);
        mat.rim.exit_light_color = mat.rim.exit_light_color.with_alpha(exit_a);
    }
    mat
}

/// Paints a unified macOS Sequoia / visionOS popover or menu shell with crisp alabaster lift in
/// Light Mode, deep obsidian crystal glass in Dark Mode, specular top catchlight, and whisper
/// outer hairline while leaving Windows High Contrast untouched.
pub(crate) fn paint_popover_shell(
    painter: &Painter<'_>,
    rect: RectF,
    radius: f32,
    theme: &ThemeSnapshot,
    prefs: &ShellRuntimePreferences,
    builder: &mut LayoutFrameBuilder,
) {
    let mat = resolve_popover_material(theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radius, theme, &mat, true);

    let theme_boost = ((theme.material.border_width_dip - 1.0) / 0.65).clamp(0.0, 1.0);
    let boost = prefs.effective_theme_contrast_boost().max(theme_boost);
    if theme.is_high_contrast || mat.kind == MaterialKind::ForcedHighContrast || boost > 0.01 {
        return;
    }

    let is_light = theme.color_mode == ColorMode::Light;
    let rad = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
    let hairline = if is_light {
        Color::rgba(15, 23, 42, 0.09)
    } else {
        Color::rgba(255, 255, 255, 0.11)
    };
    painter.stroke_rounded_rect(
        rect.inset(0.4, 0.4),
        (rad - 0.4).max(0.0),
        hairline,
        0.8,
        false,
    );

    let catch_inset = rad.max(10.0).min(rect.w * 0.35);
    let catch_w = (rect.w - catch_inset * 2.0).max(0.0);
    if catch_w > 8.0 {
        let catchlight = if is_light {
            Color::rgba(255, 255, 255, 0.82)
        } else {
            Color::rgba(255, 255, 255, 0.16)
        };
        painter.fill_rect(
            RectF::new(rect.x + catch_inset, rect.y + 0.9, catch_w, 0.9),
            catchlight,
        );
    }
}

/// Borderless macOS Sequoia translucent hover/pressed pill wash for menu rows and controls.
#[inline]
pub(crate) fn popover_hover_fill(theme: &ThemeSnapshot, pressed: bool) -> Color {
    if theme.is_high_contrast {
        return if pressed {
            theme.control_pressed
        } else {
            theme.control_hover
        };
    }
    if theme.color_mode == ColorMode::Light {
        Color::rgba(15, 23, 42, if pressed { 0.10 } else { 0.06 })
    } else {
        Color::rgba(255, 255, 255, if pressed { 0.13 } else { 0.08 })
    }
}

/// Accessible soft coral danger ink tuned for both alabaster Light and obsidian Dark shells.
#[inline]
pub(crate) fn popover_danger_ink(theme: &ThemeSnapshot) -> Color {
    if theme.is_high_contrast {
        theme.state_danger
    } else if theme.color_mode == ColorMode::Light {
        Color::from_hex("#C81E1E")
    } else {
        Color::from_hex("#FB7185")
    }
}

/// Soft coral translucent hover/pressed background for destructive menu actions.
#[inline]
pub(crate) fn popover_danger_fill(theme: &ThemeSnapshot, pressed: bool) -> Color {
    if theme.color_mode == ColorMode::Light {
        Color::from_hex("#EF4444").with_alpha(if pressed { 0.15 } else { 0.09 })
    } else {
        Color::from_hex("#FB7185").with_alpha(if pressed { 0.22 } else { 0.14 })
    }
}

/// Subtle recessed pill-trough fill used behind segmented selectors and search wells.
#[inline]
pub(crate) fn popover_trough_fill(theme: &ThemeSnapshot) -> Color {
    if theme.is_high_contrast {
        theme.surface_recessed
    } else if theme.color_mode == ColorMode::Light {
        Color::rgba(15, 23, 42, 0.055)
    } else {
        Color::rgba(255, 255, 255, 0.065)
    }
}

/// Luminous frosted card/tile background tuned for crisp separation inside Light & Dark popovers.
#[inline]
pub(crate) fn popover_card_fill(theme: &ThemeSnapshot, hovered: bool) -> Color {
    if theme.is_high_contrast {
        return if hovered {
            theme.control_hover
        } else {
            theme.surface2
        };
    }
    if theme.color_mode == ColorMode::Light {
        Color::rgba(255, 255, 255, if hovered { 0.96 } else { 0.72 })
    } else {
        Color::rgba(255, 255, 255, if hovered { 0.10 } else { 0.048 })
    }
}

/// Whisper hairline divider/rim color for popovers, menus, and recessed pill troughs.
#[inline]
pub(crate) fn popover_hairline(theme: &ThemeSnapshot) -> Color {
    if theme.is_high_contrast {
        theme.border_strong
    } else if theme.color_mode == ColorMode::Light {
        Color::rgba(15, 23, 42, 0.085)
    } else {
        Color::rgba(255, 255, 255, 0.095)
    }
}

/// Subtle frosted medallion wash rendered behind row icons inside menus and pickers.
#[inline]
pub(crate) fn popover_icon_pill_fill(theme: &ThemeSnapshot, active: bool, danger: bool) -> Color {
    if theme.is_high_contrast {
        return theme.surface2;
    }
    let is_light = theme.color_mode == ColorMode::Light;
    if danger {
        popover_danger_fill(theme, false)
    } else if active {
        theme
            .accent_primary
            .with_alpha(if is_light { 0.12 } else { 0.18 })
    } else if is_light {
        Color::rgba(15, 23, 42, 0.045)
    } else {
        Color::rgba(255, 255, 255, 0.068)
    }
}

/// Physical-pixel-snapped whisper hairline divider for menus and popovers.
pub(crate) fn draw_popover_divider(
    painter: &Painter<'_>,
    x0: f32,
    y: f32,
    x1: f32,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
) {
    let w = crisp_hairline_dip(dpi_scale);
    painter.draw_line(x0, y, x1, y, popover_hairline(theme), w, false);
}

/// Draws a sleek recessed segmented-control trough with whisper rim and zero heavy borders.
pub(crate) fn draw_recessed_trough(
    painter: &Painter<'_>,
    r: RectF,
    radius: f32,
    theme: &ThemeSnapshot,
) {
    painter.fill_rounded_rect(r, radius, popover_trough_fill(theme));
    let rim = if theme.is_high_contrast {
        theme.border_strong
    } else if theme.color_mode == ColorMode::Light {
        Color::rgba(15, 23, 42, 0.055)
    } else {
        Color::rgba(255, 255, 255, 0.065)
    };
    painter.stroke_rounded_rect(r, radius, rim, 0.75, false);
}

/// Draws an elevated pure-white active pill in Light Mode or a soft luminous tinted capsule in
/// Dark Mode inside a recessed trough (falls back to solid `accent_primary` in High Contrast).
pub(crate) fn draw_active_segment_pill(
    painter: &Painter<'_>,
    r: RectF,
    radius: f32,
    theme: &ThemeSnapshot,
) -> Color {
    if theme.is_high_contrast {
        painter.fill_rounded_rect(r, radius, theme.accent_primary);
        return theme.accent_ink;
    }
    if theme.color_mode == ColorMode::Light {
        painter.fill_rounded_rect(
            RectF::new(r.x, r.y + 1.0, r.w, r.h),
            radius,
            Color::rgba(15, 23, 42, 0.08),
        );
        painter.fill_rounded_rect(r, radius, Color::rgba(255, 255, 255, 0.98));
        painter.stroke_rounded_rect(r, radius, Color::rgba(15, 23, 42, 0.075), 0.75, false);
        Color::from_hex("#0F172A")
    } else {
        let cap =
            Color::rgba(255, 255, 255, 0.14).lerp(theme.accent_primary.with_alpha(0.28), 0.32);
        painter.fill_rounded_rect(r, radius, cap);
        painter.stroke_rounded_rect(r, radius, Color::rgba(255, 255, 255, 0.13), 0.75, false);
        let catch_w = (r.w - radius * 1.6).max(0.0);
        if catch_w > 6.0 {
            painter.fill_rect(
                RectF::new(r.center_x() - catch_w * 0.5, r.y + 0.7, catch_w, 0.8),
                Color::rgba(255, 255, 255, 0.18),
            );
        }
        Color::from_hex("#F8FAFC")
    }
}

/// Draws a borderless macOS Sequoia translucent hover/pressed pill background for menu rows.
pub(crate) fn draw_menu_row_bg(
    painter: &Painter<'_>,
    r: RectF,
    radius: f32,
    st: InteractionState,
    danger: bool,
    theme: &ThemeSnapshot,
) {
    let pressed = st == InteractionState::Pressed;
    let hovered = matches!(
        st,
        InteractionState::Hover | InteractionState::Pressed | InteractionState::Selected
    );
    if hovered {
        let fill = if danger && !theme.is_high_contrast {
            popover_danger_fill(theme, pressed)
        } else {
            popover_hover_fill(theme, pressed)
        };
        painter.fill_rounded_rect(r, radius, fill);
    }
    if st.shows_focus_ring() {
        painter.draw_focus_ring(r, radius, theme);
    }
}

/// Draws a subtle frosted `size x size` rounded medallion carrying a centered vector icon.
// Helper accepts icon geometry, semantic state flags, and painter/theme references directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_icon_medallion(
    painter: &Painter<'_>,
    cx: f32,
    cy: f32,
    size: f32,
    radius: f32,
    icon: IconKind,
    icon_sz: f32,
    active: bool,
    danger: bool,
    icon_col: Color,
    theme: &ThemeSnapshot,
) {
    let box_r = RectF::new(cx - size * 0.5, cy - size * 0.5, size, size);
    painter.fill_rounded_rect(box_r, radius, popover_icon_pill_fill(theme, active, danger));
    if !theme.is_high_contrast && theme.color_mode == ColorMode::Light && !active && !danger {
        painter.stroke_rounded_rect(box_r, radius, Color::rgba(15, 23, 42, 0.045), 0.65, false);
    }
    painter.draw_icon(icon, cx, cy, icon_sz, icon_col);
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

    #[test]
    fn popover_material_lifts_light_to_alabaster_and_dark_to_obsidian_crystal() {
        let pal = WindowsSystemPalette::default();
        let prefs = ShellRuntimePreferences::default();

        let light = resolve_theme_by_id("frosted-quartz-light", &pal, None);
        let lm = resolve_popover_material(&light, &prefs);
        let alabaster = Color::from_hex("#FAFAFC");
        assert!((lm.tint_color.r - alabaster.r).abs() < 0.04);
        assert!((lm.tint_color.g - alabaster.g).abs() < 0.04);
        assert!((lm.tint_color.b - alabaster.b).abs() < 0.04);
        assert!((lm.rim.exit_light_color.a - 0.09).abs() < 1e-3);

        // `resolve_surface_material` preserves custom Dock surface1 hues untouched.
        let raw = resolve_surface_material(MaterialKind::FrostedMica, &light, &prefs);
        assert!((raw.tint_color.r - light.surface1.r).abs() < 1e-3);

        let dark = resolve_theme_by_id("aurora-glass-dark", &pal, None);
        let dm = resolve_popover_material(&dark, &prefs);
        assert!(dm.tint_color.r < 0.14 && dm.tint_color.g < 0.14);
        assert!((dm.rim.exit_light_color.a - 0.11).abs() < 1e-3);

        let hc_pal = WindowsSystemPalette {
            forced_high_contrast: true,
            ..WindowsSystemPalette::default()
        };
        let hc = resolve_theme_by_id("frosted-quartz-light", &hc_pal, None);
        let hm = resolve_popover_material(&hc, &prefs);
        assert_eq!(hm.kind, MaterialKind::ForcedHighContrast);
        assert!((hm.tint_opacity - 1.0).abs() < 1e-4);
    }
}
