//! Productivity Desktop Widgets (3 of 19):
//! `calendar` (interactive Month/Year picker + per-day agenda notes in `widgets_calendar.rs`),
//! `notes` (interactive inline Turkish UTF-8 typing with live `|` caret),
//! `todo` (inline `+ Yeni görev ekle...` input + clickable checkboxes + `×` delete).

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_hit::{
    todo_delete_rect, todo_input_rect, todo_max_visible_rows, todo_row_rect,
};
use crate::desktop::canvas_text::DesktopTextField;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_calendar::CalendarDesktopWidget;
use crate::desktop::widgets_productivity_styles::{
    paint_notes_variant_body, paint_todo_variant_rows,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![
        Box::new(CalendarDesktopWidget),
        Box::new(NotesDesktopWidget),
        Box::new(TodoDesktopWidget),
    ]
}

struct NotesDesktopWidget;
impl DesktopWidget for NotesDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "notes",
            title_tr: "Not Defteri",
            title_en: "Quick Notes",
            variants: &["glass", "paper", "sticky-amber", "terminal-mono"],
            default_variant: "glass",
            default_skin: DesktopWidgetSkin::PorcelainMatte,
            demand: WidgetDemand::NONE,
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
        let focused = ctx.focused_field == Some(DesktopTextField::NotesBody);
        let right_tag = if focused {
            if ctx.locale_tr {
                "Yazılıyor · Esc"
            } else {
                "Editing · Esc"
            }
        } else if ctx.locale_tr {
            "Tıkla ve yaz"
        } else {
            "Click to edit"
        };
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Hızlı Notlar"
            } else {
                "Notes"
            },
            Some(right_tag),
        );

        let raw_text = ctx
            .instance
            .note_text
            .as_deref()
            .unwrap_or(&d.scratchpad_preview);
        let note_variant = normalize_desktop_widget_variant("notes", &ctx.instance.variant);
        if paint_notes_variant_body(p, tc, ctx, body, note_variant, raw_text, focused, accent) {
            return;
        }

        if focused {
            p.fill_rounded_rect(body, 8.0, ctx.theme.surface_recessed.with_alpha(0.36));
            p.stroke_rounded_rect(body, 8.0, accent, 1.8, false);
            let live_text = format!("{raw_text}|");
            p.draw_text_role(
                &live_text,
                body.inset(6.0, 5.0),
                TypeRole::Body,
                ctx.theme.text_primary,
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
        } else if raw_text.trim().is_empty() {
            let hint = if ctx.locale_tr {
                "Not yazmak için tıklayın..."
            } else {
                "Click to write a quick note..."
            };
            p.draw_text_role(
                hint,
                body.inset(2.0, 4.0),
                TypeRole::Body,
                ctx.theme.text_muted,
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
        } else {
            p.draw_text_role(
                raw_text,
                body.inset(2.0, 2.0),
                TypeRole::Body,
                ctx.theme.text_primary,
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

struct TodoDesktopWidget;
impl DesktopWidget for TodoDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "todo",
            title_tr: "Yapılacaklar",
            title_en: "Todo Checklist",
            variants: &["default", "kanban-chips", "minimal-check"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::NONE,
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
        let done_cnt = d.todos.iter().filter(|t| t.done).count();
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Görev Listesi"
            } else {
                "Tasks"
            },
            Some(&format!("{done_cnt}/{}", d.todos.len())),
        );
        let accent = widget_accent_color(ctx);
        let max_rows = todo_max_visible_rows(body);

        let is_light = ctx.theme.color_mode == ColorMode::Light;
        let input_r = todo_input_rect(body);
        let todo_variant = normalize_desktop_widget_variant("todo", &ctx.instance.variant);
        if d.todos.is_empty() {
            let empty_h = (input_r.y - body.y - 4.0).max(28.0);
            let show_sub = empty_h >= 56.0;
            let icon_cy = if show_sub {
                body.y + empty_h * 0.34
            } else {
                body.y + empty_h * 0.38
            };
            let badge_fill = if ctx.theme.is_high_contrast {
                ctx.theme.control_rest
            } else if is_light {
                Color::rgba(15, 23, 42, 0.045)
            } else {
                Color::WHITE.with_alpha(0.065)
            };
            let badge_border = if ctx.theme.is_high_contrast {
                ctx.theme.border_strong
            } else if is_light {
                Color::rgba(15, 23, 42, 0.07)
            } else {
                Color::WHITE.with_alpha(0.09)
            };
            p.fill_circle(body.center_x(), icon_cy, 13.0, badge_fill);
            p.stroke_circle(body.center_x(), icon_cy, 13.0, badge_border, 0.9, false);
            p.draw_icon(
                IconKind::Check,
                body.center_x(),
                icon_cy,
                11.5,
                ctx.theme.text_muted,
            );
            let empty_title = if ctx.locale_tr {
                "Henüz görev yok"
            } else {
                "No tasks yet"
            };
            p.draw_text_role(
                empty_title,
                RectF::new(body.x, icon_cy + 16.0, body.w, 16.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            if show_sub {
                let empty_sub = if ctx.locale_tr {
                    "Aşağıdan yeni bir görev ekleyin"
                } else {
                    "Add a new task below"
                };
                p.draw_text_role(
                    empty_sub,
                    RectF::new(body.x, icon_cy + 31.0, body.w, 14.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
        } else if !paint_todo_variant_rows(p, tc, ctx, d, body, todo_variant, accent) {
            for (i, item) in d.todos.iter().take(max_rows).enumerate() {
                let row_r = todo_row_rect(body, i);
                let cx = row_r.x + 8.0;
                let cy = row_r.center_y();
                if item.done {
                    p.fill_circle(cx, cy, 6.5, accent);
                    p.draw_icon(IconKind::Check, cx, cy, 8.5, ctx.theme.accent_ink);
                } else {
                    p.stroke_circle(cx, cy, 6.5, ctx.theme.border_strong, 1.3, false);
                }
                let del_r = todo_delete_rect(row_r);
                let text_w = (del_r.x - (row_r.x + 22.0) - 4.0).max(20.0);
                p.draw_text_role(
                    &item.text,
                    RectF::new(row_r.x + 22.0, row_r.y, text_w, row_r.h),
                    TypeRole::Control,
                    if item.done {
                        ctx.theme.text_muted
                    } else {
                        ctx.theme.text_primary
                    },
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                // Subtle pill `×` delete button
                let del_bg = if ctx.theme.is_high_contrast {
                    ctx.theme.control_rest
                } else if is_light {
                    Color::rgba(15, 23, 42, 0.045)
                } else {
                    Color::WHITE.with_alpha(0.06)
                };
                p.fill_rounded_rect(del_r, del_r.h * 0.5, del_bg);
                p.draw_icon(
                    IconKind::Close,
                    del_r.center_x(),
                    del_r.center_y(),
                    9.0,
                    ctx.theme.text_secondary,
                );
            }
        }

        // Calm clean recessed pill input with subtle vector `+` icon
        let input_focused = ctx.focused_field == Some(DesktopTextField::NewTodoDraft);
        let pill_rad = input_r.h * 0.5;
        let pill_fill = if ctx.theme.is_high_contrast {
            ctx.theme.surface_recessed
        } else if input_focused {
            if is_light {
                Color::rgba(255, 255, 255, 0.86)
            } else {
                Color::WHITE.with_alpha(0.10)
            }
        } else if is_light {
            Color::rgba(15, 23, 42, 0.045)
        } else {
            Color::rgba(0, 0, 0, 0.24)
        };
        let pill_border = if input_focused {
            accent.with_alpha(0.88)
        } else if ctx.theme.is_high_contrast {
            ctx.theme.border_strong
        } else if is_light {
            Color::rgba(15, 23, 42, 0.08)
        } else {
            Color::WHITE.with_alpha(0.09)
        };
        p.fill_rounded_rect(input_r, pill_rad, pill_fill);
        p.stroke_rounded_rect(
            input_r,
            pill_rad,
            pill_border,
            if input_focused { 1.4 } else { 0.9 },
            false,
        );
        // Subtle crisp vector `+` icon inside the left end of the pill
        let plus_cx = input_r.x + 13.0;
        let plus_cy = input_r.center_y();
        let plus_col = if input_focused {
            accent
        } else {
            ctx.theme.text_muted
        };
        p.draw_line(
            plus_cx - 4.0,
            plus_cy,
            plus_cx + 4.0,
            plus_cy,
            plus_col,
            1.35,
            false,
        );
        p.draw_line(
            plus_cx,
            plus_cy - 4.0,
            plus_cx,
            plus_cy + 4.0,
            plus_col,
            1.35,
            false,
        );
        let input_text = if input_focused {
            format!("{}|", ctx.todo_draft)
        } else if !ctx.todo_draft.is_empty() {
            ctx.todo_draft.to_string()
        } else if ctx.locale_tr {
            "Yeni görev ekle...".into()
        } else {
            "Add new task...".into()
        };
        let text_col = if input_focused || !ctx.todo_draft.is_empty() {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_muted
        };
        p.draw_text_role(
            &input_text,
            RectF::new(
                input_r.x + 24.0,
                input_r.y,
                (input_r.w - 46.0).max(20.0),
                input_r.h,
            ),
            TypeRole::Control,
            text_col,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        if input_focused {
            p.draw_text_role(
                "↵",
                RectF::new(input_r.right() - 22.0, input_r.y, 18.0, input_r.h),
                TypeRole::Control,
                accent,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}
