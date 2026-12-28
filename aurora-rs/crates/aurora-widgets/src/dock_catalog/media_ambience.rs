//! Media & Ambience Dock/Island Widgets (5 widgets):
//! `mini-spectrum`, `album-companion`, `ambient-mixer`, `wallpaper-quick`, `sun-arc`.

use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::{
    paint_chip_backing, paint_status_dot_chip, paint_two_line_chip,
};
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetAction, WidgetCategory, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DockWidget>> {
    vec![
        Box::new(MiniSpectrumWidget),
        Box::new(AlbumCompanionWidget),
        Box::new(AmbientMixerWidget),
        Box::new(WallpaperQuickWidget),
        Box::new(SunArcWidget),
    ]
}

struct MiniSpectrumWidget;
impl DockWidget for MiniSpectrumWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "mini-spectrum",
            title_tr: "Mini Spektrum",
            title_en: "Mini Spectrum",
            category: WidgetCategory::MediaAmbience,
            variants: &["eq"],
            default_variant: "eq",
            icon: IconKind::Activity,
            demand: WidgetDemand::MEDIA | WidgetDemand::AUDIO,
            default_visibility: VisibilityCondition::MediaPlaying,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 76.0,
            preferred_width_dip: 114.0,
            supports_scroll_scrub: false,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        _tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let bars = &d.spectrum_bars;
        let inner_w = (r.w - 20.0).max(24.0);
        let bw = ((inner_w - (bars.len() as f32 - 1.0) * 3.0) / bars.len() as f32).max(2.5);
        let max_h = (r.h - 14.0).max(8.0);
        for (i, &lvl) in bars.iter().enumerate() {
            let h = (max_h * lvl.clamp(0.12, 1.0)).max(3.0);
            let x = r.x + 10.0 + i as f32 * (bw + 3.0);
            let y = r.center_y() - h * 0.5;
            let col = if i % 2 == 0 {
                ctx.theme.accent_primary
            } else {
                ctx.theme.accent_secondary
            };
            p.fill_rounded_rect(RectF::new(x, y, bw, h), bw * 0.5, col);
        }
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "mini-spectrum".into(),
            title: "Canlı Ses Spektrumu".into(),
            subtitle: d.media.app_name.clone(),
            rows: vec![FlyoutRow::new(
                "Durum",
                if d.media.is_playing {
                    "Aktif"
                } else {
                    "Sessiz"
                },
            )],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}

struct AlbumCompanionWidget;
impl DockWidget for AlbumCompanionWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "album-companion",
            title_tr: "Albüm Eşlikçi",
            title_en: "Album Companion",
            category: WidgetCategory::MediaAmbience,
            variants: &["cover"],
            default_variant: "cover",
            icon: IconKind::Headphones,
            demand: WidgetDemand::MEDIA,
            default_visibility: VisibilityCondition::MediaPlaying,
            shrink_priority: ShrinkPriority::Medium,
            min_width_dip: 82.0,
            preferred_width_dip: 146.0,
            supports_scroll_scrub: true,
        }
    }
    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        d: &WidgetDataSnapshot,
    ) {
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let art = RectF::new(r.x + 7.0, r.center_y() - 13.0, 26.0, 26.0);
        p.fill_rounded_rect(art, 7.0, ctx.theme.accent_primary);
        p.draw_icon(
            IconKind::Headphones,
            art.center_x(),
            art.center_y(),
            13.0,
            ctx.theme.accent_ink,
        );
        let tx = art.right() + 7.0;
        let tw = (r.right() - 7.0 - tx).max(16.0);
        p.draw_text_role(
            &d.media.title,
            RectF::new(tx, r.y + 5.0, tw, 16.0),
            TypeRole::ChipPrimary,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            &d.media.artist,
            RectF::new(tx, r.y + 21.0, tw, 14.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "album-companion".into(),
            title: d.media.title.clone(),
            subtitle: d.media.artist.clone(),
            rows: vec![FlyoutRow::new("Uygulama", &d.media.app_name)],
            quick_actions: vec![("Oynat / Duraklat".into(), WidgetAction::TogglePlayPause)],
            preferred_width_dip: 250.0,
        }
    }
    fn on_scroll_scrub(&self, delta: i32, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::SeekMedia(delta.saturating_mul(5)))
    }
}

struct AmbientMixerWidget;
impl DockWidget for AmbientMixerWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "ambient-mixer",
            title_tr: "Ambiyans Mikser",
            title_en: "Ambient Mixer",
            category: WidgetCategory::MediaAmbience,
            variants: &["focus-sound"],
            default_variant: "focus-sound",
            icon: IconKind::Moon,
            demand: WidgetDemand::AUDIO,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 78.0,
            preferred_width_dip: 124.0,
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
        let scene = if ctx.locale_tr {
            d.ambient.active_scene_tr.as_str()
        } else {
            d.ambient.active_scene_en.as_str()
        };
        paint_status_dot_chip(
            p,
            tc,
            ctx,
            if d.ambient.playing {
                ctx.theme.state_info
            } else {
                ctx.theme.text_muted
            },
            scene,
            Some(&format!("Ses {}%", d.ambient.volume_percent)),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "ambient-mixer".into(),
            title: "Odak Ambiyans Sesi".into(),
            subtitle: d.ambient.active_scene_tr.clone(),
            rows: vec![FlyoutRow::new(
                "Seviye",
                format!("{}%", d.ambient.volume_percent),
            )],
            quick_actions: vec![("Sahne Değiştir".into(), WidgetAction::CycleAmbientSound)],
            preferred_width_dip: 230.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CycleAmbientSound)
    }
}

struct WallpaperQuickWidget;
impl DockWidget for WallpaperQuickWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "wallpaper-quick",
            title_tr: "Duvar Kağıdı",
            title_en: "Wallpaper Switcher",
            category: WidgetCategory::MediaAmbience,
            variants: &["pill"],
            default_variant: "pill",
            icon: IconKind::Palette,
            demand: WidgetDemand::NONE,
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
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(IconKind::Palette),
            ctx.theme.accent_secondary,
            &d.wallpaper_name,
            Some(if ctx.locale_tr {
                "Duvar Kağıdı"
            } else {
                "Wallpaper"
            }),
            false,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "wallpaper-quick".into(),
            title: "Duvar Kağıdı".into(),
            subtitle: d.wallpaper_name.clone(),
            rows: vec![],
            quick_actions: vec![("Sonraki Sahne".into(), WidgetAction::CycleWallpaper)],
            preferred_width_dip: 230.0,
        }
    }
    fn on_click(&self, _d: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::CycleWallpaper)
    }
}

struct SunArcWidget;
impl DockWidget for SunArcWidget {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "sun-arc",
            title_tr: "Gün Işığı Yayı",
            title_en: "Sun Arc",
            category: WidgetCategory::MediaAmbience,
            variants: &["solar"],
            default_variant: "solar",
            icon: IconKind::Sun,
            demand: WidgetDemand::WEATHER,
            default_visibility: VisibilityCondition::Always,
            shrink_priority: ShrinkPriority::First,
            min_width_dip: 80.0,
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
        paint_chip_backing(p, ctx);
        let r = ctx.bounds;
        let span = d.sunset_min.saturating_sub(d.sunrise_min).max(1);
        let prog = (f32::from(d.minute_of_day.saturating_sub(d.sunrise_min)) / f32::from(span))
            .clamp(0.0, 1.0);
        let arc_cx = r.x + 22.0;
        let arc_cy = r.bottom() - 10.0;
        p.draw_progress_ring(
            arc_cx,
            arc_cy - 6.0,
            10.0,
            2.2,
            prog,
            ctx.theme.surface3,
            ctx.theme.state_warning,
        );
        let tx = arc_cx + 17.0;
        let tw = (r.right() - 7.0 - tx).max(16.0);
        p.draw_text_role(
            &format!("{:02}:{:02}", d.sunset_min / 60, d.sunset_min % 60),
            RectF::new(tx, r.y + 5.0, tw, 16.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            if ctx.locale_tr {
                "Gün Batımı"
            } else {
                "Sunset"
            },
            RectF::new(tx, r.y + 21.0, tw, 14.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
    fn flyout_spec(&self, d: &WidgetDataSnapshot, _tr: bool) -> FlyoutSpec {
        FlyoutSpec {
            widget_id: "sun-arc".into(),
            title: "Gün Doğumu & Batımı".into(),
            subtitle: d.weather.city.clone(),
            rows: vec![
                FlyoutRow::new(
                    "Doğum",
                    format!("{:02}:{:02}", d.sunrise_min / 60, d.sunrise_min % 60),
                ),
                FlyoutRow::accented(
                    "Batım",
                    format!("{:02}:{:02}", d.sunset_min / 60, d.sunset_min % 60),
                ),
            ],
            quick_actions: vec![],
            preferred_width_dip: 230.0,
        }
    }
}
