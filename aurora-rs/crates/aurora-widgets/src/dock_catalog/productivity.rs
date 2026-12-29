//! Productivity & Time Dock/Island Widgets (1–5 of 10):
//! `world-clock`, `day-progress`, `year-progress`, `stopwatch`, `countdown-chip`.

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_bar_chip, paint_ring_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(WorldClockWidget),
        Box::new(DayProgressWidget),
        Box::new(YearProgressWidget),
        Box::new(StopwatchWidget),
        Box::new(CountdownChipWidget),
    ]
}

struct WorldClockWidget;
impl DockWidget for WorldClockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "world-clock",
            title_tr: "Dünya Saati",
            title_en: "World Clock",
            category: WidgetCategory::ProductivityTime,
            variants: &["multi-zone"],
            default_variant: "multi-zone",
            icon: IconKind::Globe,
            demand: WidgetDemand::NONE,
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
        let now_str = format!("{:02}:{:02}", d.hour, d.minute);
        let (city, time) = d
            .world_clocks
            .first()
            .map(|w| (w.city.as_str(), w.time_hhmm.as_str()))
            .unwrap_or(("Yerel", now_str.as_str()));
        let sec = d
            .world_clocks
            .get(1)
            .map(|w| format!("{} {}", w.city, w.time_hhmm))
            .unwrap_or_else(|| "UTC".into());
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Globe),
            ctx.theme.state_info,
            &format!("{city} {time}"),
            Some(&sec),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "world-clock".into(),
            title: "Dünya Saatleri".into(),
            subtitle: "Çoklu Saat Dilimi".into(),
            rows: d
                .world_clocks
                .iter()
                .map(|w| FlyoutRow::new(&w.city, format!("{} ({})", w.time_hhmm, w.offset_label)))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct DayProgressWidget;
impl DockWidget for DayProgressWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "day-progress",
            title_tr: "Gün İlerlemesi",
            title_en: "Day Progress",
            category: WidgetCategory::ProductivityTime,
            variants: &["bar"],
            default_variant: "bar",
            icon: IconKind::Sun,
            demand: WidgetDemand::NONE,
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
        let pct = (f32::from(d.minute_of_day) / 1440.0).clamp(0.0, 1.0);
        paint_bar_chip(
            p,
            tc,
            ctx,
            IconKind::Sun,
            pct,
            ctx.theme.accent_primary,
            if ctx.locale_tr { "Gün" } else { "Day" },
            &format!("{:.0}%", pct * 100.0),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        let pct = (f32::from(d.minute_of_day) / 1440.0 * 100.0).round();
        FlyoutSpec {
            widget_id: "day-progress".into(),
            title: "Gün İlerlemesi".into(),
            subtitle: format!("%{pct:.0} tamamlandı"),
            rows: vec![],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct YearProgressWidget;
impl DockWidget for YearProgressWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "year-progress",
            title_tr: "Yıl İlerlemesi",
            title_en: "Year Progress",
            category: WidgetCategory::ProductivityTime,
            variants: &["ring"],
            default_variant: "ring",
            icon: IconKind::Calendar,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
            preferred_width_dip: 118.0,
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
        let frac = (f32::from(d.day_of_year) / f32::from(d.days_in_year.max(1))).clamp(0.0, 1.0);
        paint_ring_chip(
            p,
            tc,
            ctx,
            frac,
            ctx.theme.accent_secondary,
            &format!("{:.0}%", frac * 100.0),
            Some(&format!("{}/{}", d.day_of_year, d.days_in_year)),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "year-progress".into(),
            title: format!("{} İlerlemesi", d.agenda_year),
            subtitle: format!("Gün {}/{}", d.day_of_year, d.days_in_year),
            rows: vec![],
            quick_actions: vec![],
            preferred_width_dip: 220.0,
        }
    }
}

struct StopwatchWidget;
impl DockWidget for StopwatchWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "stopwatch",
            title_tr: "Kronometre",
            title_en: "Stopwatch",
            category: WidgetCategory::ProductivityTime,
            variants: &["tnum"],
            default_variant: "tnum",
            icon: IconKind::Clock,
            demand: WidgetDemand::CLOCK_SECONDS,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
            preferred_width_dip: 118.0,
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
        let total_s = d.stopwatch.elapsed_ms / 1000;
        let m = total_s / 60;
        let s = total_s % 60;
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Clock),
            ctx.theme.state_success,
            &format!("{m:02}:{s:02}"),
            Some(&format!("Tur {}", d.stopwatch.lap_count)),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "stopwatch".into(),
            title: "Kronometre".into(),
            subtitle: format!("{} tur", d.stopwatch.lap_count),
            rows: vec![],
            quick_actions: vec![("Sıfırla".into(), WidgetAction::ResetStopwatch)],
            preferred_width_dip: 220.0,
        }
    }
}

struct CountdownChipWidget;
impl DockWidget for CountdownChipWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "countdown-chip",
            title_tr: "Geri Sayım",
            title_en: "Countdown",
            category: WidgetCategory::ProductivityTime,
            variants: &["days"],
            default_variant: "days",
            icon: IconKind::Calendar,
            demand: WidgetDemand::CALENDAR,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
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
            Some(IconKind::Calendar),
            ctx.theme.accent_primary,
            &format!("{}g", d.countdown_days_left.max(0)),
            Some(&d.countdown.title),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "countdown-chip".into(),
            title: d.countdown.title.clone(),
            subtitle: d.countdown.target_date.clone(),
            rows: vec![FlyoutRow::accented(
                "Kalan",
                format!("{} gün", d.countdown_days_left),
            )],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}
