//! Shared Aurora Crystal v9 Dock/Island chip painting primitives.
//!
//! Enforces Law 1 (zero glass-on-glass: frameless `Clean` default or subtle tonal tint +
//! 1 DIP hairline), Law 3 (solid semantic accents), and Law 5 (strict 2-line optical budget
//! with OpenType `tnum` on every numeric value).

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::traits::{ChipRenderContext, WidgetChipStyle};

/// Paints the optional frameless/tinted/hardware chip backing without nested backdrop blur.
pub fn paint_chip_backing(p: &Painter<'_>, ctx: &ChipRenderContext<'_>) {
    let r = ctx.bounds;
    if r.is_empty() {
        return;
    }
    let rad = 10.0_f32.min(r.h * 0.44);
    let theme = ctx.theme;

    if let Some(ov) = ctx.glass_override {
        let base_tint = ov
            .tint_hex
            .as_deref()
            .filter(|h| is_valid_hex_color(h))
            .map(Color::from_hex)
            .unwrap_or(theme.surface_elevated);
        let alpha = ov.opacity.unwrap_or(0.24).clamp(0.08, 0.72);
        match ov.style_mode {
            WidgetChipStyle::Clean => {}
            WidgetChipStyle::Tinted | WidgetChipStyle::Pill => {
                p.fill_rounded_rect(r, rad, base_tint.with_alpha(alpha));
                p.stroke_rounded_rect(r, rad, theme.border_subtle, 1.0, false);
            }
            WidgetChipStyle::Hardware => {
                p.fill_rounded_rect(r, 6.0, theme.surface_recessed.with_alpha(0.76));
                p.stroke_rounded_rect(r, 6.0, theme.border_strong, 1.0, false);
            }
        }
    }

    match ctx.state {
        InteractionState::Hover => p.fill_rounded_rect(r, rad, theme.control_hover),
        InteractionState::Pressed => p.fill_rounded_rect(r, rad, theme.control_pressed),
        InteractionState::Selected => {
            p.fill_rounded_rect(r, rad, theme.selection_fill);
            p.stroke_rounded_rect(r, rad, theme.accent_primary, 1.2, false);
        }
        InteractionState::FocusVisible => p.draw_focus_ring(r, rad, theme),
        _ => {}
    }
}

/// Paints a crisp 2-line optical chip with optional left icon, colored accent dot, and `tnum`.
#[allow(clippy::too_many_arguments)]
pub fn paint_two_line_chip(
    p: &Painter<'_>,
    text_cache: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    icon: Option<IconKind>,
    icon_color: Color,
    primary: &str,
    secondary: Option<&str>,
    primary_numeric: bool,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let pad_x = 8.0;
    let mut tx = r.x + pad_x;

    if let Some(kind) = icon {
        let sz = 14.5;
        p.draw_icon(kind, tx + sz * 0.5, r.center_y(), sz, icon_color);
        tx += sz + 6.5;
    }

    let tw = (r.right() - pad_x - tx).max(4.0);
    let primary_role = if primary_numeric {
        TypeRole::ChipNumeric
    } else {
        TypeRole::ChipPrimary
    };

    if let Some(sec) = secondary.filter(|_| !ctx.compact) {
        let top_y = r.y + ((r.h - 29.0) * 0.5).max(3.5);
        p.draw_text_role(
            primary,
            RectF::new(tx, top_y, tw, 15.5),
            primary_role,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        p.draw_text_role(
            sec,
            RectF::new(tx, top_y + 15.0, tw, 13.5),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    } else {
        p.draw_text_role(
            primary,
            RectF::new(tx, r.y, tw, r.h),
            primary_role,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    }
}

/// Paints a chip pairing a circular progress ring with a 2-line tabular metric.
#[allow(clippy::too_many_arguments)]
pub fn paint_ring_chip(
    p: &Painter<'_>,
    text_cache: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    progress_0_1: f32,
    ring_color: Color,
    primary: &str,
    secondary: Option<&str>,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let ring_r = 10.5_f32.min(r.h * 0.30);
    let cx = r.x + 8.0 + ring_r;
    p.draw_progress_ring(
        cx,
        r.center_y(),
        ring_r,
        2.4,
        progress_0_1,
        ctx.theme.surface3,
        ring_color,
    );
    let tx = cx + ring_r + 7.0;
    let tw = (r.right() - 7.0 - tx).max(4.0);
    if let Some(sec) = secondary.filter(|_| !ctx.compact) {
        let top_y = r.y + ((r.h - 30.0) * 0.5).max(3.0);
        p.draw_text_role(
            primary,
            RectF::new(tx, top_y, tw, 16.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        p.draw_text_role(
            sec,
            RectF::new(tx, top_y + 15.0, tw, 14.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    } else {
        p.draw_text_role(
            primary,
            RectF::new(tx, r.y, tw, r.h),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    }
}

/// Paints a chip with a left icon, compact tabular bar meter, and value readout (Law 5).
#[allow(clippy::too_many_arguments)]
pub fn paint_bar_chip(
    p: &Painter<'_>,
    text_cache: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    icon: IconKind,
    fill_0_1: f32,
    bar_color: Color,
    label: &str,
    value: &str,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let ix = r.x + 15.0;
    p.draw_icon(icon, ix, r.center_y(), 14.0, bar_color);
    let tx = r.x + 28.0;
    let tw = (r.right() - 8.0 - tx).max(20.0);

    if ctx.compact {
        p.draw_text_role(
            value,
            RectF::new(tx, r.y, tw, r.h),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        return;
    }

    let top_y = r.y + ((r.h - 27.0) * 0.5).max(4.0);
    p.draw_text_role(
        label,
        RectF::new(tx, top_y, (tw - 34.0).max(16.0), 15.0),
        TypeRole::ChipSecondary,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        text_cache,
    );
    p.draw_text_role(
        value,
        RectF::new(tx, top_y, tw, 15.0),
        TypeRole::ChipNumeric,
        ctx.theme.text_primary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        text_cache,
    );
    let bar = RectF::new(tx, top_y + 19.0, tw, 3.6);
    p.fill_rounded_rect(bar, 1.8, ctx.theme.surface3);
    let fw = (bar.w * fill_0_1.clamp(0.0, 1.0)).max(2.0);
    p.fill_rounded_rect(RectF::new(bar.x, bar.y, fw, bar.h), 1.8, bar_color);
}

/// Paints a crisp status-LED chip (used for Privacy Guard, VPN, Keep-Awake, CI, Local AI).
#[allow(clippy::too_many_arguments)]
pub fn paint_status_dot_chip(
    p: &Painter<'_>,
    text_cache: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    dot_color: Color,
    primary: &str,
    secondary: Option<&str>,
    primary_numeric: bool,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let cx = r.x + 13.0;
    p.fill_circle(cx, r.center_y(), 6.0, dot_color.with_alpha(0.20));
    p.fill_circle(cx, r.center_y(), 3.6, dot_color);
    let tx = cx + 9.0;
    let tw = (r.right() - 8.0 - tx).max(4.0);
    let role = if primary_numeric {
        TypeRole::ChipNumeric
    } else {
        TypeRole::ChipPrimary
    };
    if let Some(sec) = secondary.filter(|_| !ctx.compact) {
        let top_y = r.y + ((r.h - 30.0) * 0.5).max(3.0);
        p.draw_text_role(
            primary,
            RectF::new(tx, top_y, tw, 16.0),
            role,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        p.draw_text_role(
            sec,
            RectF::new(tx, top_y + 15.0, tw, 14.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    } else {
        p.draw_text_role(
            primary,
            RectF::new(tx, r.y, tw, r.h),
            role,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    }
}

/// Paints a brand-monogram AI provider quota chip with zero cramped truncation:
/// - Compact mode: crisp `[GM]` monogram badge + tabular `100%`
/// - Standard Dock slot (`tw < 86` DIP): clean `[GM]` badge + bold `100%` + slim quota bar (zero `Gem...`!)
/// - Wide / expanded slot (`tw >= 86` DIP): `[GM]` badge + full provider name + `100%` + slim quota bar
#[allow(clippy::too_many_arguments)]
pub fn paint_ai_provider_chip(
    p: &Painter<'_>,
    text_cache: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    monogram: &str,
    provider_label: &str,
    plan_label: &str,
    remaining_pct: u8,
    badge_color: Color,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let badge_sz = 21.0_f32.min(r.h - 10.0);
    let badge_r = RectF::new(r.x + 7.0, r.center_y() - badge_sz * 0.5, badge_sz, badge_sz);
    p.fill_rounded_rect(badge_r, 6.0, badge_color);
    let ink = pick_readable_ink_color(badge_color);
    p.draw_text_role(
        monogram,
        badge_r,
        TypeRole::MicroBadge,
        ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        text_cache,
    );

    let tx = badge_r.right() + 6.5;
    let tw = (r.right() - 7.0 - tx).max(16.0);
    let pct_str = format!("{remaining_pct}%");
    let bar_col = if remaining_pct < 20 {
        ctx.theme.state_danger
    } else if remaining_pct < 45 {
        ctx.theme.state_warning
    } else {
        badge_color
    };

    if ctx.compact {
        p.draw_text_role(
            &pct_str,
            RectF::new(tx, r.y, tw, r.h),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        return;
    }

    let top_y = r.y + ((r.h - 27.0) * 0.5).max(4.0);
    let name_fits = tw >= 88.0;
    if name_fits {
        let title = if ctx.expanded && tw >= 116.0 {
            format!("{provider_label} · {plan_label}")
        } else {
            provider_label.to_string()
        };
        p.draw_text_role(
            &title,
            RectF::new(tx, top_y, (tw - 40.0).max(24.0), 15.0),
            TypeRole::ChipPrimary,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        p.draw_text_role(
            &pct_str,
            RectF::new(tx + tw - 40.0, top_y, 40.0, 15.0),
            TypeRole::ChipNumeric,
            bar_col,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
    } else {
        // Crisp non-truncated `[GM] 100%` layout + subtle slim bar (eliminates `Gem... 100%`!)
        p.draw_text_role(
            &pct_str,
            RectF::new(tx, top_y, tw, 15.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            text_cache,
        );
        p.fill_circle(r.right() - 10.0, top_y + 7.5, 2.8, bar_col);
    }
    let bar = RectF::new(tx, top_y + 19.0, tw, 3.6);
    p.fill_rounded_rect(bar, 1.8, ctx.theme.surface3);
    let fw = (bar.w * (f32::from(remaining_pct) / 100.0)).max(2.0);
    p.fill_rounded_rect(RectF::new(bar.x, bar.y, fw, bar.h), 1.8, bar_col);
}
