//! Interactive Desktop Calendar Widget (`calendar`) renderer:
//! clickable header cycling `Days -> Months (12 Turkish months Oca..Ara) -> Years (12-year grid)`,
//! per-day `YYYY-MM-DD` selection with accent note dots, saved agenda notes, and inline
//! `"Ajanda notu..."` live text input.

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_text::DesktopTextField;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_calendar_state::{
    calendar_agenda_input_rect, calendar_day_cell_rect, calendar_days_in_month,
    calendar_grid_start_day, calendar_next_rect, calendar_picker_tile_rect, calendar_prev_rect,
    format_date_key, month_full_name, snapshot_ym, DesktopCalendarViewMode, ENGLISH_MONTHS_SHORT,
    TURKISH_MONTHS_SHORT,
};
use crate::desktop::widgets_calendar_styles::{
    paint_calendar_agenda_timeline, paint_calendar_minimal_date,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

#[allow(clippy::too_many_arguments)]
fn draw_label(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    text: &str,
    rect: RectF,
    role: TypeRole,
    color: Color,
    align: TextAlign,
) {
    p.draw_text_role(
        text,
        rect,
        role,
        color,
        align,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

pub(crate) struct CalendarDesktopWidget;

impl DesktopWidget for CalendarDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "calendar",
            title_tr: "Takvim ve Ajanda",
            title_en: "Calendar & Agenda",
            variants: &["today", "month", "agenda-timeline", "minimal-date"],
            default_variant: "today",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::CALENDAR,
            supports_inline_edit: true,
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
        let disp_year = ctx.calendar_display_year;
        let disp_month = ctx.calendar_display_month.clamp(1, 12);
        let title = match ctx.calendar_view_mode {
            DesktopCalendarViewMode::Days => {
                format!(
                    "{} {} ▾",
                    month_full_name(disp_month, ctx.locale_tr),
                    disp_year
                )
            }
            DesktopCalendarViewMode::Months => format!("{disp_year} ▾"),
            DesktopCalendarViewMode::Years => {
                let s = ctx.calendar_year_grid_start;
                format!("{s} – {} ▾", s + 11)
            }
        };
        let body = draw_card_header(p, tc, ctx, inner, &title, None);

        for &(r, ico) in &[
            (calendar_prev_rect(inner), IconKind::ChevronLeft),
            (calendar_next_rect(inner), IconKind::ChevronRight),
        ] {
            p.fill_rounded_rect(r, 6.0, ctx.theme.control_rest);
            p.draw_icon(
                ico,
                r.center_x(),
                r.center_y(),
                11.0,
                ctx.theme.text_primary,
            );
        }

        match ctx.calendar_view_mode {
            DesktopCalendarViewMode::Days => {
                match normalize_desktop_widget_variant("calendar", &ctx.instance.variant) {
                    "agenda-timeline" => paint_calendar_agenda_timeline(
                        p,
                        tc,
                        ctx,
                        d,
                        body,
                        accent,
                        paint_agenda_note_input,
                    ),
                    "minimal-date" => paint_calendar_minimal_date(
                        p,
                        tc,
                        ctx,
                        d,
                        body,
                        accent,
                        paint_agenda_note_input,
                    ),
                    "month" => paint_days_mode(p, tc, ctx, d, body, accent, true),
                    _ => paint_days_mode(p, tc, ctx, d, body, accent, false),
                }
            }
            DesktopCalendarViewMode::Months => {
                paint_months_grid(p, tc, ctx, body, accent, disp_month)
            }
            DesktopCalendarViewMode::Years => paint_years_grid(
                p,
                tc,
                ctx,
                body,
                accent,
                disp_year,
                ctx.calendar_year_grid_start,
            ),
        }
    }
}

fn paint_days_mode(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    accent: Color,
    month_grid_frame: bool,
) {
    if month_grid_frame {
        let grid_bg = RectF::new(body.x - 2.0, body.y - 2.0, body.w + 4.0, 66.0);
        p.fill_rounded_rect(grid_bg, 9.0, ctx.theme.surface_recessed.with_alpha(0.32));
        p.stroke_rounded_rect(grid_bg, 9.0, accent.with_alpha(0.32), 0.9, false);
    }
    let disp_year = ctx.calendar_display_year;
    let disp_month = ctx.calendar_display_month.clamp(1, 12);
    let (snap_y, snap_m) = snapshot_ym(d);
    let is_default_month = disp_year == snap_y && disp_month == snap_m;
    let max_day = calendar_days_in_month(disp_year, disp_month);

    let days = if ctx.locale_tr {
        ["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pz"]
    } else {
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    };
    let cw = body.w / 7.0;
    for (i, &lbl) in days.iter().enumerate() {
        draw_label(
            p,
            tc,
            ctx,
            lbl,
            RectF::new(body.x + i as f32 * cw, body.y, cw, 14.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_muted,
            TextAlign::Center,
        );
    }

    let start_day = calendar_grid_start_day(d.agenda_day, is_default_month);
    for idx in 0..14u8 {
        let day_num = start_day.saturating_add(idx);
        if day_num > max_day {
            break;
        }
        let cell = calendar_day_cell_rect(body, idx);
        let pill = RectF::new(cell.center_x() - 12.0, cell.y, 24.0, 19.0);
        let is_today = is_default_month && day_num == d.agenda_day;
        let is_selected = ctx.selected_calendar_day == Some(day_num);
        let date_key = format_date_key(disp_year, disp_month, day_num);
        let has_notes = d.agenda_notes.get(&date_key).is_some_and(|v| !v.is_empty());

        if is_today {
            p.fill_rounded_rect(pill, 9.5, accent);
            if is_selected {
                p.stroke_rounded_rect(
                    pill.outset(1.5, 1.5),
                    11.0,
                    ctx.theme.text_primary,
                    1.4,
                    false,
                );
            }
        } else if is_selected {
            p.fill_rounded_rect(pill, 9.5, ctx.theme.accent_soft);
            p.stroke_rounded_rect(pill, 9.5, accent, 1.6, false);
        }

        let col = if is_today {
            ctx.theme.accent_ink
        } else if is_selected {
            accent
        } else {
            ctx.theme.text_primary
        };
        draw_label(
            p,
            tc,
            ctx,
            &day_num.to_string(),
            pill,
            TypeRole::ControlNumeric,
            col,
            TextAlign::Center,
        );
        if has_notes {
            p.fill_circle(cell.center_x(), cell.y + 20.5, 1.9, accent);
        }
    }

    let div_y = body.y + 67.0;
    p.draw_hairline_divider(body.x, div_y, body.right(), div_y, ctx.theme, ctx.dpi_scale);

    let input_r = calendar_agenda_input_rect(body);
    let active_day = ctx
        .selected_calendar_day
        .unwrap_or(d.agenda_day)
        .clamp(1, max_day);
    let active_key = format_date_key(disp_year, disp_month, active_day);
    let list_top = div_y + 4.0;
    let max_rows = ((input_r.y - list_top - 3.0).max(0.0) / 19.0)
        .floor()
        .clamp(0.0, 4.0) as usize;

    if let Some(notes) = d.agenda_notes.get(&active_key).filter(|v| !v.is_empty()) {
        for (i, note) in notes.iter().take(max_rows).enumerate() {
            let ny = list_top + i as f32 * 19.0;
            p.fill_circle(body.x + 5.0, ny + 9.0, 2.8, accent);
            draw_label(
                p,
                tc,
                ctx,
                note,
                RectF::new(body.x + 14.0, ny, (body.w - 16.0).max(24.0), 18.0),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
            );
        }
    } else if ctx.selected_calendar_day.is_none()
        && is_default_month
        && !d.calendar_events.is_empty()
    {
        for (i, ev) in d.calendar_events.iter().take(max_rows).enumerate() {
            let ey = list_top + i as f32 * 19.0;
            p.fill_circle(body.x + 5.0, ey + 9.0, 2.8, accent);
            draw_label(
                p,
                tc,
                ctx,
                &ev.time_hhmm,
                RectF::new(body.x + 14.0, ey, 44.0, 18.0),
                TypeRole::ControlNumeric,
                accent,
                TextAlign::Left,
            );
            draw_label(
                p,
                tc,
                ctx,
                &ev.title,
                RectF::new(body.x + 62.0, ey, (body.w - 62.0).max(20.0), 18.0),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
            );
        }
    } else if max_rows > 0 {
        let empty = if ctx.locale_tr {
            format!("{active_key} · Ajanda notu yok")
        } else {
            format!("{active_key} · No agenda notes")
        };
        draw_label(
            p,
            tc,
            ctx,
            &empty,
            RectF::new(body.x, list_top + 2.0, body.w, 18.0),
            TypeRole::Caption,
            ctx.theme.text_muted,
            TextAlign::Left,
        );
    }

    paint_agenda_note_input(p, tc, ctx, input_r, accent);
}

fn paint_agenda_note_input(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    input_r: RectF,
    accent: Color,
) {
    let focused = ctx.focused_field == Some(DesktopTextField::CalendarAgendaNote);
    p.fill_rounded_rect(
        input_r,
        7.0,
        if focused {
            ctx.theme.surface_recessed.with_alpha(0.56)
        } else {
            ctx.theme.control_rest
        },
    );
    p.stroke_rounded_rect(
        input_r,
        7.0,
        if focused {
            accent
        } else {
            ctx.theme.border_subtle
        },
        if focused { 1.6 } else { 1.0 },
        false,
    );
    let label = if focused {
        format!("{}|", ctx.calendar_agenda_draft)
    } else if !ctx.calendar_agenda_draft.is_empty() {
        ctx.calendar_agenda_draft.to_string()
    } else if ctx.locale_tr {
        "Ajanda notu...".into()
    } else {
        "Agenda note...".into()
    };
    let text_col = if focused || !ctx.calendar_agenda_draft.is_empty() {
        ctx.theme.text_primary
    } else {
        ctx.theme.text_muted
    };
    draw_label(
        p,
        tc,
        ctx,
        &label,
        RectF::new(
            input_r.x + 8.0,
            input_r.y,
            (input_r.w - 28.0).max(20.0),
            input_r.h,
        ),
        TypeRole::Control,
        text_col,
        TextAlign::Left,
    );
    if focused {
        draw_label(
            p,
            tc,
            ctx,
            "↵",
            RectF::new(input_r.right() - 20.0, input_r.y, 16.0, input_r.h),
            TypeRole::Control,
            accent,
            TextAlign::Center,
        );
    }
}

fn paint_months_grid(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    body: RectF,
    accent: Color,
    active_month: u8,
) {
    let labels = if ctx.locale_tr {
        &TURKISH_MONTHS_SHORT
    } else {
        &ENGLISH_MONTHS_SHORT
    };
    for (idx, &lbl) in labels.iter().enumerate() {
        let tile = calendar_picker_tile_rect(body, idx as u8);
        let selected = (idx + 1) as u8 == active_month;
        p.fill_rounded_rect(
            tile,
            8.0,
            if selected {
                accent
            } else {
                ctx.theme.control_rest
            },
        );
        if !selected {
            p.stroke_rounded_rect(tile, 8.0, ctx.theme.border_subtle, 1.0, false);
        }
        draw_label(
            p,
            tc,
            ctx,
            lbl,
            tile,
            TypeRole::Control,
            if selected {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
            },
            TextAlign::Center,
        );
    }
}

fn paint_years_grid(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    body: RectF,
    accent: Color,
    active_year: i32,
    start_year: i32,
) {
    for idx in 0..12u8 {
        let year = start_year.saturating_add(i32::from(idx));
        let tile = calendar_picker_tile_rect(body, idx);
        let selected = year == active_year;
        p.fill_rounded_rect(
            tile,
            8.0,
            if selected {
                accent
            } else {
                ctx.theme.control_rest
            },
        );
        if !selected {
            p.stroke_rounded_rect(tile, 8.0, ctx.theme.border_subtle, 1.0, false);
        }
        draw_label(
            p,
            tc,
            ctx,
            &year.to_string(),
            tile,
            TypeRole::ControlNumeric,
            if selected {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
            },
            TextAlign::Center,
        );
    }
}
