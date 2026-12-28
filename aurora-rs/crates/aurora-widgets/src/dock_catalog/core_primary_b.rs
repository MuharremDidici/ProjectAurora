//! Core Aurora Migrated Dock Widgets (5–8 of 16):
//! `brightness-slider` [2], `mic-privacy` [2], `desktops` [2], `weather` [2].

use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{
    paint_bar_chip, paint_chip_backing, paint_status_dot_chip, paint_two_line_chip,
};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(BrightnessSliderDockWidget),
        Box::new(MicPrivacyDockWidget),
        Box::new(DesktopsDockWidget),
        Box::new(WeatherDockWidget),
    ]
}

struct BrightnessSliderDockWidget;
impl DockWidget for BrightnessSliderDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "brightness-slider",
            title_tr: "Parlaklık",
            title_en: "Brightness",
            category: WidgetCategory::Core,
            variants: &["bar", "compact"],
            default_variant: "bar",
            icon: IconKind::Sun,
            demand: WidgetDemand::POWER_STATE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 72.0,
            preferred_width_dip: 128.0,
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
        let pct = data.brightness_percent;
        paint_bar_chip(
            p,
            tc,
            ctx,
            IconKind::Sun,
            f32::from(pct) / 100.0,
            ctx.theme.state_warning,
            if ctx.locale_tr { "Işık" } else { "Bright" },
            &format!("{pct}%"),
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "brightness-slider".into(),
            title: if locale_tr {
                "DDC/CI Parlaklık"
            } else {
                "Display Brightness"
            }
            .into(),
            subtitle: format!("{}%", data.brightness_percent),
            rows: data
                .monitors_brightness
                .iter()
                .map(|m| FlyoutRow::new(&m.name, format!("{}%", m.brightness_percent)))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 250.0,
        }
    }

    fn on_scroll_scrub(
        &self,
        delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        Some(WidgetAction::AdjustBrightness(
            delta_steps.saturating_mul(5),
        ))
    }
}

struct MicPrivacyDockWidget;
impl DockWidget for MicPrivacyDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "mic-privacy",
            title_tr: "Gizlilik LED",
            title_en: "Mic & Cam Privacy",
            category: WidgetCategory::Core,
            variants: &["pill", "led"],
            default_variant: "pill",
            icon: IconKind::Mic,
            demand: WidgetDemand::PRIVACY | WidgetDemand::AUDIO,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Never,
            min_width_dip: 68.0,
            preferred_width_dip: 112.0,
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
        let active = data.privacy.mic_active || data.privacy.camera_active;
        let dot_col = if active {
            ctx.theme.state_danger
        } else if data.audio.is_mic_muted {
            ctx.theme.state_warning
        } else {
            ctx.theme.state_success
        };
        let label = if active {
            if ctx.locale_tr {
                "Canlı"
            } else {
                "Live"
            }
        } else if data.audio.is_mic_muted {
            if ctx.locale_tr {
                "Kapalı"
            } else {
                "Muted"
            }
        } else if ctx.locale_tr {
            "Güvenli"
        } else {
            "Safe"
        };
        let sub = if data.privacy.camera_active {
            "Kamera"
        } else {
            "Mikrofon"
        };
        paint_status_dot_chip(p, tc, ctx, dot_col, label, Some(sub), false);
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "mic-privacy".into(),
            title: if locale_tr {
                "Gizlilik Koruması"
            } else {
                "Privacy Guard"
            }
            .into(),
            subtitle: data.audio.default_input_name.clone(),
            rows: vec![
                FlyoutRow::new(
                    "Mikrofon",
                    if data.privacy.mic_active {
                        "Aktif"
                    } else {
                        "Kapalı"
                    },
                ),
                FlyoutRow::new(
                    "Kamera",
                    if data.privacy.camera_active {
                        "Aktif"
                    } else {
                        "Kapalı"
                    },
                ),
            ],
            quick_actions: vec![("Mikrofonu Kapat".into(), WidgetAction::ToggleMicMute)],
            preferred_width_dip: 240.0,
        }
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::ToggleMicMute)
    }
}

struct DesktopsDockWidget;
impl DockWidget for DesktopsDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "desktops",
            title_tr: "Sanal Masaüstleri",
            title_en: "Virtual Desktops",
            category: WidgetCategory::Core,
            variants: &["pills", "number"],
            default_variant: "pills",
            icon: IconKind::Desktop,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 72.0,
            preferred_width_dip: 108.0,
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
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let count = data.virtual_desktops_count.clamp(1, 5);
        let active = data.active_desktop_index.clamp(1, count);
        let label = format!("D{active}/{count}");
        p.draw_text_role(
            &label,
            RectF::new(r.x + 8.0, r.y + 5.0, r.w - 16.0, 16.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        let dot_gap = 9.0;
        let start_x = r.center_x() - ((count.saturating_sub(1)) as f32 * dot_gap) * 0.5;
        let dot_y = r.bottom() - 10.0;
        for idx in 1..=count {
            let cx = start_x + (idx - 1) as f32 * dot_gap;
            let is_cur = idx == active;
            p.fill_circle(
                cx,
                dot_y,
                if is_cur { 3.2 } else { 2.0 },
                if is_cur {
                    ctx.theme.accent_primary
                } else {
                    ctx.theme.text_muted
                },
            );
        }
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "desktops".into(),
            title: if locale_tr {
                "Sanal Masaüstleri"
            } else {
                "Virtual Desktops"
            }
            .into(),
            subtitle: format!(
                "Masaüstü {}/{}",
                data.active_desktop_index, data.virtual_desktops_count
            ),
            rows: vec![],
            quick_actions: vec![("Sonraki".into(), WidgetAction::SwitchDesktop(1))],
            preferred_width_dip: 220.0,
        }
    }

    fn on_scroll_scrub(
        &self,
        delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        Some(WidgetAction::SwitchDesktop(delta_steps.signum()))
    }
}

struct WeatherDockWidget;
impl DockWidget for WeatherDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "weather",
            title_tr: "Hava Durumu",
            title_en: "Weather",
            category: WidgetCategory::Core,
            variants: &["studio", "compact"],
            default_variant: "studio",
            icon: IconKind::Cloud,
            demand: WidgetDemand::WEATHER,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 72.0,
            preferred_width_dip: 122.0,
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
        let primary = format!("{:.0}°C", data.weather.temp_c);
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Cloud),
            ctx.theme.state_info,
            &primary,
            Some(&data.weather.city),
            true,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "weather".into(),
            title: format!("{} · {:.0}°C", data.weather.city, data.weather.temp_c),
            subtitle: data.weather.condition_tr.clone(),
            rows: data
                .weather
                .hourly_forecast
                .iter()
                .map(|h| FlyoutRow::new(&h.hour, format!("{}°C · {}", h.temp_c, h.summary)))
                .collect(),
            quick_actions: vec![(
                if locale_tr { "Yenile" } else { "Refresh" }.into(),
                WidgetAction::OpenFlyout("weather".into()),
            )],
            preferred_width_dip: 260.0,
        }
    }
}
