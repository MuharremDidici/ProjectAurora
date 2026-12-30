//! Distinct Direct2D per-variant Dock widget painters (System, Battery, Privacy LED, Quick Tools).

use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{
    paint_bar_chip, paint_chip_backing, paint_ring_chip, paint_two_line_chip,
};
use crate::traits::ChipRenderContext;

pub(crate) fn paint_system_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    variant: &str,
    data: &WidgetDataSnapshot,
) {
    let cpu = format!("CPU {:.0}%", data.metrics.cpu_percent);
    let ram = format!("RAM {:.0}%", data.metrics.ram_percent);
    match variant {
        "compact" => {
            paint_ring_chip(
                p,
                tc,
                ctx,
                (data.metrics.cpu_percent / 100.0).clamp(0.0, 1.0),
                ctx.theme.accent_primary,
                &format!("{:.0}%", data.metrics.cpu_percent),
                None,
            );
        }
        "sparkline" => {
            paint_chip_backing(p, ctx);
            let r = ctx.bounds;
            let sp_r = RectF::new(r.x + 8.0, r.y + 8.0, 42.0, (r.h - 16.0).max(12.0));
            p.fill_rounded_rect(sp_r, 5.0, ctx.theme.surface_recessed.with_alpha(0.32));
            if !data.cpu_history.is_empty() {
                p.draw_sparkline(
                    &data.cpu_history,
                    sp_r.inset(2.0, 2.0),
                    ctx.theme.accent_primary,
                    0.28,
                );
            }
            let tx = sp_r.right() + 7.0;
            let tw = (r.right() - 7.0 - tx).max(16.0);
            let top_y = r.y + ((r.h - 29.0) * 0.5).max(3.5);
            p.draw_text_role(
                &cpu,
                RectF::new(tx, top_y, tw, 15.5),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &ram,
                RectF::new(tx, top_y + 15.0, tw, 13.5),
                TypeRole::ChipSecondary,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        _ => {
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Activity),
                ctx.theme.accent_primary,
                &cpu,
                Some(&ram),
                true,
            );
        }
    }
}

pub(crate) fn paint_battery_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    variant: &str,
    data: &WidgetDataSnapshot,
) {
    let pct = data.metrics.battery_percent;
    let chg = data.metrics.is_charging;
    let col = if chg || pct >= 40 {
        ctx.theme.state_success
    } else if pct < 20 {
        ctx.theme.state_danger
    } else {
        ctx.theme.state_warning
    };
    let ico = if chg {
        IconKind::Bolt
    } else {
        IconKind::Battery
    };
    let pct_str = format!("{pct}%");
    match variant {
        "compact" => {
            paint_two_line_chip(p, tc, ctx, Some(ico), col, &pct_str, None, true);
        }
        "bar" => {
            paint_bar_chip(
                p,
                tc,
                ctx,
                ico,
                f32::from(pct) / 100.0,
                col,
                if chg {
                    "Şarj"
                } else if ctx.locale_tr {
                    "Pil"
                } else {
                    "Bat"
                },
                &pct_str,
            );
        }
        _ => {
            let sec = if chg {
                "⚡ Şarj".into()
            } else {
                data.bluetooth_devices
                    .first()
                    .map(|bt| format!("BT {}%", bt.battery_percent))
                    .unwrap_or_else(|| "Pil".into())
            };
            paint_ring_chip(
                p,
                tc,
                ctx,
                f32::from(pct) / 100.0,
                col,
                &pct_str,
                Some(&sec),
            );
        }
    }
}

pub(crate) fn paint_mic_compact_led(
    p: &Painter<'_>,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let active = data.privacy.mic_active || data.privacy.camera_active;
    let dot_col = if active {
        ctx.theme.state_danger
    } else if data.audio.is_mic_muted {
        ctx.theme.state_warning
    } else {
        ctx.theme.state_success
    };
    let ico = if data.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    let cx = r.x + 16.0;
    p.fill_circle(cx, r.center_y(), 6.5, dot_col.with_alpha(0.24));
    p.fill_circle(cx, r.center_y(), 3.8, dot_col);
    p.draw_icon(ico, r.right() - 16.0, r.center_y(), 13.5, dot_col);
}

pub(crate) fn paint_quick_tools_variant(
    p: &Painter<'_>,
    ctx: &ChipRenderContext<'_>,
    variant: &str,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let icons = [IconKind::Scissors, IconKind::Pipette, IconKind::Qr];
    let step = (r.w - 12.0) / icons.len() as f32;
    let ico_sz = if variant == "compact" { 12.0 } else { 14.0 };
    for (i, ico) in icons.iter().enumerate() {
        let bx = r.x + 6.0 + step * i as f32;
        let cx = bx + step * 0.5;
        if variant != "compact" {
            let btn = RectF::new(bx + 2.0, r.center_y() - 12.0, (step - 4.0).max(18.0), 24.0);
            p.fill_rounded_rect(btn, 7.0, ctx.theme.control_rest);
        }
        let col = if i == 0 {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_primary
        };
        p.draw_icon(*ico, cx, r.center_y(), ico_sz, col);
    }
}
