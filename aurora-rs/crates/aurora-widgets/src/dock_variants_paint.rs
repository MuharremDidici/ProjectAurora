//! Distinct Direct2D per-variant Dock widget painters (Sliders, Clock, Media)
//! consumed by [`crate::dock_slot_render`].

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_bar_chip, paint_chip_backing, paint_two_line_chip};
use crate::dock_media_paint::paint_dock_media_variant;
use crate::dock_variants_paint_b::{
    paint_battery_variant, paint_mic_compact_led, paint_quick_tools_variant, paint_system_variant,
};
use crate::traits::ChipRenderContext;

/// Paints genuinely distinct Direct2D visuals for variant-aware Dock widgets.
/// Returns `true` if handled directly, or `false` to fall back to `DockWidget::paint_chip`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_dock_widget_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    canonical: &str,
    norm_variant: &str,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    device_generation: u64,
) -> bool {
    match canonical {
        "brightness-slider" => {
            let pct = data.brightness_percent;
            paint_slider_variant(
                p,
                tc,
                ctx,
                norm_variant,
                IconKind::Sun,
                f32::from(pct) / 100.0,
                ctx.theme.state_warning,
                if ctx.locale_tr { "Işık" } else { "Bright" },
                &format!("{pct}%"),
            );
            true
        }
        "volume-slider" => {
            let muted = data.audio.is_master_muted || data.audio.master_volume_percent == 0;
            let pct = data.audio.master_volume_percent;
            let ico = if muted {
                IconKind::Mute
            } else {
                IconKind::Volume
            };
            let col = if muted {
                ctx.theme.state_warning
            } else {
                ctx.theme.accent_primary
            };
            paint_slider_variant(
                p,
                tc,
                ctx,
                norm_variant,
                ico,
                f32::from(pct) / 100.0,
                col,
                if ctx.locale_tr { "Ses" } else { "Vol" },
                &format!("{pct}%"),
            );
            true
        }
        "clock" => {
            paint_clock_variant(p, tc, ctx, norm_variant, data);
            true
        }
        "media" => {
            paint_dock_media_variant(p, tc, ctx, norm_variant, data, atlas, device_generation);
            true
        }
        "system" => {
            paint_system_variant(p, tc, ctx, norm_variant, data);
            true
        }
        "battery" => {
            paint_battery_variant(p, tc, ctx, norm_variant, data);
            true
        }
        "weather" if norm_variant == "compact" => {
            let primary = format!("{:.0}°C", data.weather.temp_c);
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Cloud),
                ctx.theme.state_info,
                &primary,
                None,
                true,
            );
            true
        }
        "mic-privacy" if norm_variant == "compact" => {
            paint_mic_compact_led(p, ctx, data);
            true
        }
        "quick-tools" => {
            paint_quick_tools_variant(p, ctx, norm_variant);
            true
        }
        "ai-quota" if norm_variant == "compact" => {
            let avg = if data.ai_providers.is_empty() {
                100
            } else {
                let sum: u32 = data
                    .ai_providers
                    .iter()
                    .map(|a| u32::from(a.remaining_percent))
                    .sum();
                (sum / data.ai_providers.len() as u32) as u8
            };
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Sparkles),
                ctx.theme.accent_primary,
                &format!("{avg}%"),
                None,
                true,
            );
            true
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_slider_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    variant: &str,
    icon: IconKind,
    fill_0_1: f32,
    bar_color: aurora_core::Color,
    label: &str,
    value: &str,
) {
    let r = ctx.bounds;
    match variant {
        "compact" => {
            paint_two_line_chip(p, tc, ctx, Some(icon), bar_color, value, None, true);
        }
        "pill" => {
            paint_chip_backing(p, ctx);
            let is_light = ctx.theme.color_mode == ColorMode::Light;
            let pill = r.inset(3.0, 5.5);
            let rad = pill.h * 0.5;
            let base_fill = if ctx.theme.is_high_contrast {
                ctx.theme.surface_elevated
            } else if is_light {
                ctx.theme.surface_elevated.with_alpha(0.76)
            } else {
                ctx.theme.surface_elevated.with_alpha(0.62)
            };
            let border_col = if ctx.theme.is_high_contrast {
                ctx.theme.border_strong
            } else if is_light {
                Color::rgba(15, 23, 42, 0.09)
            } else {
                Color::WHITE.with_alpha(0.12)
            };
            // Sleek translucent frosted pill with subtle tinted progress wash (no loud neon block).
            p.fill_rounded_rect(pill, rad, base_fill);
            let clipped = p.push_rounded_clip(pill, rad);
            let fw = (pill.w * fill_0_1.clamp(0.0, 1.0)).max(0.0);
            if fw > 1.0 {
                p.fill_rounded_rect(
                    RectF::new(pill.x, pill.y, fw, pill.h),
                    rad.min(fw * 0.5),
                    bar_color.with_alpha(if is_light { 0.12 } else { 0.16 }),
                );
                p.fill_rounded_rect(
                    RectF::new(pill.x, pill.bottom() - 2.2, fw, 2.2),
                    1.1,
                    bar_color.with_alpha(if is_light { 0.50 } else { 0.62 }),
                );
            }
            if clipped {
                p.pop_rounded_clip();
            }
            p.stroke_rounded_rect(pill, rad, border_col, 0.9, false);
            let ico_col = if matches!(icon, IconKind::Mute) {
                ctx.theme.state_warning
            } else {
                ctx.theme.text_primary
            };
            p.draw_icon(icon, pill.x + 14.0, pill.center_y(), 13.0, ico_col);
            p.draw_text_role(
                value,
                RectF::new(pill.x + 26.0, pill.y, (pill.w - 34.0).max(20.0), pill.h),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        _ => {
            paint_bar_chip(p, tc, ctx, icon, fill_0_1, bar_color, label, value);
            if !ctx.compact {
                let tx = r.x + 28.0;
                let tw = (r.right() - 8.0 - tx).max(20.0);
                let top_y = r.y + ((r.h - 27.0) * 0.5).max(4.0);
                let thumb_x = tx + (tw * fill_0_1.clamp(0.0, 1.0)).clamp(3.0, (tw - 3.0).max(3.0));
                p.fill_circle(thumb_x, top_y + 20.8, 3.5, ctx.theme.text_primary);
                p.stroke_circle(thumb_x, top_y + 20.8, 3.5, bar_color, 1.2, false);
            }
        }
    }
}

fn paint_clock_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    variant: &str,
    data: &WidgetDataSnapshot,
) {
    let r = ctx.bounds;
    let date = if ctx.locale_tr {
        data.date_short_tr.as_str()
    } else {
        data.date_short_en.as_str()
    };
    match variant {
        "minimal" => {
            paint_chip_backing(p, ctx);
            p.draw_text_role(
                &format!("{:02}:{:02}", data.hour, data.minute),
                r.inset(6.0, 0.0),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        "large" => {
            paint_chip_backing(p, ctx);
            p.draw_text_role(
                &format!("{:02}:{:02}", data.hour, data.minute),
                r.inset(4.0, 0.0),
                TypeRole::SectionTitle,
                ctx.theme.text_primary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        "seconds" => {
            let primary = format!("{:02}:{:02}:{:02}", data.hour, data.minute, data.second);
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Clock),
                ctx.theme.accent_primary,
                &primary,
                Some(date),
                true,
            );
        }
        _ => {
            let primary = format!("{:02}:{:02}", data.hour, data.minute);
            paint_two_line_chip(
                p,
                tc,
                ctx,
                Some(IconKind::Clock),
                ctx.theme.accent_primary,
                &primary,
                Some(date),
                true,
            );
        }
    }
}
