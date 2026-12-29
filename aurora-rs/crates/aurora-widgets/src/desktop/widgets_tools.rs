//! Audio, Market & AI Desktop Widgets:
//! - `audio-mixer`: Per-app monogram pills, muted coral indicators, and tactile sliders.
//! - `market`: Currency/crypto symbol badges (`$`, `€`, `₿`), tabular rates & colored delta pills.
//! - `local-ai`: Live Ollama / LM Studio glowing status LEDs, model pills & `t/s` throughput pill.
//! - `ai-quota`: Branded provider pills (`CL`, `CX`, `GM`, `CP`, `OC`), segmented 10-block
//!   precision quota meters, reset/updated pills, and honest source tags!

use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_segmented_bar;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_tools_styles::{
    ai_provider_brand, paint_ai_quota_variant, paint_audio_mixer_variant, paint_local_ai_variant,
    paint_market_variant,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![
        Box::new(AudioMixerDesktopWidget),
        Box::new(MarketDesktopWidget),
        Box::new(LocalAiDesktopWidget),
        Box::new(AiQuotaDesktopWidget),
    ]
}

struct AudioMixerDesktopWidget;
impl DesktopWidget for AudioMixerDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "audio-mixer",
            title_tr: "Ses Mikseri",
            title_en: "Audio Mixer",
            variants: &["default", "studio-faders", "compact"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::AUDIO,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Ses Mikseri"
            } else {
                "Audio Mixer"
            },
            Some(&format!("Ana {}%", d.audio.master_volume_percent)),
        );
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("audio-mixer", &ctx.instance.variant);
        if paint_audio_mixer_variant(p, tc, ctx, d, body, variant, accent) {
            return;
        }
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
            return;
        }
        for (i, app) in d.audio.app_sessions.iter().take(3).enumerate() {
            let y = body.y + i as f32 * 40.0;
            let badge = RectF::new(body.x, y, 18.0, 17.0);
            let badge_col = if app.is_muted {
                ctx.theme.state_warning
            } else {
                accent
            };
            p.fill_rounded_rect(badge, 5.0, badge_col.with_alpha(0.22));
            let initial: String = app.display_name.chars().take(1).collect();
            p.draw_text_role(
                &initial,
                badge,
                TypeRole::MicroBadge,
                badge_col,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &app.display_name,
                RectF::new(body.x + 24.0, y, body.w * 0.56, 17.0),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let vol_lbl = if app.is_muted {
                "Sessiz".to_string()
            } else {
                format!("{}%", app.volume_percent)
            };
            p.draw_text_role(
                &vol_lbl,
                RectF::new(body.x + body.w * 0.65, y, body.w * 0.35, 17.0),
                TypeRole::ControlNumeric,
                if app.is_muted {
                    ctx.theme.state_warning
                } else {
                    ctx.theme.text_secondary
                },
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_slider(
                RectF::new(body.x, y + 19.0, body.w, 14.0),
                f32::from(app.volume_percent) / 100.0,
                if app.is_muted {
                    InteractionState::Disabled
                } else {
                    InteractionState::Default
                },
                ctx.theme,
            );
        }
    }
}

struct MarketDesktopWidget;
impl DesktopWidget for MarketDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "market",
            title_tr: "Piyasa ve Döviz",
            title_en: "Market & FX",
            variants: &["default", "ticker-strip", "spark-cards"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::HardwareDial,
            demand: WidgetDemand::MARKET,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Piyasa ve Döviz"
            } else {
                "Markets"
            },
            Some(&d.market.updated_at_hhmm),
        );
        let variant = normalize_desktop_widget_variant("market", &ctx.instance.variant);
        if paint_market_variant(p, tc, ctx, d, body, variant) {
            return;
        }
        let btc_up = d.market.btc_change_24h >= 0.0;
        let btc_col = if !d.market.valid {
            ctx.theme.text_muted
        } else if btc_up {
            ctx.theme.state_success
        } else {
            ctx.theme.state_danger
        };
        let rows = [
            (
                "$",
                "USD / TRY",
                if d.market.usd_try > 0.0 {
                    format!("{:.2} ₺", d.market.usd_try)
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
                "€",
                "EUR / TRY",
                if d.market.eur_try > 0.0 {
                    format!("{:.2} ₺", d.market.eur_try)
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
                "₿",
                "BTC / USD",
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
        for (i, (sym, lbl, val, delta, col)) in rows.iter().enumerate() {
            let y = body.y + i as f32 * 38.0;
            if i > 0 {
                p.draw_hairline_divider(
                    body.x,
                    y - 4.0,
                    body.right(),
                    y - 4.0,
                    ctx.theme,
                    ctx.dpi_scale,
                );
            }
            let badge = RectF::new(body.x, y + 4.0, 22.0, 22.0);
            p.fill_rounded_rect(badge, 6.0, col.with_alpha(0.20));
            p.draw_text_role(
                sym,
                badge,
                TypeRole::ControlNumeric,
                *col,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                lbl,
                RectF::new(badge.right() + 8.0, y + 4.0, 92.0, 22.0),
                TypeRole::RowTitle,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let pill = RectF::new(body.right() - 48.0, y + 6.0, 48.0, 18.0);
            p.fill_rounded_rect(pill, 9.0, col.with_alpha(0.18));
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
            p.draw_text_role(
                val,
                RectF::new(
                    body.x + 116.0,
                    y + 4.0,
                    (pill.x - body.x - 122.0).max(44.0),
                    22.0,
                ),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

struct LocalAiDesktopWidget;
impl DesktopWidget for LocalAiDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "local-ai",
            title_tr: "Yerel AI Sunucu",
            title_en: "Local AI",
            variants: &["status", "models", "vram-gauge"],
            default_variant: "status",
            default_skin: DesktopWidgetSkin::HardwareDial,
            demand: WidgetDemand::LOCAL_AI,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let tag_str = if d.local_ai_tps > 0.0 {
            format!("{:.1} t/s", d.local_ai_tps)
        } else if d.local_ai.ollama_running || d.local_ai.lmstudio_running {
            "Canlı".into()
        } else {
            "Kapalı".into()
        };
        let body = draw_card_header(p, tc, ctx, inner, "Ollama & LM Studio", Some(&tag_str));
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("local-ai", &ctx.instance.variant);
        let _ = paint_local_ai_variant(p, tc, ctx, d, body, variant, accent);
    }
}

struct AiQuotaDesktopWidget;
impl DesktopWidget for AiQuotaDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "ai-quota",
            title_tr: "AI Kota Merkezi",
            title_en: "AI Quota Hub",
            variants: &["default", "bars", "radial-hub", "compact-strip"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::HardwareDial,
            demand: WidgetDemand::AI_QUOTA,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "AI Kota Merkezi"
            } else {
                "AI Quota Hub"
            },
            Some(&format!("{} sağlayıcı", d.ai_providers.len())),
        );
        let variant = normalize_desktop_widget_variant("ai-quota", &ctx.instance.variant);
        if d.ai_providers.is_empty() {
            p.draw_text_role(
                if ctx.locale_tr {
                    "Sağlayıcı yapılandırılmadı · Stüdyo > AI Kota"
                } else {
                    "No providers configured · Studio > AI Quota"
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
            return;
        }
        if paint_ai_quota_variant(p, tc, ctx, d, body, variant) {
            return;
        }
        for (i, prov) in d.ai_providers.iter().take(4).enumerate() {
            let y = body.y + i as f32 * 36.0;
            let (mono, col) = ai_provider_brand(
                &prov.provider,
                ctx.theme.is_high_contrast,
                ctx.theme.accent_primary,
            );

            let badge = RectF::new(body.x, y + 2.0, 24.0, 24.0);
            p.fill_rounded_rect(badge, 6.5, col);
            p.draw_text_role(
                mono,
                badge,
                TypeRole::MicroBadge,
                pick_readable_ink_color(col),
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );

            let tx = badge.right() + 8.0;
            let tw = (body.right() - tx).max(64.0);
            p.draw_text_role(
                &prov.display_name,
                RectF::new(tx, y, 76.0, 15.0),
                TypeRole::ChipPrimary,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            // Honest source badge pill (`CLI Log` / `API Canlı` / `Sayaç`)
            let src_pill = RectF::new(tx + 74.0, y, 56.0, 15.0);
            p.fill_rounded_rect(src_pill, 7.5, ctx.theme.control_rest);
            p.draw_text_role(
                &prov.source_badge,
                src_pill,
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            // Updated/reset pill & tabular remaining %
            p.draw_text_role(
                &prov.updated_at_hhmm,
                RectF::new(tx + tw - 84.0, y, 42.0, 15.0),
                TypeRole::MicroBadge,
                ctx.theme.text_muted,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{}%", prov.remaining_percent),
                RectF::new(tx + tw - 40.0, y, 40.0, 15.0),
                TypeRole::ChipNumeric,
                col,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );

            // Segmented 12-block precision quota meter
            draw_segmented_bar(
                p,
                RectF::new(tx, y + 19.0, tw, 6.0),
                f32::from(prov.remaining_percent) / 100.0,
                12,
                col,
                ctx.theme.surface3.with_alpha(0.72),
            );
        }
    }
}
