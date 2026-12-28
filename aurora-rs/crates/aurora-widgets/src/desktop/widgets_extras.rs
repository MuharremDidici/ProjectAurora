//! Launcher, Drop Shelf & Photo Frame Desktop Widgets (`launcher`, `quick-drop`, `photo-frame`)
//! with tactile micro-icons, clean framing, and zero unfinished boxes.

use aurora_design::{concentric_radius, TypeRole};
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_extras_styles::{
    paint_launcher_variant, paint_photo_frame_variant, paint_quick_drop_variant,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![
        Box::new(LauncherDesktopWidget),
        Box::new(QuickDropDesktopWidget),
        Box::new(PhotoFrameDesktopWidget),
    ]
}

fn launcher_icon_for(name: &str) -> IconKind {
    let l = name.to_ascii_lowercase();
    if l.contains("term") {
        IconKind::Activity
    } else if l.contains("code") {
        IconKind::Layers
    } else if l.contains("fire") || l.contains("edge") || l.contains("chrome") {
        IconKind::Globe
    } else if l.contains("fig") || l.contains("des") {
        IconKind::Palette
    } else if l.contains("spot") || l.contains("mus") {
        IconKind::Headphones
    } else {
        IconKind::Folder
    }
}

struct LauncherDesktopWidget;
impl DesktopWidget for LauncherDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "launcher",
            title_tr: "Hızlı Başlatıcı",
            title_en: "Quick Launcher",
            variants: &["default", "pill-deck", "minimal-grid"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::NONE,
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
                "Hızlı Başlatıcı"
            } else {
                "Quick Launch"
            },
            Some(&format!("{} uyg.", d.launcher_apps.len())),
        );
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("launcher", &ctx.instance.variant);
        if paint_launcher_variant(p, tc, ctx, d, body, variant, accent, launcher_icon_for) {
            return;
        }
        let cols = 3usize;
        let gap = 8.0;
        let tw = (body.w - gap * 2.0) / cols as f32;
        let th = ((body.h - gap) / 2.0).max(40.0);
        let tile_rad = concentric_radius(20.0, 10.0);
        for (i, app) in d.launcher_apps.iter().take(6).enumerate() {
            let c = (i % cols) as f32;
            let r = (i / cols) as f32;
            let tile = RectF::new(body.x + c * (tw + gap), body.y + r * (th + gap), tw, th);
            p.fill_rounded_rect(tile, tile_rad, ctx.theme.control_rest);
            p.stroke_rounded_rect(tile, tile_rad, ctx.theme.border_subtle, 1.0, false);
            p.draw_icon(
                launcher_icon_for(app),
                tile.center_x(),
                tile.y + tile.h * 0.36,
                14.0,
                if i == 0 {
                    accent
                } else {
                    ctx.theme.text_primary
                },
            );
            p.draw_text_role(
                app,
                RectF::new(tile.x + 4.0, tile.bottom() - 20.0, tile.w - 8.0, 16.0),
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

struct QuickDropDesktopWidget;
impl DesktopWidget for QuickDropDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "quick-drop",
            title_tr: "Hızlı Bırak & LAN QR",
            title_en: "Quick Drop Shelf",
            variants: &["default", "qr-ready", "compact"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::NONE,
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
        let accent = widget_accent_color(ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            "Quick Drop · LAN QR",
            Some(&format!("{} dosya", d.drop_shelf_files.len())),
        );
        let variant = normalize_desktop_widget_variant("quick-drop", &ctx.instance.variant);
        if paint_quick_drop_variant(p, tc, ctx, d, body, variant, accent) {
            return;
        }
        let zone = RectF::new(body.x, body.y, body.w, (body.h - 24.0).max(56.0));
        p.fill_rounded_rect(zone, 10.0, ctx.theme.surface_recessed.with_alpha(0.32));
        p.stroke_rounded_rect(zone, 10.0, accent.with_alpha(0.55), 1.2, true);
        for (i, file) in d.drop_shelf_files.iter().take(2).enumerate() {
            let fy = zone.y + 8.0 + i as f32 * 28.0;
            let row_pill = RectF::new(zone.x + 8.0, fy, zone.w - 16.0, 22.0);
            p.fill_rounded_rect(row_pill, 7.0, ctx.theme.control_rest);
            p.draw_icon(
                IconKind::Folder,
                row_pill.x + 12.0,
                row_pill.center_y(),
                12.0,
                accent,
            );
            p.draw_text_role(
                file,
                RectF::new(row_pill.x + 24.0, row_pill.y, row_pill.w - 30.0, row_pill.h),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        p.draw_icon(
            IconKind::Qr,
            body.x + 10.0,
            body.bottom() - 9.0,
            11.5,
            accent,
        );
        p.draw_text_role(
            "LAN QR AirDrop · Dosya veya klasör bırakın",
            RectF::new(body.x + 22.0, body.bottom() - 18.0, body.w - 22.0, 16.0),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}

struct PhotoFrameDesktopWidget;
impl DesktopWidget for PhotoFrameDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "photo-frame",
            title_tr: "Fotoğraf Çerçevesi",
            title_en: "Photo Frame",
            variants: &["polaroid", "frameless", "gallery-mat", "film-strip"],
            default_variant: "polaroid",
            default_skin: DesktopWidgetSkin::PorcelainMatte,
            demand: WidgetDemand::NONE,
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
        let variant = normalize_desktop_widget_variant("photo-frame", &ctx.instance.variant);
        paint_photo_frame_variant(p, tc, ctx, d, variant);
    }
}
