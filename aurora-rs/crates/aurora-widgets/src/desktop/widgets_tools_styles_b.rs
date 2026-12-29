//! Additional museum-grade Desktop Tools styles (Part B: `audio-mixer` & `market`).

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_input::DesktopWidgetAction;
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::DesktopRenderContext;

pub(crate) fn hit_test_audio_mixer(
    body: RectF,
    variant: &str,
    x_dip: f32,
    y_dip: f32,
    audio_sessions: &[(u32, u8)],
) -> Option<DesktopWidgetAction> {
    if y_dip < body.y {
        return None;
    }
    if normalize_desktop_widget_variant("audio-mixer", variant) == "studio-faders" {
        let count = audio_sessions.len().clamp(1, 3);
        let col = (((x_dip - body.x) / (body.w / count as f32).max(1.0)).floor() as usize)
            .min(count.saturating_sub(1));
        let pid = audio_sessions
            .get(col)
            .map(|(p, _)| *p)
            .unwrap_or((col as u32) + 1);
        let vol = (1.0 - ((y_dip - (body.y + 22.0)) / (body.h - 46.0).max(1.0))).clamp(0.0, 1.0);
        return Some(DesktopWidgetAction::AudioSetAppVolume { pid, vol });
    }
    let row = ((y_dip - body.y) / 40.0).floor() as usize;
    if row < 3 {
        let pid = audio_sessions
            .get(row)
            .map(|(p, _)| *p)
            .unwrap_or((row as u32) + 1);
        let vol = ((x_dip - body.x) / body.w.max(1.0)).clamp(0.0, 1.0);
        Some(DesktopWidgetAction::AudioSetAppVolume { pid, vol })
    } else {
        None
    }
}

pub(crate) fn paint_audio_mixer_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
) -> bool {
    match variant {
        "studio-faders" => {
            if d.audio.app_sessions.is_empty() {
                p.draw_text_role(
                    if ctx.locale_tr {
                        "Aktif ses uygulaması yok"
                    } else {
                        "No active audio apps"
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
            let count = d.audio.app_sessions.len().clamp(1, 3);
            let gap = 10.0;
            let cw = (body.w - gap * (count as f32 - 1.0)) / count as f32;
            for (i, app) in d.audio.app_sessions.iter().take(count).enumerate() {
                let x = body.x + i as f32 * (cw + gap);
                let ch = RectF::new(x, body.y, cw, body.h);
                p.fill_rounded_rect(ch, 9.0, ctx.theme.surface_recessed.with_alpha(0.38));
                p.stroke_rounded_rect(ch, 9.0, ctx.theme.border_subtle, 0.85, false);

                let col = if app.is_muted {
                    ctx.theme.state_warning
                } else {
                    accent
                };
                p.draw_text_role(
                    &format!("{}%", app.volume_percent),
                    RectF::new(ch.x + 2.0, ch.y + 4.0, ch.w - 4.0, 14.0),
                    TypeRole::MicroBadge,
                    col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let rail_top = ch.y + 22.0;
                let rail_h = (ch.h - 46.0).max(34.0);
                let rcx = ch.center_x();
                let rail = RectF::new(rcx - 3.0, rail_top, 6.0, rail_h);
                p.fill_rounded_rect(rail, 3.0, ctx.theme.surface3);
                let frac = f32::from(app.volume_percent) / 100.0;
                let fill_h = (rail_h * frac).max(4.0);
                p.fill_rounded_rect(
                    RectF::new(rail.x, rail.bottom() - fill_h, rail.w, fill_h),
                    3.0,
                    col,
                );
                for tick in 0..5 {
                    let ty = rail_top + (tick as f32 / 4.0) * rail_h;
                    p.draw_line(
                        rcx - 12.0,
                        ty,
                        rcx - 6.0,
                        ty,
                        ctx.theme.text_muted.with_alpha(0.45),
                        0.9,
                        false,
                    );
                    p.draw_line(
                        rcx + 6.0,
                        ty,
                        rcx + 12.0,
                        ty,
                        ctx.theme.text_muted.with_alpha(0.45),
                        0.9,
                        false,
                    );
                }
                let cap_y = (rail.bottom() - fill_h).clamp(rail_top + 4.0, rail.bottom() - 4.0);
                let cap = RectF::new(rcx - 11.0, cap_y - 4.5, 22.0, 9.0);
                p.fill_rounded_rect(cap, 3.0, ctx.theme.text_primary);
                p.draw_line(
                    cap.x + 4.0,
                    cap.center_y(),
                    cap.right() - 4.0,
                    cap.center_y(),
                    col,
                    1.4,
                    false,
                );

                p.draw_text_role(
                    &app.display_name,
                    RectF::new(ch.x + 3.0, ch.bottom() - 19.0, ch.w - 6.0, 15.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_primary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "compact" => {
            if d.audio.app_sessions.is_empty() {
                p.draw_text_role(
                    if ctx.locale_tr {
                        "Aktif ses uygulaması yok"
                    } else {
                        "No active audio apps"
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
            let row_h = (body.h / 3.0).clamp(24.0, 36.0);
            for (i, app) in d.audio.app_sessions.iter().take(3).enumerate() {
                let y = body.y + i as f32 * row_h;
                let col = if app.is_muted {
                    ctx.theme.state_warning
                } else {
                    accent
                };
                p.draw_text_role(
                    &app.display_name,
                    RectF::new(body.x, y, 76.0, row_h),
                    TypeRole::Control,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let bar = RectF::new(
                    body.x + 80.0,
                    y + row_h * 0.5 - 3.5,
                    (body.w - 122.0).max(32.0),
                    7.0,
                );
                p.fill_rounded_rect(bar, 3.5, ctx.theme.surface3);
                p.fill_rounded_rect(
                    RectF::new(
                        bar.x,
                        bar.y,
                        (bar.w * f32::from(app.volume_percent) / 100.0).max(4.0),
                        bar.h,
                    ),
                    3.5,
                    col,
                );
                p.draw_text_role(
                    &format!("{}%", app.volume_percent),
                    RectF::new(body.right() - 38.0, y, 38.0, row_h),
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

pub(crate) fn paint_market_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
) -> bool {
    let btc_up = d.market.btc_change_24h >= 0.0;
    let btc_col = if !d.market.valid {
        ctx.theme.text_muted
    } else if btc_up {
        ctx.theme.state_success
    } else {
        ctx.theme.state_danger
    };
    let items: [(&str, String, String, Color); 3] = [
        (
            "USD",
            if d.market.usd_try > 0.0 {
                format!("{:.2}₺", d.market.usd_try)
            } else {
                "—".into()
            },
            if d.market.usd_try > 0.0 {
                "TRY".into()
            } else {
                "—".into()
            },
            Color::from_hex("#22C55E"),
        ),
        (
            "EUR",
            if d.market.eur_try > 0.0 {
                format!("{:.2}₺", d.market.eur_try)
            } else {
                "—".into()
            },
            if d.market.eur_try > 0.0 {
                "TRY".into()
            } else {
                "—".into()
            },
            Color::from_hex("#38BDF8"),
        ),
        (
            "BTC",
            if d.market.btc_usd > 0.0 {
                format!("${:.0}", d.market.btc_usd)
            } else {
                "—".into()
            },
            if d.market.btc_usd > 0.0 {
                format!("{:+.1}%", d.market.btc_change_24h)
            } else {
                "—".into()
            },
            btc_col,
        ),
    ];

    match variant {
        "ticker-strip" => {
            let gap = 7.0;
            let cw = (body.w - gap * 2.0) / 3.0;
            for (i, (sym, val, delta, col)) in items.iter().enumerate() {
                let card = RectF::new(
                    body.x + i as f32 * (cw + gap),
                    body.y + 4.0,
                    cw,
                    (body.h - 8.0).max(76.0),
                );
                p.fill_rounded_rect(card, 10.0, ctx.theme.control_rest);
                p.stroke_rounded_rect(card, 10.0, col.with_alpha(0.40), 0.9, false);
                p.draw_text_role(
                    sym,
                    RectF::new(card.x + 6.0, card.y + 8.0, card.w - 12.0, 16.0),
                    TypeRole::SectionKicker,
                    *col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    val,
                    RectF::new(card.x + 4.0, card.center_y() - 12.0, card.w - 8.0, 22.0),
                    TypeRole::ChipNumeric,
                    ctx.theme.text_primary,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let pill = RectF::new(card.center_x() - 24.0, card.bottom() - 24.0, 48.0, 17.0);
                p.fill_rounded_rect(pill, 8.5, col.with_alpha(0.18));
                p.draw_text_role(
                    delta,
                    pill,
                    TypeRole::MicroBadge,
                    *col,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "spark-cards" => {
            let row_h = (body.h / 3.0).clamp(30.0, 40.0);
            for (i, (sym, val, delta, col)) in items.iter().enumerate() {
                let y = body.y + i as f32 * row_h;
                p.draw_text_role(
                    sym,
                    RectF::new(body.x, y + 6.0, 40.0, 18.0),
                    TypeRole::ChipPrimary,
                    *col,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    if d.market.valid {
                        d.market.updated_at_hhmm.as_str()
                    } else {
                        "Çevrimdışı"
                    },
                    RectF::new(body.x + 44.0, y + 6.0, (body.w - 154.0).max(36.0), 18.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    val,
                    RectF::new(body.right() - 106.0, y + 6.0, 62.0, 18.0),
                    TypeRole::ChipNumeric,
                    ctx.theme.text_primary,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    delta,
                    RectF::new(body.right() - 42.0, y + 7.0, 42.0, 16.0),
                    TypeRole::MicroBadge,
                    *col,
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
