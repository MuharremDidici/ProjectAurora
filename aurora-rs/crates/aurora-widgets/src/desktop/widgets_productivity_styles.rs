//! Additional museum-grade Desktop Productivity styles:
//! - `notes`: `paper` (*Defter Kağıdı*), `sticky-amber` (*Yapışkan Not*),
//!   `terminal-mono` (*Geliştirici Notu*).
//! - `todo`: `kanban-chips` (*Öncelik Rozetli*), `minimal-check` (*Sade Liste*).

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_hit::{todo_delete_rect, todo_max_visible_rows, todo_row_rect};
use crate::desktop::canvas_text::DesktopTextField;
use crate::traits::DesktopRenderContext;

/// Paints variant-specific styled Notes body (preserving live UTF-8 typing & `|` caret!).
// Direct2D painter helper passing text focus & style state explicitly without intermediate structs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_notes_variant_body(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    body: RectF,
    variant: &str,
    raw_text: &str,
    focused: bool,
    accent: Color,
) -> bool {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let display_text = if focused {
        format!("{raw_text}|")
    } else if raw_text.trim().is_empty() {
        if ctx.locale_tr {
            "Not yazmak için tıklayın...".into()
        } else {
            "Click to write a quick note...".into()
        }
    } else {
        raw_text.to_string()
    };
    let is_placeholder = !focused && raw_text.trim().is_empty();

    match variant {
        "paper" => {
            let bg = if is_light {
                Color::from_hex("#FAF6EC")
            } else {
                Color::from_hex("#1F1D18")
            };
            let rule_col = if is_light {
                Color::rgba(148, 163, 184, 0.34)
            } else {
                Color::rgba(255, 255, 255, 0.10)
            };
            let ink = if is_light {
                Color::from_hex("#1E293B")
            } else {
                Color::from_hex("#F5EFE2")
            };
            p.fill_rounded_rect(body, 8.0, bg);
            p.stroke_rounded_rect(
                body,
                8.0,
                if focused { accent } else { rule_col },
                if focused { 1.6 } else { 1.0 },
                false,
            );
            // Left red notebook margin line + horizontal ruled lines
            p.draw_line(
                body.x + 18.0,
                body.y + 4.0,
                body.x + 18.0,
                body.bottom() - 4.0,
                Color::from_hex("#F43F5E").with_alpha(0.42),
                1.0,
                false,
            );
            let mut ry = body.y + 22.0;
            while ry < body.bottom() - 6.0 {
                p.draw_line(
                    body.x + 6.0,
                    ry,
                    body.right() - 6.0,
                    ry,
                    rule_col,
                    0.8,
                    false,
                );
                ry += 20.0;
            }
            p.draw_text_role(
                &display_text,
                RectF::new(
                    body.x + 24.0,
                    body.y + 5.0,
                    (body.w - 30.0).max(20.0),
                    (body.h - 10.0).max(16.0),
                ),
                TypeRole::Body,
                if is_placeholder {
                    ctx.theme.text_muted
                } else {
                    ink
                },
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
            true
        }
        "sticky-amber" => {
            let top = if is_light {
                Color::from_hex("#FEF3C7")
            } else {
                Color::from_hex("#3B2B0A")
            };
            let bot = if is_light {
                Color::from_hex("#FDE68A")
            } else {
                Color::from_hex("#291E07")
            };
            let border = Color::from_hex("#F59E0B").with_alpha(if focused { 0.95 } else { 0.55 });
            let ink = if is_light {
                Color::from_hex("#451A03")
            } else {
                Color::from_hex("#FEF3C7")
            };
            p.fill_linear_gradient_rounded(body, 9.0, top, bot, true);
            p.stroke_rounded_rect(body, 9.0, border, if focused { 1.8 } else { 1.0 }, false);
            // Top warm tape highlight bar + folded corner accent triangle cue
            p.fill_rounded_rect(
                RectF::new(body.center_x() - 28.0, body.y + 3.0, 56.0, 5.0),
                2.5,
                Color::from_hex("#F59E0B").with_alpha(0.38),
            );
            p.fill_rounded_rect(
                RectF::new(body.right() - 14.0, body.bottom() - 14.0, 12.0, 12.0),
                3.0,
                Color::from_hex("#D97706").with_alpha(0.28),
            );
            p.draw_text_role(
                &display_text,
                body.inset(10.0, 12.0),
                TypeRole::Body,
                if is_placeholder {
                    ink.with_alpha(0.55)
                } else {
                    ink
                },
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
            true
        }
        "terminal-mono" => {
            p.fill_rounded_rect(body, 8.0, Color::from_hex("#0D1117"));
            p.stroke_rounded_rect(
                body,
                8.0,
                if focused {
                    Color::from_hex("#38BDF8")
                } else {
                    Color::rgba(148, 163, 184, 0.24)
                },
                if focused { 1.6 } else { 1.0 },
                false,
            );
            // Tiny IDE header bar with 3 dots + `notes.md`
            let hdr = RectF::new(body.x, body.y, body.w, 18.0);
            p.fill_rounded_rect(hdr, 8.0, Color::from_hex("#161B22"));
            for (i, hex) in ["#EF4444", "#F59E0B", "#22C55E"].iter().enumerate() {
                p.fill_circle(
                    body.x + 10.0 + i as f32 * 9.0,
                    body.y + 9.0,
                    2.5,
                    Color::from_hex(hex),
                );
            }
            p.draw_text_role(
                "notes.md",
                RectF::new(body.x + 40.0, body.y + 1.0, body.w - 48.0, 16.0),
                TypeRole::MicroBadge,
                Color::from_hex("#94A3B8"),
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            // Line gutter numbers `01..04`
            for ln in 1..=4usize {
                let ly = body.y + 21.0 + (ln - 1) as f32 * 18.0;
                if ly + 14.0 > body.bottom() {
                    break;
                }
                p.draw_text_role(
                    &format!("{ln:02}"),
                    RectF::new(body.x + 4.0, ly, 18.0, 15.0),
                    TypeRole::MicroBadge,
                    Color::from_hex("#475569"),
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            p.draw_text_role(
                &display_text,
                RectF::new(
                    body.x + 28.0,
                    body.y + 21.0,
                    (body.w - 34.0).max(20.0),
                    (body.h - 24.0).max(16.0),
                ),
                TypeRole::ControlNumeric,
                if is_placeholder {
                    Color::from_hex("#64748B")
                } else {
                    Color::from_hex("#E2E8F0")
                },
                TextAlign::Left,
                false,
                true,
                ctx.dpi_scale,
                tc,
            );
            true
        }
        _ => false,
    }
}

/// Paints `kanban-chips` or `minimal-check` rows for Todo while keeping exact `todo_row_rect`
/// and `todo_delete_rect` click hitboxes aligned 1:1.
pub(crate) fn paint_todo_variant_rows(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
) -> bool {
    if variant != "kanban-chips" && variant != "minimal-check" {
        return false;
    }
    let max_rows = todo_max_visible_rows(body);
    let prio_cols = [
        (
            Color::from_hex("#FB7185"),
            if ctx.locale_tr { "P1" } else { "HI" },
        ),
        (
            Color::from_hex("#F59E0B"),
            if ctx.locale_tr { "P2" } else { "MD" },
        ),
        (
            Color::from_hex("#38BDF8"),
            if ctx.locale_tr { "P3" } else { "LO" },
        ),
    ];

    for (i, item) in d.todos.iter().take(max_rows).enumerate() {
        let row_r = todo_row_rect(body, i);
        let del_r = todo_delete_rect(row_r);

        if variant == "kanban-chips" {
            let (pcol, plbl) = prio_cols[i % prio_cols.len()];
            p.fill_rounded_rect(row_r, 7.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(row_r, 7.0, ctx.theme.border_subtle, 0.85, false);
            p.fill_rounded_rect(
                RectF::new(row_r.x + 2.0, row_r.y + 4.0, 2.8, row_r.h - 8.0),
                1.4,
                pcol,
            );
            let badge = RectF::new(row_r.x + 8.0, row_r.y + 4.0, 24.0, 16.0);
            p.fill_rounded_rect(badge, 5.0, pcol.with_alpha(0.20));
            p.draw_text_role(
                plbl,
                badge,
                TypeRole::MicroBadge,
                pcol,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let tw = (del_r.x - (badge.right() + 6.0) - 4.0).max(20.0);
            p.draw_text_role(
                &item.text,
                RectF::new(badge.right() + 6.0, row_r.y, tw, row_r.h),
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
        } else {
            // `minimal-check`: hairline dividers + crisp square check box
            if i > 0 {
                p.draw_hairline_divider(
                    body.x,
                    row_r.y - 1.0,
                    body.right(),
                    row_r.y - 1.0,
                    ctx.theme,
                    ctx.dpi_scale,
                );
            }
            let box_r = RectF::new(row_r.x + 2.0, row_r.center_y() - 6.0, 12.0, 12.0);
            if item.done {
                p.fill_rounded_rect(box_r, 3.0, accent);
                p.draw_icon(
                    IconKind::Check,
                    box_r.center_x(),
                    box_r.center_y(),
                    8.0,
                    ctx.theme.accent_ink,
                );
            } else {
                p.stroke_rounded_rect(box_r, 3.0, ctx.theme.border_strong, 1.2, false);
            }
            let tw = (del_r.x - (box_r.right() + 8.0) - 4.0).max(20.0);
            p.draw_text_role(
                &item.text,
                RectF::new(box_r.right() + 8.0, row_r.y, tw, row_r.h),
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
        }

        p.fill_rounded_rect(del_r, 6.0, ctx.theme.control_rest);
        p.draw_icon(
            IconKind::Close,
            del_r.center_x(),
            del_r.center_y(),
            9.5,
            ctx.theme.text_secondary,
        );
    }
    let _ = DesktopTextField::NotesBody;
    true
}
