//! Network & Connectivity Dock/Island Widgets (8 widgets):
//! `wifi-signal`, `vpn-status`, `local-ip`, `ping-watch`,
//! `bt-battery-chip`, `bt-quick`, `hotspot-status`, `dns-link`.

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{
    paint_bar_chip, paint_ring_chip, paint_status_dot_chip, paint_two_line_chip,
};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(WifiSignalWidget),
        Box::new(VpnStatusWidget),
        Box::new(LocalIpWidget),
        Box::new(PingWatchWidget),
        Box::new(BtBatteryChipWidget),
        Box::new(BtQuickWidget),
        Box::new(HotspotStatusWidget),
        Box::new(DnsLinkWidget),
    ]
}

struct WifiSignalWidget;
impl DockWidget for WifiSignalWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "wifi-signal",
            title_tr: "Wi-Fi Sinyali",
            title_en: "Wi-Fi Signal",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["studio", "compact"],
            default_variant: "studio",
            icon: IconKind::Wifi,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::High,
            min_width_dip: 76.0,
            preferred_width_dip: 126.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let col = if d.wifi.connected {
            ctx.theme.state_success
        } else {
            ctx.theme.state_danger
        };
        paint_bar_chip(
            p,
            tc,
            ctx,
            IconKind::Wifi,
            f32::from(d.wifi.signal_percent) / 100.0,
            col,
            &d.wifi.ssid,
            &format!("{}%", d.wifi.signal_percent),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "wifi-signal".into(),
            title: d.wifi.ssid.clone(),
            subtitle: d.wifi.band.clone(),
            rows: vec![
                FlyoutRow::accented("Sinyal", format!("{}%", d.wifi.signal_percent)),
                FlyoutRow::new("Yerel IP", &d.local_ip),
            ],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct VpnStatusWidget;
impl DockWidget for VpnStatusWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "vpn-status",
            title_tr: "VPN Tüneli",
            title_en: "VPN Status",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["led"],
            default_variant: "led",
            icon: IconKind::Lock,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::VpnActive,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 72.0,
            preferred_width_dip: 120.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let col = if d.vpn.connected {
            ctx.theme.state_success
        } else {
            ctx.theme.text_muted
        };
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            col,
            &d.vpn.provider,
            Some(if d.vpn.connected {
                &d.vpn.exit_node
            } else {
                "Kapalı"
            }),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "vpn-status".into(),
            title: format!("VPN · {}", d.vpn.provider),
            subtitle: if d.vpn.connected {
                "Şifreli Bağlantı"
            } else {
                "Bağlı Değil"
            }
            .into(),
            rows: vec![FlyoutRow::accented("Çıkış", &d.vpn.exit_node)],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct LocalIpWidget;
impl DockWidget for LocalIpWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "local-ip",
            title_tr: "Yerel IP",
            title_en: "Local IP",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["copy"],
            default_variant: "copy",
            icon: IconKind::Copy,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 88.0,
            preferred_width_dip: 132.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Copy),
            ctx.theme.text_secondary,
            &d.local_ip,
            Some("LAN IPv4"),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "local-ip".into(),
            title: "Yerel Ağ Adresi".into(),
            subtitle: d.local_ip.clone(),
            rows: vec![FlyoutRow::new("DNS", &d.dns_server)],
            quick_actions: vec![(
                "IP Kopyala".into(),
                WidgetAction::CopyText(d.local_ip.clone()),
            )],
            preferred_width_dip: 230.0,
        }
    }
    fn on_click(&self, d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CopyText(d.local_ip.clone()))
    }
}

struct PingWatchWidget;
impl DockWidget for PingWatchWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "ping-watch",
            title_tr: "Ping Gecikmesi",
            title_en: "Ping Watch",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["tnum"],
            default_variant: "tnum",
            icon: IconKind::Activity,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 72.0,
            preferred_width_dip: 112.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let col = if !d.ping.reachable || d.ping.latency_ms > 120 {
            ctx.theme.state_danger
        } else if d.ping.latency_ms > 55 {
            ctx.theme.state_warning
        } else {
            ctx.theme.state_success
        };
        let ping_s = if d.ping.reachable {
            format!("{} ms", d.ping.latency_ms)
        } else {
            "— ms".into()
        };
        paint_status_dot_chip(p, tc, ctx, col, &ping_s, Some(&d.ping.host), true);
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "ping-watch".into(),
            title: "Ağ Gecikmesi".into(),
            subtitle: d.ping.host.clone(),
            rows: vec![
                FlyoutRow::accented("Ping", format!("{} ms", d.ping.latency_ms)),
                FlyoutRow::new("Jitter", format!("{} ms", d.ping.jitter_ms)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct BtBatteryChipWidget;
impl DockWidget for BtBatteryChipWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "bt-battery-chip",
            title_tr: "Bluetooth Pil",
            title_en: "BT Battery",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["ring"],
            default_variant: "ring",
            icon: IconKind::Bluetooth,
            demand: WidgetDemand::BATTERY_BT,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 78.0,
            preferred_width_dip: 126.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let (name, pct, lbl) = d
            .bluetooth_devices
            .first()
            .map(|b| {
                (
                    b.name.as_str(),
                    b.battery_percent,
                    format!("{}%", b.battery_percent),
                )
            })
            .unwrap_or(("BT Yok", 0, "—".into()));
        paint_ring_chip(
            p,
            tc,
            ctx,
            f32::from(pct) / 100.0,
            ctx.theme.state_info,
            &lbl,
            Some(name),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "bt-battery-chip".into(),
            title: "Bluetooth Pilleri".into(),
            subtitle: format!("{} bağlı aygıt", d.bluetooth_devices.len()),
            rows: d
                .bluetooth_devices
                .iter()
                .map(|b| FlyoutRow::new(&b.name, format!("{}%", b.battery_percent)))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
}

struct BtQuickWidget;
impl DockWidget for BtQuickWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "bt-quick",
            title_tr: "Bluetooth Hızlı",
            title_en: "Bluetooth Quick",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Bluetooth,
            demand: WidgetDemand::BATTERY_BT,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 72.0,
            preferred_width_dip: 112.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Bluetooth),
            ctx.theme.state_info,
            &format!("{} BT", d.bluetooth_devices.len()),
            Some(if ctx.locale_tr { "Bağlı" } else { "Paired" }),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "bt-quick".into(),
            title: "Bluetooth Hızlı Bağlan".into(),
            subtitle: format!("{} cihaz", d.bluetooth_devices.len()),
            rows: d
                .bluetooth_devices
                .iter()
                .map(|b| FlyoutRow::new(&b.name, &b.category))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct HotspotStatusWidget;
impl DockWidget for HotspotStatusWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "hotspot-status",
            title_tr: "Erişim Noktası",
            title_en: "Hotspot & Radio",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Wifi,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
            preferred_width_dip: 116.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let (lbl, col) = if d.airplane_mode {
            ("Uçak", ctx.theme.state_warning)
        } else if d.hotspot_active {
            ("Hotspot", ctx.theme.state_success)
        } else {
            ("Radyo", ctx.theme.text_secondary)
        };
        paint_status_dot_chip(p, tc, ctx, col, lbl, Some("Wi-Fi · BT"), false);
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "hotspot-status".into(),
            title: "Mobil Erişim & Uçak Modu".into(),
            subtitle: if d.hotspot_active {
                "Hotspot Açık"
            } else {
                "Hazır"
            }
            .into(),
            rows: vec![],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct DnsLinkWidget;
impl DockWidget for DnsLinkWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "dns-link",
            title_tr: "DNS Bağlantısı",
            title_en: "DNS Link",
            category: WidgetCategory::NetworkConnectivity,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Globe,
            demand: WidgetDemand::NETWORK_SPEED,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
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
        d: &WidgetDataSnapshot,
    ) {
        let dns_lbl = if d.dns_latency_ms > 0 {
            format!("{} ms", d.dns_latency_ms)
        } else {
            "— ms".into()
        };
        let dns_sub = if d.dns_server.is_empty() {
            "DNS"
        } else {
            d.dns_server.as_str()
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Globe),
            ctx.theme.state_success,
            &dns_lbl,
            Some(dns_sub),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "dns-link".into(),
            title: "Şifreli DNS (DoH)".into(),
            subtitle: d.dns_server.clone(),
            rows: vec![FlyoutRow::accented(
                "Yanıt",
                format!("{} ms", d.dns_latency_ms),
            )],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}
