//! Horological Masterpiece Desktop Clock style 6: `swiss-railway` (*İsviçre Garı (SBB)*) —
//! authentic Mondaine Swiss railway dial with bold flat-ended baton hour/minute markers, iconic
//! crimson **red lollipop second hand**, porcelain/obsidian face, and station date pill.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{FontFamily, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::fill_rotated_bar;
use crate::traits::DesktopRenderContext;

/// Style 6: `swiss-railway` (*İsviçre Garı (SBB)*) — authentic Mondaine SBB CFF FFS railway dial.
pub(crate) fn paint_swiss_railway_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    _accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let sbb_red = Color::from_hex("#DC2626");
    let dial_r = (inner.h * 0.47).clamp(40.0, 66.0);
    let cx = inner.x + dial_r + 6.0;
    let cy = inner.center_y();

    let (face, baton_ink, case_outer, case_inner) = if is_light {
        (
            Color::from_hex("#FCFBFA"),
            Color::from_hex("#0F172A"),
            Color::from_hex("#94A3B8"),
            Color::from_hex("#E2E8F0"),
        )
    } else {
        (
            Color::from_hex("#11141B"),
            Color::from_hex("#F8FAFC"),
            Color::from_hex("#CBD5E1"),
            Color::from_hex("#334155"),
        )
    };

    // Brushed Swiss steel railway case bezel
    p.fill_circle(cx, cy + 1.4, dial_r + 2.2, Color::BLACK.with_alpha(0.24));
    p.fill_circle(cx, cy, dial_r + 1.8, case_outer);
    p.fill_circle(cx, cy, dial_r + 0.3, case_inner);
    p.fill_circle(cx, cy, dial_r - 1.4, face);

    // 60 crisp minute bars + 12 bold flat-ended Mondaine hour batons
    let outer_edge = dial_r - 4.4;
    for i in 0..60 {
        let ang = (i as f32 / 60.0) * PI * 2.0 - PI * 0.5;
        if i % 5 == 0 {
            let is_cardinal = i % 15 == 0;
            let len = dial_r * if is_cardinal { 0.22 } else { 0.19 };
            let hw = (dial_r * if is_cardinal { 0.036 } else { 0.029 }).clamp(1.25, 2.3);
            fill_rotated_bar(
                p,
                cx,
                cy,
                ang,
                outer_edge - len,
                outer_edge,
                hw,
                hw,
                baton_ink,
            );
        } else {
            fill_rotated_bar(
                p,
                cx,
                cy,
                ang,
                outer_edge - dial_r * 0.075,
                outer_edge,
                0.55,
                0.55,
                baton_ink.with_alpha(0.74),
            );
        }
    }

    p.draw_text(
        "SBB CFF FFS",
        RectF::new(cx - dial_r * 0.55, cy - dial_r * 0.42, dial_r * 1.1, 10.0),
        (dial_r * 0.115).clamp(5.8, 7.6),
        700,
        baton_ink.with_alpha(0.55),
        FontFamily::Ui,
        TextAlign::Center,
        true,
        false,
    );

    // Bold tapered Mondaine hour & minute paddle hands
    let hr_a = ((f32::from(d.hour % 12) + f32::from(d.minute) / 60.0) / 12.0) * PI * 2.0 - PI * 0.5;
    let mn_a = ((f32::from(d.minute) + f32::from(d.second) / 60.0) / 60.0) * PI * 2.0 - PI * 0.5;
    let sc_a = (f32::from(d.second) / 60.0) * PI * 2.0 - PI * 0.5;

    let hr_hw = (dial_r * 0.046).clamp(1.8, 2.9);
    let mn_hw = (dial_r * 0.036).clamp(1.4, 2.3);
    fill_rotated_bar(
        p,
        cx,
        cy,
        hr_a,
        -dial_r * 0.15,
        dial_r * 0.54,
        hr_hw,
        hr_hw * 0.72,
        baton_ink,
    );
    fill_rotated_bar(
        p,
        cx,
        cy,
        mn_a,
        -dial_r * 0.17,
        dial_r * 0.78,
        mn_hw,
        mn_hw * 0.65,
        baton_ink,
    );

    // Iconic SBB Red Lollipop Second Hand (crimson stem + signature circular signal paddle!)
    let stem_end = dial_r * 0.64;
    fill_rotated_bar(
        p,
        cx,
        cy,
        sc_a,
        -dial_r * 0.25,
        stem_end,
        0.85,
        0.70,
        sbb_red,
    );
    p.fill_circle(
        cx + sc_a.cos() * stem_end,
        cy + sc_a.sin() * stem_end,
        (dial_r * 0.105).clamp(4.0, 6.6),
        sbb_red,
    );
    p.fill_circle(cx, cy, (dial_r * 0.055).clamp(2.2, 3.5), sbb_red);
    p.fill_circle(cx, cy, 1.1, face);

    // Right Swiss station editorial column with Swiss cross badge & date pill
    let tx = cx + dial_r + 18.0;
    let tw = (inner.right() - tx).max(74.0);
    let flag_r = RectF::new(tx, inner.y + 8.0, 12.0, 12.0);
    p.fill_rounded_rect(flag_r, 2.5, sbb_red);
    p.fill_rect(
        RectF::new(flag_r.x + 5.0, flag_r.y + 2.4, 2.0, 7.2),
        Color::WHITE,
    );
    p.fill_rect(
        RectF::new(flag_r.x + 2.4, flag_r.y + 5.0, 7.2, 2.0),
        Color::WHITE,
    );

    p.draw_text_role(
        "SBB · İSVİÇRE GARI",
        RectF::new(tx + 17.0, inner.y + 7.0, (tw - 17.0).max(40.0), 14.0),
        TypeRole::MicroBadge,
        if is_light {
            Color::from_hex("#B91C1C")
        } else {
            Color::from_hex("#F87171")
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{:02}:{:02}", d.hour, d.minute),
        RectF::new(tx, inner.y + 26.0, tw - 38.0, 36.0),
        TypeRole::WidgetMetric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let sec_r = RectF::new(inner.right() - 36.0, inner.y + 34.0, 36.0, 20.0);
    p.fill_rounded_rect(
        sec_r,
        6.0,
        sbb_red.with_alpha(if is_light { 0.14 } else { 0.24 }),
    );
    p.draw_text_role(
        &format!(":{:02}", d.second),
        sec_r,
        TypeRole::ControlNumeric,
        if is_light {
            Color::from_hex("#B91C1C")
        } else {
            Color::from_hex("#FCA5A5")
        },
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &d.weekday_tr,
        RectF::new(tx, inner.y + 66.0, tw, 16.0),
        TypeRole::ChipPrimary,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let date_pill = RectF::new(tx, inner.bottom() - 28.0, tw.min(132.0), 22.0);
    p.fill_rounded_rect(date_pill, 11.0, ctx.theme.control_rest);
    p.stroke_rounded_rect(date_pill, 11.0, ctx.theme.border_subtle, 0.9, false);
    p.draw_text_role(
        &format!("{} · {}", d.date_short_tr, d.agenda_year),
        date_pill,
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
