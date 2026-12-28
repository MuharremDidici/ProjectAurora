//! Productivity & Time Dock/Island Widgets (6–10 of 10):
//! `scratchpad-chip`, `color-swatch`, `meeting-next`, `folder-pin`, `hydration-habit`.

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_chip_backing, paint_ring_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(ScratchpadChipWidget),
        Box::new(ColorSwatchWidget),
        Box::new(MeetingNextWidget),
        Box::new(FolderPinWidget),
        Box::new(HydrationHabitWidget),
    ]
}

struct ScratchpadChipWidget;
impl DockWidget for ScratchpadChipWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "scratchpad-chip",
            title_tr: "Hızlı Not",
            title_en: "Scratchpad",
            category: WidgetCategory::ProductivityTime,
            variants: &["note"],
            default_variant: "note",
            icon: IconKind::Note,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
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
            Some(IconKind::Note),
            ctx.theme.state_warning,
            if ctx.locale_tr {
                "Not Defteri"
            } else {
                "Scratchpad"
            },
            Some(&d.scratchpad_preview),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "scratchpad-chip".into(),
            title: "Hızlı Not".into(),
            subtitle: "Anlık Karalama".into(),
            rows: vec![FlyoutRow::new("İçerik", &d.scratchpad_preview)],
            quick_actions: vec![],
            preferred_width_dip: 270.0,
        }
    }
}

struct ColorSwatchWidget;
impl DockWidget for ColorSwatchWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "color-swatch",
            title_tr: "Renk Paleti",
            title_en: "Color Swatch",
            category: WidgetCategory::ProductivityTime,
            variants: &["hex"],
            default_variant: "hex",
            icon: IconKind::Palette,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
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
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let col = if is_valid_hex_color(&d.color_swatch_hex) {
            Color::from_hex(&d.color_swatch_hex)
        } else {
            ctx.theme.accent_primary
        };
        let sw = RectF::new(r.x + 8.0, r.center_y() - 10.0, 20.0, 20.0);
        p.fill_rounded_rect(sw, 6.0, col);
        p.stroke_rounded_rect(sw, 6.0, ctx.theme.border_strong, 1.0, false);
        p.draw_text_role(
            &d.color_swatch_hex,
            RectF::new(
                sw.right() + 7.0,
                r.y,
                (r.right() - sw.right() - 14.0).max(16.0),
                r.h,
            ),
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "color-swatch".into(),
            title: "Pipette Renk Kartı".into(),
            subtitle: d.color_swatch_hex.clone(),
            rows: vec![],
            quick_actions: vec![(
                "HEX Kopyala".into(),
                WidgetAction::CopyText(d.color_swatch_hex.clone()),
            )],
            preferred_width_dip: 220.0,
        }
    }
    fn on_click(&self, d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CopyText(d.color_swatch_hex.clone()))
    }
}

struct MeetingNextWidget;
impl DockWidget for MeetingNextWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "meeting-next",
            title_tr: "Sıradaki Toplantı",
            title_en: "Next Meeting",
            category: WidgetCategory::ProductivityTime,
            variants: &["agenda"],
            default_variant: "agenda",
            icon: IconKind::Calendar,
            demand: WidgetDemand::CALENDAR,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::High,
            min_width_dip: 82.0,
            preferred_width_dip: 140.0,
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
        let (title, sub) = d
            .next_meeting
            .as_ref()
            .map(|m| {
                (
                    m.title.as_str(),
                    format!("{} · {} dk", m.time_label, m.starts_in_mins),
                )
            })
            .unwrap_or(("Toplantı Yok", "Takvim Boş".into()));
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Calendar),
            ctx.theme.state_info,
            title,
            Some(&sub),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "meeting-next".into(),
            title: "Yaklaşan Toplantılar".into(),
            subtitle: d.date_short_tr.clone(),
            rows: d
                .calendar_events
                .iter()
                .map(|e| FlyoutRow::new(&e.time_hhmm, &e.title))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 260.0,
        }
    }
}

struct FolderPinWidget;
impl DockWidget for FolderPinWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "folder-pin",
            title_tr: "Sabit Klasör",
            title_en: "Folder Pin",
            category: WidgetCategory::ProductivityTime,
            variants: &["stack"],
            default_variant: "stack",
            icon: IconKind::Folder,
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
        let first = d
            .pinned_folders
            .first()
            .map(String::as_str)
            .unwrap_or("Klasörler");
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Folder),
            ctx.theme.state_warning,
            first,
            Some(&format!("{} klasör", d.pinned_folders.len())),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "folder-pin".into(),
            title: "Sabit Klasörler".into(),
            subtitle: format!("{} öğe", d.pinned_folders.len()),
            rows: d
                .pinned_folders
                .iter()
                .map(|f| FlyoutRow::new("Klasör", f))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct HydrationHabitWidget;
impl DockWidget for HydrationHabitWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "hydration-habit",
            title_tr: "Su Takibi",
            title_en: "Hydration Habit",
            category: WidgetCategory::ProductivityTime,
            variants: &["ring"],
            default_variant: "ring",
            icon: IconKind::Sparkles,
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
        let frac = (f32::from(d.hydration.cups_today) / f32::from(d.hydration.daily_goal.max(1)))
            .clamp(0.0, 1.0);
        paint_ring_chip(
            p,
            tc,
            ctx,
            frac,
            ctx.theme.state_info,
            &format!("{}/{}", d.hydration.cups_today, d.hydration.daily_goal),
            Some(&format!("{}g seri", d.hydration.streak_days)),
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "hydration-habit".into(),
            title: "Su ve Alışkanlık".into(),
            subtitle: format!("{} gün seri", d.hydration.streak_days),
            rows: vec![FlyoutRow::accented(
                "Bugün",
                format!(
                    "{} / {} bardak",
                    d.hydration.cups_today, d.hydration.daily_goal
                ),
            )],
            quick_actions: vec![("+1 Bardak".into(), WidgetAction::IncrementHydration)],
            preferred_width_dip: 230.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::IncrementHydration)
    }
}
