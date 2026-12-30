//! Six unmistakable Aurora Crystal v9 Desktop Widget visual skins (`clear-crystal`,
//! `liquid-glass`, `porcelain-matte`, `frameless`, `hardware-dial`, `neon-hud`).
//!
//! Each skin maintains strict WCAG ink contrast across both Dark and Porcelain Light themes
//! and respects OS Forced High Contrast without glass-on-glass stacking.

use aurora_core::{Color, ColorMode};
use aurora_design::{MaterialKind, MaterialSpec, SurfaceRadii};
use aurora_render::{Painter, RectF};

use crate::desktop::skin_frame::{paint_theme_synced_surface, widget_accent_color};
use crate::traits::{DesktopRenderContext, DesktopWidgetSkin};

/// Canonical `(skin_id, turkish_label)` catalog for Settings Studio & Edit Mode pickers.
pub const DESKTOP_WIDGET_SKINS: &[(&str, &str)] = &[
    ("clear-crystal", "Kristal Cam"),
    ("liquid-glass", "Sıvı Cam"),
    ("porcelain-matte", "Porselen Mat"),
    ("frameless", "Çerçevesiz"),
    ("hardware-dial", "Donanım Kadranı"),
    ("neon-hud", "Neon HUD"),
];

/// Returns the plain Turkish label for any canonical or legacy desktop skin ID.
pub fn desktop_widget_skin_label_tr(skin_id: &str) -> &'static str {
    DesktopWidgetSkin::from_str_lossy(skin_id).label_tr()
}

/// Paints the active skin shell for a Desktop Widget and returns its padded inner content rect.
pub fn paint_skin_surface(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>) -> RectF {
    let r = ctx.bounds;
    let small = ctx.instance.size.eq_ignore_ascii_case("S");
    let radii = SurfaceRadii::for_desktop_widget(small);

    let outer_radius = if ctx.sync_theme_to_widgets {
        paint_theme_synced_surface(p, ctx, r, radii.outer)
    } else {
        match ctx.skin {
            DesktopWidgetSkin::ClearCrystal => paint_clear_crystal(p, ctx, r, radii.outer),
            DesktopWidgetSkin::LiquidGlass => paint_liquid_glass(p, ctx, r, radii.outer),
            DesktopWidgetSkin::PorcelainMatte => paint_porcelain_matte(p, ctx, r, radii.outer),
            DesktopWidgetSkin::FramelessTypography => {
                return paint_frameless(p, ctx, r, radii.outer)
            }
            DesktopWidgetSkin::HardwareDial => paint_hardware_dial(p, ctx, r),
            DesktopWidgetSkin::NeonHud => paint_neon_hud(p, ctx, r),
        }
        radii.outer
    };

    if ctx.selected {
        p.stroke_rounded_rect(
            r.outset(2.0, 2.0),
            outer_radius + 2.0,
            ctx.theme.accent_primary,
            2.0,
            false,
        );
    } else if ctx.edit_mode {
        p.stroke_rounded_rect(r, outer_radius, ctx.theme.border_strong, 1.0, true);
    }

    r.inset(14.0, 12.0)
}

/// Lifts Light Mode widget glass toward crisp macOS Sonoma/Sequoia luminous frost while
/// preserving whisper-delicate hairlines and soft diffused elevation shadows.
fn calibrate_skin_material(
    mat: &mut MaterialSpec,
    ctx: &DesktopRenderContext<'_>,
    light_mix_surface: f32,
    light_alpha: f32,
) {
    let theme = ctx.theme;
    if theme.is_high_contrast {
        return;
    }
    let is_light = theme.color_mode == ColorMode::Light;
    let has_user_op = ctx.instance.opacity.is_some();
    if is_light {
        let base = Color::WHITE.lerp(theme.surface1, light_mix_surface);
        let alpha = if has_user_op {
            mat.tint_color.a
        } else {
            light_alpha
        };
        mat.tint_color = base.with_alpha(alpha);
        mat.atmospheric_hue_alpha = mat.atmospheric_hue_alpha.min(0.02);
        mat.rim.key_light_color = Color::rgba(255, 255, 255, 0.90);
        mat.rim.exit_light_color = Color::rgba(15, 23, 42, 0.06);
        mat.rim.stroke_dip = 1.0;
        mat.border_width_dip = 1.0;
        mat.lift_shadow.color = Color::rgba(15, 23, 42, 0.13);
        mat.contact_shadow.color = Color::rgba(15, 23, 42, 0.07);
    } else {
        mat.atmospheric_hue_alpha = mat.atmospheric_hue_alpha.min(0.055);
        mat.rim.key_light_color = Color::WHITE.with_alpha(0.20);
        mat.rim.exit_light_color = Color::WHITE.with_alpha(0.05);
        mat.rim.stroke_dip = 1.0;
        mat.border_width_dip = 1.0;
    }
}

/// 1. `clear-crystal` (*Kristal Cam*): crisp frosted optical glass with directional Snell rim.
fn paint_clear_crystal(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>, r: RectF, radius: f32) {
    let theme = ctx.theme;
    let is_light = theme.color_mode == ColorMode::Light;
    let mut mat = MaterialSpec::resolve(
        MaterialKind::ClearCrystal,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op);
    }
    calibrate_skin_material(&mut mat, ctx, 0.14, 0.76);
    p.draw_crystal_surface(r, radius, theme, &mat, true);
    if !theme.is_high_contrast {
        let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
        let sheen_h = (r.h * 0.34).clamp(20.0, 64.0);
        let sheen_top = Color::rgba(255, 255, 255, if is_light { 0.42 } else { 0.09 });
        p.fill_linear_gradient_rounded(
            RectF::new(r.x, r.y, r.w, sheen_h),
            0.0,
            sheen_top,
            sheen_top.with_alpha(0.0),
            true,
        );
        if clipped {
            p.pop_rounded_clip();
        }
        // Subtle crisp frost rim catchlight along the top edge
        let top_col = if is_light {
            Color::rgba(255, 255, 255, 0.90)
        } else {
            Color::WHITE.with_alpha(0.22)
        };
        p.draw_line(
            r.x + radius * 0.72,
            r.y + 1.0,
            r.right() - radius * 0.72,
            r.y + 1.0,
            top_col,
            1.0,
            false,
        );
        let hairline = if is_light {
            Color::rgba(15, 23, 42, 0.08)
        } else {
            Color::WHITE.with_alpha(0.11)
        };
        p.stroke_rounded_rect(r, radius, hairline, 1.0, false);
        if is_light {
            p.stroke_rounded_rect(
                r.inset(1.0, 1.0),
                (radius - 1.0).max(2.0),
                Color::rgba(255, 255, 255, 0.62),
                0.75,
                false,
            );
        }
    }
}

/// 2. `liquid-glass` (*Sıvı Cam*): deep curved gloss sheen + thicker specular top lip.
fn paint_liquid_glass(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>, r: RectF, radius: f32) {
    let theme = ctx.theme;
    let accent = widget_accent_color(ctx);
    let is_light = theme.color_mode == ColorMode::Light;
    let mut mat = MaterialSpec::resolve(
        MaterialKind::LiquidGlass,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op);
    }
    calibrate_skin_material(&mut mat, ctx, 0.12, 0.70);
    p.draw_crystal_surface(r, radius, theme, &mat, true);

    if theme.is_high_contrast {
        return;
    }

    let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
    // Deep curved specular gloss band across the upper 42% of the card
    let gloss_h = (r.h * 0.42).clamp(24.0, 82.0);
    let gloss_top = if is_light {
        Color::rgba(255, 255, 255, 0.56)
    } else {
        Color::rgba(255, 255, 255, 0.18)
    };
    p.fill_linear_gradient_rounded(
        RectF::new(r.x, r.y, r.w, gloss_h),
        0.0,
        gloss_top,
        gloss_top.with_alpha(0.0),
        true,
    );
    // Atmospheric convex lower internal accent refraction glow
    p.fill_radial_glow(
        r.center_x(),
        r.bottom() - 4.0,
        r.w * 0.52,
        r.h * 0.28,
        accent.with_alpha(if is_light { 0.055 } else { 0.12 }),
    );
    if clipped {
        p.pop_rounded_clip();
    }

    // Refined refractive specular top lip + whisper hairline rim
    let lip_col = if is_light {
        Color::rgba(255, 255, 255, 0.94)
    } else {
        Color::rgba(240, 248, 255, 0.42)
    };
    p.draw_line(
        r.x + radius * 0.65,
        r.y + 1.25,
        r.right() - radius * 0.65,
        r.y + 1.25,
        lip_col,
        1.8,
        false,
    );
    let outer_hairline = if is_light {
        Color::rgba(15, 23, 42, 0.08)
    } else {
        Color::WHITE.with_alpha(0.11)
    };
    p.stroke_rounded_rect(r, radius, outer_hairline, 1.0, false);
    p.stroke_rounded_rect(
        r.inset(1.0, 1.0),
        (radius - 1.0).max(4.0),
        if is_light {
            Color::rgba(255, 255, 255, 0.68)
        } else {
            accent.with_alpha(0.14)
        },
        0.85,
        false,
    );
}

/// 3. `porcelain-matte` (*Porselen Mat*): clean airy alabaster-ceramic card with soft elevation shadow.
fn paint_porcelain_matte(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>, r: RectF, radius: f32) {
    let theme = ctx.theme;
    let is_light = theme.color_mode == ColorMode::Light;
    let ceramic_tint = if is_light {
        Color::from_hex("#FAFBFD")
    } else {
        Color::from_hex("#23242A")
    };
    let mut mat = MaterialSpec::resolve(
        MaterialKind::PorcelainMatte,
        theme.color_mode,
        ceramic_tint,
        theme.border_strong,
        theme.is_high_contrast,
        false,
    );
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op.max(0.84));
    }
    if !theme.is_high_contrast && is_light {
        let alpha = if ctx.instance.opacity.is_some() {
            mat.tint_color.a
        } else {
            0.90
        };
        mat.tint_color = ceramic_tint.with_alpha(alpha);
        mat.lift_shadow.color = Color::rgba(15, 23, 42, 0.13);
        mat.contact_shadow.color = Color::rgba(15, 23, 42, 0.07);
        mat.rim.key_light_color = Color::rgba(255, 255, 255, 0.92);
        mat.rim.exit_light_color = Color::rgba(15, 23, 42, 0.06);
        mat.rim.stroke_dip = 1.0;
        mat.border_width_dip = 1.0;
    }
    p.draw_crystal_surface(r, radius, theme, &mat, true);

    if theme.is_high_contrast {
        return;
    }
    if is_light {
        let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
        let sheen_h = (r.h * 0.28).clamp(18.0, 56.0);
        p.fill_linear_gradient_rounded(
            RectF::new(r.x, r.y, r.w, sheen_h),
            0.0,
            Color::rgba(255, 255, 255, 0.58),
            Color::rgba(255, 255, 255, 0.0),
            true,
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }
    // Crisp luminous alabaster bevel + whisper hairline edge
    let rim_top = if is_light {
        Color::rgba(255, 255, 255, 0.96)
    } else {
        Color::WHITE.with_alpha(0.14)
    };
    let border_col = if is_light {
        Color::rgba(15, 23, 42, 0.08)
    } else {
        Color::WHITE.with_alpha(0.11)
    };
    p.stroke_rounded_rect(r, radius, border_col, 1.0, false);
    p.draw_line(
        r.x + radius,
        r.y + 1.0,
        r.right() - radius,
        r.y + 1.0,
        rim_top,
        1.0,
        false,
    );
}

/// Skin 4: `frameless` (*Çerçevesiz Tipografi*) — zero card border/box, floating wallpaper
/// typography with soft borderless radial legibility shadow.
fn paint_frameless(
    p: &Painter<'_>,
    ctx: &DesktopRenderContext<'_>,
    r: RectF,
    radius: f32,
) -> RectF {
    let theme = ctx.theme;
    if !theme.is_high_contrast {
        let shadow_veil = if theme.color_mode == ColorMode::Light {
            Color::rgba(255, 255, 255, 0.28)
        } else {
            Color::rgba(5, 8, 16, 0.26)
        };
        p.fill_radial_glow(
            r.center_x(),
            r.center_y(),
            r.w * 0.56,
            r.h * 0.56,
            shadow_veil,
        );
    }
    if ctx.edit_mode || ctx.selected {
        p.stroke_rounded_rect(
            r,
            radius,
            if ctx.selected {
                theme.accent_primary
            } else {
                theme.border_strong
            },
            if ctx.selected { 1.8 } else { 1.1 },
            !ctx.selected,
        );
    }
    r.inset(10.0, 8.0)
}

/// Skin 5: `hardware-dial` (*Donanım Kadranı*) — Dieter Rams / Braun matte charcoal instrument
/// panel with recessed micro-bezel, machined fasteners, and precision accent scale ticks.
fn paint_hardware_dial(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>, r: RectF) {
    let theme = ctx.theme;
    let is_light = theme.color_mode == ColorMode::Light;
    let accent = widget_accent_color(ctx);
    let chassis = if is_light {
        Color::from_hex("#E3E5E8")
    } else {
        Color::from_hex("#14161A")
    };
    let mut mat = MaterialSpec::resolve(
        MaterialKind::OledInk,
        theme.color_mode,
        chassis,
        theme.border_strong,
        theme.is_high_contrast,
        false,
    );
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op.max(0.88));
    }
    p.draw_crystal_surface(r, 12.0, theme, &mat, true);

    if theme.is_high_contrast {
        return;
    }

    // Recessed micro-bezel cavity
    let bezel = r.inset(4.0, 4.0);
    p.stroke_rounded_rect(
        bezel,
        9.0,
        if is_light {
            Color::rgba(30, 34, 42, 0.22)
        } else {
            Color::rgba(255, 255, 255, 0.12)
        },
        1.1,
        false,
    );

    let clipped = p.push_rounded_clip(bezel, 9.0);
    p.draw_dot_matrix(
        bezel.inset(5.0, 5.0),
        10.0,
        theme
            .border_subtle
            .with_alpha(if is_light { 0.36 } else { 0.28 }),
    );
    if clipped {
        p.pop_rounded_clip();
    }

    // Machined corner fasteners
    for &(cx, cy) in &[
        (r.x + 9.0, r.y + 9.0),
        (r.right() - 9.0, r.y + 9.0),
        (r.x + 9.0, r.bottom() - 9.0),
        (r.right() - 9.0, r.bottom() - 9.0),
    ] {
        p.fill_circle(cx, cy, 1.8, theme.border_strong);
    }

    // Precision Braun/Rams calibration ticks along top instrument rail
    let tick_count = 9usize;
    let span_w = (r.w * 0.34).clamp(44.0, 96.0);
    let start_x = r.center_x() - span_w * 0.5;
    let step = span_w / (tick_count - 1) as f32;
    let braun_orange = Color::from_hex("#F97316");
    for i in 0..tick_count {
        let tx = start_x + i as f32 * step;
        let is_center = i == tick_count / 2;
        let h = if is_center { 5.0 } else { 3.0 };
        let col = if is_center {
            braun_orange
        } else if i % 2 == 0 {
            accent.with_alpha(0.70)
        } else {
            theme.text_muted.with_alpha(0.55)
        };
        p.draw_line(
            tx,
            r.y + 4.5,
            tx,
            r.y + 4.5 + h,
            col,
            if is_center { 1.6 } else { 1.0 },
            false,
        );
    }
}

/// Skin 6: `neon-hud` (*Neon HUD*) — dark translucent cockpit frame with luminous chamfered
/// accent corner brackets and tactical edge hairlines.
fn paint_neon_hud(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>, r: RectF) {
    let theme = ctx.theme;
    let is_light = theme.color_mode == ColorMode::Light;
    let accent = widget_accent_color(ctx);
    let fill_top = if theme.is_high_contrast {
        theme.surface1
    } else if is_light {
        Color::rgba(235, 243, 255, 0.92)
    } else {
        Color::rgba(8, 15, 30, 0.88)
    };
    let fill_bot = if theme.is_high_contrast {
        theme.surface1
    } else if is_light {
        Color::rgba(222, 234, 250, 0.94)
    } else {
        Color::rgba(4, 9, 20, 0.92)
    };
    let (fill_top, fill_bot) = if let Some(op) = ctx.instance.opacity {
        (
            fill_top.with_alpha((fill_top.a * op).clamp(0.45, 0.96)),
            fill_bot.with_alpha((fill_bot.a * op).clamp(0.48, 0.98)),
        )
    } else {
        (fill_top, fill_bot)
    };

    let c = 10.0_f32.min(r.w * 0.12).min(r.h * 0.16);
    let pts = [
        (r.x + c, r.y),
        (r.right() - c, r.y),
        (r.right(), r.y + c),
        (r.right(), r.bottom() - c),
        (r.right() - c, r.bottom()),
        (r.x + c, r.bottom()),
        (r.x, r.bottom() - c),
        (r.x, r.y + c),
    ];
    let glow_col = if theme.is_high_contrast {
        Color::rgba(0, 0, 0, 0.0)
    } else {
        accent.with_alpha(if is_light { 0.34 } else { 0.50 })
    };
    p.draw_chamfered_shell(
        &pts,
        fill_top,
        fill_bot,
        accent.with_alpha(if is_light { 0.65 } else { 0.55 }),
        glow_col,
        1.1,
    );

    if theme.is_high_contrast {
        return;
    }

    // Subtle cockpit blueprint corner glow & hairline rails
    p.fill_radial_glow(
        r.x + 14.0,
        r.y + 14.0,
        44.0,
        36.0,
        accent.with_alpha(if is_light { 0.14 } else { 0.22 }),
    );
    p.fill_radial_glow(
        r.right() - 14.0,
        r.bottom() - 14.0,
        44.0,
        36.0,
        accent.with_alpha(if is_light { 0.12 } else { 0.18 }),
    );

    // Luminous chamfered corner brackets at all 4 corners
    let arm = 15.0_f32.min(r.w * 0.14).min(r.h * 0.22);
    let ch = 6.0_f32;
    let neon = accent;
    let glow = accent.with_alpha(0.32);

    type BracketChain = [(f32, f32); 4];
    let corners: [BracketChain; 4] = [
        // Top-left chamfered bracket
        [
            (r.x + 2.0, r.y + arm),
            (r.x + 2.0, r.y + ch + 2.0),
            (r.x + ch + 2.0, r.y + 2.0),
            (r.x + arm, r.y + 2.0),
        ],
        // Top-right chamfered bracket
        [
            (r.right() - arm, r.y + 2.0),
            (r.right() - ch - 2.0, r.y + 2.0),
            (r.right() - 2.0, r.y + ch + 2.0),
            (r.right() - 2.0, r.y + arm),
        ],
        // Bottom-right chamfered bracket
        [
            (r.right() - 2.0, r.bottom() - arm),
            (r.right() - 2.0, r.bottom() - ch - 2.0),
            (r.right() - ch - 2.0, r.bottom() - 2.0),
            (r.right() - arm, r.bottom() - 2.0),
        ],
        // Bottom-left chamfered bracket
        [
            (r.x + arm, r.bottom() - 2.0),
            (r.x + ch + 2.0, r.bottom() - 2.0),
            (r.x + 2.0, r.bottom() - ch - 2.0),
            (r.x + 2.0, r.bottom() - arm),
        ],
    ];

    for [p0, p1, p2, p3] in corners {
        for &(col, w) in &[(glow, 4.2), (neon, 2.0)] {
            p.draw_line(p0.0, p0.1, p1.0, p1.1, col, w, false);
            p.draw_line(p1.0, p1.1, p2.0, p2.1, col, w, false);
            p.draw_line(p2.0, p2.1, p3.0, p3.1, col, w, false);
        }
    }
}
