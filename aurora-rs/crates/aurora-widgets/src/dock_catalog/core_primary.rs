//! Core Aurora Migrated Dock Widgets (1–4 of 16):
//! `clock` [7], `media` [5], `quick-tools` [2], `volume-slider` [2].

use aurora_render::{IconKind, Painter, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{paint_bar_chip, paint_chip_backing, paint_two_line_chip};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(ClockDockWidget),
        Box::new(MediaDockWidget),
        Box::new(QuickToolsDockWidget),
        Box::new(VolumeSliderDockWidget),
    ]
}

struct ClockDockWidget;
impl DockWidget for ClockDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "clock",
            title_tr: "Saat ve Tarih",
            title_en: "Clock & Date",
            category: WidgetCategory::Core,
            variants: &[
                "editorial-2line",
                "compact-time",
                "seconds-tnum",
                "word-tr",
                "analog-mini",
                "iso-dev",
                "date-pill",
            ],
            default_variant: "editorial-2line",
            icon: IconKind::Clock,
            demand: WidgetDemand::CLOCK_SECONDS,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::Never,
            min_width_dip: 72.0,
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
        let primary = match ctx.variant {
            "compact-time" => format!("{:02}:{:02}", data.hour, data.minute),
            "iso-dev" => format!(
                "{}-{:02}-{:02}",
                data.agenda_year,
                data.month.clamp(1, 12),
                data.agenda_day
            ),
            _ => format!("{:02}:{:02}:{:02}", data.hour, data.minute, data.second),
        };
        let sec = if ctx.locale_tr {
            data.date_short_tr.as_str()
        } else {
            data.date_short_en.as_str()
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Clock),
            ctx.theme.accent_primary,
            &primary,
            Some(sec),
            true,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "clock".into(),
            title: if locale_tr {
                "Saat ve Takvim"
            } else {
                "Clock & Calendar"
            }
            .into(),
            subtitle: format!(
                "{:02}:{:02}:{:02} · {}",
                data.hour, data.minute, data.second, data.date_short_tr
            ),
            rows: data
                .world_clocks
                .iter()
                .map(|w| FlyoutRow::new(&w.city, format!("{} ({})", w.time_hhmm, w.offset_label)))
                .collect(),
            quick_actions: vec![],
            preferred_width_dip: 260.0,
        }
    }
}

struct MediaDockWidget;
impl DockWidget for MediaDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "media",
            title_tr: "Medya Stüdyosu",
            title_en: "Media Studio",
            category: WidgetCategory::Core,
            variants: &[
                "default",
                "vinyl",
                "controls",
                "waveform",
                "cassette",
                "compact",
                "cd-jewel",
                "beo-wheel",
                "vu-analog",
                "stage-glass",
            ],
            default_variant: "default",
            icon: IconKind::Headphones,
            demand: WidgetDemand::MEDIA,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::High,
            min_width_dip: 102.0,
            preferred_width_dip: 168.0,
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
        let title = if data.media.has_session && !data.media.title.is_empty() {
            data.media.title.as_str()
        } else if ctx.locale_tr {
            "Medya Hazır"
        } else {
            "Media Ready"
        };
        let sub = if data.media.has_session && !data.media.artist.is_empty() {
            format!(
                "{} · {:01}:{:02}",
                data.media.artist,
                data.media.position_secs / 60,
                data.media.position_secs % 60
            )
        } else if ctx.locale_tr {
            "Oynatmak için tıkla".into()
        } else {
            "Click to play".into()
        };
        let icon = if data.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        };
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(icon),
            ctx.theme.accent_primary,
            title,
            Some(&sub),
            false,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "media".into(),
            title: data.media.title.clone(),
            subtitle: format!("{} · {}", data.media.artist, data.media.app_name),
            rows: vec![FlyoutRow::accented(
                if locale_tr { "Konum" } else { "Position" },
                format!(
                    "{}:{:02} / {}:{:02}",
                    data.media.position_secs / 60,
                    data.media.position_secs % 60,
                    data.media.duration_secs / 60,
                    data.media.duration_secs % 60
                ),
            )],
            quick_actions: vec![(
                if data.media.is_playing {
                    "Duraklat"
                } else {
                    "Oynat"
                }
                .into(),
                WidgetAction::TogglePlayPause,
            )],
            preferred_width_dip: 280.0,
        }
    }

    fn on_scroll_scrub(
        &self,
        delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        Some(WidgetAction::SeekMedia(delta_steps.saturating_mul(5)))
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::TogglePlayPause)
    }
}

struct QuickToolsDockWidget;
impl DockWidget for QuickToolsDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "quick-tools",
            title_tr: "Hızlı Araçlar",
            title_en: "Quick Tools",
            category: WidgetCategory::Core,
            variants: &["strip", "compact"],
            default_variant: "strip",
            icon: IconKind::Sparkles,
            demand: WidgetDemand::NONE,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 118.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        _tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        _data: &WidgetDataSnapshot,
    ) {
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let icons = [IconKind::Scissors, IconKind::Pipette, IconKind::Qr];
        let step = (r.w - 16.0) / icons.len() as f32;
        for (i, ico) in icons.iter().enumerate() {
            let cx = r.x + 8.0 + step * (i as f32 + 0.5);
            let col = if i == 0 {
                ctx.theme.accent_primary
            } else {
                ctx.theme.text_primary
            };
            p.draw_icon(*ico, cx, r.center_y(), 14.5, col);
        }
    }

    fn flyout_spec(&self, _data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "quick-tools".into(),
            title: if locale_tr {
                "Hızlı Araçlar"
            } else {
                "Quick Tools"
            }
            .into(),
            subtitle: "OCR · Pipette · LAN QR".into(),
            rows: vec![
                FlyoutRow::new("OCR", "Ekran metin yakalama"),
                FlyoutRow::new("Pipette", "Piksel renk seçici"),
                FlyoutRow::new("LAN QR", "Yerel dosya paylaşımı"),
            ],
            quick_actions: vec![("Ekran Yakala".into(), WidgetAction::TriggerScreenshot)],
            preferred_width_dip: 240.0,
        }
    }
}

struct VolumeSliderDockWidget;
impl DockWidget for VolumeSliderDockWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "volume-slider",
            title_tr: "Ses Seviyesi",
            title_en: "Volume Slider",
            category: WidgetCategory::Core,
            variants: &["bar", "compact"],
            default_variant: "bar",
            icon: IconKind::Volume,
            demand: WidgetDemand::AUDIO,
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
        let muted = data.audio.is_master_muted || data.audio.master_volume_percent == 0;
        let ico = if muted {
            IconKind::Mute
        } else {
            IconKind::Volume
        };
        let pct = data.audio.master_volume_percent;
        let col = if muted {
            ctx.theme.state_warning
        } else {
            ctx.theme.accent_primary
        };
        paint_bar_chip(
            p,
            tc,
            ctx,
            ico,
            f32::from(pct) / 100.0,
            col,
            if ctx.locale_tr { "Ses" } else { "Vol" },
            &format!("{pct}%"),
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "volume-slider".into(),
            title: if locale_tr {
                "Ses Kontrolü"
            } else {
                "Audio Output"
            }
            .into(),
            subtitle: data.audio.default_output_name.clone(),
            rows: vec![FlyoutRow::accented(
                if locale_tr { "Ana Ses" } else { "Master" },
                format!("{}%", data.audio.master_volume_percent),
            )],
            quick_actions: vec![("Sessize Al".into(), WidgetAction::ToggleMute)],
            preferred_width_dip: 250.0,
        }
    }

    fn on_scroll_scrub(
        &self,
        delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        Some(WidgetAction::AdjustVolume(delta_steps.saturating_mul(2)))
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::ToggleMute)
    }
}
