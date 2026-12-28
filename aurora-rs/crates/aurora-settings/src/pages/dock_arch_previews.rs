//! Unmistakable bespoke Direct2D miniature renderers for Project Aurora's 21 Dock
//! architectures (part 1: dispatcher + architectures 1–11). Part 2 + Live Preview Stage
//! shell painting live in `dock_arch_previews_b.rs` to keep every module cleanly `<= 450` LOC.

use aurora_core::{Color, ColorMode};
use aurora_design::DockStyleSpec;
use aurora_render::RectF;

use crate::pages::dock_arch_previews_b::draw_mini_dock_arch_part2;
use crate::pages::rows::PageCtx;

/// Palette bundle shared across miniature Dock architecture sketches.
pub(crate) struct MiniDockColors {
    pub is_light: bool,
    pub fill: Color,
    pub dark_body: Color,
    pub matte_body: Color,
    pub stroke: Color,
    pub accent: Color,
    pub secondary: Color,
}

/// Renders an unmistakable miniature visual preview for each of the 21 Dock architectures
/// inside its `Tasarım Stili (21)` gallery card sketch box (`~180..240 x 40 DIP`).
pub(crate) fn draw_mini_dock_architecture_card(
    ctx: &PageCtx<'_, '_>,
    r: RectF,
    spec: &DockStyleSpec,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let c = MiniDockColors {
        is_light,
        fill: if is_light {
            ctx.theme.surface_elevated.with_alpha(0.96)
        } else {
            ctx.theme.surface1.with_alpha(0.95)
        },
        dark_body: Color::from_hex("#14171F").with_alpha(0.96),
        matte_body: if is_light {
            Color::from_hex("#2B2E36").with_alpha(0.94)
        } else {
            Color::from_hex("#1B1E26").with_alpha(0.96)
        },
        stroke: ctx.theme.border_strong,
        accent: ctx.theme.accent_primary,
        secondary: ctx.theme.text_secondary,
    };

    match spec.id {
        "tahoe-glass" => {
            let bar = RectF::new(r.x + 14.0, r.y + 11.0, r.w - 28.0, 18.0);
            ctx.painter.fill_rounded_rect(bar, 9.0, c.fill);
            ctx.painter
                .stroke_rounded_rect(bar, 9.0, c.stroke, 1.0, false);
            ctx.painter.draw_line(
                bar.x + 9.0,
                bar.y + 1.2,
                bar.right() - 9.0,
                bar.y + 1.2,
                Color::rgba(255, 255, 255, if is_light { 0.85 } else { 0.42 }),
                1.0,
                false,
            );
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
            ctx.painter.fill_rounded_rect(
                RectF::new(bar.center_x() - 10.0, bar.bottom() - 3.2, 8.0, 2.0),
                1.0,
                c.accent,
            );
        }
        "fluent-mica" => {
            let bar = RectF::new(r.x, r.bottom() - 17.0, r.w, 17.0);
            ctx.painter.fill_rect(bar, c.fill);
            ctx.painter
                .draw_line(bar.x, bar.y, bar.right(), bar.y, c.stroke, 1.1, false);
            ctx.painter.fill_rounded_rect(
                RectF::new(bar.x + 8.0, bar.center_y() - 3.5, 7.0, 7.0),
                1.5,
                c.accent,
            );
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
            ctx.painter.fill_rounded_rect(
                RectF::new(bar.right() - 22.0, bar.center_y() - 2.0, 14.0, 4.0),
                1.5,
                c.secondary.with_alpha(0.65),
            );
        }
        "linear-studio" => {
            let bar = RectF::new(r.x, r.bottom() - 11.0, r.w, 11.0);
            ctx.painter.fill_rect(bar, c.dark_body);
            ctx.painter.draw_line(
                bar.x,
                bar.y,
                bar.right(),
                bar.y,
                c.stroke.with_alpha(0.75),
                0.8,
                false,
            );
            for i in 0..5 {
                let cx = bar.center_x() - 24.0 + i as f32 * 12.0;
                let col = if i == 2 {
                    c.accent
                } else {
                    Color::from_hex("#94A3B8")
                };
                ctx.painter.fill_rounded_rect(
                    RectF::new(cx - 2.5, bar.y + 3.0, 5.0, 4.0),
                    1.0,
                    col,
                );
            }
            ctx.painter.fill_rect(
                RectF::new(bar.center_x() - 4.0, bar.bottom() - 2.0, 8.0, 1.8),
                c.accent,
            );
        }
        "arc-split" => {
            let gap = 8.0;
            let left = RectF::new(r.x + 12.0, r.y + 11.0, (r.w - 24.0 - gap) * 0.42, 18.0);
            let right = RectF::new(
                left.right() + gap,
                r.y + 11.0,
                (r.w - 24.0 - gap) * 0.58,
                18.0,
            );
            for p in [left, right] {
                ctx.painter.fill_rounded_rect(p, 7.0, c.fill);
                ctx.painter
                    .stroke_rounded_rect(p, 7.0, c.stroke, 1.0, false);
            }
            ctx.painter
                .fill_circle(left.center_x() - 7.0, left.center_y(), 2.4, c.accent);
            ctx.painter
                .fill_circle(left.center_x() + 6.0, left.center_y(), 2.2, c.secondary);
            draw_mini_icon_dots(ctx, right, 3, c.accent, c.secondary);
        }
        "braun-atelier" => {
            let braun_orange = Color::from_hex("#F97316");
            let bar = RectF::new(r.x + 14.0, r.y + 10.0, r.w - 28.0, 19.0);
            ctx.painter.fill_rounded_rect(bar, 3.0, c.matte_body);
            ctx.painter.stroke_rounded_rect(
                bar,
                3.0,
                Color::from_hex("#525866").with_alpha(0.8),
                1.0,
                false,
            );
            for row in 0..2 {
                for col in 0..3 {
                    ctx.painter.fill_circle(
                        bar.x + 7.0 + col as f32 * 3.5,
                        bar.y + 7.0 + row as f32 * 5.0,
                        0.9,
                        Color::from_hex("#94A3B8").with_alpha(0.55),
                    );
                }
            }
            for i in 0..4 {
                let cx = bar.center_x() - 12.0 + i as f32 * 11.0;
                ctx.painter.fill_rounded_rect(
                    RectF::new(cx - 3.0, bar.center_y() - 3.5, 6.0, 6.0),
                    1.2,
                    Color::from_hex("#CBD5E1").with_alpha(0.82),
                );
            }
            ctx.painter
                .fill_circle(bar.center_x() - 1.0, bar.bottom() - 3.0, 2.0, braun_orange);
            ctx.painter.fill_rect(
                RectF::new(bar.right() - 13.0, bar.center_y() - 2.0, 7.0, 4.0),
                braun_orange,
            );
        }
        "zen-ghost" => {
            let bar = RectF::new(r.x + 18.0, r.y + 11.0, r.w - 36.0, 18.0);
            ctx.painter
                .fill_rounded_rect(bar, 9.0, c.fill.with_alpha(0.18));
            ctx.painter
                .stroke_rounded_rect(bar, 9.0, c.stroke.with_alpha(0.45), 0.9, true);
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
        }
        "tri-island" => {
            let side_w = ((r.w - 24.0) * 0.23).clamp(24.0, 38.0);
            let gap = 6.0;
            let mid_w = (r.w - 24.0 - side_w * 2.0 - gap * 2.0).max(48.0);
            let p1 = RectF::new(r.x + 12.0, r.y + 11.0, side_w, 18.0);
            let p2 = RectF::new(p1.right() + gap, r.y + 11.0, mid_w, 18.0);
            let p3 = RectF::new(p2.right() + gap, r.y + 11.0, side_w, 18.0);
            for p in [p1, p2, p3] {
                ctx.painter.fill_rounded_rect(p, 9.0, c.fill);
                ctx.painter
                    .stroke_rounded_rect(p, 9.0, c.stroke, 0.95, false);
            }
            ctx.painter
                .fill_circle(p1.center_x(), p1.center_y(), 2.2, c.secondary);
            draw_mini_icon_dots(ctx, p2, 3, c.accent, c.secondary);
            ctx.painter.fill_rounded_rect(
                RectF::new(p3.center_x() - 6.0, p3.center_y() - 1.8, 12.0, 3.6),
                1.5,
                c.secondary,
            );
        }
        "shelf-pedestal" => {
            let shelf = RectF::new(r.x + 14.0, r.bottom() - 13.0, r.w - 28.0, 9.0);
            ctx.painter.fill_rounded_rect(shelf, 4.0, c.fill);
            ctx.painter
                .stroke_rounded_rect(shelf, 4.0, c.stroke, 1.0, false);
            ctx.painter.draw_line(
                shelf.x + 4.0,
                shelf.y + 1.0,
                shelf.right() - 4.0,
                shelf.y + 1.0,
                c.accent.with_alpha(0.65),
                1.1,
                false,
            );
            for i in 0..4 {
                let cx = shelf.center_x() - 21.0 + i as f32 * 14.0;
                let tile = RectF::new(cx - 4.5, shelf.y - 8.5, 9.0, 9.0);
                ctx.painter.fill_rounded_rect(
                    tile,
                    2.8,
                    if i == 1 {
                        c.accent
                    } else {
                        c.secondary.with_alpha(0.85)
                    },
                );
            }
        }
        "peninsula-tab" => {
            let tab = RectF::new(r.x + 24.0, r.bottom() - 20.0, r.w - 48.0, 20.0);
            ctx.painter.fill_rounded_rect(tab, 8.0, c.fill);
            ctx.painter
                .fill_rect(RectF::new(tab.x, tab.bottom() - 8.0, tab.w, 8.0), c.fill);
            ctx.painter
                .stroke_rounded_rect(tab, 8.0, c.stroke, 1.0, false);
            ctx.painter.draw_line(
                tab.x + 6.0,
                tab.y + 1.2,
                tab.right() - 6.0,
                tab.y + 1.2,
                c.accent,
                1.3,
                false,
            );
            draw_mini_icon_dots(ctx, tab, 4, c.accent, c.secondary);
        }
        "keycap-deck" => {
            let deck = RectF::new(r.x + 12.0, r.y + 9.0, r.w - 24.0, 22.0);
            ctx.painter.fill_rounded_rect(deck, 5.5, c.matte_body);
            ctx.painter
                .stroke_rounded_rect(deck, 5.5, c.stroke, 1.0, false);
            let n = 5;
            let kw = 13.0_f32;
            let kgap = 4.0_f32;
            let sx = deck.center_x() - (n as f32 * kw + (n - 1) as f32 * kgap) * 0.5;
            for i in 0..n {
                let kr = RectF::new(sx + i as f32 * (kw + kgap), deck.y + 4.0, kw, 14.0);
                ctx.painter
                    .fill_rounded_rect(kr, 3.0, Color::from_hex("#0B0E14"));
                let cap = RectF::new(kr.x + 1.0, kr.y + 1.0, kr.w - 2.0, kr.h - 3.0);
                ctx.painter.fill_rounded_rect(
                    cap,
                    2.4,
                    if i == 2 {
                        c.accent.with_alpha(0.92)
                    } else {
                        Color::from_hex("#334155")
                    },
                );
                ctx.painter.draw_line(
                    cap.x + 1.5,
                    cap.y + 1.0,
                    cap.right() - 1.5,
                    cap.y + 1.0,
                    Color::rgba(255, 255, 255, 0.35),
                    0.8,
                    false,
                );
            }
        }
        "command-rail" => {
            let rail = RectF::new(r.x + 10.0, r.y + 13.0, r.w - 20.0, 14.0);
            ctx.painter.fill_rounded_rect(rail, 3.0, c.fill);
            ctx.painter
                .stroke_rounded_rect(rail, 3.0, c.stroke, 0.9, false);
            ctx.painter
                .fill_rect(RectF::new(rail.x + 5.0, rail.y + 3.5, 4.0, 7.0), c.accent);
            ctx.painter.draw_line(
                rail.x + 13.0,
                rail.y + 3.0,
                rail.x + 13.0,
                rail.bottom() - 3.0,
                c.stroke,
                0.9,
                false,
            );
            for i in 0..4 {
                let cx = rail.x + 26.0 + i as f32 * 16.0;
                if cx + 6.0 < rail.right() - 12.0 {
                    ctx.painter.fill_rounded_rect(
                        RectF::new(cx, rail.center_y() - 2.0, 9.0, 4.0),
                        1.2,
                        if i == 1 { c.accent } else { c.secondary },
                    );
                }
            }
            ctx.painter.draw_line(
                rail.x,
                rail.bottom(),
                rail.right(),
                rail.bottom(),
                c.accent,
                1.6,
                false,
            );
        }
        other => draw_mini_dock_arch_part2(ctx, r, other, &c),
    }
}

pub(crate) fn draw_mini_icon_dots(
    ctx: &PageCtx<'_, '_>,
    bar: RectF,
    count: usize,
    accent: Color,
    secondary: Color,
) {
    let step = 12.0_f32;
    let start_x = bar.center_x() - (count.saturating_sub(1) as f32) * step * 0.5;
    for i in 0..count {
        let cx = start_x + i as f32 * step;
        ctx.painter.fill_circle(
            cx,
            bar.center_y(),
            2.4,
            if i == 1 { accent } else { secondary },
        );
    }
}
