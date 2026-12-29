//! Dedicated 9 AI Quota Provider Dock/Island Widgets:
//! `ai-claude`, `ai-codex`, `ai-gemini`, `ai-copilot`, `ai-opencode`,
//! `ai-cursor`, `ai-deepseek`, `ai-openai`, `ai-anthropic`.
//!
//! Each chip shrinks cleanly to monogram badge + remaining `%` and expands on hover/click.

use aurora_core::Color;
use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::paint_ai_provider_chip;
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    AI_PROVIDER_SPECS
        .iter()
        .copied()
        .map(|spec| -> Box<dyn DockWidget> { Box::new(AiProviderDockWidget(spec)) })
        .collect()
}

#[derive(Clone, Copy)]
struct AiProviderSpec {
    widget_id: &'static str,
    provider_key: &'static str,
    monogram: &'static str,
    title_tr: &'static str,
    title_en: &'static str,
    brand_hex: &'static str,
}

const AI_PROVIDER_SPECS: [AiProviderSpec; 9] = [
    AiProviderSpec {
        widget_id: "ai-claude",
        provider_key: "claude",
        monogram: "CL",
        title_tr: "Claude Kota",
        title_en: "Claude",
        brand_hex: "#D97757",
    },
    AiProviderSpec {
        widget_id: "ai-codex",
        provider_key: "codex",
        monogram: "CX",
        title_tr: "Codex Kota",
        title_en: "Codex",
        brand_hex: "#10B981",
    },
    AiProviderSpec {
        widget_id: "ai-gemini",
        provider_key: "gemini",
        monogram: "GM",
        title_tr: "Gemini Kota",
        title_en: "Gemini",
        brand_hex: "#38BDF8",
    },
    AiProviderSpec {
        widget_id: "ai-copilot",
        provider_key: "copilot",
        monogram: "CP",
        title_tr: "Copilot Kota",
        title_en: "Copilot",
        brand_hex: "#818CF8",
    },
    AiProviderSpec {
        widget_id: "ai-opencode",
        provider_key: "opencode",
        monogram: "OC",
        title_tr: "OpenCode Kota",
        title_en: "OpenCode",
        brand_hex: "#14B8A6",
    },
    AiProviderSpec {
        widget_id: "ai-cursor",
        provider_key: "cursor",
        monogram: "CR",
        title_tr: "Cursor Kota",
        title_en: "Cursor",
        brand_hex: "#A78BFA",
    },
    AiProviderSpec {
        widget_id: "ai-deepseek",
        provider_key: "deepseek",
        monogram: "DS",
        title_tr: "DeepSeek Kota",
        title_en: "DeepSeek",
        brand_hex: "#3B82F6",
    },
    AiProviderSpec {
        widget_id: "ai-openai",
        provider_key: "openai",
        monogram: "OA",
        title_tr: "OpenAI Kota",
        title_en: "OpenAI",
        brand_hex: "#22C55E",
    },
    AiProviderSpec {
        widget_id: "ai-anthropic",
        provider_key: "anthropic",
        monogram: "AN",
        title_tr: "Anthropic Kota",
        title_en: "Anthropic",
        brand_hex: "#F59E0B",
    },
];

struct AiProviderDockWidget(AiProviderSpec);

impl DockWidget for AiProviderDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: self.0.widget_id,
            title_tr: self.0.title_tr,
            title_en: self.0.title_en,
            category: WidgetCategory::DeveloperAi,
            variants: &["compact-badge", "expanded-bar"],
            default_variant: "expanded-bar",
            icon: IconKind::Sparkles,
            demand: WidgetDemand::AI_QUOTA,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 68.0,
            preferred_width_dip: 126.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        let (rem, plan) = data
            .ai_provider(self.0.provider_key)
            .map(|a| (a.remaining_percent, a.plan_name.as_str()))
            .unwrap_or((0, "Bekleniyor"));
        let badge_col = if ctx.theme.is_high_contrast {
            ctx.theme.accent_primary
        } else {
            Color::from_hex(self.0.brand_hex)
        };
        paint_ai_provider_chip(
            p,
            tc,
            ctx,
            self.0.monogram,
            self.0.title_en,
            plan,
            rem,
            badge_col,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        let snap = data.ai_provider(self.0.provider_key);
        let (rem, used, limit, plan, badge, tokens) = snap
            .map(|a| {
                (
                    a.remaining_percent,
                    a.used_count,
                    a.limit_count,
                    a.plan_name.as_str(),
                    a.source_badge.as_str(),
                    a.tokens_today,
                )
            })
            .unwrap_or((0, 0, 0, "Yapılandırılmadı", "—", 0));
        FlyoutSpec {
            widget_id: self.0.widget_id.into(),
            title: format!("{} · {plan}", self.0.title_en),
            subtitle: format!("Kaynak: {badge}"),
            rows: vec![
                FlyoutRow::accented("Kalan Kota", format!("{rem}%")),
                FlyoutRow::new("Pencere", format!("{used} / {limit}")),
                FlyoutRow::new("Bugün Token", format!("{tokens}")),
            ],
            quick_actions: vec![(
                "+1 Kullanım".into(),
                WidgetAction::BumpAiProvider(self.0.provider_key.into()),
            )],
            preferred_width_dip: 260.0,
        }
    }
}
