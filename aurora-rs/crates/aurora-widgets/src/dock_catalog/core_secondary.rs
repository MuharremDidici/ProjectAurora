//! Core Aurora Migrated Dock Widgets (9–12 of 16):
//! `ai-quota` [3], `battery` [3], `system` [4], `network` [1].

use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_chip_backing, paint_ring_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(AiQuotaSummaryDockWidget),
        Box::new(BatteryDockWidget),
        Box::new(SystemDockWidget),
        Box::new(NetworkDockWidget),
    ]
}

struct AiQuotaSummaryDockWidget;
impl DockWidget for AiQuotaSummaryDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "ai-quota",
            title_tr: "AI Kota Özeti",
            title_en: "AI Quota Summary",
            category: WidgetCategory::Core,
            variants: &["dots", "bars", "compact"],
            default_variant: "dots",
            icon: IconKind::Sparkles,
            demand: WidgetDemand::AI_QUOTA,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 80.0,
            preferred_width_dip: 132.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let avg_lbl = if data.ai_providers.is_empty() {
            "AI —".into()
        } else {
            let sum: u32 = data
                .ai_providers
                .iter()
                .map(|a| u32::from(a.remaining_percent))
                .sum();
            format!("AI {}%", sum / data.ai_providers.len() as u32)
        };
        p.draw_icon(
            IconKind::Sparkles,
            r.x + 15.0,
            r.center_y(),
            14.0,
            ctx.theme.accent_primary,
        );
        let tx = r.x + 28.0;
        let tw = (r.right() - 8.0 - tx).max(20.0);
        p.draw_text_role(
            &avg_lbl,
            RectF::new(tx, r.y + 5.0, tw, 16.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        let bar_y = r.bottom() - 10.0;
        let seg_w = ((tw - 6.0) / 3.0).max(6.0);
        let keys = ["claude", "gemini", "openai"];
        let cols = [
            ctx.theme.accent_primary,
            ctx.theme.state_info,
            ctx.theme.state_success,
        ];
        for (i, (&k, &c)) in keys.iter().zip(cols.iter()).enumerate() {
            let pct = data
                .ai_provider(k)
                .map(|a| f32::from(a.remaining_percent) / 100.0)
                .unwrap_or(0.0);
            let bx = tx + i as f32 * (seg_w + 3.0);
            p.fill_rounded_rect(RectF::new(bx, bar_y, seg_w, 4.0), 2.0, ctx.theme.surface3);
            p.fill_rounded_rect(RectF::new(bx, bar_y, (seg_w * pct).max(2.0), 4.0), 2.0, c);
        }
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "ai-quota".into(),
            title: if locale_tr {
                "AI Kota Özeti (9 Sağlayıcı)"
            } else {
                "AI Quota (9 Providers)"
            }
            .into(),
            subtitle: "DPAPI & CLI Log".into(),
            rows: data
                .ai_providers
                .iter()
                .map(|a| {
                    FlyoutRow::new(
                        format!("{} ({})", a.display_name, a.plan_name),
                        format!("{}% · {}", a.remaining_percent, a.source_badge),
                    )
                })
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 300.0,
        }
    }
}

struct BatteryDockWidget;
impl DockWidget for BatteryDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "battery",
            title_tr: "Pil ve Bluetooth",
            title_en: "Battery & BT",
            category: WidgetCategory::Core,
            variants: &["studio", "ring", "compact"],
            default_variant: "studio",
            icon: IconKind::Battery,
            demand: WidgetDemand::BATTERY_BT,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::High,
            min_width_dip: 72.0,
            preferred_width_dip: 118.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        let pct = data.metrics.battery_percent;
        let col = if pct < 20 {
            ctx.theme.state_danger
        } else if pct < 40 {
            ctx.theme.state_warning
        } else {
            ctx.theme.state_success
        };
        let sec = data
            .bluetooth_devices
            .first()
            .map(|bt| format!("BT {}%", bt.battery_percent))
            .unwrap_or_else(|| {
                if data.metrics.is_charging {
                    "Şarj".into()
                } else {
                    "Pil".into()
                }
            });
        paint_ring_chip(
            p,
            tc,
            ctx,
            f32::from(pct) / 100.0,
            col,
            &format!("{pct}%"),
            Some(&sec),
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        let mut rows = vec![FlyoutRow::accented(
            if locale_tr {
                "Dizüstü Pil"
            } else {
                "System Battery"
            },
            format!("{}%", data.metrics.battery_percent),
        )];
        for bt in &data.bluetooth_devices {
            rows.push(FlyoutRow::new(&bt.name, format!("{}%", bt.battery_percent)));
        }
        FlyoutSpec {
            widget_id: "battery".into(),
            title: if locale_tr {
                "Pil ve Çevre Birimleri"
            } else {
                "Power & Peripherals"
            }
            .into(),
            subtitle: format!("{} BT", data.bluetooth_devices.len()),
            rows,
            quick_actions: vec![],
            preferred_width_dip: 260.0,
        }
    }
}

struct SystemDockWidget;
impl DockWidget for SystemDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "system",
            title_tr: "CPU ve RAM",
            title_en: "System Telemetry",
            category: WidgetCategory::Core,
            variants: &["studio", "sparkline", "cpu-ram", "compact"],
            default_variant: "studio",
            icon: IconKind::Activity,
            demand: WidgetDemand::SYSTEM_METRICS,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 80.0,
            preferred_width_dip: 146.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        if !ctx.compact && !data.cpu_history.is_empty() {
            let sp_r = RectF::new(r.x + 8.0, r.y + 8.0, 42.0, r.h - 16.0);
            p.draw_sparkline(&data.cpu_history, sp_r, ctx.theme.accent_primary, 0.24);
            let tx = sp_r.right() + 6.0;
            let tw = (r.right() - 7.0 - tx).max(16.0);
            p.draw_text_role(
                &format!("CPU {:.0}%", data.metrics.cpu_percent),
                RectF::new(tx, r.y + 5.0, tw, 16.0),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("RAM {:.0}%", data.metrics.ram_percent),
                RectF::new(tx, r.y + 21.0, tw, 14.0),
                TypeRole::ChipSecondary,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        } else {
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Activity),
                ctx.theme.accent_primary,
                &format!("CPU {:.0}%", data.metrics.cpu_percent),
                Some(&format!("RAM {:.0}%", data.metrics.ram_percent)),
                true,
            );
        }
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        let mut rows = vec![
            FlyoutRow::accented("CPU", format!("{:.1}%", data.metrics.cpu_percent)),
            FlyoutRow::new(
                "RAM",
                format!(
                    "{:.1} / {:.0} GB ({:.0}%)",
                    data.metrics.ram_used_gb, data.metrics.ram_total_gb, data.metrics.ram_percent
                ),
            ),
        ];
        for proc_info in &data.metrics.top_processes {
            rows.push(FlyoutRow::new(
                &proc_info.name,
                format!("{} MB", proc_info.memory_mb),
            ));
        }
        FlyoutSpec {
            widget_id: "system".into(),
            title: if locale_tr {
                "Sistem Telemetrisi"
            } else {
                "System Telemetry"
            }
            .into(),
            subtitle: "GetSystemTimes · Memory".into(),
            rows,
            quick_actions: vec![],
            preferred_width_dip: 270.0,
        }
    }
}

struct NetworkDockWidget;
impl DockWidget for NetworkDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "network",
            title_tr: "Ağ Hızı",
            title_en: "Network Speed",
            category: WidgetCategory::Core,
            variants: &["speed"],
            default_variant: "speed",
            icon: IconKind::Globe,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 78.0,
            preferred_width_dip: 122.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        let down = format!("↓{:.0} Mb", data.metrics.net_down_mbps);
        let up = format!("↑{:.0} Mb/s", data.metrics.net_up_mbps);
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Globe),
            ctx.theme.state_info,
            &down,
            Some(&up),
            true,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "network".into(),
            title: if locale_tr {
                "Canlı Ağ Hızı"
            } else {
                "Network Throughput"
            }
            .into(),
            subtitle: data.wifi.ssid.clone(),
            rows: vec![
                FlyoutRow::accented("İndirme", format!("{:.1} Mbps", data.metrics.net_down_mbps)),
                FlyoutRow::new("Yükleme", format!("{:.1} Mbps", data.metrics.net_up_mbps)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}
