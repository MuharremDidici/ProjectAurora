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
use crate::studio_palette::{draw_status_pill, StudioRadii};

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

/// Renders a crisp elevated **Mini Widget Card** in the upper-right of the Live Preview Stage so
/// users immediately see how `"Widget'lara Tema Yedir"` and custom colors paint widgets live.
pub(crate) fn draw_preview_mini_widget_card(ctx: &mut PageCtx<'_, '_>, stage: RectF) {
    if stage.h < 128.0 || stage.w < 520.0 {
        return;
    }
    let pal = ctx.palette();
    let synced = ctx.state.prefs.sync_theme_to_widgets;
    let card_h = if stage.h >= 140.0 { 46.0 } else { 42.0 };
    let card_y = if stage.h >= 140.0 {
        stage.y + 34.0
    } else {
        stage.y + 32.0
    };
    let card = RectF::new(stage.right() - 180.0, card_y, 168.0, card_h);

    if !pal.is_high_contrast {
        let shadow = RectF::new(card.x, card.y + 2.0, card.w, card.h);
        ctx.painter
            .fill_rounded_rect(shadow, StudioRadii::CONTROL + 0.5, pal.card_shadow);
    }
    let card_bg = if synced {
        pal.surface_card
            .with_alpha(if pal.is_light { 0.94 } else { 0.90 })
    } else {
        pal.surface_card_inset
            .with_alpha(if pal.is_light { 0.88 } else { 0.80 })
    };
    let card_border = pal.outline_variant;
    ctx.painter
        .fill_rounded_rect(card, StudioRadii::CONTROL, card_bg);
    ctx.painter.stroke_rounded_rect(
        card,
        StudioRadii::CONTROL,
        card_border,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );

    let accent_pri = if synced {
        pal.primary
    } else {
        pal.text_secondary
    };
    let accent_sec = if synced {
        pal.secondary
    } else {
        pal.outline_strong
    };
    let text_pri = if synced {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    let text_sec = pal.text_secondary;

    ctx.painter.fill_rounded_rect(
        RectF::new(card.x + 5.0, card.y + 9.0, 2.0, card.h - 18.0),
        1.0,
        accent_sec.with_alpha(if pal.is_high_contrast { 1.0 } else { 0.85 }),
    );

    ctx.painter.draw_icon(
        IconKind::Activity,
        card.x + 17.0,
        card.y + 13.0,
        10.0,
        accent_sec,
    );
    ctx.painter.draw_text_role(
        "Widget Kartı",
        RectF::new(card.x + 25.0, card.y + 5.0, 82.0, 16.0),
        TypeRole::MicroBadge,
        text_pri,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let badge = RectF::new(card.right() - 50.0, card.y + 6.0, 43.0, 14.0);
    ctx.painter.fill_rounded_rect(
        badge,
        badge.h * 0.5,
        if synced {
            accent_sec.with_alpha(0.20)
        } else {
            pal.surface_track
        },
    );
    let badge_ink = if synced {
        aurora_design::ensure_min_contrast(accent_sec, card_bg, 4.5)
    } else {
        text_sec
    };
    ctx.painter.draw_text_role(
        if synced { "Tema" } else { "Sabit" },
        badge,
        TypeRole::MicroBadge,
        badge_ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let cpu_frac = (f32::from(ctx.state.preview.cpu_percent) / 100.0).clamp(0.15, 1.0);
    let ram_frac = (f32::from(ctx.state.preview.ram_percent) / 100.0).clamp(0.15, 1.0);
    let bar_x = card.x + 14.0;
    let bar_w = 68.0_f32;
    let row_y = card.bottom() - 21.0;
    for (offset, label, frac, col) in [
        (
            0.0,
            format!("CPU %{}", ctx.state.preview.cpu_percent),
            cpu_frac,
            accent_pri,
        ),
        (
            bar_w + 10.0,
            format!("RAM %{}", ctx.state.preview.ram_percent),
            ram_frac,
            accent_sec,
        ),
    ] {
        let bx = bar_x + offset;
        ctx.painter.draw_text_role(
            &label,
            RectF::new(bx, row_y - 1.0, bar_w, 12.0),
            TypeRole::MicroBadge,
            text_sec,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        let tr = RectF::new(bx, row_y + 11.0, bar_w, 4.0);
        ctx.painter.fill_rounded_rect(tr, 2.0, pal.surface_track);
        ctx.painter
            .fill_rounded_rect(RectF::new(tr.x, tr.y, tr.w * frac, tr.h), 2.0, col);
    }
}

/// Renders a single calm editorial lockup top-left (bold theme title + subtle material subtitle,
/// zero boxy double-stacking) and clean minimalist clock/weather + WCAG pills top-right.
pub(crate) fn draw_stage_overlay_badges(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    island_spec: &IslandStyleSpec,
) {
    let pal = ctx.palette();
    let isl_half_w = match island_spec.shape {
        IslandSilhouetteShape::SlimBar => 296.0_f32.min(stage.w * 0.40) * 0.5,
        IslandSilhouetteShape::EdgeHairline => 92.0,
        IslandSilhouetteShape::SplitPills => 282.0_f32.min(stage.w * 0.39) * 0.5,
        _ => 248.0_f32.min(stage.w * 0.34) * 0.5,
    };

    let side_w = (stage.w * 0.5 - isl_half_w - 22.0).max(118.0);

    // Top-left unboxed editorial lockup floating cleanly over the cinematic top scrim.
    let (title_ink, sub_ink) = if pal.is_high_contrast {
        (pal.text_primary, pal.text_secondary)
    } else if pal.is_light {
        (
            aurora_design::ensure_min_contrast(
                Color::from_hex("#0F172A"),
                Color::rgba(248, 250, 252, 0.90),
                7.0,
            ),
            aurora_design::ensure_min_contrast(
                Color::from_hex("#334155"),
                Color::rgba(248, 250, 252, 0.90),
                4.5,
            ),
        )
    } else {
        (
            Color::from_hex("#F8FAFC"),
            Color::from_hex("#CBD5E1").with_alpha(0.88),
        )
    };
    let meta_sub = format!(
        "{} · {}",
        material_name_tr(ctx.state.active_material),
        dock_bar_layout_name_tr(&ctx.state.dock_bar_layout)
    );
    let title_w = side_w.min(340.0);
    ctx.painter.draw_text_role(
        &ctx.theme.display_name,
        RectF::new(stage.x + 18.0, stage.y + 8.0, title_w, 22.0),
        TypeRole::SectionTitle,
        title_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        &meta_sub,
        RectF::new(stage.x + 18.0, stage.y + 29.0, title_w, 16.0),
        TypeRole::Caption,
        sub_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // Top-right Material 3 full-pill WCAG status badge
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let wcag_w = side_w.clamp(118.0, 140.0);
    let wcag_pill = RectF::new(stage.right() - wcag_w - 14.0, stage.y + 8.0, wcag_w, 22.0);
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

    // Minimalist clock/weather readout: frosted pill next to WCAG when stage is wide,
    // or whisper-quiet unboxed micro-line below the editorial title on compact stages.
    let clock_short = ctx
        .state
        .preview
        .clock_hhmmss
        .get(..5)
        .unwrap_or(&ctx.state.preview.clock_hhmmss);
    let wx_label = format!(
        "{clock_short} · {} · {}",
        ctx.state.preview.weather_city, ctx.state.preview.weather_temp
    );
    let wx_w = (wx_label.chars().count() as f32 * 6.8 + 24.0).clamp(142.0, 196.0);
    if side_w >= wcag_w + wx_w + 16.0 {
        let wx_pill = RectF::new(wcag_pill.x - wx_w - 8.0, stage.y + 8.0, wx_w, 22.0);
        let pill_bg = if pal.is_high_contrast {
            pal.surface_card
        } else if pal.is_light {
            pal.surface_card.with_alpha(0.78)
        } else {
            Color::rgba(15, 20, 30, 0.54)
        };
        ctx.painter
            .fill_rounded_rect(wx_pill, wx_pill.h * 0.5, pill_bg);
        ctx.painter.stroke_rounded_rect(
            wx_pill,
            wx_pill.h * 0.5,
            pal.outline_variant,
            if pal.is_high_contrast { 1.25 } else { 0.85 },
            false,
        );
        ctx.painter.draw_text_role(
            &wx_label,
            wx_pill.inset(10.0, 0.0),
            TypeRole::ControlNumeric,
            title_ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else if stage.h >= 120.0 {
        ctx.painter.draw_text_role(
            &wx_label,
            RectF::new(stage.x + 18.0, stage.y + 47.0, title_w, 15.0),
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
