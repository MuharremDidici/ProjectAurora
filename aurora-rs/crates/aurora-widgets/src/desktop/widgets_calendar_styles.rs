//! Additional museum-grade Desktop Calendar styles:
//! - `month` (*Etkileşimli Ay*): 4-week month overview highlight with subtle active-week band.
//! - `agenda-timeline` (*Zaman Çizelgesi*): Vertical glowing accent time rail with event cards.
//! - `minimal-date` (*Editoryal Tarih*): Sculptural oversized day numeral + next-event callout.

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::widgets_calendar_state::{
    calendar_agenda_input_rect, calendar_days_in_month, format_date_key, month_full_name,
};
use crate::traits::DesktopRenderContext;

pub(crate) fn paint_calendar_agenda_timeline(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    accent: Color,
    paint_input: impl FnOnce(
        &Painter<'_>,
        &mut TextLayoutCache,
        &DesktopRenderContext<'_>,
        RectF,
        Color,
    ),
) {
    let input_r = calendar_agenda_input_rect(body);
    let rail_x = body.x + 48.0;
    let rail_top = body.y + 6.0;
    let rail_bot = (input_r.y - 8.0).max(rail_top + 24.0);
    p.draw_line(
        rail_x,
        rail_top,
        rail_x,
        rail_bot,
        accent.with_alpha(0.45),
        1.6,
        false,
    );

    let max_items = ((rail_bot - rail_top) / 34.0).floor().clamp(1.0, 3.0) as usize;
    if d.calendar_events.is_empty() {
        p.fill_circle(rail_x, rail_top + 14.0, 4.0, accent);
        p.draw_text_role(
            if ctx.locale_tr {
                "Bugün planlı etkinlik yok"
            } else {
                "No scheduled events today"
            },
            RectF::new(
                rail_x + 12.0,
                rail_top + 5.0,
                (body.right() - rail_x - 12.0).max(40.0),
                20.0,
            ),
            TypeRole::Caption,
            ctx.theme.text_muted,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    } else {
        for (i, ev) in d.calendar_events.iter().take(max_items).enumerate() {
            let y = rail_top + i as f32 * 34.0;
            p.draw_text_role(
                &ev.time_hhmm,
                RectF::new(body.x, y + 6.0, 42.0, 16.0),
                TypeRole::ControlNumeric,
                if i == 0 {
                    accent
                } else {
                    ctx.theme.text_secondary
                },
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.fill_circle(rail_x, y + 14.0, 5.2, accent.with_alpha(0.24));
            p.fill_circle(rail_x, y + 14.0, 3.0, accent);
            let card = RectF::new(
                rail_x + 10.0,
                y + 1.0,
                (body.right() - rail_x - 10.0).max(48.0),
                27.0,
            );
            p.fill_rounded_rect(card, 7.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(
                card,
                7.0,
                if i == 0 {
                    accent.with_alpha(0.45)
                } else {
                    ctx.theme.border_subtle
                },
                0.85,
                false,
            );
            p.draw_text_role(
                &ev.title,
                RectF::new(card.x + 8.0, card.y, card.w - 14.0, card.h),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }

    paint_input(p, tc, ctx, input_r, accent);
}

pub(crate) fn paint_calendar_minimal_date(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    accent: Color,
    paint_input: impl FnOnce(
        &Painter<'_>,
        &mut TextLayoutCache,
        &DesktopRenderContext<'_>,
        RectF,
        Color,
    ),
) {
    let input_r = calendar_agenda_input_rect(body);
    let disp_month = ctx.calendar_display_month.clamp(1, 12);
    let max_day = calendar_days_in_month(ctx.calendar_display_year, disp_month);
    let show_day = ctx
        .selected_calendar_day
        .unwrap_or(d.agenda_day)
        .clamp(1, max_day);

    // Sculptural hero day numeral block on left
    let num_box = RectF::new(body.x, body.y + 4.0, 82.0, 74.0);
    p.fill_rounded_rect(num_box, 12.0, accent.with_alpha(0.14));
    p.stroke_rounded_rect(num_box, 12.0, accent.with_alpha(0.45), 1.0, false);
    p.draw_text_role(
        &format!("{show_day:02}"),
        RectF::new(num_box.x, num_box.y + 6.0, num_box.w, 46.0),
        TypeRole::WidgetHero,
        accent,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        month_full_name(disp_month, ctx.locale_tr),
        RectF::new(
            num_box.x + 4.0,
            num_box.bottom() - 20.0,
            num_box.w - 8.0,
            15.0,
        ),
        TypeRole::MicroBadge,
        ctx.theme.text_primary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Right editorial weekday + next event or active day note
    let rx = num_box.right() + 14.0;
    let rw = (body.right() - rx).max(60.0);
    p.draw_text_role(
        if ctx.locale_tr {
            &d.weekday_tr
        } else {
            &d.weekday_en
        },
        RectF::new(rx, body.y + 6.0, rw, 22.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let key = format_date_key(ctx.calendar_display_year, disp_month, show_day);
    let sub_line = if let Some(first_note) = d.agenda_notes.get(&key).and_then(|v| v.first()) {
        first_note.clone()
    } else if let Some(ev) = d.calendar_events.first() {
        format!("{} · {}", ev.time_hhmm, ev.title)
    } else if ctx.locale_tr {
        "Takvim sakin".into()
    } else {
        "Clear schedule".into()
    };
    p.draw_text_role(
        &sub_line,
        RectF::new(rx, body.y + 30.0, rw, 18.0),
        TypeRole::Control,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let year_pill = RectF::new(rx, body.y + 54.0, 68.0, 20.0);
    p.fill_rounded_rect(year_pill, 10.0, ctx.theme.control_rest);
    p.draw_text_role(
        &ctx.calendar_display_year.to_string(),
        year_pill,
        TypeRole::ControlNumeric,
        ctx.theme.text_muted,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    paint_input(p, tc, ctx, input_r, accent);
}
