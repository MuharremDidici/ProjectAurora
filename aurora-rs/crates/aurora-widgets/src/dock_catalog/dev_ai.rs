//! Developer Dock/Island Widgets (6 widgets):
//! `git-branch`, `wsl-docker`, `port-watch`, `ci-status`, `dev-hash-epoch`, `local-ai-pulse`.

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_status_dot_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(GitBranchWidget),
        Box::new(WslDockerWidget),
        Box::new(PortWatchWidget),
        Box::new(CiStatusWidget),
        Box::new(DevHashEpochWidget),
        Box::new(LocalAiPulseWidget),
    ]
}

struct GitBranchWidget;
impl DockWidget for GitBranchWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "git-branch",
            title_tr: "Git Dalı",
            title_en: "Git Branch",
            category: WidgetCategory::DeveloperAi,
            variants: &["repo-branch"],
            default_variant: "repo-branch",
            icon: IconKind::Layers,
            demand: WidgetDemand::DEV_WORKSPACE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 82.0,
            preferred_width_dip: 136.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let branch = if d.git.branch.is_empty() {
            "Repo yok"
        } else {
            d.git.branch.as_str()
        };
        let dirty = if d.git.branch.is_empty() {
            "—".into()
        } else if d.git.dirty_files > 0 {
            format!("*{} ↑{}", d.git.dirty_files, d.git.ahead)
        } else {
            "Temiz".into()
        };
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            if d.git.dirty_files > 0 {
                ctx.theme.state_warning
            } else if d.git.branch.is_empty() {
                ctx.theme.text_muted
            } else {
                ctx.theme.state_success
            },
            branch,
            Some(&dirty),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "git-branch".into(),
            title: d.git.repo_name.clone(),
            subtitle: format!("branch: {}", d.git.branch),
            rows: vec![
                FlyoutRow::new("Değişen", format!("{} dosya", d.git.dirty_files)),
                FlyoutRow::new("Senkron", format!("↑{} ↓{}", d.git.ahead, d.git.behind)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
}

struct WslDockerWidget;
impl DockWidget for WslDockerWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "wsl-docker",
            title_tr: "WSL & Docker",
            title_en: "WSL & Docker",
            category: WidgetCategory::DeveloperAi,
            variants: &["pulse"],
            default_variant: "pulse",
            icon: IconKind::Grid,
            demand: WidgetDemand::DEV_WORKSPACE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 80.0,
            preferred_width_dip: 132.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let distro = if d.wsl_docker.wsl_distro.is_empty() {
            "WSL Kapalı"
        } else {
            d.wsl_docker.wsl_distro.as_str()
        };
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            if d.wsl_docker.wsl_running {
                ctx.theme.state_info
            } else {
                ctx.theme.text_muted
            },
            &format!("{} Kont.", d.wsl_docker.docker_containers_running),
            Some(distro),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "wsl-docker".into(),
            title: "WSL2 & Docker".into(),
            subtitle: d.wsl_docker.wsl_distro.clone(),
            rows: vec![FlyoutRow::accented(
                "Konteyner",
                format!("{} çalışıyor", d.wsl_docker.docker_containers_running),
            )],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}

struct PortWatchWidget;
impl DockWidget for PortWatchWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "port-watch",
            title_tr: "Port İzleyici",
            title_en: "Port Watch",
            category: WidgetCategory::DeveloperAi,
            variants: &["localhost"],
            default_variant: "localhost",
            icon: IconKind::Globe,
            demand: WidgetDemand::DEV_WORKSPACE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 126.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let first = d
            .ports
            .first()
            .map(|p| format!(":{}", p.port))
            .unwrap_or_else(|| ":—".into());
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Globe),
            ctx.theme.accent_primary,
            &first,
            Some(&format!("{} port", d.ports.len())),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "port-watch".into(),
            title: "Localhost Portlar".into(),
            subtitle: format!("{} dinleyici", d.ports.len()),
            rows: d
                .ports
                .iter()
                .map(|pt| FlyoutRow::new(format!(":{}", pt.port), &pt.process))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct CiStatusWidget;
impl DockWidget for CiStatusWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "ci-status",
            title_tr: "CI Derleme",
            title_en: "CI Status",
            category: WidgetCategory::DeveloperAi,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Check,
            demand: WidgetDemand::DEV_WORKSPACE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 126.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let st = if d.ci.status.is_empty() {
            "—"
        } else {
            d.ci.status.as_str()
        };
        let dur = if d.ci.duration_label.is_empty() {
            "CI"
        } else {
            d.ci.duration_label.as_str()
        };
        let col = if d.ci.status.is_empty() {
            ctx.theme.text_muted
        } else if d.ci.passing {
            ctx.theme.state_success
        } else {
            ctx.theme.state_danger
        };
        paint_status_dot_chip(p, tc, ctx, col, st, Some(dur), false);
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "ci-status".into(),
            title: d.ci.pipeline.clone(),
            subtitle: d.ci.status.clone(),
            rows: vec![FlyoutRow::new("Süre", &d.ci.duration_label)],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct DevHashEpochWidget;
impl DockWidget for DevHashEpochWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "dev-hash-epoch",
            title_tr: "Epoch & Hash",
            title_en: "Epoch / Hash Tool",
            category: WidgetCategory::DeveloperAi,
            variants: &["epoch"],
            default_variant: "epoch",
            icon: IconKind::Copy,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 80.0,
            preferred_width_dip: 130.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Copy),
            ctx.theme.accent_secondary,
            &d.dev_hash_preview,
            Some(&format!("t:{}", d.epoch_secs % 1_000_000)),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "dev-hash-epoch".into(),
            title: "Epoch / Hash / UUID".into(),
            subtitle: format!("{}", d.epoch_secs),
            rows: vec![FlyoutRow::new("SHA256", &d.dev_hash_preview)],
            quick_actions: vec![(
                "Epoch Kopyala".into(),
                WidgetAction::CopyText(d.epoch_secs.to_string()),
            )],
            preferred_width_dip: 240.0,
        }
    }
    fn on_click(&self, d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CopyText(d.epoch_secs.to_string()))
    }
}

struct LocalAiPulseWidget;
impl DockWidget for LocalAiPulseWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "local-ai-pulse",
            title_tr: "Yerel AI Nabzı",
            title_en: "Local AI Pulse",
            category: WidgetCategory::DeveloperAi,
            variants: &["ollama"],
            default_variant: "ollama",
            icon: IconKind::Sparkles,
            demand: WidgetDemand::LOCAL_AI,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 80.0,
            preferred_width_dip: 132.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        let up = d.local_ai.ollama_running || d.local_ai.lmstudio_running;
        let models = d.local_ai.ollama_models.len() + d.local_ai.lmstudio_models.len();
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            if up {
                ctx.theme.state_success
            } else {
                ctx.theme.text_muted
            },
            &format!("{:.0} t/s", d.local_ai_tps),
            Some(&format!("{models} model")),
            true,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "local-ai-pulse".into(),
            title: "Ollama & LM Studio".into(),
            subtitle: format!("{:.1} tok/sn", d.local_ai_tps),
            rows: d
                .local_ai
                .ollama_models
                .iter()
                .map(|m| FlyoutRow::new("Ollama", m))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 260.0,
        }
    }
}
