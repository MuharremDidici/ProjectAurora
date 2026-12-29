//! Additional museum-grade Flagship Desktop Widget styles (Part B: `network-desk` &
//! `habits-desk`).

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_radial_gauge_istat;
use crate::desktop::canvas_hit::{habit_plus_rect, habit_ring_plus_rect, network_copy_ip_rect};
use crate::traits::DesktopRenderContext;

pub(crate) fn paint_network_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    body: RectF,
    variant: &str,
) -> bool {
    let down_col = ctx.theme.state_success;
    let up_col = ctx.theme.accent_primary;
    match variant {
        "speedometer" => {
            let half_w = body.w * 0.5;
            let rad = 34.0_f32.min((body.h - 32.0) * 0.42).max(24.0);
            let cy = body.y + rad + 8.0;
            let down_frac = (d.metrics.net_down_mbps / 250.0).clamp(0.04, 1.0);
            let up_frac = (d.metrics.net_up_mbps / 100.0).clamp(0.04, 1.0);
            draw_radial_gauge_istat(
                p,
                tc,
                body.x + half_w * 0.5,
                cy,
                rad,
                down_frac,
                down_col,
                &format!("{:.0}", d.metrics.net_down_mbps),
                "↓ Mbps",
                ctx.theme,
                ctx.dpi_scale,
            );
            draw_radial_gauge_istat(
                p,
                tc,
                body.x + half_w * 1.5,
                cy,
                rad,
                up_frac,
                up_col,
                &format!("{:.0}", d.metrics.net_up_mbps),
                "↑ Mbps",
                ctx.theme,
                ctx.dpi_scale,
            );
            paint_network_footer_ip(p, tc, ctx, d, inner, body);
            true
        }
        "compact" => {
            let gap = 7.0;
            let cw = (body.w - gap * 2.0) / 3.0;
            let stats = [
                (
                    "↓ İNDİRME",
                    format!("{:.0}M", d.metrics.net_down_mbps),
                    down_col,
                ),
                (
                    "↑ YÜKLEME",
                    format!("{:.0}M", d.metrics.net_up_mbps),
                    up_col,
                ),
                (
                    "PİNG",
                    if d.ping.reachable {
                        format!("{}ms", d.ping.latency_ms)
                    } else {
                        "— ms".into()
                    },
                    ctx.theme.state_info,
                ),
            ];
            for (i, (lbl, val, col)) in stats.iter().enumerate() {
                let card = RectF::new(body.x + i as f32 * (cw + gap), body.y + 8.0, cw, 62.0);
                p.fill_rounded_rect(card, 9.0, ctx.theme.control_rest);
                p.stroke_rounded_rect(card, 9.0, col.with_alpha(0.38), 0.9, false);
                p.draw_text_role(
                    lbl,
                    RectF::new(card.x + 4.0, card.y + 7.0, card.w - 8.0, 14.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    val,
                    RectF::new(card.x + 4.0, card.y + 26.0, card.w - 8.0, 26.0),
                    TypeRole::SectionTitle,
                    *col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            paint_network_footer_ip(p, tc, ctx, d, inner, body);
            true
        }
        _ => false,
    }
}

fn paint_network_footer_ip(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    body: RectF,
) {
    p.draw_icon(
        IconKind::Wifi,
        body.x + 8.0,
        inner.bottom() - 12.0,
        12.0,
        if d.wifi.connected {
            ctx.theme.state_success
        } else {
            ctx.theme.state_warning
        },
    );
    p.draw_text_role(
        if d.vpn.connected {
            &d.vpn.provider
        } else {
            "LAN"
        },
        RectF::new(
            body.x + 20.0,
            inner.bottom() - 21.0,
            (body.w - 160.0).max(36.0),
            18.0,
        ),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let ip_pill = network_copy_ip_rect(inner);
    p.fill_rounded_rect(ip_pill, 11.0, ctx.theme.control_rest);
    p.stroke_rounded_rect(ip_pill, 11.0, ctx.theme.border_subtle, 1.0, false);
    p.draw_icon(
        IconKind::Copy,
        ip_pill.x + 12.0,
        ip_pill.center_y(),
        10.5,
        ctx.theme.accent_primary,
    );
    let ip_label = if d.local_ip.is_empty() {
        "Çevrimdışı"
    } else {
        d.local_ip.as_str()
    };
    p.draw_text_role(
        ip_label,
        RectF::new(ip_pill.x + 22.0, ip_pill.y, ip_pill.w - 28.0, ip_pill.h),
        TypeRole::ControlNumeric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

pub(crate) fn paint_habits_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    fallback_accent: Color,
) -> bool {
    match variant {
        "compact" => {
            let row_h = ((body.h - 4.0) / 3.0).clamp(28.0, 40.0);
            for (i, h) in d.habits.iter().take(3).enumerate() {
                let y = body.y + i as f32 * row_h;
                let col = if !ctx.theme.is_high_contrast && is_valid_hex_color(&h.color_hex) {
                    Color::from_hex(&h.color_hex)
                } else {
                    fallback_accent
                };
                let plus_r = habit_plus_rect(body, i);
                let label = if ctx.locale_tr {
                    h.label_tr.as_str()
                } else {
                    h.label_en.as_str()
                };
                p.draw_text_role(
                    label,
                    RectF::new(body.x, y + 1.0, 82.0, 16.0),
                    TypeRole::ChipPrimary,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let bar = RectF::new(body.x, y + 19.0, (plus_r.x - body.x - 10.0).max(40.0), 6.5);
                let frac = (f32::from(h.count) / f32::from(h.goal.max(1))).clamp(0.0, 1.0);
                p.fill_rounded_rect(bar, 3.2, ctx.theme.surface3);
                p.fill_rounded_rect(
                    RectF::new(bar.x, bar.y, (bar.w * frac).max(4.0), bar.h),
                    3.2,
                    col,
                );
                p.draw_text_role(
                    &format!("{}/{}", h.count, h.goal),
                    RectF::new(plus_r.x - 46.0, y + 1.0, 40.0, 16.0),
                    TypeRole::ControlNumeric,
                    col,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.fill_rounded_rect(plus_r, 8.0, col.with_alpha(0.20));
                p.stroke_rounded_rect(plus_r, 8.0, col.with_alpha(0.65), 1.0, false);
                p.draw_text_role(
                    "+1",
                    plus_r,
                    TypeRole::ControlNumeric,
                    col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "streak-rings" => {
            let count = d.habits.len().clamp(1, 3);
            let cw = body.w / count as f32;
            let rad = 26.0_f32.min(cw * 0.34).max(20.0);
            let cy = body.y + rad + 8.0;
            for (i, h) in d.habits.iter().take(count).enumerate() {
                let cx = body.x + cw * (i as f32 + 0.5);
                let col = if !ctx.theme.is_high_contrast && is_valid_hex_color(&h.color_hex) {
                    Color::from_hex(&h.color_hex)
                } else {
                    fallback_accent
                };
                let frac = (f32::from(h.count) / f32::from(h.goal.max(1))).clamp(0.0, 1.0);
                p.draw_progress_ring(cx, cy, rad, 5.4, frac, col.with_alpha(0.18), col);
                p.draw_text_role(
                    &format!("{}/{}", h.count, h.goal),
                    RectF::new(cx - rad, cy - 9.0, rad * 2.0, 18.0),
                    TypeRole::ControlNumeric,
                    ctx.theme.text_primary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let lbl = if ctx.locale_tr {
                    h.label_tr.as_str()
                } else {
                    h.label_en.as_str()
                };
                p.draw_text_role(
                    lbl,
                    RectF::new(cx - cw * 0.48, cy + rad + 5.0, cw * 0.96, 15.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_secondary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let plus_r = habit_ring_plus_rect(body, i, count);
                p.fill_rounded_rect(plus_r, 8.0, col.with_alpha(0.20));
                p.stroke_rounded_rect(plus_r, 8.0, col.with_alpha(0.65), 1.0, false);
                p.draw_text_role(
                    "+1",
                    plus_r,
                    TypeRole::MicroBadge,
                    col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        _ => false,
    }
}
