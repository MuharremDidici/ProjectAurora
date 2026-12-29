//! Ambient Desktop Widget (`daily-brief`) — elevated morning/afternoon/evening editorial brief
//! with metric micro-pills and accent-anchored next-meeting card band.

use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
pub use crate::desktop::widgets_clock::format_turkish_word_clock;
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![Box::new(DailyBriefDesktopWidget)]
}

struct DailyBriefDesktopWidget;
impl DesktopWidget for DailyBriefDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "daily-brief",
            title_tr: "Günlük Özet",
            title_en: "Daily Brief",
            variants: &["brief", "editorial", "magazine"],
            default_variant: "brief",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::WEATHER | WidgetDemand::CALENDAR,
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
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("daily-brief", &ctx.instance.variant);
        if variant == "magazine" {
            paint_daily_brief_magazine(p, tc, ctx, d, inner, accent);
            return;
        }
        if variant == "editorial" {
            paint_daily_brief_editorial(p, tc, ctx, d, inner, accent);
            return;
        }
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Günlük Özet"
            } else {
                "Daily Brief"
            },
            Some(if ctx.locale_tr {
                &d.date_short_tr
            } else {
                &d.date_short_en
            }),
        );

        let greeting = if ctx.locale_tr {
            if d.hour < 12 {
                "Günaydın"
            } else if d.hour < 18 {
                "İyi Günler"
            } else {
                "İyi Akşamlar"
            }
        } else if d.hour < 12 {
            "Good Morning"
        } else if d.hour < 18 {
            "Good Afternoon"
        } else {
            "Good Evening"
        };
        let open_tasks = d.todos.iter().filter(|t| !t.done).count();
        p.draw_text_role(
            greeting,
            RectF::new(body.x, body.y, body.w * 0.62, 26.0),
            TypeRole::PageTitle,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        // Right weather quick badge
        let w_pill = RectF::new(body.right() - 86.0, body.y + 3.0, 86.0, 22.0);
        p.fill_rounded_rect(w_pill, 11.0, ctx.theme.control_rest);
        p.draw_icon(
            IconKind::Sun,
            w_pill.x + 13.0,
            w_pill.center_y(),
            11.0,
            ctx.theme.state_warning,
        );
        p.draw_text_role(
            &if d.weather.valid {
                format!("{:.0}°C", d.weather.temp_c)
            } else {
                "—°C".into()
            },
            RectF::new(w_pill.x + 22.0, w_pill.y, w_pill.w - 28.0, w_pill.h),
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        let city_s = if d.weather.city.is_empty() {
            "Konum"
        } else {
            d.weather.city.as_str()
        };
        let cond_s = if d.weather.condition_tr.is_empty() {
            "Bekleniyor"
        } else {
            d.weather.condition_tr.as_str()
        };
        let sub = format!("{city_s} · {cond_s} · {open_tasks} açık görev");
        p.draw_text_role(
            &sub,
            RectF::new(body.x, body.y + 28.0, body.w, 16.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        // Highlighted next-meeting card band with vertical accent stripe
        let band = RectF::new(body.x, body.y + 52.0, body.w, 38.0);
        p.fill_rounded_rect(band, 10.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(band, 10.0, ctx.theme.border_subtle, 0.9, false);
        p.fill_rounded_rect(
            RectF::new(band.x + 6.0, band.y + 7.0, 3.2, band.h - 14.0),
            1.6,
            accent,
        );
        if let Some(m) = &d.next_meeting {
            p.draw_text_role(
                &m.title,
                RectF::new(band.x + 16.0, band.y + 4.0, band.w - 86.0, 16.0),
                TypeRole::ChipPrimary,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{} · {} dk kaldı", m.time_label, m.starts_in_mins),
                RectF::new(band.x + 16.0, band.y + 20.0, band.w - 24.0, 14.0),
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let mins_pill = RectF::new(band.right() - 56.0, band.y + 9.0, 48.0, 20.0);
            p.fill_rounded_rect(mins_pill, 10.0, ctx.theme.accent_soft);
            p.draw_text_role(
                &format!("{} dk", m.starts_in_mins),
                mins_pill,
                TypeRole::MicroBadge,
                accent,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        } else {
            p.draw_text_role(
                "Takvim sakin — derin odak zamanı",
                RectF::new(band.x + 16.0, band.y, band.w - 24.0, band.h),
                TypeRole::Control,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }

        // Bottom 3 structured micro-pills: Focus, Battery, AI Average
        let ai_lbl = if d.ai_providers.is_empty() {
            "AI —".into()
        } else {
            let sum: u32 = d
                .ai_providers
                .iter()
                .map(|a| u32::from(a.remaining_percent))
                .sum();
            format!("AI %{}", sum / d.ai_providers.len() as u32)
        };
        let batt_lbl = if d.metrics.battery_present {
            format!("Pil %{}", d.metrics.battery_percent)
        } else {
            "AC Güç".into()
        };
        let pills = [
            (
                IconKind::Activity,
                format!("Odak {}d", d.screen_time.focus_minutes_today),
                accent,
            ),
            (IconKind::Battery, batt_lbl, ctx.theme.state_success),
            (IconKind::Sparkles, ai_lbl, ctx.theme.state_info),
        ];
        let gap = 6.0;
        let pw = (body.w - gap * 2.0) / 3.0;
        let py = body.bottom() - 22.0;
        for (i, (ico, lbl, col)) in pills.iter().enumerate() {
            let pr = RectF::new(body.x + i as f32 * (pw + gap), py, pw, 22.0);
            p.fill_rounded_rect(pr, 8.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(pr, 8.0, ctx.theme.border_subtle, 0.85, false);
            p.draw_icon(*ico, pr.x + 11.0, pr.center_y(), 10.5, *col);
            p.draw_text_role(
                lbl,
                RectF::new(pr.x + 19.0, pr.y, pr.w - 22.0, pr.h),
                TypeRole::MicroBadge,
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

fn paint_daily_brief_editorial(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: aurora_core::Color,
) {
    // Left vertical editorial accent pillar
    p.fill_rounded_rect(
        RectF::new(inner.x, inner.y + 2.0, 3.5, inner.h - 4.0),
        1.7,
        accent,
    );
    let x = inner.x + 12.0;
    let w = (inner.w - 12.0).max(80.0);
    p.draw_text_role(
        &format!(
            "{} · {}",
            d.weekday_tr.to_uppercase(),
            d.date_short_tr.to_uppercase()
        ),
        RectF::new(x, inner.y, w, 15.0),
        TypeRole::MicroBadge,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let open_tasks = d.todos.iter().filter(|t| !t.done).count();
    let temp_ed = if d.weather.valid {
        format!("{:.0}°C · {open_tasks} açık görev", d.weather.temp_c)
    } else {
        format!("{open_tasks} açık görev")
    };
    p.draw_text_role(
        &temp_ed,
        RectF::new(x, inner.y + 18.0, w, 28.0),
        TypeRole::PageTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_hairline_divider(
        x,
        inner.y + 52.0,
        inner.right(),
        inner.y + 52.0,
        ctx.theme,
        ctx.dpi_scale,
    );

    let next_str = d
        .next_meeting
        .as_ref()
        .map(|m| format!("{} · {}", m.time_label, m.title))
        .unwrap_or_else(|| "Takvim sakin — derin odak".into());
    p.draw_text_role(
        &next_str,
        RectF::new(x, inner.y + 60.0, w, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let batt_ed = if d.metrics.battery_present {
        format!("Pil %{}", d.metrics.battery_percent)
    } else {
        "AC".into()
    };
    p.draw_text_role(
        &format!(
            "{} {} · Odak {} dk · {batt_ed}",
            d.weather.city, d.weather.condition_tr, d.screen_time.focus_minutes_today,
        ),
        RectF::new(x, inner.bottom() - 20.0, w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

fn paint_daily_brief_magazine(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: aurora_core::Color,
) {
    // Magazine cover masthead with double-rule hairline
    p.draw_text_role(
        "AURORA DAILY",
        RectF::new(inner.x, inner.y, inner.w * 0.65, 16.0),
        TypeRole::SectionKicker,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("NO. {}", d.day_of_year),
        RectF::new(inner.right() - 72.0, inner.y, 72.0, 16.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_muted,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.fill_rounded_rect(
        RectF::new(inner.x, inner.y + 18.0, inner.w, 2.0),
        1.0,
        accent,
    );

    // Three cover callout blocks: Weather, Focus, Tasks
    let open_tasks = d.todos.iter().filter(|t| !t.done).count();
    let boxes = [
        (
            if d.weather.valid {
                format!("{:.0}°", d.weather.temp_c)
            } else {
                "—°".into()
            },
            if d.weather.city.is_empty() {
                "KONUM"
            } else {
                d.weather.city.as_str()
            },
            ctx.theme.state_warning,
        ),
        (
            format!("{}d", d.screen_time.focus_minutes_today),
            if ctx.locale_tr { "ODAK" } else { "FOCUS" },
            accent,
        ),
        (
            format!("{open_tasks}"),
            if ctx.locale_tr { "GÖREV" } else { "TASKS" },
            ctx.theme.state_success,
        ),
    ];
    let gap = 7.0;
    let bw = (inner.w - gap * 2.0) / 3.0;
    let by = inner.y + 28.0;
    let bh = (inner.h - 62.0).clamp(56.0, 82.0);
    for (i, (val, lbl, col)) in boxes.iter().enumerate() {
        let card = RectF::new(inner.x + i as f32 * (bw + gap), by, bw, bh);
        p.fill_rounded_rect(card, 9.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(card, 9.0, ctx.theme.border_subtle, 0.85, false);
        p.draw_text_role(
            val,
            RectF::new(card.x + 4.0, card.y + 8.0, card.w - 8.0, 32.0),
            TypeRole::WidgetMetric,
            *col,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            lbl,
            RectF::new(card.x + 4.0, card.bottom() - 20.0, card.w - 8.0, 14.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }

    let ticker = d
        .next_meeting
        .as_ref()
        .map(|m| format!("SIRADAKİ: {} · {}", m.time_label, m.title))
        .unwrap_or_else(|| format!("{} · {}", d.date_short_tr, d.weather.condition_tr));
    p.draw_text_role(
        &ticker,
        RectF::new(inner.x, inner.bottom() - 17.0, inner.w, 15.0),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
