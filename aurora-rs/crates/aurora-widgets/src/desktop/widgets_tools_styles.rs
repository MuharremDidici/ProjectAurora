//! Additional museum-grade Desktop Tools styles (Part A: `ai-quota` & `local-ai`).
//! Part B (`audio-mixer` & `market`) lives in [`crate::desktop::widgets_tools_styles_b`].

use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_radial_gauge_istat;
pub(crate) use crate::desktop::widgets_tools_styles_b::{
    paint_audio_mixer_variant, paint_market_variant,
};
use crate::traits::DesktopRenderContext;

pub(crate) fn ai_provider_brand(provider: &str, hc: bool, accent: Color) -> (&'static str, Color) {
    let (mono, hex) = match provider {
        "claude" => ("CL", "#D97757"),
        "codex" => ("CX", "#10B981"),
        "gemini" => ("GM", "#38BDF8"),
        "copilot" => ("CP", "#818CF8"),
        "opencode" => ("OC", "#14B8A6"),
        "cursor" => ("CR", "#A78BFA"),
        "deepseek" => ("DS", "#3B82F6"),
        "openai" => ("OA", "#22C55E"),
        "anthropic" => ("AN", "#F59E0B"),
        _ => ("AI", "#38BDF8"),
    };
    (mono, if hc { accent } else { Color::from_hex(hex) })
}

pub(crate) fn paint_ai_quota_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
) -> bool {
    match variant {
        "bars" => {
            let row_h = (body.h / 4.0).clamp(28.0, 38.0);
            for (i, prov) in d.ai_providers.iter().take(4).enumerate() {
                let y = body.y + i as f32 * row_h;
                let (_, col) = ai_provider_brand(
                    &prov.provider,
                    ctx.theme.is_high_contrast,
                    ctx.theme.accent_primary,
                );
                p.draw_text_role(
                    &prov.display_name,
                    RectF::new(body.x, y, 86.0, 15.0),
                    TypeRole::ChipPrimary,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    &format!("{} · {}%", prov.plan_name, prov.remaining_percent),
                    RectF::new(body.x + 88.0, y, (body.w - 88.0).max(40.0), 15.0),
                    TypeRole::ControlNumeric,
                    col,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let bar = RectF::new(body.x, y + 18.0, body.w, 8.0);
                p.fill_rounded_rect(bar, 4.0, ctx.theme.surface3.with_alpha(0.75));
                let fw = (bar.w * f32::from(prov.remaining_percent) / 100.0).max(6.0);
                p.fill_rounded_rect(RectF::new(bar.x, bar.y, fw, bar.h), 4.0, col);
            }
            true
        }
        "radial-hub" => {
            let count = d.ai_providers.len().clamp(1, 4);
            let cw = body.w / count as f32;
            let rad = 26.0_f32.min(cw * 0.36);
            let cy = body.y + rad + 12.0;
            for (i, prov) in d.ai_providers.iter().take(count).enumerate() {
                let cx = body.x + cw * (i as f32 + 0.5);
                let (mono, col) = ai_provider_brand(
                    &prov.provider,
                    ctx.theme.is_high_contrast,
                    ctx.theme.accent_primary,
                );
                p.draw_progress_ring(
                    cx,
                    cy,
                    rad,
                    5.2,
                    f32::from(prov.remaining_percent) / 100.0,
                    col.with_alpha(0.18),
                    col,
                );
                p.draw_text_role(
                    mono,
                    RectF::new(cx - rad, cy - 9.0, rad * 2.0, 18.0),
                    TypeRole::ChipPrimary,
                    ctx.theme.text_primary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    &format!("{}%", prov.remaining_percent),
                    RectF::new(cx - cw * 0.46, cy + rad + 6.0, cw * 0.92, 16.0),
                    TypeRole::ChipNumeric,
                    col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    &prov.display_name,
                    RectF::new(cx - cw * 0.48, cy + rad + 22.0, cw * 0.96, 14.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_secondary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "compact-strip" => {
            let cols = 2usize;
            let gap = 7.0;
            let cw = (body.w - gap) / cols as f32;
            let rh = ((body.h - gap * 2.0) / 3.0).clamp(28.0, 42.0);
            for (i, prov) in d.ai_providers.iter().take(6).enumerate() {
                let c = (i % cols) as f32;
                let r = (i / cols) as f32;
                let cell = RectF::new(body.x + c * (cw + gap), body.y + r * (rh + gap), cw, rh);
                let (mono, col) = ai_provider_brand(
                    &prov.provider,
                    ctx.theme.is_high_contrast,
                    ctx.theme.accent_primary,
                );
                p.fill_rounded_rect(cell, 8.0, ctx.theme.control_rest);
                p.stroke_rounded_rect(cell, 8.0, ctx.theme.border_subtle, 0.85, false);
                let b = RectF::new(cell.x + 6.0, cell.center_y() - 9.0, 20.0, 18.0);
                p.fill_rounded_rect(b, 5.0, col);
                p.draw_text_role(
                    mono,
                    b,
                    TypeRole::MicroBadge,
                    pick_readable_ink_color(col),
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    &prov.display_name,
                    RectF::new(
                        b.right() + 6.0,
                        cell.y + 3.0,
                        (cell.w - 64.0).max(20.0),
                        cell.h - 6.0,
                    ),
                    TypeRole::Control,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    &format!("{}%", prov.remaining_percent),
                    RectF::new(cell.right() - 36.0, cell.y + 3.0, 31.0, cell.h - 6.0),
                    TypeRole::ControlNumeric,
                    col,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        _ => false,
    }
}

pub(crate) fn paint_local_ai_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
) -> bool {
    match variant {
        "models" => {
            let mut models: Vec<(&str, &str, bool)> = Vec::new();
            for m in d.local_ai.ollama_models.iter().take(2) {
                models.push((m.as_str(), "Ollama", d.local_ai.ollama_running));
            }
            for m in d.local_ai.lmstudio_models.iter().take(2) {
                models.push((m.as_str(), "LM Studio", d.local_ai.lmstudio_running));
            }
            if models.is_empty() {
                p.draw_text_role(
                    if ctx.locale_tr {
                        "Aktif yerel model yok · Ollama / LM Studio kapalı"
                    } else {
                        "No active local models · Ollama / LM Studio stopped"
                    },
                    body,
                    TypeRole::Caption,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                return true;
            }
            let row_h = (body.h / models.len().clamp(1, 3) as f32).clamp(28.0, 36.0);
            for (i, &(model, host, up)) in models.iter().take(3).enumerate() {
                let card = RectF::new(body.x, body.y + i as f32 * row_h, body.w, row_h - 5.0);
                p.fill_rounded_rect(card, 7.0, ctx.theme.control_rest);
                p.stroke_rounded_rect(card, 7.0, ctx.theme.border_subtle, 0.85, false);
                let col = if up {
                    ctx.theme.state_success
                } else {
                    ctx.theme.text_muted
                };
                p.fill_circle(card.x + 11.0, card.center_y(), 3.2, col);
                p.draw_text_role(
                    model,
                    RectF::new(card.x + 20.0, card.y, (card.w - 86.0).max(30.0), card.h),
                    TypeRole::ControlNumeric,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let tag = RectF::new(card.right() - 62.0, card.center_y() - 8.5, 56.0, 17.0);
                p.fill_rounded_rect(tag, 8.5, accent.with_alpha(0.16));
                p.draw_text_role(
                    host,
                    tag,
                    TypeRole::MicroBadge,
                    accent,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "vram-gauge" => {
            let vram_frac = (d.gpu.vram_used_gb / d.gpu.vram_total_gb.max(1.0)).clamp(0.0, 1.0);
            let r = 36.0_f32.min(body.h * 0.42);
            let cx = body.x + r + 10.0;
            let cy = body.center_y();
            draw_radial_gauge_istat(
                p,
                tc,
                cx,
                cy,
                r,
                vram_frac,
                accent,
                &format!("{:.1}G", d.gpu.vram_used_gb),
                "VRAM",
                ctx.theme,
                ctx.dpi_scale,
            );
            let tx = cx + r + 18.0;
            let tw = (body.right() - tx).max(72.0);
            let tps_lbl = if d.local_ai_tps > 0.0 {
                format!("{:.1} t/s", d.local_ai_tps)
            } else if d.local_ai.ollama_running || d.local_ai.lmstudio_running {
                "Canlı".into()
            } else {
                "Kapalı".into()
            };
            p.draw_text_role(
                &tps_lbl,
                RectF::new(tx, body.y + 8.0, tw, 28.0),
                TypeRole::WidgetMetric,
                if d.local_ai.ollama_running || d.local_ai.lmstudio_running {
                    ctx.theme.state_success
                } else {
                    ctx.theme.text_muted
                },
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let gpu_lbl = if d.gpu.name.is_empty() {
                format!("VRAM {:.0} GB", d.gpu.vram_total_gb)
            } else {
                format!("{} · {:.0} GB", d.gpu.name, d.gpu.vram_total_gb)
            };
            p.draw_text_role(
                &gpu_lbl,
                RectF::new(tx, body.y + 38.0, tw, 15.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let st_txt = format!(
                "Ollama: {} · LM: {}",
                if d.local_ai.ollama_running {
                    "ON"
                } else {
                    "OFF"
                },
                if d.local_ai.lmstudio_running {
                    "ON"
                } else {
                    "OFF"
                }
            );
            p.draw_text_role(
                &st_txt,
                RectF::new(tx, body.bottom() - 20.0, tw, 16.0),
                TypeRole::MicroBadge,
                ctx.theme.text_muted,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            true
        }
        _ => {
            let rows = [
                (
                    "Ollama",
                    d.local_ai.ollama_running,
                    d.local_ai
                        .ollama_models
                        .first()
                        .map(String::as_str)
                        .unwrap_or("Beklemede"),
                ),
                (
                    "LM Studio",
                    d.local_ai.lmstudio_running,
                    d.local_ai
                        .lmstudio_models
                        .first()
                        .map(String::as_str)
                        .unwrap_or("Beklemede"),
                ),
            ];
            for (i, (srv, up, model)) in rows.iter().enumerate() {
                let y = body.y + i as f32 * 48.0;
                let card = RectF::new(body.x, y, body.w, 42.0);
                p.fill_rounded_rect(card, 9.0, ctx.theme.control_rest);
                let led = if *up {
                    ctx.theme.state_success
                } else {
                    ctx.theme.text_muted
                };
                p.fill_circle(card.x + 14.0, card.center_y(), 6.0, led.with_alpha(0.24));
                p.fill_circle(card.x + 14.0, card.center_y(), 3.4, led);
                p.draw_text_role(
                    srv,
                    RectF::new(card.x + 26.0, card.y + 5.0, card.w - 92.0, 16.0),
                    TypeRole::ChipPrimary,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    model,
                    RectF::new(card.x + 26.0, card.y + 21.0, card.w - 34.0, 15.0),
                    TypeRole::ControlNumeric,
                    ctx.theme.text_secondary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let st_pill = RectF::new(card.right() - 56.0, card.y + 6.0, 48.0, 16.0);
                p.fill_rounded_rect(st_pill, 8.0, led.with_alpha(0.18));
                p.draw_text_role(
                    if *up { "Canlı" } else { "Kapalı" },
                    st_pill,
                    TypeRole::MicroBadge,
                    led,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
    }
}
