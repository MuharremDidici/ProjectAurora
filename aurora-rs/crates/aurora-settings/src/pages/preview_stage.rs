//! Live interactive miniature **Dock + Dynamic Island Preview Canvas** rendered directly with
//! `aurora-render::Painter` + `ThemeSnapshot` + `DockStyleSpec` + `IslandStyleSpec` + `IconAtlas`.
//!
//! Spawns **zero** extra telemetry workers — reads purely from cached `PreviewFixture` state!

use aurora_core::{Color, ColorMode};
use aurora_design::{
    scene_for_theme, DockSilhouetteKind, DockStyleSpec, IconBakeContext, InteractionState,
    IslandSilhouetteShape, IslandStyleSpec, MaterialSpec, SurfaceRadii, TypeRole,
};
use aurora_render::{draw_aurora_scene, IconKind, RectF, TextAlign};

use crate::pages::dock_arch_previews_b::paint_preview_dock_body;
use crate::pages::preview_icons::{
    draw_preview_indicator, draw_stage_overlay_badges, ensure_preview_icons,
};
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_elevated_card, StudioRadii};

const STAGE_BEZEL_DIP: f32 = 0.0;
const STAGE_INNER_RADIUS_DIP: f32 = StudioRadii::STAGE_OUTER;

/// Paints an optical preview surface inside the Live Preview Stage.
///
/// When `mat.kind.uses_host_backdrop()` and `mat.blur_sigma > 0.5`, paints a soft frosted
/// backdrop halo inside `(r, rad)` proportional to `blur_sigma / 32.0` BEFORE `draw_crystal_surface`
/// so dragging `Cam Bulanıklığı` visibly frosts the Dock and Dynamic Island on the stage.
pub(crate) fn draw_preview_frosted_surface(
    ctx: &PageCtx<'_, '_>,
    r: RectF,
    rad: f32,
    mat: &MaterialSpec,
) {
    if mat.kind.uses_host_backdrop() && mat.blur_sigma > 0.5 && !ctx.theme.is_high_contrast {
        let blur_t = (mat.blur_sigma / 32.0).clamp(0.0, 1.0);
        let is_light = ctx.theme.color_mode == ColorMode::Light;
        let clipped = ctx.painter.push_rounded_clip(r, rad);
        let mist = if is_light {
            Color::WHITE.with_alpha(0.08 + blur_t * 0.26)
        } else {
            ctx.theme
                .surface2
                .lerp(Color::WHITE, 0.22)
                .with_alpha(0.06 + blur_t * 0.22)
        };
        ctx.painter.fill_rounded_rect(r, rad, mist);
        ctx.painter.fill_radial_glow(
            r.x + r.w * 0.30,
            r.center_y(),
            r.w * 0.38,
            r.h * 0.95,
            ctx.theme.accent_primary.with_alpha(0.04 + blur_t * 0.14),
        );
        ctx.painter.fill_radial_glow(
            r.x + r.w * 0.74,
            r.center_y(),
            r.w * 0.34,
            r.h * 0.85,
            ctx.theme.accent_secondary.with_alpha(0.03 + blur_t * 0.11),
        );
        if blur_t >= 0.40 {
            let grain_a = ((blur_t - 0.32) * 0.11).clamp(0.0, 0.08);
            let grain_col = if is_light {
                Color::rgba(15, 23, 42, grain_a)
            } else {
                Color::rgba(255, 255, 255, grain_a)
            };
            ctx.painter
                .draw_dot_matrix(r.inset(3.0, 3.0), 4.5, grain_col);
        }
        if clipped {
            ctx.painter.pop_rounded_clip();
        }
    }
    ctx.painter
        .draw_crystal_surface(r, rad, ctx.theme, mat, true);
}

/// Renders the framed Hero Live Preview Stage showcasing the active Theme, Optical Material,
/// Shell Architecture (all 21 styles), Bar Layout, Indicator & Hover styles, Dynamic Island
/// Silhouette (all 8 styles), App Icon Look, Mini Widget Card, and Material 3 WCAG status pill.
pub fn render_live_preview_stage(ctx: &mut PageCtx<'_, '_>, y: f32, height: f32) -> f32 {
    let pal = ctx.palette();
    let outer = RectF::new(ctx.content_x(), y, ctx.content_w(), height);
    draw_elevated_card(ctx.painter, outer, StudioRadii::STAGE_OUTER, &pal, true);

    let stage = outer.inset(STAGE_BEZEL_DIP, STAGE_BEZEL_DIP);
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let dock_spec = DockStyleSpec::by_id(&ctx.state.prefs.shell_architecture);
    let island_spec = IslandStyleSpec::by_id(&ctx.state.prefs.island_style);
    let mut preview_mat = if ctx.theme.material.kind == ctx.state.active_material {
        ctx.theme.material
    } else {
        MaterialSpec::resolve(
            ctx.state.active_material,
            ctx.theme.color_mode,
            ctx.theme.surface1,
            ctx.theme.border_strong,
            ctx.theme.is_high_contrast,
            ctx.state.windows_palette.transparency_enabled,
        )
    };
    preview_mat = preview_mat.with_user_blur(ctx.state.blur_sigma);
    if ctx.state.user_overrides.colors.surface_opacity.is_some()
        || ctx.state.prefs.theme_contrast_boost <= 0.01
    {
        preview_mat = preview_mat.with_user_opacity(ctx.state.surface_opacity);
    }

    let clipped = ctx.painter.push_rounded_clip(stage, STAGE_INNER_RADIUS_DIP);
    let scene = scene_for_theme(&ctx.state.active_theme_id);
    draw_aurora_scene(
        ctx.painter,
        stage,
        scene,
        ctx.theme.accent_primary,
        is_light,
    );
    // Refined atmospheric scrims protect editorial copy and Dock while letting artwork shine.
    if !pal.is_high_contrast {
        if is_light {
            let left_r = RectF::new(stage.x, stage.y, stage.w * 0.44, stage.h);
            ctx.painter.fill_linear_gradient_rounded(
                left_r,
                0.0,
                Color::rgba(255, 255, 255, 0.56),
                Color::rgba(255, 255, 255, 0.0),
                false,
            );
            let bot_r = RectF::new(stage.x, stage.y + stage.h * 0.58, stage.w, stage.h * 0.42);
            ctx.painter.fill_linear_gradient_rounded(
                bot_r,
                0.0,
                Color::rgba(248, 250, 252, 0.0),
                Color::rgba(248, 250, 252, 0.44),
                true,
            );
            if stage.h >= 140.0 {
                ctx.painter.fill_radial_glow(
                    stage.right() - 108.0,
                    stage.y + stage.h * 0.42,
                    168.0,
                    76.0,
                    Color::rgba(255, 255, 255, 0.50),
                );
            }
        } else {
            let left_r = RectF::new(stage.x, stage.y, stage.w * 0.46, stage.h);
            ctx.painter.fill_linear_gradient_rounded(
                left_r,
                0.0,
                Color::rgba(7, 10, 18, 0.58),
                Color::rgba(7, 10, 18, 0.0),
                false,
            );
            let bot_r = RectF::new(stage.x, stage.y + stage.h * 0.50, stage.w, stage.h * 0.50);
            ctx.painter.fill_linear_gradient_rounded(
                bot_r,
                0.0,
                Color::rgba(7, 10, 18, 0.0),
                Color::rgba(7, 10, 18, 0.62),
                true,
            );
            if stage.h >= 140.0 {
                ctx.painter.fill_radial_glow(
                    stage.right() - 108.0,
                    stage.y + stage.h * 0.42,
                    168.0,
                    76.0,
                    Color::rgba(7, 10, 18, 0.34),
                );
            }
        }
    }

    draw_stage_overlay_badges(ctx, stage, island_spec);
    draw_mini_dynamic_island(ctx, stage, island_spec, &preview_mat);
    draw_mini_dock(ctx, stage, dock_spec, &preview_mat);

    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    if !pal.is_high_contrast {
        ctx.painter.draw_line(
            outer.x + STAGE_INNER_RADIUS_DIP * 0.65,
            outer.y + 0.75,
            outer.right() - STAGE_INNER_RADIUS_DIP * 0.65,
            outer.y + 0.75,
            pal.card_top_highlight,
            1.0,
            false,
        );
    }
    ctx.painter.stroke_rounded_rect(
        outer,
        StudioRadii::STAGE_OUTER,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    outer.bottom() + 12.0
}

fn draw_mini_dynamic_island(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    spec: &IslandStyleSpec,
    mat: &MaterialSpec,
) {
    let pal = ctx.palette();
    if spec.shape == IslandSilhouetteShape::EdgeHairline {
        // Render a sleek 3.5 DIP centered top-edge luminous hairline instead of a blank pill.
        let hw = 124.0_f32.min(stage.w * 0.28);
        let hh = 3.5_f32;
        let hr = RectF::new(stage.center_x() - hw * 0.5, stage.y + 7.0, hw, hh);
        if !pal.is_high_contrast {
            let glow_col = if pal.is_light {
                pal.primary.with_alpha(0.20)
            } else {
                Color::WHITE.with_alpha(0.22)
            };
            ctx.painter
                .fill_radial_glow(hr.center_x(), hr.center_y(), hw * 0.62, 6.0, glow_col);
        }
        let body_col = if pal.is_high_contrast {
            pal.text_primary
        } else if pal.is_light {
            Color::rgba(15, 23, 42, 0.28).lerp(pal.primary, 0.34)
        } else {
            Color::WHITE.with_alpha(0.68)
        };
        ctx.painter.fill_rounded_rect(hr, hh * 0.5, body_col);
        if !pal.is_high_contrast {
            let glint_w = (hw * 0.30).max(24.0);
            let glint_r = RectF::new(
                hr.center_x() - glint_w * 0.5,
                hr.y + 0.75,
                glint_w,
                (hh - 1.5).max(1.5),
            );
            let glint_col = if pal.is_light {
                pal.primary.with_alpha(0.72)
            } else {
                Color::WHITE.with_alpha(0.92)
            };
            ctx.painter
                .fill_rounded_rect(glint_r, glint_r.h * 0.5, glint_col);
        }
        return;
    }

    let isl_y = match spec.shape {
        IslandSilhouetteShape::TopNotch | IslandSilhouetteShape::SlimBar => stage.y + 3.0,
        _ => stage.y + 9.0,
    };
    let (isl_w, isl_h) = match spec.shape {
        IslandSilhouetteShape::SlimBar => (296.0_f32.min(stage.w * 0.40), 22.0),
        IslandSilhouetteShape::SplitPills => (282.0_f32.min(stage.w * 0.39), 24.0),
        IslandSilhouetteShape::StudioBar => (248.0_f32.min(stage.w * 0.34), 22.0),
        _ => (248.0_f32.min(stage.w * 0.34), 24.0),
    };
    let isl_r = RectF::new(stage.center_x() - isl_w * 0.5, isl_y, isl_w, isl_h);

    if spec.shape == IslandSilhouetteShape::SplitPills {
        let left_r = RectF::new(isl_r.x, isl_r.y, isl_r.w * 0.58 - 4.0, isl_r.h);
        let right_r = RectF::new(left_r.right() + 8.0, isl_r.y, isl_r.w * 0.42 - 4.0, isl_r.h);
        draw_preview_frosted_surface(ctx, left_r, isl_h * 0.5, mat);
        draw_preview_frosted_surface(ctx, right_r, isl_h * 0.5, mat);
    } else {
        let rad = if spec.shape == IslandSilhouetteShape::SlimBar {
            StudioRadii::CONTROL
        } else {
            isl_h * 0.5
        };
        draw_preview_frosted_surface(ctx, isl_r, rad, mat);
        if spec.dot_matrix_overlay {
            ctx.painter.draw_dot_matrix(
                isl_r.inset(4.0, 4.0),
                5.0,
                pal.outline_strong.with_alpha(0.35),
            );
        }
    }

    let icon_cx = isl_r.x + 13.0;
    let cy = isl_r.center_y();
    ctx.painter.fill_circle(icon_cx, cy, 6.5, pal.primary);
    ctx.painter
        .draw_icon(IconKind::Headphones, icon_cx, cy, 8.5, pal.on_primary);
    let title_r = RectF::new(isl_r.x + 25.0, isl_r.y, (isl_r.w - 116.0).max(52.0), isl_h);
    draw_stage_text(
        ctx,
        &ctx.state.preview.media_title,
        title_r,
        TypeRole::ChipSecondary,
        pal.text_primary,
        TextAlign::Left,
    );
    for (i, bh) in [5.0_f32, 11.0, 7.0, 9.0].iter().enumerate() {
        let bx = isl_r.right() - 84.0 + i as f32 * 5.0;
        ctx.painter
            .fill_rounded_rect(RectF::new(bx, cy - bh * 0.5, 2.5, *bh), 1.2, pal.primary);
    }
    ctx.painter
        .fill_circle(isl_r.right() - 52.0, cy, 3.0, pal.success);
    let clk = ctx
        .state
        .preview
        .clock_hhmmss
        .get(..5)
        .unwrap_or(&ctx.state.preview.clock_hhmmss);
    let clk_r = RectF::new(isl_r.right() - 46.0, isl_r.y, 36.0, isl_h);
    draw_stage_text(
        ctx,
        clk,
        clk_r,
        TypeRole::ControlNumeric,
        pal.text_primary,
        TextAlign::Right,
    );
}

fn draw_stage_text(
    ctx: &mut PageCtx<'_, '_>,
    text: &str,
    rect: RectF,
    role: TypeRole,
    color: Color,
    align: TextAlign,
) {
    ctx.painter.draw_text_role(
        text,
        rect,
        role,
        color,
        align,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
}

fn draw_mini_dock(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    spec: &DockStyleSpec,
    mat: &MaterialSpec,
) {
    let pal = ctx.palette();
    let p = &ctx.state.prefs;
    let bar_layout = ctx.state.dock_bar_layout.clone();
    let (real_thick, real_ico) = aurora_core::dock_resolved_dimensions_dip(
        spec.id,
        p.effective_dock_density(),
        p.dock_scale_percent,
        p.dock_icon_size_percent,
    );
    let dock_h = (real_thick * 0.84).clamp(36.0, 56.0);
    let fill_ratio = (real_ico / real_thick.max(1.0)).clamp(0.42, 0.92);
    let base_ico = (dock_h * fill_ratio).clamp(16.0, dock_h - 6.0);
    let is_flush = bar_layout == "FullWidth"
        || matches!(
            spec.silhouette,
            DockSilhouetteKind::FlushBar | DockSilhouetteKind::FlushPeninsula
        );
    let dock_w = if bar_layout == "FullWidth" || spec.silhouette == DockSilhouetteKind::FlushBar {
        stage.w
    } else {
        (stage.w - 48.0).min(640.0)
    };
    let float_margin = if stage.h >= 164.0 {
        11.0
    } else if stage.h >= 136.0 {
        10.0
    } else {
        8.0
    };
    let dock_r = RectF::new(
        stage.center_x() - dock_w * 0.5,
        stage.bottom() - dock_h - if is_flush { 0.0 } else { float_margin },
        dock_w,
        dock_h,
    );
    let radii = SurfaceRadii::for_dock(dock_h, spec.radius_profile);

    paint_preview_dock_body(ctx, dock_r, radii.outer, spec, mat, &bar_layout);

    let rad = radii.control.min(StudioRadii::CONTROL);
    let btn_sz = base_ico.clamp(16.0, dock_h - 8.0);
    let glyph_sz = (btn_sz * 0.46).clamp(10.0, 16.5);
    let start_r = RectF::new(
        dock_r.x + 12.0,
        dock_r.center_y() - btn_sz * 0.5,
        btn_sz,
        btn_sz,
    );
    let search_r = RectF::new(start_r.right() + 6.0, start_r.y, btn_sz, btn_sz);
    for (rect, icon, col, sz) in [
        (start_r, IconKind::Grid, pal.primary, glyph_sz),
        (
            search_r,
            IconKind::Search,
            pal.text_primary,
            glyph_sz * 0.96,
        ),
    ] {
        ctx.painter
            .draw_interaction_frame(rect, rad, InteractionState::Default, false, ctx.theme);
        ctx.painter
            .draw_icon(icon, rect.center_x(), rect.center_y(), sz, col);
    }

    let is_split = bar_layout == "Split3Zone"
        || matches!(spec.id, "tri-island" | "bento-bricks" | "floating-cards");
    let div1 = (search_r.right() + 12.0).max(if is_split { dock_r.x + 112.0 } else { 0.0 });
    if !is_split {
        ctx.painter.draw_hairline_divider(
            div1,
            dock_r.y + 9.0,
            div1,
            dock_r.bottom() - 9.0,
            ctx.theme,
            ctx.dpi_scale,
        );
    }

    let keys = ensure_preview_icons(
        ctx.atlas,
        ctx.state.icon_look,
        &IconBakeContext::from_theme(ctx.theme),
    );
    let hover_style = ctx.state.dock_hover_style.clone();
    let indicator_style = ctx.state.dock_indicator_style.clone();
    let mag_boost = 1.0 + (p.dock_magnification_percent.clamp(0, 80) as f32 / 240.0);
    let right_limit = dock_r.right() - 196.0;
    let max_apps_w = (right_limit - (div1 + 12.0)).max(110.0);
    let step = (base_ico + 9.0).min(max_apps_w / keys.len().max(1) as f32);
    let mut ix = div1 + 12.0;
    for (idx, key) in keys.iter().enumerate() {
        let hovered = idx == 1;
        let adjacent = idx == 0 || idx == 2;
        let sz = if hovered && hover_style == "scale" {
            (base_ico * (mag_boost * 1.06)).min(dock_h - 4.0)
        } else if hovered {
            (base_ico * mag_boost).min(dock_h - 6.0)
        } else {
            base_ico.min(dock_h - 6.0)
        };
        let max_lift = ((dock_h - sz) * 0.25).clamp(0.0, 3.0);
        let hover_lift = match (hovered, adjacent, hover_style.as_str()) {
            (true, _, "lift") => max_lift,
            (true, _, "wave") => max_lift * 0.9,
            (false, true, "wave") => max_lift * 0.4,
            (true, _, _) => max_lift * 0.55,
            _ => 0.0,
        };
        let shelf_lift = if spec.silhouette == DockSilhouetteKind::PedestalShelf {
            3.5
        } else {
            0.0
        };
        let raw_iy = dock_r.center_y() - sz * 0.5 - hover_lift - shelf_lift;
        let iy = raw_iy.clamp(
            dock_r.y + 2.0,
            (dock_r.bottom() - sz - 5.0).max(dock_r.y + 2.0),
        );
        let ir = RectF::new(ix, iy, sz, sz);

        if spec.id == "keycap-deck" {
            let cap_r = ir.outset(2.5, 2.0);
            ctx.painter.fill_rounded_rect(
                cap_r,
                StudioRadii::SEGMENT_INNER,
                pal.surface_card_inset
                    .with_alpha(mat.tint_opacity.clamp(0.65, 0.96)),
            );
            ctx.painter.stroke_rounded_rect(
                cap_r,
                StudioRadii::SEGMENT_INNER,
                pal.outline_variant,
                mat.border_width_dip.max(1.0),
                false,
            );
        } else if spec.id == "magnetic-beads" {
            if mat.kind.uses_host_backdrop() && mat.blur_sigma > 0.5 {
                let blur_t = (mat.blur_sigma / 32.0).clamp(0.0, 1.0);
                ctx.painter.fill_circle(
                    ir.center_x(),
                    ir.center_y(),
                    sz * 0.58,
                    Color::WHITE.with_alpha(0.06 + blur_t * 0.14),
                );
            }
            ctx.painter
                .fill_circle(ir.center_x(), ir.center_y(), sz * 0.58, mat.tint_color);
            ctx.painter.stroke_circle(
                ir.center_x(),
                ir.center_y(),
                sz * 0.58,
                if hovered {
                    pal.primary
                } else {
                    pal.outline_strong
                },
                mat.border_width_dip.max(1.0),
                false,
            );
        }

        if hovered {
            if hover_style == "glow" {
                ctx.painter.fill_radial_glow(
                    ir.center_x(),
                    ir.center_y(),
                    22.0,
                    18.0,
                    pal.primary.with_alpha(0.38),
                );
            }
            ctx.painter.fill_rounded_rect(
                ir.outset(3.0, 2.5),
                radii.control.min(StudioRadii::CONTROL),
                ctx.theme.control_hover,
            );
        }
        let _ = ctx
            .painter
            .draw_atlas_icon(ctx.atlas, ctx.dev_gen, key, ir, 0.0);

        if idx != 3 {
            let ind_col = if hovered {
                pal.primary
            } else {
                pal.text_secondary
            };
            let ind_y = if dock_r.bottom() - ir.bottom() < 5.5 {
                dock_r.bottom() - 2.5
            } else {
                dock_r.bottom() - 4.5
            };
            draw_preview_indicator(
                ctx,
                ir.center_x(),
                ind_y,
                hovered,
                ind_col,
                &indicator_style,
            );
        }
        if idx == 4 {
            ctx.painter.draw_presence_jewel(
                ir.right() - 2.0,
                ir.bottom() - 2.0,
                pal.success,
                ctx.theme.surface1,
            );
            ctx.painter.draw_unread_badge(
                ir.right(),
                ir.y + 2.0,
                ctx.state.preview.teams_unread,
                ctx.theme,
                ctx.dpi_scale,
                ctx.text_cache,
            );
        }
        ix += step;
    }

    let right_x = (dock_r.right() - 184.0).max(ix + 6.0);
    if right_x + 170.0 <= dock_r.right() {
        if !is_split {
            ctx.painter.draw_hairline_divider(
                right_x - 6.0,
                dock_r.y + 9.0,
                right_x - 6.0,
                dock_r.bottom() - 9.0,
                ctx.theme,
                ctx.dpi_scale,
            );
        }
        let status_style = ctx.state.prefs.effective_dock_status_style();
        let pill_r = RectF::new(right_x, dock_r.y + 6.0, 82.0, dock_h - 12.0);
        let cy = pill_r.center_y();
        match status_style {
            "minimal-glyph" => {
                ctx.painter.draw_hairline_divider(
                    pill_r.x + 16.0,
                    pill_r.y + 4.0,
                    pill_r.x + 16.0,
                    pill_r.bottom() - 4.0,
                    ctx.theme,
                    ctx.dpi_scale,
                );
            }
            "segmented-bento" => {
                let tw = (pill_r.w - 6.0) / 3.0;
                for i in 0..3 {
                    let tr = RectF::new(pill_r.x + i as f32 * (tw + 3.0), pill_r.y, tw, pill_r.h);
                    let bg = if i == 2 {
                        pal.primary.with_alpha(0.18)
                    } else {
                        ctx.theme.surface2.with_alpha(0.75)
                    };
                    ctx.painter.fill_rounded_rect(tr, 5.0, bg);
                    ctx.painter
                        .stroke_rounded_rect(tr, 5.0, pal.outline_variant, 0.8, false);
                }
            }
            "braun-telemetry" => {
                ctx.painter
                    .fill_rounded_rect(pill_r, 4.0, ctx.theme.surface2.with_alpha(0.78));
                ctx.painter
                    .stroke_rounded_rect(pill_r, 4.0, pal.outline_strong, 1.0, false);
                ctx.painter
                    .fill_circle(pill_r.x + 6.0, cy, 2.0, pal.success);
            }
            "aurora-pill" => {
                let rad = pill_r.h * 0.5;
                ctx.painter
                    .fill_rounded_rect(pill_r, rad, ctx.theme.surface2.with_alpha(0.70));
                ctx.painter.stroke_rounded_rect(
                    pill_r,
                    rad,
                    pal.primary.with_alpha(0.55),
                    1.0,
                    false,
                );
            }
            _ => {
                ctx.painter.fill_rounded_rect(
                    pill_r,
                    StudioRadii::CONTROL,
                    ctx.theme.surface2.with_alpha(0.62),
                );
                ctx.painter.stroke_rounded_rect(
                    pill_r,
                    StudioRadii::CONTROL,
                    pal.outline_variant,
                    0.9,
                    false,
                );
            }
        }
        ctx.painter
            .draw_icon(IconKind::Wifi, pill_r.x + 19.0, cy, 10.5, pal.text_primary);
        ctx.painter.draw_icon(
            IconKind::Volume,
            pill_r.x + 41.0,
            cy,
            10.5,
            pal.text_primary,
        );
        ctx.painter
            .draw_icon(IconKind::Bell, pill_r.x + 64.0, cy, 10.5, pal.primary);
        if matches!(status_style, "braun-telemetry" | "aurora-pill") {
            let br = RectF::new(pill_r.x + 67.0, cy - 8.0, 9.0, 9.0);
            ctx.painter
                .fill_rounded_rect(br, 4.5, ctx.theme.state_danger);
        } else {
            ctx.painter
                .fill_circle(pill_r.x + 69.0, cy - 4.0, 2.2, ctx.theme.state_danger);
        }
        let clk_r = RectF::new(pill_r.right() + 4.0, dock_r.y + 4.0, 92.0, dock_h - 8.0);
        ctx.painter.draw_dock_chip_2line(
            clk_r,
            None,
            &ctx.state.preview.clock_hhmmss,
            Some(&ctx.state.preview.date_short),
            true,
            InteractionState::Default,
            ctx.theme,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use aurora_core::ShellRuntimePreferences;
    use aurora_render::{render_offscreen_to_png, GpuContext, IconAtlas, TextLayoutCache};

    use crate::model::{StudioSection, StudioState, ThemeGalleryFilter, ThemesSubTab};
    use crate::render_studio_frame;

    #[test]
    fn kyoto_paper_edge_hairline_optional_visual_snapshot() {
        let Ok(out_path) = std::env::var("AURORA_VERIFY_KYOTO_PNG") else {
            return;
        };
        let gpu = GpuContext::new().expect("gpu context");
        let dev_gen = gpu.device_generation();
        let prefs = ShellRuntimePreferences {
            dock_bar_layout: "FullWidth".into(),
            island_style: "stealth-horizon".into(),
            auto_sync_theme_wallpaper: true,
            sync_theme_to_widgets: true,
            saved_original_wallpaper_path: Some(
                r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into(),
            ),
            ..Default::default()
        };
        let mut state = StudioState::new(prefs, "warm-latte-light");
        state.set_section(StudioSection::ThemesAndOptics);
        state.set_themes_sub_tab(ThemesSubTab::PresetThemes);
        state.theme_filter = ThemeGalleryFilter::Signature;
        state.is_maximized = true;
        let mut text_cache = TextLayoutCache::new();
        let mut atlas = IconAtlas::new();
        render_offscreen_to_png(
            &gpu,
            1920,
            1200,
            144.0,
            &PathBuf::from(out_path),
            |p, dw, dh| {
                let _ = render_studio_frame(
                    p,
                    dw,
                    dh,
                    1.5,
                    dev_gen,
                    true,
                    &mut state,
                    &mut text_cache,
                    &mut atlas,
                );
            },
        )
        .expect("render kyoto png");
    }
}
