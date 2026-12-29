//! Brand-new flagship Desktop Widgets (part B):
//! - `network-desk` (*Ağ Hız Ölçer*): Dual layered live Download/Upload area sparkline +
//!   Wi-Fi/Ethernet badge + 1-click LAN IP copy pill (`CopyLanIp`).
//! - `habits-desk` (*Alışkanlık & Su Takibi*): Tactile dot-grid & `+1` counter pills
//!   (*Su*, *Derin Odak*, *Hareket*) emitting `HabitIncrement(String)`.

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_hit::{habit_plus_rect, network_copy_ip_rect};
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_flagship_styles::{paint_habits_variant, paint_network_variant};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub(crate) fn net_and_habits_widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![Box::new(NetworkDeskWidget), Box::new(HabitsDeskWidget)]
}

struct NetworkDeskWidget;
impl DesktopWidget for NetworkDeskWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "network-desk",
            title_tr: "Ağ Hız Ölçer",
            title_en: "Network Speedometer",
            variants: &["default", "compact", "speedometer"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::NETWORK_SPEED,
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
        let iface = if d.wifi.connected {
            format!("{} · {}", d.wifi.ssid, d.wifi.band)
        } else if !d.wifi.band.is_empty() {
            d.wifi.band.clone()
        } else {
            "Ethernet".into()
        };
        let ping_lbl = if d.ping.reachable {
            format!("{} ms", d.ping.latency_ms)
        } else {
            "— ms".into()
        };
        let body = draw_card_header(p, tc, ctx, inner, &iface, Some(&ping_lbl));
        let net_variant = normalize_desktop_widget_variant("network-desk", &ctx.instance.variant);
        if paint_network_variant(p, tc, ctx, d, inner, body, net_variant) {
            return;
        }
        let down_col = ctx.theme.state_success;
        let up_col = ctx.theme.accent_primary;

        p.draw_text_role(
            &format!("↓ {:.1} Mbps", d.metrics.net_down_mbps),
            RectF::new(body.x, body.y, body.w * 0.52, 24.0),
            TypeRole::WidgetMetric,
            down_col,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            &format!("↑ {:.1} Mbps", d.metrics.net_up_mbps),
            RectF::new(body.x + body.w * 0.50, body.y, body.w * 0.50, 24.0),
            TypeRole::WidgetMetric,
            up_col,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        let sp_r = RectF::new(body.x, body.y + 30.0, body.w, (body.h - 60.0).max(40.0));
        p.fill_rounded_rect(sp_r, 8.0, ctx.theme.surface_recessed.with_alpha(0.32));
        for frac in [0.33_f32, 0.66] {
            let gy = sp_r.y + sp_r.h * frac;
            p.draw_line(
                sp_r.x + 6.0,
                gy,
                sp_r.right() - 6.0,
                gy,
                ctx.theme.hairline_divider,
                0.8,
                true,
            );
        }
        let sp_in = sp_r.inset(4.0, 4.0);
        p.draw_sparkline(&d.net_down_history, sp_in, down_col, 0.28);
        p.draw_sparkline(&d.net_up_history, sp_in, up_col, 0.16);

        let wifi_col = if d.wifi.connected {
            ctx.theme.state_success
        } else {
            ctx.theme.state_warning
        };
        p.draw_icon(
            IconKind::Wifi,
            body.x + 8.0,
            inner.bottom() - 12.0,
            12.0,
            wifi_col,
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
}

struct HabitsDeskWidget;
impl DesktopWidget for HabitsDeskWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "habits-desk",
            title_tr: "Alışkanlık ve Su Takibi",
            title_en: "Habits & Hydration",
            variants: &["default", "compact", "streak-rings"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::NONE,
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
                "Alışkanlıklar"
            } else {
                "Daily Habits"
            },
            Some(&format!("{}g seri", d.hydration.streak_days)),
        );
        let hab_variant = normalize_desktop_widget_variant("habits-desk", &ctx.instance.variant);
        if paint_habits_variant(p, tc, ctx, d, body, hab_variant, widget_accent_color(ctx)) {
            return;
        }
        let row_h = ((body.h - 4.0) / 3.0).clamp(28.0, 40.0);

        for (i, h) in d.habits.iter().take(3).enumerate() {
            let y = body.y + i as f32 * row_h;
            let col = if !ctx.theme.is_high_contrast && is_valid_hex_color(&h.color_hex) {
                Color::from_hex(&h.color_hex)
            } else {
                widget_accent_color(ctx)
            };
            let plus_r = habit_plus_rect(body, i);
            let label = if ctx.locale_tr {
                h.label_tr.as_str()
            } else {
                h.label_en.as_str()
            };

            p.fill_circle(body.x + 5.0, y + 10.0, 3.8, col);
            p.draw_text_role(
                label,
                RectF::new(
                    body.x + 15.0,
                    y + 1.0,
                    (plus_r.x - body.x - 62.0).max(40.0),
                    17.0,
                ),
                TypeRole::ChipPrimary,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{}/{}", h.count, h.goal),
                RectF::new(plus_r.x - 46.0, y + 1.0, 40.0, 17.0),
                TypeRole::ControlNumeric,
                col,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );

            let goal = h.goal.clamp(1, 10) as usize;
            let done = (h.count as usize).min(goal);
            let dot_y = y + 25.0;
            let max_w = (plus_r.x - body.x - 22.0).max(48.0);
            let step = (max_w / goal as f32).min(15.0);
            for d_idx in 0..goal {
                let dx = body.x + 18.0 + d_idx as f32 * step;
                if d_idx < done {
                    p.fill_circle(dx, dot_y, 4.4, col.with_alpha(0.24));
                    p.fill_circle(dx, dot_y, 3.1, col);
                } else {
                    p.fill_circle(dx, dot_y, 2.8, ctx.theme.surface3);
                }
            }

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
    }
}
