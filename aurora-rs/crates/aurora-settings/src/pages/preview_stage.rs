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
    draw_preview_indicator, draw_preview_mini_widget_card, draw_stage_overlay_badges,
    ensure_preview_icons,
};
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_elevated_card, StudioRadii};

const STAGE_BEZEL_DIP: f32 = 8.0;
const STAGE_INNER_RADIUS_DIP: f32 = StudioRadii::STAGE_OUTER - STAGE_BEZEL_DIP;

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

    draw_stage_overlay_badges(ctx, stage, island_spec);
    draw_mini_dynamic_island(ctx, stage, island_spec, &preview_mat);
    draw_preview_mini_widget_card(ctx, stage);
    draw_mini_dock(ctx, stage, dock_spec, &preview_mat);

    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    ctx.painter.stroke_rounded_rect(
        stage,
        STAGE_INNER_RADIUS_DIP,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    outer.bottom() + 16.0
}

fn draw_mini_dynamic_island(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    spec: &IslandStyleSpec,
    mat: &MaterialSpec,
) {
    let pal = ctx.palette();
    let isl_y = match spec.shape {
        IslandSilhouetteShape::TopNotch
        | IslandSilhouetteShape::SlimBar
        | IslandSilhouetteShape::EdgeHairline => stage.y + 2.0,
        _ => stage.y + 7.0,
    };
    let (isl_w, isl_h) = match spec.shape {
        IslandSilhouetteShape::SlimBar => (296.0_f32.min(stage.w * 0.40), 22.0),
        IslandSilhouetteShape::EdgeHairline => (184.0, 16.0),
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

    if spec.shape == IslandSilhouetteShape::EdgeHairline {
        return;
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
    let bar_layout = ctx.state.dock_bar_layout.clone();
    let dock_h = if spec.id == "linear-studio" {
        40.0
    } else {
        46.0
    };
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
    let float_margin = if stage.h >= 136.0 { 10.0 } else { 8.0 };
    let dock_r = RectF::new(
        stage.center_x() - dock_w * 0.5,
        stage.bottom() - dock_h - if is_flush { 0.0 } else { float_margin },
        dock_w,
        dock_h,
    );
    let radii = SurfaceRadii::for_dock(dock_h, spec.radius_profile);

    paint_preview_dock_body(ctx, dock_r, radii.outer, spec, mat, &bar_layout);

    let rad = radii.control.min(StudioRadii::CONTROL);
    let start_r = RectF::new(dock_r.x + 12.0, dock_r.center_y() - 14.0, 28.0, 28.0);
    let search_r = RectF::new(start_r.right() + 6.0, start_r.y, 28.0, 28.0);
    for (rect, icon, col, sz) in [
        (start_r, IconKind::Grid, pal.primary, 13.0),
        (search_r, IconKind::Search, pal.text_primary, 12.5),
    ] {
        ctx.painter
            .draw_interaction_frame(rect, rad, InteractionState::Default, false, ctx.theme);
        ctx.painter
            .draw_icon(icon, rect.center_x(), rect.center_y(), sz, col);
    }

    let is_split = bar_layout == "Split3Zone"
        || matches!(spec.id, "tri-island" | "bento-bricks" | "floating-cards");
    let div1 = if is_split {
        dock_r.x + 112.0
    } else {
        search_r.right() + 12.0
    };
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
    let mut ix = div1 + 12.0;
    for (idx, key) in keys.iter().enumerate() {
        let hovered = idx == 1;
        let adjacent = idx == 0 || idx == 2;
        let sz = if hovered && hover_style == "scale" {
            34.0
        } else if hovered {
            31.5
        } else {
            28.5
        };
        let hover_lift = match (hovered, adjacent, hover_style.as_str()) {
            (true, _, "lift") => 4.0,
            (true, _, "wave") => 3.6,
            (false, true, "wave") => 1.6,
            (true, _, _) => 2.2,
            _ => 0.5,
        };
        let shelf_lift = if spec.silhouette == DockSilhouetteKind::PedestalShelf {
            4.5
        } else {
            0.0
        };
        let iy = dock_r.center_y() - sz * 0.5 - hover_lift - shelf_lift;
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
            draw_preview_indicator(
                ctx,
                ir.center_x(),
                dock_r.bottom() - 4.5,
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
        ix += 38.0;
    }

    let right_x = (dock_r.right() - 184.0).max(ix + 10.0);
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
        let weather_r = RectF::new(right_x, dock_r.y + 4.0, 82.0, dock_h - 8.0);
        ctx.painter.fill_rounded_rect(
            weather_r,
            StudioRadii::CONTROL,
            pal.secondary.with_alpha(0.16),
        );
        ctx.painter.draw_dock_chip_2line(
            weather_r,
            None,
            &ctx.state.preview.weather_temp,
            Some(&ctx.state.preview.weather_city),
            true,
            InteractionState::Default,
            ctx.theme,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.fill_circle(
            weather_r.right() - 8.5,
            weather_r.y + 9.5,
            2.8,
            pal.secondary,
        );
        let clk_r = RectF::new(weather_r.right() + 4.0, dock_r.y + 4.0, 92.0, dock_h - 8.0);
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
