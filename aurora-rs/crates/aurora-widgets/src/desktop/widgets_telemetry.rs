//! Telemetry & Power Desktop Widgets:
//! - `battery`: Apple-Watch-Style luminous rounded-cap rings with vector device icons inside
//!   (Laptop, Headphones, Mouse, Keyboard), charging bolt badge, and low-battery coral alert!
//! - `system`: iStat-Grade Precision Cockpit — 3 color-coded segmented radial arc gauges
//!   (CPU, RAM, GPU) with center tabular readouts + dual smooth area sparkline chart with faint
//!   gridlines + structured Temp/VRAM/Mbps hardware footer!

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{device_category_icon, draw_radial_gauge_istat};
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_telemetry_styles::{
    paint_battery_minimal_pill, paint_battery_power_card, paint_system_braun_meter,
    paint_system_sparkline_pro,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![
        Box::new(BatteryDesktopWidget),
        Box::new(SystemDesktopWidget),
    ]
}

struct BatteryDesktopWidget;
impl DesktopWidget for BatteryDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "battery",
            title_tr: "Pil ve Bluetooth",
            title_en: "Battery & Bluetooth",
            variants: &["default", "bars", "power-card", "minimal-pill"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::BATTERY_BT,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Pil ve Bluetooth"
            } else {
                "Battery & BT"
            },
            Some(&format!("{} aygıt", 1 + d.bluetooth_devices.len())),
        );
        let variant = normalize_desktop_widget_variant("battery", &ctx.instance.variant);
        if variant == "power-card" {
            paint_battery_power_card(p, tc, ctx, d, body);
            return;
        }
        if variant == "minimal-pill" {
            paint_battery_minimal_pill(p, tc, ctx, d, body);
            return;
        }

        let coral_alert = Color::from_hex("#FB7185");
        let pc_col = if d.metrics.battery_percent < 20 {
            coral_alert
        } else {
            ctx.theme.state_success
        };
        let mut entries: Vec<(&str, u8, IconKind, Color, bool)> = vec![(
            "PC",
            d.metrics.battery_percent,
            device_category_icon("laptop"),
            pc_col,
            d.metrics.is_charging,
        )];
        let bt_cols = [
            ctx.theme.accent_primary,
            ctx.theme.state_info,
            Color::from_hex("#A78BFA"),
        ];
        for (i, bt) in d.bluetooth_devices.iter().take(3).enumerate() {
            let short = bt.name.split_whitespace().next().unwrap_or(&bt.name);
            let col = if bt.is_low || bt.battery_percent < 20 {
                coral_alert
            } else {
                bt_cols[i % bt_cols.len()]
            };
            entries.push((
                short,
                bt.battery_percent,
                device_category_icon(&bt.category),
                col,
                false,
            ));
        }

        if normalize_desktop_widget_variant("battery", &ctx.instance.variant) == "bars" {
            let row_h = (body.h / entries.len().max(1) as f32).clamp(24.0, 34.0);
            for (i, &(label, pct, ico, col, charging)) in entries.iter().enumerate() {
                let y = body.y + i as f32 * row_h;
                p.draw_icon(ico, body.x + 9.0, y + row_h * 0.5, 13.0, col);
                p.draw_text_role(
                    label,
                    RectF::new(body.x + 24.0, y, 70.0, row_h),
                    TypeRole::ChipPrimary,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let bar = RectF::new(
                    body.x + 96.0,
                    y + row_h * 0.5 - 3.5,
                    (body.w - 146.0).max(36.0),
                    7.0,
                );
                p.fill_rounded_rect(bar, 3.5, ctx.theme.surface3);
                p.fill_rounded_rect(
                    RectF::new(
                        bar.x,
                        bar.y,
                        (bar.w * f32::from(pct) / 100.0).max(4.0),
                        bar.h,
                    ),
                    3.5,
                    col,
                );
                let pct_txt = if charging {
                    format!("⚡{pct}%")
                } else {
                    format!("{pct}%")
                };
                p.draw_text_role(
                    &pct_txt,
                    RectF::new(body.right() - 46.0, y, 46.0, row_h),
                    TypeRole::ChipNumeric,
                    col,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            return;
        }

        // Apple-Watch-Style luminous rounded-cap rings with crisp vector device icons inside
        let col_w = body.w / entries.len().max(1) as f32;
        let ring_r = 28.0_f32.min(col_w * 0.37).max(20.0);
        let cy = body.y + ring_r + 10.0;

        for (i, &(label, pct, ico, col, charging)) in entries.iter().enumerate() {
            let cx = body.x + col_w * (i as f32 + 0.5);
            let low = pct < 20;
            if !ctx.theme.is_high_contrast {
                p.fill_radial_glow(
                    cx,
                    cy,
                    ring_r + 10.0,
                    ring_r + 10.0,
                    col.with_alpha(if low { 0.28 } else { 0.16 }),
                );
            }
            p.draw_progress_ring(
                cx,
                cy,
                ring_r,
                5.6,
                f32::from(pct) / 100.0,
                ctx.theme.surface3.with_alpha(0.75),
                col,
            );
            // Crisp vector device icon centered inside the Watch ring
            p.draw_icon(ico, cx, cy, 16.5, ctx.theme.text_primary);

            // Charging lightning bolt OR low-battery coral alert jewel
            if charging {
                let bx = cx + ring_r * 0.72;
                let by = cy - ring_r * 0.72;
                p.fill_circle(bx, by, 7.0, ctx.theme.state_success);
                p.draw_icon(IconKind::Bolt, bx, by, 8.5, ctx.theme.accent_ink);
            } else if low {
                let bx = cx + ring_r * 0.72;
                let by = cy - ring_r * 0.72;
                p.fill_circle(bx, by, 6.0, coral_alert);
                p.draw_text_role(
                    "!",
                    RectF::new(bx - 6.0, by - 6.0, 12.0, 12.0),
                    TypeRole::MicroBadge,
                    Color::from_hex("#FFFFFF"),
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }

            p.draw_text_role(
                &format!("{pct}%"),
                RectF::new(cx - col_w * 0.46, cy + ring_r + 8.0, col_w * 0.92, 16.0),
                TypeRole::ChipNumeric,
                if low {
                    coral_alert
                } else {
                    ctx.theme.text_primary
                },
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                label,
                RectF::new(cx - col_w * 0.48, cy + ring_r + 24.0, col_w * 0.96, 14.0),
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

struct SystemDesktopWidget;
impl DesktopWidget for SystemDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "system",
            title_tr: "Sistem Kokpiti",
            title_en: "System Cockpit",
            variants: &["default", "rings", "sparkline-pro", "braun-meter"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::HardwareDial,
            demand: WidgetDemand::SYSTEM_METRICS | WidgetDemand::GPU_TELEMETRY,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let header_right = if d.thermals.cpu_temp_c > 0 && d.thermals.fan_rpm > 0 {
            format!("{}°C · {} RPM", d.thermals.cpu_temp_c, d.thermals.fan_rpm)
        } else {
            format!(
                "RAM {:.1}/{:.0} GB",
                d.metrics.ram_used_gb, d.metrics.ram_total_gb
            )
        };
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Sistem Kokpiti"
            } else {
                "System Cockpit"
            },
            Some(&header_right),
        );
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("system", &ctx.instance.variant);
        if variant == "sparkline-pro" {
            paint_system_sparkline_pro(p, tc, ctx, d, body, accent);
            return;
        }
        if variant == "braun-meter" {
            paint_system_braun_meter(p, tc, ctx, d, body);
            return;
        }
        let ram_col = ctx.theme.state_info;
        let gpu_col = ctx.theme.state_success;
        let col_w = body.w / 3.0;
        let is_rings = variant == "rings";

        // 1. Three iStat-grade color-coded segmented radial arc gauges (CPU, RAM, GPU)
        let gauge_r = if is_rings {
            34.0_f32.min(col_w * 0.38)
        } else {
            22.5_f32.min(col_w * 0.32)
        };
        let gauge_cy = body.y + gauge_r + 6.0;
        let gauges = [
            (
                "CPU",
                (d.metrics.cpu_percent / 100.0).clamp(0.0, 1.0),
                format!("{:.0}%", d.metrics.cpu_percent),
                accent,
                if d.thermals.cpu_temp_c > 0 {
                    format!("{}°C", d.thermals.cpu_temp_c)
                } else {
                    "CPU".into()
                },
            ),
            (
                "RAM",
                (d.metrics.ram_percent / 100.0).clamp(0.0, 1.0),
                format!("{:.0}%", d.metrics.ram_percent),
                ram_col,
                format!(
                    "{:.1}/{:.0}G",
                    d.metrics.ram_used_gb, d.metrics.ram_total_gb
                ),
            ),
            (
                "GPU",
                (f32::from(d.gpu.util_percent) / 100.0).clamp(0.0, 1.0),
                format!("{}%", d.gpu.util_percent),
                gpu_col,
                format!("{:.1}G VRAM", d.gpu.vram_used_gb),
            ),
        ];

        for (i, (lbl, frac, val, col, sub)) in gauges.iter().enumerate() {
            let cx = body.x + col_w * (i as f32 + 0.5);
            draw_radial_gauge_istat(
                p,
                tc,
                cx,
                gauge_cy,
                gauge_r,
                *frac,
                *col,
                val,
                lbl,
                ctx.theme,
                ctx.dpi_scale,
            );
            if is_rings {
                p.draw_text_role(
                    sub,
                    RectF::new(
                        cx - col_w * 0.48,
                        gauge_cy + gauge_r + 18.0,
                        col_w * 0.96,
                        15.0,
                    ),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
        }

        // 2. Dual smooth area sparkline chart with faint calibration gridlines (Cockpit mode)
        if !is_rings {
            let sp_top = gauge_cy + gauge_r + 16.0;
            let sp_h = (body.bottom() - sp_top - 22.0).max(32.0);
            let sp_box = RectF::new(body.x, sp_top, body.w, sp_h);
            p.fill_rounded_rect(sp_box, 8.0, ctx.theme.surface_recessed.with_alpha(0.36));
            p.stroke_rounded_rect(
                sp_box,
                8.0,
                ctx.theme.border_subtle.with_alpha(0.55),
                0.8,
                false,
            );
            for frac in [0.33_f32, 0.66] {
                let gy = sp_box.y + sp_box.h * frac;
                p.draw_line(
                    sp_box.x + 6.0,
                    gy,
                    sp_box.right() - 6.0,
                    gy,
                    ctx.theme.hairline_divider,
                    0.8,
                    true,
                );
            }
            let sp_in = sp_box.inset(4.0, 4.0);
            p.draw_sparkline(&d.cpu_history, sp_in, accent, 0.26);
            p.draw_sparkline(&d.ram_history, sp_in, ram_col, 0.14);
        }

        // 3. Structured Temp / VRAM / Net Mbps hardware telemetry footer
        let foot_y = body.bottom() - 17.0;
        let gpu_label = if d.gpu.name.is_empty() {
            "GPU"
        } else {
            d.gpu.name.as_str()
        };
        let footer = format!(
            "{gpu_label} {:.1}G · RAM {:.1}/{:.0}G · ↓{:.1} Mbps",
            d.gpu.vram_used_gb,
            d.metrics.ram_used_gb,
            d.metrics.ram_total_gb,
            d.metrics.net_down_mbps
        );
        p.draw_text_role(
            &footer,
            RectF::new(body.x, foot_y, body.w, 16.0),
            TypeRole::ControlNumeric,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}
