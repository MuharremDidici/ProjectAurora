//! Deterministic synthetic GPU `IconAtlas` artwork for the live Settings Studio preview canvas
//! (zero filesystem/telemetry I/O).

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, BgraSurface, IconBakeContext, IconLook, TypeRole};
use aurora_render::{IconAtlas, IconAtlasKey, IconKind, RectF, TextAlign};

use crate::hsv::WcagBadgeSummary;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::{dock_arch_name_tr, dock_bar_layout_name_tr};
use aurora_design::{DockStyleSpec, IslandSilhouetteShape, IslandStyleSpec};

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

/// Renders a compact live **Mini Widget Card** in the upper-right of the Live Preview Stage so
/// users immediately see how `"Widget'lara Tema Yedir"` and custom colors (`Surface2`,
/// `AccentPrimary`, `AccentSecondary`) paint desktop & dock widgets in real time.
pub(crate) fn draw_preview_mini_widget_card(ctx: &mut PageCtx<'_, '_>, stage: RectF) {
    if stage.h < 142.0 || stage.w < 540.0 {
        return;
    }
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let synced = ctx.state.prefs.sync_theme_to_widgets;
    let card = RectF::new(stage.right() - 178.0, stage.y + 38.0, 166.0, 50.0);

    let card_bg = if synced {
        ctx.theme
            .surface2
            .with_alpha(if is_light { 0.94 } else { 0.90 })
    } else if is_light {
        Color::rgba(248, 250, 252, 0.86)
    } else {
        Color::rgba(17, 24, 39, 0.78)
    };
    let card_border = if synced {
        ctx.theme.border_strong.with_alpha(0.72)
    } else {
        ctx.theme.border_subtle
    };
    ctx.painter.fill_rounded_rect(card, 9.0, card_bg);
    ctx.painter
        .stroke_rounded_rect(card, 9.0, card_border, 1.0, false);

    let accent_pri = if synced {
        ctx.theme.accent_primary
    } else {
        Color::from_hex("#64748B")
    };
    let accent_sec = if synced {
        ctx.theme.accent_secondary
    } else {
        Color::from_hex("#94A3B8")
    };
    let text_pri = if synced {
        ctx.theme.text_primary
    } else if is_light {
        Color::from_hex("#1E293B")
    } else {
        Color::from_hex("#E2E8F0")
    };
    let text_sec = if synced {
        ctx.theme.text_secondary
    } else if is_light {
        Color::from_hex("#475569")
    } else {
        Color::from_hex("#94A3B8")
    };

    // Subtle left color bar tied to Widget & Rozet Rengi (AccentSecondary)
    ctx.painter.fill_rounded_rect(
        RectF::new(card.x + 5.0, card.y + 8.0, 3.0, card.h - 16.0),
        1.5,
        accent_sec,
    );

    // Top row: Mini icon + label + live "Tema" / "Bağımsız" badge pill
    ctx.painter.draw_icon(
        IconKind::Activity,
        card.x + 17.0,
        card.y + 15.0,
        10.0,
        accent_sec,
    );
    ctx.painter.draw_text_role(
        "Widget Kartı",
        RectF::new(card.x + 25.0, card.y + 6.0, 82.0, 17.0),
        TypeRole::MicroBadge,
        text_pri,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let badge = RectF::new(card.right() - 52.0, card.y + 7.0, 44.0, 15.0);
    ctx.painter.fill_rounded_rect(
        badge,
        5.0,
        if synced {
            accent_sec
        } else {
            ctx.theme.control_rest
        },
    );
    let badge_ink = if synced {
        pick_readable_ink_color(accent_sec)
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

    // Bottom row: CPU & RAM micro progress gauges showing AccentPrimary + AccentSecondary live
    let track_bg = if is_light {
        Color::rgba(15, 23, 42, 0.12)
    } else {
        Color::rgba(255, 255, 255, 0.14)
    };
    let cpu_frac = (f32::from(ctx.state.preview.cpu_percent) / 100.0).clamp(0.15, 1.0);
    let ram_frac = (f32::from(ctx.state.preview.ram_percent) / 100.0).clamp(0.15, 1.0);
    let bar_x = card.x + 14.0;
    let bar_w = 66.0_f32;
    let row_y = card.y + 27.0;
    ctx.painter.draw_text_role(
        &format!("CPU %{}", ctx.state.preview.cpu_percent),
        RectF::new(bar_x, row_y - 2.0, bar_w, 12.0),
        TypeRole::MicroBadge,
        text_sec,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let cpu_tr = RectF::new(bar_x, row_y + 11.0, bar_w, 4.0);
    ctx.painter.fill_rounded_rect(cpu_tr, 2.0, track_bg);
    ctx.painter.fill_rounded_rect(
        RectF::new(cpu_tr.x, cpu_tr.y, cpu_tr.w * cpu_frac, cpu_tr.h),
        2.0,
        accent_pri,
    );

    let ram_x = bar_x + bar_w + 10.0;
    ctx.painter.draw_text_role(
        &format!("RAM %{}", ctx.state.preview.ram_percent),
        RectF::new(ram_x, row_y - 2.0, bar_w, 12.0),
        TypeRole::MicroBadge,
        text_sec,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let ram_tr = RectF::new(ram_x, row_y + 11.0, bar_w, 4.0);
    ctx.painter.fill_rounded_rect(ram_tr, 2.0, track_bg);
    ctx.painter.fill_rounded_rect(
        RectF::new(ram_tr.x, ram_tr.y, ram_tr.w * ram_frac, ram_tr.h),
        2.0,
        accent_sec,
    );
}

/// Renders the Live Preview Stage top-left desktop clock glance, metadata pill, and top-right WCAG pill.
pub(crate) fn draw_stage_overlay_badges(
    ctx: &mut PageCtx<'_, '_>,
    stage: RectF,
    dock_spec: &DockStyleSpec,
    island_spec: &IslandStyleSpec,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let hero_ink = if is_light {
        Color::from_hex("#1E293B").with_alpha(0.86)
    } else {
        Color::from_hex("#F8FAFC").with_alpha(0.92)
    };
    let sub_ink = if is_light {
        Color::from_hex("#334155").with_alpha(0.82)
    } else {
        Color::from_hex("#E2E8F0").with_alpha(0.82)
    };
    ctx.painter.draw_text_role(
        &ctx.state.preview.clock_hhmmss[..5],
        RectF::new(stage.x + 18.0, stage.y + 36.0, 110.0, 22.0),
        TypeRole::SectionTitle,
        hero_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let wx = format!(
        "{} · {}",
        ctx.state.preview.weather_city, ctx.state.preview.weather_temp
    );
    ctx.painter.draw_text_role(
        &wx,
        RectF::new(stage.x + 18.0, stage.y + 57.0, 140.0, 15.0),
        TypeRole::ChipSecondary,
        sub_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let pill_bg = if is_light {
        Color::rgba(255, 255, 255, 0.84)
    } else {
        Color::rgba(15, 23, 42, 0.74)
    };
    let isl_half_w = match island_spec.shape {
        IslandSilhouetteShape::SlimBar => 300.0_f32.min(stage.w * 0.42) * 0.5,
        IslandSilhouetteShape::EdgeHairline => 92.0,
        IslandSilhouetteShape::SplitPills => 143.0,
        _ => 256.0_f32.min(stage.w * 0.36) * 0.5,
    };
    let meta_pill = RectF::new(
        stage.x + 12.0,
        stage.y + 10.0,
        (stage.w * 0.5 - isl_half_w - 20.0).clamp(150.0, 256.0),
        22.0,
    );
    ctx.painter.fill_rounded_rect(meta_pill, 7.0, pill_bg);
    ctx.painter
        .stroke_rounded_rect(meta_pill, 7.0, ctx.theme.border_subtle, 1.0, false);
    let meta_text = format!(
        "{} · {} · {}",
        ctx.theme.display_name,
        dock_arch_name_tr(dock_spec.id),
        dock_bar_layout_name_tr(&ctx.state.dock_bar_layout)
    );
    ctx.painter.draw_text_role(
        &meta_text,
        meta_pill.inset(8.0, 0.0),
        TypeRole::ChipSecondary,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let wcag_pill = RectF::new(stage.right() - 134.0, stage.y + 10.0, 122.0, 22.0);
    ctx.painter.fill_rounded_rect(wcag_pill, 7.0, pill_bg);
    let wcag_col = if wcag.passes_v9_contract {
        ctx.theme.state_success
    } else {
        ctx.theme.state_warning
    };
    ctx.painter
        .stroke_rounded_rect(wcag_pill, 7.0, wcag_col, 1.1, false);
    ctx.painter
        .fill_circle(wcag_pill.x + 11.0, wcag_pill.center_y(), 3.2, wcag_col);
    ctx.painter.draw_text_role(
        &wcag.studio_badge_text(),
        RectF::new(
            wcag_pill.x + 18.0,
            wcag_pill.y,
            wcag_pill.w - 22.0,
            wcag_pill.h,
        ),
        TypeRole::MicroBadge,
        ctx.theme.text_primary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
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
