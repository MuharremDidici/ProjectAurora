//! Part 2 of bespoke 21-architecture miniature card sketches (architectures 12–21) plus the
//! Live Preview Stage shell-body & running-app indicator renderer.

use aurora_core::Color;
use aurora_design::{DockStyleSpec, MaterialSpec};
use aurora_render::RectF;

use crate::pages::dock_arch_previews::{draw_mini_icon_dots, MiniDockColors};
use crate::pages::preview_stage::draw_preview_frosted_surface;
use crate::pages::rows::PageCtx;

pub(crate) fn draw_mini_dock_arch_part2(
    ctx: &PageCtx<'_, '_>,
    r: RectF,
    arch_id: &str,
    c: &MiniDockColors,
) {
    let leica_red = Color::from_hex("#E11D48");
    match arch_id {
        "magnetic-beads" => {
            let count = 5;
            let rad = 7.2_f32;
            let step = 20.0_f32;
            let start_cx = r.center_x() - (count - 1) as f32 * step * 0.5;
            for i in 0..count {
                let cx = start_cx + i as f32 * step;
                let cy = r.center_y();
                ctx.painter.fill_circle(cx, cy, rad, c.fill);
                ctx.painter.stroke_circle(
                    cx,
                    cy,
                    rad,
                    if i == 2 { c.accent } else { c.stroke },
                    1.1,
                    false,
                );
                ctx.painter
                    .fill_circle(cx, cy, 2.6, if i == 2 { c.accent } else { c.secondary });
            }
        }
        "origami-prism" => {
            let bar = RectF::new(r.x + 14.0, r.y + 10.0, r.w - 28.0, 20.0);
            let ch = 7.0;
            let pts = [
                (bar.x + ch, bar.y),
                (bar.right() - ch, bar.y),
                (bar.right(), bar.center_y()),
                (bar.right() - ch, bar.bottom()),
                (bar.x + ch, bar.bottom()),
                (bar.x, bar.center_y()),
            ];
            ctx.painter.draw_chamfered_shell(
                &pts,
                c.fill,
                c.fill,
                c.accent,
                c.accent.with_alpha(0.28),
                1.3,
            );
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
        }
        "vinyl-deck" => {
            let bar = RectF::new(r.x + 12.0, r.y + 10.0, r.w - 24.0, 20.0);
            ctx.painter.fill_rounded_rect(bar, 10.0, c.dark_body);
            ctx.painter.stroke_rounded_rect(
                bar,
                10.0,
                Color::from_hex("#94A3B8").with_alpha(0.75),
                1.1,
                false,
            );
            ctx.painter.stroke_circle(
                bar.x + 11.0,
                bar.center_y(),
                6.0,
                Color::from_hex("#CBD5E1").with_alpha(0.55),
                0.9,
                false,
            );
            ctx.painter
                .fill_circle(bar.x + 11.0, bar.center_y(), 2.2, c.accent);
            draw_mini_icon_dots(ctx, bar, 3, c.accent, Color::from_hex("#CBD5E1"));
            ctx.painter.stroke_circle(
                bar.right() - 10.0,
                bar.center_y(),
                4.5,
                Color::from_hex("#E2E8F0").with_alpha(0.7),
                1.0,
                false,
            );
        }
        "horizon-ribbon" => {
            let bar = RectF::new(r.x, r.bottom() - 15.0, r.w, 15.0);
            ctx.painter.fill_rect(bar, c.fill.with_alpha(0.88));
            ctx.painter.fill_radial_glow(
                bar.center_x(),
                bar.y,
                bar.w * 0.45,
                6.0,
                c.accent.with_alpha(0.45),
            );
            ctx.painter
                .draw_line(bar.x, bar.y, bar.right(), bar.y, c.accent, 1.5, false);
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
        }
        "aurora-halo" => {
            let bar = RectF::new(r.x + 16.0, r.y + 13.0, r.w - 32.0, 17.0);
            ctx.painter.fill_radial_glow(
                bar.center_x(),
                bar.y + 1.0,
                bar.w * 0.44,
                12.0,
                c.accent.with_alpha(0.42),
            );
            ctx.painter.fill_rounded_rect(bar, 8.5, c.fill);
            ctx.painter
                .stroke_rounded_rect(bar, 8.5, c.accent.with_alpha(0.85), 1.3, false);
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
        }
        "bento-bricks" => {
            let brick_w = ((r.w - 36.0) / 4.0).clamp(18.0, 32.0);
            let gap = 5.0;
            let sx = r.center_x() - (brick_w * 4.0 + gap * 3.0) * 0.5;
            for i in 0..4 {
                let br = RectF::new(sx + i as f32 * (brick_w + gap), r.y + 10.0, brick_w, 20.0);
                let bfill = if i == 1 {
                    c.accent.with_alpha(0.22)
                } else {
                    c.fill
                };
                ctx.painter.fill_rounded_rect(br, 4.5, bfill);
                ctx.painter.stroke_rounded_rect(
                    br,
                    4.5,
                    if i == 1 { c.accent } else { c.stroke },
                    1.0,
                    false,
                );
                ctx.painter.fill_rounded_rect(
                    RectF::new(br.center_x() - 4.0, br.center_y() - 2.0, 8.0, 4.0),
                    1.5,
                    if i == 1 { c.accent } else { c.secondary },
                );
            }
        }
        "leica-dial" => {
            let bar = RectF::new(r.x + 12.0, r.y + 11.0, r.w - 24.0, 19.0);
            ctx.painter.fill_rounded_rect(bar, 3.0, c.matte_body);
            ctx.painter.stroke_rounded_rect(
                bar,
                3.0,
                Color::from_hex("#64748B").with_alpha(0.85),
                1.0,
                false,
            );
            ctx.painter
                .fill_circle(bar.x + 10.0, bar.center_y(), 3.6, leica_red);
            let mut tx = bar.x + 22.0;
            let mut idx = 0usize;
            while tx <= bar.right() - 10.0 {
                let th = if idx.is_multiple_of(3) { 4.2 } else { 2.4 };
                ctx.painter.draw_line(
                    tx,
                    bar.y + 1.5,
                    tx,
                    bar.y + 1.5 + th,
                    Color::from_hex("#E2E8F0").with_alpha(0.75),
                    0.9,
                    false,
                );
                tx += 6.5;
                idx += 1;
            }
            draw_mini_icon_dots(
                ctx,
                RectF::new(bar.x + 14.0, bar.y + 4.0, bar.w - 18.0, bar.h - 4.0),
                3,
                leica_red,
                Color::from_hex("#CBD5E1"),
            );
        }
        "kinetic-wave" => {
            let base = RectF::new(r.x + 14.0, r.y + 15.0, r.w - 28.0, 14.0);
            ctx.painter.fill_rounded_rect(base, 7.0, c.fill);
            ctx.painter
                .stroke_rounded_rect(base, 7.0, c.stroke, 0.9, false);
            for (i, lift) in [0.0_f32, 3.0, 6.0, 3.0, 0.0].iter().enumerate() {
                let cx = base.center_x() - 28.0 + i as f32 * 14.0;
                ctx.painter.fill_circle(
                    cx,
                    base.center_y() - *lift,
                    if i == 2 { 3.8 } else { 2.6 },
                    if i == 2 { c.accent } else { c.secondary },
                );
            }
        }
        "floating-cards" => {
            let cw = 18.0_f32;
            let gap = 7.0_f32;
            let sx = r.center_x() - (cw * 4.0 + gap * 3.0) * 0.5;
            for i in 0..4 {
                let cr = RectF::new(sx + i as f32 * (cw + gap), r.y + 7.0, cw, 20.0);
                ctx.painter.fill_rounded_rect(
                    RectF::new(cr.x + 2.0, cr.bottom() + 2.5, cr.w - 4.0, 2.5),
                    1.2,
                    Color::rgba(0, 0, 0, if c.is_light { 0.16 } else { 0.45 }),
                );
                ctx.painter.fill_rounded_rect(cr, 5.0, c.fill);
                ctx.painter.stroke_rounded_rect(
                    cr,
                    5.0,
                    if i == 1 { c.accent } else { c.stroke },
                    1.0,
                    false,
                );
                ctx.painter.fill_circle(
                    cr.center_x(),
                    cr.center_y(),
                    2.6,
                    if i == 1 { c.accent } else { c.secondary },
                );
            }
        }
        "neon-monorail" => {
            let bar = RectF::new(r.x + 10.0, r.y + 12.0, r.w - 20.0, 16.0);
            ctx.painter.fill_rounded_rect(bar, 4.0, c.dark_body);
            ctx.painter.fill_radial_glow(
                bar.center_x(),
                bar.center_y(),
                bar.w * 0.44,
                9.0,
                c.accent.with_alpha(0.22),
            );
            ctx.painter.draw_line(
                bar.x + 2.0,
                bar.y,
                bar.right() - 2.0,
                bar.y,
                c.accent.with_alpha(0.76),
                1.2,
                false,
            );
            ctx.painter.draw_line(
                bar.x + 2.0,
                bar.bottom(),
                bar.right() - 2.0,
                bar.bottom(),
                c.accent.with_alpha(0.76),
                1.2,
                false,
            );
            draw_mini_icon_dots(ctx, bar, 4, c.accent, Color::from_hex("#E2E8F0"));
        }
        _ => {
            let bar = RectF::new(r.x + 14.0, r.y + 11.0, r.w - 28.0, 18.0);
            ctx.painter.fill_rounded_rect(bar, 8.0, c.fill);
            ctx.painter
                .stroke_rounded_rect(bar, 8.0, c.stroke, 1.0, false);
            draw_mini_icon_dots(ctx, bar, 4, c.accent, c.secondary);
        }
    }
}

/// Paints the full Live Preview Stage Dock shell body combining BOTH the chosen
/// `dock_bar_layout` (`"Split3Zone"` | `"Unified"` | `"FullWidth"`) AND the active
/// architecture's distinctive hardware/optical details.
pub(crate) fn paint_preview_dock_body(
    ctx: &PageCtx<'_, '_>,
    dock_r: RectF,
    outer_r: f32,
    spec: &DockStyleSpec,
    mat: &MaterialSpec,
    bar_layout: &str,
) {
    let accent = ctx.theme.accent_primary;
    let split_islands = bar_layout == "Split3Zone"
        || matches!(spec.id, "tri-island" | "bento-bricks" | "floating-cards");

    if bar_layout == "FullWidth" {
        draw_preview_frosted_surface(ctx, dock_r, 0.0, mat);
    } else if split_islands {
        let left_w = 100.0_f32;
        let right_w = 190.0_f32;
        let mid_w = (dock_r.w - left_w - right_w - 20.0).max(160.0);
        let r1 = RectF::new(dock_r.x, dock_r.y, left_w, dock_r.h);
        let r2 = RectF::new(r1.right() + 10.0, dock_r.y, mid_w, dock_r.h);
        let r3 = RectF::new(r2.right() + 10.0, dock_r.y, right_w, dock_r.h);
        let rad = if spec.id == "bento-bricks" {
            8.0
        } else {
            outer_r
        };
        for seg in [r1, r2, r3] {
            draw_preview_frosted_surface(ctx, seg, rad, mat);
            if spec.id == "bento-bricks" {
                ctx.painter.stroke_rounded_rect(
                    seg,
                    rad,
                    ctx.theme.border_strong,
                    mat.border_width_dip.max(1.0),
                    false,
                );
            }
        }
    } else if spec.id == "arc-split" {
        let left_w = dock_r.w * 0.24;
        let r1 = RectF::new(dock_r.x, dock_r.y, left_w, dock_r.h);
        let r2 = RectF::new(
            r1.right() + 10.0,
            dock_r.y,
            dock_r.w - left_w - 10.0,
            dock_r.h,
        );
        draw_preview_frosted_surface(ctx, r1, outer_r, mat);
        draw_preview_frosted_surface(ctx, r2, outer_r, mat);
    } else if spec.id == "origami-prism" {
        let ch = 9.0;
        let pts = [
            (dock_r.x + ch, dock_r.y),
            (dock_r.right() - ch, dock_r.y),
            (dock_r.right(), dock_r.y + ch),
            (dock_r.right(), dock_r.bottom() - ch),
            (dock_r.right() - ch, dock_r.bottom()),
            (dock_r.x + ch, dock_r.bottom()),
            (dock_r.x, dock_r.bottom() - ch),
            (dock_r.x, dock_r.y + ch),
        ];
        ctx.painter.draw_chamfered_shell(
            &pts,
            mat.tint_color,
            ctx.theme.surface2.with_alpha(mat.tint_opacity),
            accent,
            accent.with_alpha(0.25),
            mat.border_width_dip.max(1.3),
        );
    } else if spec.id == "shelf-pedestal" {
        let shelf = RectF::new(dock_r.x, dock_r.y + 14.0, dock_r.w, dock_r.h - 14.0);
        draw_preview_frosted_surface(ctx, shelf, outer_r, mat);
    } else if spec.id == "zen-ghost" {
        ctx.painter.fill_rounded_rect(
            dock_r,
            outer_r,
            mat.tint_color
                .with_alpha((mat.tint_opacity * 0.28).clamp(0.08, 0.36)),
        );
        ctx.painter.stroke_rounded_rect(
            dock_r,
            outer_r,
            ctx.theme.border_subtle.with_alpha(0.55),
            mat.border_width_dip.max(1.0),
            true,
        );
    } else if spec.id == "magnetic-beads" {
        ctx.painter.fill_rounded_rect(
            dock_r,
            outer_r,
            mat.tint_color
                .with_alpha((mat.tint_opacity * 0.32).clamp(0.10, 0.42)),
        );
    } else {
        let rad = if matches!(spec.id, "fluent-mica" | "linear-studio" | "horizon-ribbon") {
            0.0
        } else {
            outer_r
        };
        draw_preview_frosted_surface(ctx, dock_r, rad, mat);
    }

    match spec.id {
        "neon-monorail" => {
            ctx.painter.draw_line(
                dock_r.x + 6.0,
                dock_r.y,
                dock_r.right() - 6.0,
                dock_r.y,
                accent,
                1.8,
                false,
            );
            ctx.painter.draw_line(
                dock_r.x + 6.0,
                dock_r.bottom(),
                dock_r.right() - 6.0,
                dock_r.bottom(),
                accent,
                1.8,
                false,
            );
        }
        "leica-dial" => {
            ctx.painter.fill_circle(
                dock_r.x + 8.0,
                dock_r.y + 8.0,
                3.8,
                Color::from_hex("#E11D48"),
            );
            let left_gap_start = dock_r.x + 98.0;
            let left_gap_end = dock_r.x + 112.0;
            let right_gap_start = dock_r.right() - 202.0;
            let right_gap_end = dock_r.right() - 188.0;
            let mut tx = dock_r.x + 22.0;
            let mut n = 0usize;
            while tx < dock_r.right() - 18.0 {
                let in_gap = split_islands
                    && ((tx >= left_gap_start && tx <= left_gap_end)
                        || (tx >= right_gap_start && tx <= right_gap_end));
                if !in_gap {
                    let len = if n.is_multiple_of(4) { 5.0 } else { 2.8 };
                    ctx.painter.draw_line(
                        tx,
                        dock_r.y + 1.0,
                        tx,
                        dock_r.y + 1.0 + len,
                        ctx.theme.text_secondary.with_alpha(0.55),
                        0.9,
                        false,
                    );
                }
                tx += 12.0;
                n += 1;
            }
        }
        "braun-atelier" => {
            ctx.painter.draw_dot_matrix(
                RectF::new(dock_r.x + 14.0, dock_r.y + 6.0, 26.0, 10.0),
                4.0,
                ctx.theme.text_muted.with_alpha(0.45),
            );
            ctx.painter.fill_circle(
                dock_r.x + 8.0,
                dock_r.y + 8.0,
                2.8,
                Color::from_hex("#F97316"),
            );
        }
        "linear-studio" => {
            ctx.painter.draw_line(
                dock_r.x + 4.0,
                dock_r.y + 1.0,
                dock_r.right() - 4.0,
                dock_r.y + 1.0,
                accent.with_alpha(0.75),
                1.2,
                false,
            );
        }
        "vinyl-deck" => {
            ctx.painter.stroke_circle(
                dock_r.x + 26.0,
                dock_r.center_y(),
                15.0,
                ctx.theme.text_secondary.with_alpha(0.35),
                0.9,
                false,
            );
        }
        "aurora-halo" | "horizon-ribbon" => {
            ctx.painter.fill_radial_glow(
                dock_r.center_x(),
                dock_r.y,
                dock_r.w * 0.42,
                12.0,
                accent.with_alpha(0.32),
            );
        }
        "command-rail" => {
            ctx.painter.draw_line(
                dock_r.x,
                dock_r.bottom(),
                dock_r.right(),
                dock_r.bottom(),
                accent,
                1.6,
                false,
            );
        }
        _ => {}
    }
}
