//! System & Hardware Dock/Island Widgets (7–12 of 12):
//! `lock-leds`, `audio-output`, `active-window`, `uptime`, `screen-time`, `screenshot-tool`.

use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{
    paint_chip_backing, paint_status_dot_chip, paint_two_line_chip,
};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(LockLedsWidget),
        Box::new(AudioOutputWidget),
        Box::new(ActiveWindowWidget),
        Box::new(UptimeWidget),
        Box::new(ScreenTimeWidget),
        Box::new(ScreenshotToolWidget),
    ]
}

struct LockLedsWidget;
impl DockWidget for LockLedsWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "lock-leds",
            title_tr: "Kilit LED'leri",
            title_en: "Lock Key LEDs",
            category: WidgetCategory::SystemHardware,
            variants: &["keycaps"],
            default_variant: "keycaps",
            icon: IconKind::Lock,
            demand: WidgetDemand::KEYBOARD_LAYOUT,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 108.0,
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
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let items = [
            ("A", d.lock_leds.caps),
            ("1", d.lock_leds.num),
            ("S", d.lock_leds.scroll),
        ];
        let w = ((r.w - 20.0) / 3.0).max(20.0);
        for (i, (lbl, on)) in items.iter().enumerate() {
            let kr = RectF::new(
                r.x + 6.0 + i as f32 * (w + 4.0),
                r.center_y() - 12.0,
                w,
                24.0,
            );
            let bg = if *on {
                ctx.theme.accent_primary
            } else {
                ctx.theme.surface3
            };
            let fg = if *on {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_muted
            };
            p.fill_rounded_rect(kr, 6.0, bg);
            p.draw_text_role(
                lbl,
                kr,
                TypeRole::ControlNumeric,
                fg,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "lock-leds".into(),
            title: "Klavye Kilit Durumu".into(),
            subtitle: "Caps · Num · Scroll".into(),
            rows: vec![
                FlyoutRow::new(
                    "Caps Lock",
                    if d.lock_leds.caps {
                        "Açık"
                    } else {
                        "Kapalı"
                    },
                ),
                FlyoutRow::new("Num Lock", if d.lock_leds.num { "Açık" } else { "Kapalı" }),
                FlyoutRow::new(
                    "Scroll Lock",
                    if d.lock_leds.scroll {
                        "Açık"
                    } else {
                        "Kapalı"
                    },
                ),
            ],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct AudioOutputWidget;
impl DockWidget for AudioOutputWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "audio-output",
            title_tr: "Ses Çıkışı",
            title_en: "Audio Output",
            category: WidgetCategory::SystemHardware,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Headphones,
            demand: WidgetDemand::AUDIO,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 82.0,
            preferred_width_dip: 136.0,
            supports_scroll_scrub: true,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let short: String = d.audio.default_output_name.chars().take(12).collect();
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Headphones),
            ctx.theme.accent_primary,
            &short,
            Some(&format!("Ses {}%", d.audio.master_volume_percent)),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "audio-output".into(),
            title: "Ses Çıkış Aygıtları".into(),
            subtitle: d.audio.default_output_name.clone(),
            rows: d
                .audio
                .outputs
                .iter()
                .map(|o| FlyoutRow::new(&o.name, if o.is_default { "Aktif" } else { "Hazır" }))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
    fn on_scroll_scrub(&self, delta: i32, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::AdjustVolume(delta.saturating_mul(2)))
    }
}

struct ActiveWindowWidget;
impl DockWidget for ActiveWindowWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "active-window",
            title_tr: "Aktif Pencere",
            title_en: "Active Window",
            category: WidgetCategory::SystemHardware,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Maximize,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 84.0,
            preferred_width_dip: 146.0,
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
            Some(IconKind::Maximize),
            ctx.theme.text_primary,
            &d.active_window_app,
            Some(&d.active_window_title),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "active-window".into(),
            title: d.active_window_app.clone(),
            subtitle: d.active_window_title.clone(),
            rows: vec![],
            quick_actions: vec![],
            preferred_width_dip: 260.0,
        }
    }
}

struct UptimeWidget;
impl DockWidget for UptimeWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "uptime",
            title_tr: "Çalışma Süresi",
            title_en: "System Uptime",
            category: WidgetCategory::SystemHardware,
            variants: &["tnum"],
            default_variant: "tnum",
            icon: IconKind::Clock,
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
        let hrs = d.uptime_secs / 3600;
        let mins = (d.uptime_secs % 3600) / 60;
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Clock),
            ctx.theme.text_secondary,
            &format!("{hrs}s {mins:02}d"),
            Some(if ctx.locale_tr {
                "Açık Süre"
            } else {
                "Uptime"
            }),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        let hrs = d.uptime_secs / 3600;
        let mins = (d.uptime_secs % 3600) / 60;
        FlyoutSpec {
            widget_id: "uptime".into(),
            title: "Oturum Süresi".into(),
            subtitle: format!("{hrs} saat {mins} dakika"),
            rows: vec![],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct ScreenTimeWidget;
impl DockWidget for ScreenTimeWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "screen-time",
            title_tr: "Ekran Süresi",
            title_en: "Screen Time",
            category: WidgetCategory::SystemHardware,
            variants: &["focus"],
            default_variant: "focus",
            icon: IconKind::Activity,
            demand: WidgetDemand::SCREEN_TIME,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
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
        let h = d.screen_time.active_minutes_today / 60;
        let m = d.screen_time.active_minutes_today % 60;
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Activity),
            ctx.theme.state_info,
            &format!("{h}s {m:02}d"),
            Some(&d.screen_time.top_app),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "screen-time".into(),
            title: "Günlük Ekran Süresi".into(),
            subtitle: format!("Odak: {} dk", d.screen_time.focus_minutes_today),
            rows: vec![FlyoutRow::accented("En Çok", &d.screen_time.top_app)],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct ScreenshotToolWidget;
impl DockWidget for ScreenshotToolWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "screenshot-tool",
            title_tr: "Ekran Yakala",
            title_en: "Screenshot & OCR",
            category: WidgetCategory::SystemHardware,
            variants: &["button"],
            default_variant: "button",
            icon: IconKind::Camera,
            demand: WidgetDemand::NONE,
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
        _d: &WidgetDataSnapshot,
    ) {
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            ctx.theme.accent_primary,
            if ctx.locale_tr { "Yakala" } else { "Capture" },
            Some("OCR · GIF"),
            false,
        );
    }
    fn flyout_spec(&self, _d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "screenshot-tool".into(),
            title: "Ekran Yakalama & OCR".into(),
            subtitle: "Anlık Bölge / Metin / GIF".into(),
            rows: vec![],
            quick_actions: vec![("Yakala".into(), WidgetAction::TriggerScreenshot)],
            preferred_width_dip: 230.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::TriggerScreenshot)
    }
}
