//! Additional museum-grade Desktop Telemetry & Power styles:
//! - `system`: `sparkline-pro` (*Canlı Grafikler*) & `braun-meter` (*Braun LED Bar*).
//! - `battery`: `power-card` (*Güç Kartı*) & `minimal-pill` (*Minimal Şarj*).

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::device_category_icon;
use crate::traits::DesktopRenderContext;

/// System Style 3: `sparkline-pro` (*Canlı Grafikler*) — 3 full-width stacked live area charts
/// (CPU, RAM, NET) with calibration hairlines and crisp current/peak badges.
pub(crate) fn paint_system_sparkline_pro(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    accent: Color,
) {
    let lanes: [(&str, String, &[f32], Color); 3] = [
        (
            "CPU",
            if d.thermals.cpu_temp_c > 0 {
                format!(
                    "{:.0}% · {}°C",
                    d.metrics.cpu_percent, d.thermals.cpu_temp_c
                )
            } else {
                format!("{:.0}%", d.metrics.cpu_percent)
            },
            &d.cpu_history,
            accent,
        ),
        (
            "RAM",
            format!(
                "{:.1}/{:.0} GB",
                d.metrics.ram_used_gb, d.metrics.ram_total_gb
            ),
            &d.ram_history,
            ctx.theme.state_info,
        ),
        (
            "NET",
            format!(
                "↓{:.0} ↑{:.0}M",
                d.metrics.net_down_mbps, d.metrics.net_up_mbps
            ),
            &d.net_down_history,
            ctx.theme.state_success,
        ),
    ];

    let gap = 6.0;
    let lane_h = ((body.h - gap * 2.0) / 3.0).max(32.0);
    for (i, (tag, metric, hist, col)) in lanes.iter().enumerate() {
        let y = body.y + i as f32 * (lane_h + gap);
        let box_r = RectF::new(body.x, y, body.w, lane_h);
        p.fill_rounded_rect(box_r, 8.0, ctx.theme.surface_recessed.with_alpha(0.38));
        p.stroke_rounded_rect(box_r, 8.0, ctx.theme.border_subtle, 0.85, false);

        // Subtle mid calibration line
        p.draw_line(
            box_r.x + 8.0,
            box_r.center_y(),
            box_r.right() - 8.0,
            box_r.center_y(),
            ctx.theme.hairline_divider,
            0.7,
            true,
        );

        let sp_r = RectF::new(
            box_r.x + 98.0,
            box_r.y + 4.0,
            (box_r.w - 104.0).max(40.0),
            (box_r.h - 8.0).max(16.0),
        );
        if !hist.is_empty() {
            p.draw_sparkline(hist, sp_r, *col, 0.28);
        }

        // Left vertical accent indicator + tag + metric
        p.fill_rounded_rect(
            RectF::new(box_r.x + 6.0, box_r.y + 6.0, 3.0, box_r.h - 12.0),
            1.5,
            *col,
        );
        p.draw_text_role(
            tag,
            RectF::new(box_r.x + 14.0, box_r.y + 3.0, 56.0, 15.0),
            TypeRole::ChipPrimary,
            *col,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            metric,
            RectF::new(box_r.x + 14.0, box_r.bottom() - 17.0, 118.0, 14.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}

/// System Style 4: `braun-meter` (*Braun LED Bar*) — Dieter Rams industrial aluminum/slate
/// instrument panel with 18-LED precision color-graded VU meters for CPU, RAM & GPU.
pub(crate) fn paint_system_braun_meter(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let braun_orange = Color::from_hex("#F97316");
    let rows = [
        (
            "CPU",
            (d.metrics.cpu_percent / 100.0).clamp(0.0, 1.0),
            format!("{:.0}%", d.metrics.cpu_percent),
            if d.thermals.cpu_temp_c > 0 {
                format!("{}°C", d.thermals.cpu_temp_c)
            } else {
                "—".into()
            },
        ),
        (
            "RAM",
            (d.metrics.ram_percent / 100.0).clamp(0.0, 1.0),
            format!("{:.0}%", d.metrics.ram_percent),
            format!("{:.1}G", d.metrics.ram_used_gb),
        ),
        (
            "GPU",
            (f32::from(d.gpu.util_percent) / 100.0).clamp(0.0, 1.0),
            format!("{}%", d.gpu.util_percent),
            if d.gpu.temp_c > 0 {
                format!("{}°C", d.gpu.temp_c)
            } else {
                format!("{:.1}G", d.gpu.vram_used_gb)
            },
        ),
    ];

    let row_h = ((body.h - 24.0) / 3.0).clamp(30.0, 42.0);
    let led_count = 18usize;
    let led_off = if is_light {
        Color::rgba(15, 23, 42, 0.10)
    } else {
        Color::rgba(255, 255, 255, 0.08)
    };

    for (i, (label, frac, pct_s, sub_s)) in rows.iter().enumerate() {
        let y = body.y + i as f32 * row_h;
        p.draw_text_role(
            label,
            RectF::new(body.x, y, 36.0, 16.0),
            TypeRole::ChipPrimary,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            sub_s,
            RectF::new(body.x + 38.0, y, 52.0, 16.0),
            TypeRole::MicroBadge,
            ctx.theme.text_muted,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            pct_s,
            RectF::new(body.right() - 44.0, y, 44.0, 16.0),
            TypeRole::ChipNumeric,
            braun_orange,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        let bar = RectF::new(body.x, y + 18.0, body.w, 10.0);
        let gap = 2.4_f32;
        let sw = ((bar.w - gap * (led_count as f32 - 1.0)) / led_count as f32).max(2.5);
        let lit = (frac * led_count as f32).round() as usize;
        for s in 0..led_count {
            let sx = bar.x + s as f32 * (sw + gap);
            let led_col = if s < lit {
                if s >= 15 {
                    Color::from_hex("#EF4444")
                } else if s >= 11 {
                    braun_orange
                } else {
                    Color::from_hex("#22C55E")
                }
            } else {
                led_off
            };
            p.fill_rounded_rect(RectF::new(sx, bar.y, sw, bar.h), 2.0, led_col);
        }
    }

    // Bottom engraved calibration strip
    p.draw_hairline_divider(
        body.x,
        body.bottom() - 19.0,
        body.right(),
        body.bottom() - 19.0,
        ctx.theme,
        ctx.dpi_scale,
    );
    let gpu_name = if d.gpu.name.is_empty() {
        "GPU"
    } else {
        d.gpu.name.as_str()
    };
    let footer_s = if d.thermals.fan_rpm > 0 {
        format!(
            "FAN {} RPM · {} · {:.1}G VRAM",
            d.thermals.fan_rpm, gpu_name, d.gpu.vram_used_gb
        )
    } else {
        format!(
            "{} · {:.1}/{:.0}G VRAM",
            gpu_name, d.gpu.vram_used_gb, d.gpu.vram_total_gb
        )
    };
    p.draw_text_role(
        &footer_s,
        RectF::new(body.x, body.bottom() - 15.0, body.w, 14.0),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

/// Battery Style 3: `power-card` (*Güç Kartı*) — bold stylized laptop battery cell graphic
/// with charge segments, power-mode pill, and connected Bluetooth device chips strip.
pub(crate) fn paint_battery_power_card(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
) {
    let pct = d.metrics.battery_percent.min(100);
    let col = if pct < 20 {
        Color::from_hex("#FB7185")
    } else if pct < 40 {
        ctx.theme.state_warning
    } else {
        ctx.theme.state_success
    };

    // Hero stylized horizontal battery cell (top-left)
    let cell = RectF::new(body.x, body.y + 6.0, 96.0, 46.0);
    p.fill_rounded_rect(cell, 10.0, ctx.theme.surface_recessed.with_alpha(0.50));
    p.stroke_rounded_rect(cell, 10.0, col.with_alpha(0.70), 1.6, false);
    // Battery positive terminal nub
    p.fill_rounded_rect(
        RectF::new(cell.right() + 2.0, cell.center_y() - 9.0, 4.5, 18.0),
        2.2,
        col.with_alpha(0.75),
    );
    let inner_cell = cell.inset(5.0, 5.0);
    let segs = 5usize;
    let sgap = 3.0_f32;
    let sw = (inner_cell.w - sgap * (segs as f32 - 1.0)) / segs as f32;
    let lit = ((f32::from(pct) / 100.0) * segs as f32).ceil() as usize;
    for i in 0..segs {
        let sx = inner_cell.x + i as f32 * (sw + sgap);
        p.fill_rounded_rect(
            RectF::new(sx, inner_cell.y, sw, inner_cell.h),
            3.5,
            if i < lit {
                col
            } else {
                ctx.theme.surface3.with_alpha(0.55)
            },
        );
    }

    // Right hero numeric % + status & power-mode pill
    let tx = cell.right() + 18.0;
    let tw = (body.right() - tx).max(76.0);
    p.draw_text_role(
        &format!("{pct}%"),
        RectF::new(tx, body.y + 2.0, tw, 36.0),
        TypeRole::WidgetHero,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let mode_lbl = if d.metrics.is_charging {
        if ctx.locale_tr {
            "⚡ Şarj Oluyor"
        } else {
            "⚡ Charging"
        }
    } else if ctx.locale_tr {
        d.power_mode.label_tr()
    } else {
        d.power_mode.label_en()
    };
    let mode_pill = RectF::new(tx, body.y + 42.0, tw.min(118.0), 18.0);
    p.fill_rounded_rect(mode_pill, 9.0, col.with_alpha(0.18));
    p.draw_text_role(
        mode_lbl,
        mode_pill,
        TypeRole::MicroBadge,
        col,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Bottom connected Bluetooth device micro-chips
    let bt_y = body.bottom() - 32.0;
    let count = d.bluetooth_devices.len().min(3);
    if count > 0 {
        let gap = 6.0;
        let cw = (body.w - gap * (count as f32 - 1.0)) / count as f32;
        for (i, bt) in d.bluetooth_devices.iter().take(count).enumerate() {
            let chip = RectF::new(body.x + i as f32 * (cw + gap), bt_y, cw, 30.0);
            p.fill_rounded_rect(chip, 8.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(chip, 8.0, ctx.theme.border_subtle, 0.85, false);
            let bcol = if bt.is_low || bt.battery_percent < 20 {
                Color::from_hex("#FB7185")
            } else {
                ctx.theme.accent_primary
            };
            p.draw_icon(
                device_category_icon(&bt.category),
                chip.x + 12.0,
                chip.center_y(),
                11.5,
                bcol,
            );
            let short = bt.name.split_whitespace().next().unwrap_or(&bt.name);
            p.draw_text_role(
                short,
                RectF::new(chip.x + 22.0, chip.y + 3.0, chip.w - 26.0, 12.5),
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{}%", bt.battery_percent),
                RectF::new(chip.x + 22.0, chip.y + 15.0, chip.w - 26.0, 13.0),
                TypeRole::ControlNumeric,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

/// Battery Style 4: `minimal-pill` (*Minimal Şarj*) — sleek Swiss pill layout with glowing status
/// dot, oversized tabular %, slim rounded bar, and quiet BT summary line.
pub(crate) fn paint_battery_minimal_pill(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
) {
    let pct = d.metrics.battery_percent.min(100);
    let col = if pct < 20 {
        Color::from_hex("#FB7185")
    } else {
        ctx.theme.state_success
    };

    p.fill_circle(body.x + 9.0, body.y + 22.0, 7.0, col.with_alpha(0.24));
    p.fill_circle(body.x + 9.0, body.y + 22.0, 4.0, col);
    p.draw_text_role(
        &format!("{pct}%"),
        RectF::new(body.x + 24.0, body.y + 2.0, 120.0, 40.0),
        TypeRole::WidgetHero,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let tag = if d.metrics.is_charging {
        if ctx.locale_tr {
            "Şarjda"
        } else {
            "Charging"
        }
    } else if ctx.locale_tr {
        "Pil Gücü"
    } else {
        "On Battery"
    };
    p.draw_text_role(
        tag,
        RectF::new(body.right() - 108.0, body.y + 14.0, 108.0, 18.0),
        TypeRole::Control,
        col,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let track = RectF::new(body.x, body.y + 52.0, body.w, 12.0);
    p.fill_rounded_rect(track, 6.0, ctx.theme.surface3.with_alpha(0.75));
    let fw = (track.w * f32::from(pct) / 100.0).max(12.0);
    p.fill_rounded_rect(RectF::new(track.x, track.y, fw, track.h), 6.0, col);

    let bt_summary = if d.bluetooth_devices.is_empty() {
        if ctx.locale_tr {
            "Bağlı Bluetooth aksesuarı yok".into()
        } else {
            "No Bluetooth accessories".into()
        }
    } else {
        d.bluetooth_devices
            .iter()
            .take(3)
            .map(|b| {
                let s = b.name.split_whitespace().next().unwrap_or(&b.name);
                format!("{s} {}%", b.battery_percent)
            })
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    p.draw_text_role(
        &bt_summary,
        RectF::new(body.x, body.bottom() - 20.0, body.w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
