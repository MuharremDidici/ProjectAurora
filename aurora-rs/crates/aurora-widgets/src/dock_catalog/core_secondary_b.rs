//! Core Aurora Migrated Dock Widgets (13–16 of 16):
//! `pomodoro` [2], `market` [1], `clipboard` [1], `keyboard-layout` [4].

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_ring_chip, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(PomodoroDockWidget),
        Box::new(MarketDockWidget),
        Box::new(ClipboardDockWidget),
        Box::new(KeyboardLayoutDockWidget),
    ]
}

struct PomodoroDockWidget;
impl DockWidget for PomodoroDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "pomodoro",
            title_tr: "Pomodoro Odak",
            title_en: "Pomodoro Focus",
            category: WidgetCategory::Core,
            variants: &["ring", "timer"],
            default_variant: "ring",
            icon: IconKind::Clock,
            demand: WidgetDemand::CLOCK_SECONDS,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 76.0,
            preferred_width_dip: 118.0,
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
        let total = data.pomodoro.total_secs.max(1);
        let progress = 1.0 - (data.pomodoro.remaining_secs as f32 / total as f32);
        let mins = data.pomodoro.remaining_secs / 60;
        let secs = data.pomodoro.remaining_secs % 60;
        let sec_lbl = if data.pomodoro.is_break {
            "Mola"
        } else {
            "Odak"
        };
        paint_ring_chip(
            p,
            tc,
            ctx,
            progress,
            ctx.theme.state_danger,
            &format!("{mins:02}:{secs:02}"),
            Some(&format!("{sec_lbl} #{}", data.pomodoro.sessions_completed)),
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, _locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "pomodoro".into(),
            title: "Pomodoro".into(),
            subtitle: format!("Tur #{}", data.pomodoro.sessions_completed),
            rows: vec![FlyoutRow::accented(
                "Kalan",
                format!(
                    "{:02}:{:02}",
                    data.pomodoro.remaining_secs / 60,
                    data.pomodoro.remaining_secs % 60
                ),
            )],
            quick_actions: vec![("Başlat / Durdur".into(), WidgetAction::TogglePomodoro)],
            preferred_width_dip: 230.0,
        }
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::TogglePomodoro)
    }
}

struct MarketDockWidget;
impl DockWidget for MarketDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "market",
            title_tr: "Piyasa ve Döviz",
            title_en: "Market Ticker",
            category: WidgetCategory::Core,
            variants: &["ticker"],
            default_variant: "ticker",
            icon: IconKind::Activity,
            demand: WidgetDemand::MARKET,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 82.0,
            preferred_width_dip: 128.0,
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
        let primary = format!("${:.2}₺", data.market.usd_try);
        let sec = format!("BTC {:.1}k", data.market.btc_usd / 1000.0);
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Activity),
            ctx.theme.state_success,
            &primary,
            Some(&sec),
            true,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "market".into(),
            title: if locale_tr {
                "Piyasa Özeti"
            } else {
                "Market Ticker"
            }
            .into(),
            subtitle: data.market.updated_at_hhmm.clone(),
            rows: vec![
                FlyoutRow::accented("USD / TRY", format!("{:.2} ₺", data.market.usd_try)),
                FlyoutRow::new("EUR / TRY", format!("{:.2} ₺", data.market.eur_try)),
                FlyoutRow::new("BTC / USD", format!("${:.0}", data.market.btc_usd)),
            ],
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }
}

struct ClipboardDockWidget;
impl DockWidget for ClipboardDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "clipboard",
            title_tr: "Pano Kasası",
            title_en: "Clipboard Vault",
            category: WidgetCategory::Core,
            variants: &["latest"],
            default_variant: "latest",
            icon: IconKind::Clip,
            demand: WidgetDemand::CLIPBOARD,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 134.0,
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
        let sec = format!("{} öğe", data.clipboard_count);
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Clip),
            ctx.theme.text_primary,
            &data.clipboard_latest,
            Some(&sec),
            false,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "clipboard".into(),
            title: if locale_tr {
                "Pano Kasası"
            } else {
                "Clipboard Vault"
            }
            .into(),
            subtitle: format!("{} kayıt", data.clipboard_count),
            rows: vec![FlyoutRow::new("Son", &data.clipboard_latest)],
            quick_actions: vec![(
                "Kopyala".into(),
                WidgetAction::CopyText(data.clipboard_latest.clone()),
            )],
            preferred_width_dip: 280.0,
        }
    }
}

struct KeyboardLayoutDockWidget;
impl DockWidget for KeyboardLayoutDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "keyboard-layout",
            title_tr: "Klavye Düzeni",
            title_en: "Keyboard Layout",
            category: WidgetCategory::Core,
            variants: &["pill", "code", "flag-code", "full"],
            default_variant: "pill",
            icon: IconKind::Keyboard,
            demand: WidgetDemand::KEYBOARD_LAYOUT,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::High,
            min_width_dip: 64.0,
            preferred_width_dip: 102.0,
            supports_scroll_scrub: true,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Keyboard),
            ctx.theme.accent_primary,
            &data.keyboard_layout.code,
            Some(&data.keyboard_layout.name),
            false,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "keyboard-layout".into(),
            title: if locale_tr {
                "Klavye Düzeni"
            } else {
                "Keyboard Layout"
            }
            .into(),
            subtitle: data.keyboard_layout.name.clone(),
            rows: vec![FlyoutRow::new("HKL", &data.keyboard_layout.hkl_hex)],
            quick_actions: vec![("Değiştir".into(), WidgetAction::CycleKeyboardLayout(1))],
            preferred_width_dip: 220.0,
        }
    }

    fn on_scroll_scrub(
        &self,
        delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        Some(WidgetAction::CycleKeyboardLayout(delta_steps.signum()))
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CycleKeyboardLayout(1))
    }
}
