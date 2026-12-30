//! Deterministic synthetic GPU `IconAtlas` artwork and overlay badges for the live Settings
//! Studio preview canvas (zero filesystem/telemetry I/O).

use aurora_core::Color;
use aurora_design::{
    BgraSurface, IconBakeContext, IconLook, IslandSilhouetteShape, IslandStyleSpec, TypeRole,
};
use aurora_render::{IconAtlas, IconAtlasKey, IconKind, RectF, TextAlign};

use crate::hsv::WcagBadgeSummary;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::{dock_bar_layout_name_tr, material_name_tr};
use crate::studio_palette::draw_status_pill;

struct MiniIconSpec {
    id: &'static str,
    top: (u8, u8, u8),
    bot: (u8, u8, u8),
    kind: u8,
}

const PREVIEW_ICON_SPECS: &[MiniIconSpec] = &[
    MiniIconSpec {
        id: "studio-term",
        top: (34, 42, 58),
        bot: (15, 23, 42),
        kind: 0,
    },
    MiniIconSpec {
        id: "studio-code",
        top: (14, 165, 233),
        bot: (37, 99, 235),
        kind: 1,
    },
    MiniIconSpec {
        id: "studio-web",
        top: (56, 189, 248),
        bot: (99, 102, 241),
        kind: 2,
    },
    MiniIconSpec {
        id: "studio-files",
        top: (251, 191, 36),
        bot: (217, 119, 6),
        kind: 3,
    },
    MiniIconSpec {
        id: "studio-teams",
        top: (99, 102, 241),
        bot: (79, 70, 229),
        kind: 4,
    },
    MiniIconSpec {
        id: "studio-music",
        top: (16, 185, 129),
        bot: (5, 150, 105),
        kind: 5,
    },
];

pub(crate) fn ensure_preview_icons(
    atlas: &mut IconAtlas,
    look: IconLook,
    ctx: &IconBakeContext,
) -> Vec<IconAtlasKey> {
    let mut keys = Vec::with_capacity(PREVIEW_ICON_SPECS.len());
    for spec in PREVIEW_ICON_SPECS {
        let key = IconAtlasKey::new(spec.id, look, ctx);
        if !atlas.contains(&key) {
            let src = synth_mini_icon(48, spec.top, spec.bot, spec.kind);
            let _ = atlas.insert_with_look(spec.id, &src, look, ctx);
        }
        keys.push(key);
    }
    keys
}

fn synth_mini_icon(dim: u32, top: (u8, u8, u8), bot: (u8, u8, u8), kind: u8) -> BgraSurface {
    let mut pixels = vec![0u8; (dim as usize) * (dim as usize) * 4];
    let fdim = dim as f32;
    let half = fdim * 0.5;
    for y in 0..dim {
        let ny = ((y as f32 + 0.5) - half) / (half * 0.88);
        let ty = y as f32 / fdim;
        for x in 0..dim {
            let nx = ((x as f32 + 0.5) - half) / (half * 0.88);
            let d = (nx.abs().powf(4.5) + ny.abs().powf(4.5)).powf(1.0 / 4.5);
            let cov = (1.0 - (d - 0.96) * (fdim * 0.22)).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            let mut r = (f32::from(top.0) * (1.0 - ty) + f32::from(bot.0) * ty) / 255.0;
            let mut g = (f32::from(top.1) * (1.0 - ty) + f32::from(bot.1) * ty) / 255.0;
            let mut b = (f32::from(top.2) * (1.0 - ty) + f32::from(bot.2) * ty) / 255.0;
            if is_mini_glyph(nx, ny, kind) {
                r = 0.97;
                g = 0.98;
                b = 1.0;
            }
            let idx = ((y as usize) * (dim as usize) + (x as usize)) * 4;
            pixels[idx] = (b * cov * 255.0).round() as u8;
            pixels[idx + 1] = (g * cov * 255.0).round() as u8;
            pixels[idx + 2] = (r * cov * 255.0).round() as u8;
            pixels[idx + 3] = (cov * 255.0).round() as u8;
        }
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

fn is_mini_glyph(nx: f32, ny: f32, kind: u8) -> bool {
    match kind {
        0 => {
            let arm = (-0.05 - nx).max(0.0);
            (nx > -0.35
                && nx < 0.0
                && ((ny - arm).abs() < 0.1 || (ny + arm).abs() < 0.1)
                && ny.abs() < 0.34)
                || (nx > 0.08 && nx < 0.42 && (ny - 0.22).abs() < 0.07)
        }
        1 => {
            ((ny.abs() - (nx + 0.4).abs()).abs() < 0.1 && nx > -0.45 && nx < -0.1)
                || ((ny.abs() - (0.4 - nx).abs()).abs() < 0.1 && nx > 0.1 && nx < 0.45)
        }
        2 => {
            let rad = (nx * nx + ny * ny).sqrt();
            (rad - 0.42).abs() < 0.09 || rad < 0.16
        }
        3 => {
            (nx.abs() < 0.44 && ny > -0.18 && ny < 0.34)
                || (nx > -0.44 && nx < 0.0 && ny > -0.34 && ny <= -0.16)
        }
        4 => (nx * nx + ny * ny).sqrt() < 0.36,
        _ => {
            ((nx + 0.26).abs() < 0.08 && ny.abs() < 0.24)
                || (nx.abs() < 0.08 && ny.abs() < 0.40)
                || ((nx - 0.26).abs() < 0.08 && ny.abs() < 0.28)
        }
    }
}

/// Renders a calm unboxed editorial lockup top-left (bold theme title + material subtitle),
/// a minimal WCAG micro-badge top-right, and an airy floating `36px` tabular clock + weather
/// readout on the right side above the miniature Dock.
pub(crate) fn draw_stage_overlay_badges(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    island_spec: &IslandStyleSpec,
) {
    let pal = ctx.palette();
    let isl_half_w = match island_spec.shape {
        IslandSilhouetteShape::SlimBar => 296.0_f32.min(stage.w * 0.40) * 0.5,
        IslandSilhouetteShape::EdgeHairline => 62.0,
        IslandSilhouetteShape::SplitPills => 282.0_f32.min(stage.w * 0.39) * 0.5,
        _ => 248.0_f32.min(stage.w * 0.34) * 0.5,
    };

    let side_w = (stage.w * 0.5 - isl_half_w - 22.0).max(140.0);

    // Crisp editorial inks tuned for light/dark hero atmospheric scrims.
    let (title_ink, sub_ink, quiet_sec_ink) = if pal.is_high_contrast {
        (pal.text_primary, pal.text_secondary, pal.text_secondary)
    } else if pal.is_light {
        (
            aurora_design::ensure_min_contrast(
                Color::from_hex("#0F172A"),
                Color::rgba(255, 255, 255, 0.88),
                7.0,
            ),
            aurora_design::ensure_min_contrast(
                Color::from_hex("#334155"),
                Color::rgba(255, 255, 255, 0.88),
                4.5,
            ),
            Color::from_hex("#334155").with_alpha(0.66),
        )
    } else {
        (
            Color::from_hex("#F8FAFC"),
            Color::from_hex("#E2E8F0").with_alpha(0.86),
            Color::from_hex("#E2E8F0").with_alpha(0.62),
        )
    };
    let meta_sub = format!(
        "{} · {}",
        material_name_tr(ctx.state.active_material),
        dock_bar_layout_name_tr(&ctx.state.dock_bar_layout)
    );
    let tall_hero = stage.h >= 164.0;
    let title_y = if tall_hero {
        stage.y + 34.0
    } else {
        stage.y + 12.0
    };
    let title_w = if tall_hero {
        (stage.w * 0.48).clamp(220.0, 380.0)
    } else {
        side_w.min(340.0)
    };
    let title_role = if tall_hero {
        TypeRole::PageTitle
    } else {
        TypeRole::SectionTitle
    };
    let title_h = if tall_hero { 28.0 } else { 22.0 };
    ctx.painter.draw_text_role(
        &ctx.theme.display_name,
        RectF::new(stage.x + 22.0, title_y, title_w, title_h),
        title_role,
        title_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        &meta_sub,
        RectF::new(stage.x + 22.0, title_y + title_h + 1.0, title_w, 16.0),
        TypeRole::Caption,
        sub_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // Clean minimal WCAG micro-badge tucked top-right.
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let wcag_w = side_w.clamp(112.0, 128.0);
    let wcag_pill = RectF::new(stage.right() - wcag_w - 18.0, stage.y + 10.0, wcag_w, 20.0);
    draw_status_pill(
        ctx.painter,
        wcag_pill,
        &wcag.studio_badge_text(),
        Some(IconKind::Check),
        wcag.passes_v9_contract,
        &pal,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // Split HH:MM and quiet :SS seconds safely with zero panic risk.
    let full_clk = ctx.state.preview.clock_hhmmss.as_str();
    let (hm, sec) = match (full_clk.get(..5), full_clk.get(5..8)) {
        (Some(h), Some(s)) => (h, s),
        _ => (full_clk.get(..5).unwrap_or(full_clk), ""),
    };
    let wx_line = format!(
        "{} · {}",
        ctx.state.preview.weather_city, ctx.state.preview.weather_temp
    );

    if stage.h >= 140.0 && stage.w >= 480.0 {
        let right_edge = stage.right() - 22.0;
        let (clock_y, hm_role, sec_role, hm_h, sec_off_y, wx_off_y) = if tall_hero {
            (
                stage.y + 34.0,
                TypeRole::WidgetHero,
                TypeRole::SectionTitle,
                36.0,
                11.0,
                36.0,
            )
        } else {
            // Keep clear vertical breathing room above tall floating docks on 148-156 DIP stages.
            (
                stage.y + 33.0,
                TypeRole::WidgetMetric,
                TypeRole::Control,
                26.0,
                6.0,
                27.0,
            )
        };
        let sec_w = if sec.is_empty() {
            0.0
        } else if tall_hero {
            29.0
        } else {
            22.0
        };
        let hm_r = RectF::new(right_edge - sec_w - 132.0, clock_y, 132.0, hm_h);
        ctx.painter.draw_text_role(
            hm,
            hm_r,
            hm_role,
            title_ink,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        if !sec.is_empty() {
            let sec_r = RectF::new(right_edge - sec_w + 1.0, clock_y + sec_off_y, sec_w, 20.0);
            ctx.painter.draw_text_role(
                sec,
                sec_r,
                sec_role,
                quiet_sec_ink,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
        }
        ctx.painter.draw_text_role(
            &wx_line,
            RectF::new(right_edge - 196.0, clock_y + wx_off_y, 196.0, 16.0),
            TypeRole::Control,
            sub_ink,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else if stage.h >= 116.0 {
        let compact_meta = format!("{hm} · {wx_line}");
        ctx.painter.draw_text_role(
            &compact_meta,
            RectF::new(stage.x + 22.0, title_y + title_h + 18.0, title_w, 15.0),
            TypeRole::ControlNumeric,
            sub_ink,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
}

/// Paints the running-app indicator in the Live Preview Stage honoring `dock_indicator_style`.
pub(crate) fn draw_preview_indicator(
    ctx: &PageCtx<'_, '_>,
    cx: f32,
    cy: f32,
    hovered: bool,
    color: Color,
    style: &str,
) {
    match style {
        "glow" => {
            ctx.painter.fill_radial_glow(
                cx,
                cy,
                if hovered { 10.0 } else { 6.5 },
                4.5,
                color.with_alpha(0.65),
            );
            ctx.painter
                .fill_rounded_rect(RectF::new(cx - 5.0, cy - 1.2, 10.0, 2.4), 1.2, color);
        }
        "dot" => {
            ctx.painter
                .fill_circle(cx, cy, if hovered { 2.5 } else { 2.0 }, color);
        }
        "line" => {
            let w = if hovered { 14.0 } else { 8.0 };
            ctx.painter
                .fill_rect(RectF::new(cx - w * 0.5, cy - 1.0, w, 2.0), color);
        }
        _ => {
            let w = if hovered { 12.0 } else { 6.5 };
            ctx.painter
                .fill_rounded_rect(RectF::new(cx - w * 0.5, cy - 1.2, w, 2.4), 1.2, color);
        }
    }
}
