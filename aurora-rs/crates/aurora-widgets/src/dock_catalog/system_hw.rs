//! System & Hardware Dock/Island Widgets (1–6 of 12):
//! `gpu-stats`, `disk-io`, `storage-space`, `thermal-sensor`, `power-mode`, `keep-awake`.

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_bar_chip, paint_ring_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(GpuStatsWidget),
        Box::new(DiskIoWidget),
        Box::new(StorageSpaceWidget),
        Box::new(ThermalSensorWidget),
        Box::new(PowerModeWidget),
        Box::new(KeepAwakeWidget),
    ]
}

struct GpuStatsWidget;
impl DockWidget for GpuStatsWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "gpu-stats",
            title_tr: "GPU ve VRAM",
            title_en: "GPU Stats",
            category: WidgetCategory::SystemHardware,
            variants: &["studio", "compact"],
            default_variant: "studio",
            icon: IconKind::Monitor,
            demand: WidgetDemand::GPU_TELEMETRY,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 78.0,
            preferred_width_dip: 130.0,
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
        let gpu_sub = if d.gpu.temp_c > 0 {
            format!("{:.1}G · {}°C", d.gpu.vram_used_gb, d.gpu.temp_c)
        } else {
            format!("{:.1}/{:.0} GB", d.gpu.vram_used_gb, d.gpu.vram_total_gb)
        };
        paint_ring_chip(
            p,
            tc,
            ctx,
            f32::from(d.gpu.util_percent) / 100.0,
            ctx.theme.accent_secondary,
            &format!("GPU {}%", d.gpu.util_percent),
            Some(&gpu_sub),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "gpu-stats".into(),
            title: d.gpu.name.clone(),
            subtitle: format!("{}% · {}°C", d.gpu.util_percent, d.gpu.temp_c),
            rows: vec![
                FlyoutRow::accented(
                    "VRAM",
                    format!("{:.1} / {:.0} GB", d.gpu.vram_used_gb, d.gpu.vram_total_gb),
                ),
                FlyoutRow::new("Sıcaklık", format!("{}°C", d.gpu.temp_c)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
}

struct DiskIoWidget;
impl DockWidget for DiskIoWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "disk-io",
            title_tr: "Disk G/Ç",
            title_en: "Disk I/O",
            category: WidgetCategory::SystemHardware,
            variants: &["throughput", "compact"],
            default_variant: "throughput",
            icon: IconKind::Layers,
            demand: WidgetDemand::DISK_STORAGE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 124.0,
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
            Some(IconKind::Layers),
            ctx.theme.accent_primary,
            &format!("R {:.0}M", d.disk_io.read_mb_s),
            Some(&format!("W {:.0} MB/s", d.disk_io.write_mb_s)),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "disk-io".into(),
            title: "NVMe Disk I/O".into(),
            subtitle: format!("Aktif %{}", d.disk_io.active_percent),
            rows: vec![
                FlyoutRow::accented("Okuma", format!("{:.1} MB/s", d.disk_io.read_mb_s)),
                FlyoutRow::new("Yazma", format!("{:.1} MB/s", d.disk_io.write_mb_s)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct StorageSpaceWidget;
impl DockWidget for StorageSpaceWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "storage-space",
            title_tr: "Depolama Alanı",
            title_en: "Storage Space",
            category: WidgetCategory::SystemHardware,
            variants: &["bar", "compact"],
            default_variant: "bar",
            icon: IconKind::Folder,
            demand: WidgetDemand::DISK_STORAGE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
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
        let (drive, used_pct, free_lbl) = d
            .disks
            .first()
            .map(|x| {
                (
                    x.drive.as_str(),
                    x.used_percent,
                    format!("{:.0}G", x.free_gb),
                )
            })
            .unwrap_or(("Disk", 0, "—".into()));
        paint_bar_chip(
            p,
            tc,
            ctx,
            IconKind::Folder,
            f32::from(used_pct) / 100.0,
            ctx.theme.state_info,
            drive,
            &free_lbl,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "storage-space".into(),
            title: "Depolama Sürücüleri".into(),
            subtitle: format!("{} birim", d.disks.len()),
            rows: d
                .disks
                .iter()
                .map(|x| {
                    FlyoutRow::new(
                        &x.drive,
                        format!("{:.0} GB boş ({}%)", x.free_gb, x.used_percent),
                    )
                })
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
}

struct ThermalSensorWidget;
impl DockWidget for ThermalSensorWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "thermal-sensor",
            title_tr: "Sıcaklık ve Fan",
            title_en: "Thermal Sensor",
            category: WidgetCategory::SystemHardware,
            variants: &["studio", "compact"],
            default_variant: "studio",
            icon: IconKind::Bolt,
            demand: WidgetDemand::THERMAL,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 74.0,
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
        let col = if d.thermals.cpu_temp_c >= 80 {
            ctx.theme.state_danger
        } else if d.thermals.cpu_temp_c >= 65 {
            ctx.theme.state_warning
        } else {
            ctx.theme.state_success
        };
        let t_main = if d.thermals.cpu_temp_c > 0 {
            format!("{}°C", d.thermals.cpu_temp_c)
        } else {
            "—°C".into()
        };
        let t_sub = if d.thermals.fan_rpm > 0 {
            format!("{} RPM", d.thermals.fan_rpm)
        } else {
            "Sensör yok".into()
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Bolt),
            col,
            &t_main,
            Some(&t_sub),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "thermal-sensor".into(),
            title: "Termal İzleme".into(),
            subtitle: format!("{} RPM", d.thermals.fan_rpm),
            rows: vec![
                FlyoutRow::accented("CPU", format!("{}°C", d.thermals.cpu_temp_c)),
                FlyoutRow::new("GPU", format!("{}°C", d.thermals.gpu_temp_c)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct PowerModeWidget;
impl DockWidget for PowerModeWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "power-mode",
            title_tr: "Güç Planı",
            title_en: "Power Mode",
            category: WidgetCategory::SystemHardware,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Power,
            demand: WidgetDemand::POWER_STATE,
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
        let lbl = if ctx.locale_tr {
            d.power_mode.label_tr()
        } else {
            d.power_mode.label_en()
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Power),
            ctx.theme.accent_primary,
            lbl,
            Some(if ctx.locale_tr {
                "Güç Planı"
            } else {
                "Power Plan"
            }),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "power-mode".into(),
            title: "Güç Planı".into(),
            subtitle: d.power_mode.label_tr().into(),
            rows: vec![],
            quick_actions: vec![("Plan Değiştir".into(), WidgetAction::CyclePowerMode)],
            preferred_width_dip: 220.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CyclePowerMode)
    }
}

struct KeepAwakeWidget;
impl DockWidget for KeepAwakeWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "keep-awake",
            title_tr: "Uyanık Kal",
            title_en: "Keep Awake",
            category: WidgetCategory::SystemHardware,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Coffee,
            demand: WidgetDemand::POWER_STATE,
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
        let col = if d.keep_awake_active {
            ctx.theme.state_warning
        } else {
            ctx.theme.text_muted
        };
        let sub = if d.keep_awake_active {
            format!("{} dk", d.keep_awake_mins_left)
        } else {
            "Kapalı".into()
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Coffee),
            col,
            if ctx.locale_tr { "Uyanık" } else { "Awake" },
            Some(&sub),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "keep-awake".into(),
            title: "Uyanık Tut (Caffeine)".into(),
            subtitle: if d.keep_awake_active {
                "Aktif"
            } else {
                "Pasif"
            }
            .into(),
            rows: vec![FlyoutRow::new(
                "Kalan",
                format!("{} dk", d.keep_awake_mins_left),
            )],
            quick_actions: vec![("Aç / Kapat".into(), WidgetAction::ToggleKeepAwake)],
            preferred_width_dip: 220.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::ToggleKeepAwake)
    }
}
