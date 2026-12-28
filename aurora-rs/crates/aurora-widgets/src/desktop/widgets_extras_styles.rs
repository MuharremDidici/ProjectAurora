//! Additional museum-grade Desktop Extras styles:
//! - `photo-frame`: `polaroid` (*Polaroid*), `frameless` (*Çerçevesiz*),
//!   `gallery-mat` (*Müze Paspartu*), `film-strip` (*35mm Film*).
//! - `launcher`: `pill-deck` (*Hızlı Şerit*), `minimal-grid` (*Sade Kareler*).
//! - `quick-drop`: `qr-ready` (*QR AirDrop*), `compact` (*Kompakt Raf*).

use aurora_core::{Color, ColorMode};
use aurora_design::{SurfaceRadii, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::skin_frame::paint_desktop_skin_frame;
use crate::traits::DesktopRenderContext;

/// Paints the shared procedural scenic photograph clipped inside `pic`.
pub(crate) fn paint_photo_artwork(p: &Painter<'_>, pic: RectF, radius: f32) {
    let clipped = p.push_rounded_clip(pic, radius);
    p.fill_linear_gradient_rounded(
        pic,
        0.0,
        Color::from_hex("#1D4ED8"),
        Color::from_hex("#F97316").with_alpha(0.86),
        true,
    );
    p.fill_radial_glow(
        pic.x + pic.w * 0.30,
        pic.y + pic.h * 0.38,
        pic.w * 0.42,
        pic.h * 0.48,
        Color::from_hex("#FDE68A").with_alpha(0.60),
    );
    p.fill_circle(
        pic.x + pic.w * 0.30,
        pic.y + pic.h * 0.38,
        13.0,
        Color::from_hex("#FEF3C7"),
    );
    let ridge = [
        (pic.x, pic.bottom()),
        (pic.x + pic.w * 0.25, pic.y + pic.h * 0.62),
        (pic.x + pic.w * 0.52, pic.y + pic.h * 0.78),
        (pic.x + pic.w * 0.78, pic.y + pic.h * 0.54),
        (pic.right(), pic.y + pic.h * 0.72),
        (pic.right(), pic.bottom()),
    ];
    p.draw_chamfered_shell(
        &ridge,
        Color::rgba(15, 23, 42, 0.74),
        Color::rgba(9, 13, 24, 0.94),
        Color::rgba(255, 255, 255, 0.12),
        Color::TRANSPARENT,
        0.7,
    );
    if clipped {
        p.pop_rounded_clip();
    }
}

/// Renders all 4 distinct `photo-frame` styles (`polaroid`, `frameless`, `gallery-mat`, `film-strip`).
pub(crate) fn paint_photo_frame_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    variant: &str,
) {
    let r = ctx.bounds;
    let rad = SurfaceRadii::for_desktop_widget(ctx.instance.size.eq_ignore_ascii_case("S")).outer;
    let caption = format!("{} · {}", d.wallpaper_name, d.date_short_tr);

    match variant {
        "frameless" => {
            p.draw_soft_shadow(r, rad, 0.44, 7.0, 11.0);
            paint_photo_artwork(p, r, rad);
            let clipped = p.push_rounded_clip(r, rad);
            let scrim = RectF::new(r.x, r.bottom() - 46.0, r.w, 46.0);
            p.fill_linear_gradient_rounded(
                scrim,
                0.0,
                Color::rgba(6, 10, 18, 0.0),
                Color::rgba(6, 10, 18, 0.82),
                true,
            );
            if clipped {
                p.pop_rounded_clip();
            }
            p.stroke_rounded_rect(r, rad, Color::rgba(255, 255, 255, 0.22), 1.0, false);
            p.draw_text_role(
                &caption,
                RectF::new(r.x + 14.0, r.bottom() - 24.0, r.w - 28.0, 16.0),
                TypeRole::Caption,
                Color::from_hex("#F8FAFC"),
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        "gallery-mat" => {
            let is_light = ctx.theme.color_mode == ColorMode::Light;
            let frame_bg = if is_light {
                Color::from_hex("#1F242D")
            } else {
                Color::from_hex("#0E1117")
            };
            let mat_bg = if is_light {
                Color::from_hex("#F7F4EC")
            } else {
                Color::from_hex("#EAE6DC")
            };
            p.draw_soft_shadow(r, 12.0, 0.45, 7.0, 11.0);
            p.fill_rounded_rect(r, 12.0, frame_bg);
            p.stroke_rounded_rect(r, 12.0, Color::rgba(255, 255, 255, 0.16), 1.2, false);
            let mat = r.inset(7.0, 7.0);
            p.fill_rounded_rect(mat, 6.0, mat_bg);
            let pic = RectF::new(
                mat.x + 14.0,
                mat.y + 12.0,
                (mat.w - 28.0).max(40.0),
                (mat.h - 42.0).max(48.0),
            );
            paint_photo_artwork(p, pic, 3.0);
            p.stroke_rounded_rect(pic, 3.0, Color::rgba(15, 23, 42, 0.26), 1.0, false);
            p.draw_text_role(
                &caption.to_uppercase(),
                RectF::new(mat.x + 14.0, mat.bottom() - 22.0, mat.w - 28.0, 15.0),
                TypeRole::MicroBadge,
                Color::from_hex("#334155"),
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        "film-strip" => {
            // Authentic 35mm dark analog film strip with top/bottom sprocket holes & amber frame code
            p.draw_soft_shadow(r, 10.0, 0.48, 7.0, 11.0);
            p.fill_rounded_rect(r, 10.0, Color::from_hex("#0F1115"));
            p.stroke_rounded_rect(r, 10.0, Color::rgba(255, 255, 255, 0.14), 1.0, false);
            let sprocket_col = Color::from_hex("#272C36");
            let count = ((r.w - 24.0) / 22.0).floor().clamp(6.0, 16.0) as usize;
            let step = (r.w - 24.0) / count as f32;
            for i in 0..count {
                let sx = r.x + 12.0 + i as f32 * step + (step - 10.0) * 0.5;
                p.fill_rounded_rect(RectF::new(sx, r.y + 6.0, 10.0, 7.0), 2.0, sprocket_col);
                p.fill_rounded_rect(
                    RectF::new(sx, r.bottom() - 13.0, 10.0, 7.0),
                    2.0,
                    sprocket_col,
                );
            }
            let pic = RectF::new(
                r.x + 16.0,
                r.y + 18.0,
                (r.w - 32.0).max(40.0),
                (r.h - 52.0).max(44.0),
            );
            paint_photo_artwork(p, pic, 4.0);
            p.stroke_rounded_rect(pic, 4.0, Color::rgba(255, 255, 255, 0.16), 0.9, false);
            let amber = Color::from_hex("#F59E0B");
            let code_y = pic.bottom() + 4.0;
            p.draw_text_role(
                "AURORA 400 · 24A",
                RectF::new(r.x + 16.0, code_y, r.w * 0.50, 12.0),
                TypeRole::MicroBadge,
                amber,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &d.wallpaper_name,
                RectF::new(r.x + r.w * 0.45, code_y, r.w * 0.55 - 16.0, 12.0),
                TypeRole::MicroBadge,
                amber.with_alpha(0.85),
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
        _ => {
            // `polaroid`: authentic Polaroid print frame with wider bottom caption chin
            let inner = paint_desktop_skin_frame(p, ctx);
            let pol = inner.inset(2.0, 0.0);
            let pic = RectF::new(
                pol.x + 4.0,
                pol.y + 2.0,
                (pol.w - 8.0).max(40.0),
                (pol.h - 32.0).max(58.0),
            );
            paint_photo_artwork(p, pic, 8.0);
            p.stroke_rounded_rect(pic, 8.0, ctx.theme.border_subtle, 1.0, false);
            p.draw_text_role(
                &caption,
                RectF::new(pol.x + 4.0, pol.bottom() - 22.0, pol.w - 8.0, 18.0),
                TypeRole::Caption,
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

// Direct2D painter helper taking explicit render state without extra allocation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_launcher_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
    icon_for: impl Fn(&str) -> IconKind,
) -> bool {
    match variant {
        "pill-deck" => {
            let cols = 2usize;
            let gap = 7.0;
            let pw = (body.w - gap) / cols as f32;
            let ph = ((body.h - gap * 2.0) / 3.0).clamp(26.0, 38.0);
            for (i, app) in d.launcher_apps.iter().take(6).enumerate() {
                let c = (i % cols) as f32;
                let r = (i / cols) as f32;
                let pill = RectF::new(body.x + c * (pw + gap), body.y + r * (ph + gap), pw, ph);
                p.fill_rounded_rect(pill, ph * 0.48, ctx.theme.control_rest);
                p.stroke_rounded_rect(pill, ph * 0.48, ctx.theme.border_subtle, 0.9, false);
                let dot = RectF::new(pill.x + 5.0, pill.center_y() - 10.0, 20.0, 20.0);
                p.fill_rounded_rect(
                    dot,
                    10.0,
                    if i == 0 {
                        accent.with_alpha(0.24)
                    } else {
                        ctx.theme.surface3
                    },
                );
                p.draw_icon(
                    icon_for(app),
                    dot.center_x(),
                    dot.center_y(),
                    11.0,
                    if i == 0 {
                        accent
                    } else {
                        ctx.theme.text_primary
                    },
                );
                p.draw_text_role(
                    app,
                    RectF::new(dot.right() + 6.0, pill.y, (pill.w - 34.0).max(20.0), pill.h),
                    TypeRole::Control,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "minimal-grid" => {
            let cols = 3usize;
            let gap = 10.0;
            let tw = (body.w - gap * 2.0) / cols as f32;
            let th = ((body.h - gap) / 2.0).max(38.0);
            for (i, app) in d.launcher_apps.iter().take(6).enumerate() {
                let c = (i % cols) as f32;
                let r = (i / cols) as f32;
                let tile = RectF::new(body.x + c * (tw + gap), body.y + r * (th + gap), tw, th);
                let cx = tile.center_x();
                let cy = tile.y + tile.h * 0.36;
                if i == 0 {
                    p.fill_circle(cx, cy, 16.0, accent.with_alpha(0.20));
                }
                p.draw_icon(
                    icon_for(app),
                    cx,
                    cy,
                    16.0,
                    if i == 0 {
                        accent
                    } else {
                        ctx.theme.text_primary
                    },
                );
                p.draw_text_role(
                    app,
                    RectF::new(tile.x + 2.0, tile.bottom() - 18.0, tile.w - 4.0, 15.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_secondary,
                    TextAlign::Center,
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

pub(crate) fn paint_quick_drop_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
) -> bool {
    match variant {
        "qr-ready" => {
            // Left stylized vector QR code card + right file shelf summary
            let qr_sz = 76.0_f32.min(body.h - 4.0);
            let qr = RectF::new(body.x, body.center_y() - qr_sz * 0.5, qr_sz, qr_sz);
            p.fill_rounded_rect(qr, 9.0, Color::from_hex("#FFFFFF"));
            let ink = Color::from_hex("#0F172A");
            let cell = (qr_sz - 14.0) / 7.0;
            let pattern: [[u8; 7]; 7] = [
                [1, 1, 1, 0, 1, 1, 1],
                [1, 0, 1, 1, 1, 0, 1],
                [1, 1, 1, 0, 1, 1, 1],
                [0, 1, 0, 1, 0, 1, 0],
                [1, 1, 1, 1, 1, 0, 1],
                [1, 0, 1, 0, 0, 1, 0],
                [1, 1, 1, 1, 1, 0, 1],
            ];
            for (ry, row) in pattern.iter().enumerate() {
                for (rx, &on) in row.iter().enumerate() {
                    if on == 1 {
                        p.fill_rounded_rect(
                            RectF::new(
                                qr.x + 7.0 + rx as f32 * cell,
                                qr.y + 7.0 + ry as f32 * cell,
                                cell - 1.0,
                                cell - 1.0,
                            ),
                            1.2,
                            ink,
                        );
                    }
                }
            }
            let tx = qr.right() + 12.0;
            let tw = (body.right() - tx).max(60.0);
            p.draw_text_role(
                "LAN QR AirDrop",
                RectF::new(tx, body.y + 4.0, tw, 18.0),
                TypeRole::ChipPrimary,
                accent,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            for (i, f) in d.drop_shelf_files.iter().take(2).enumerate() {
                p.draw_text_role(
                    &format!("• {f}"),
                    RectF::new(tx, body.y + 26.0 + i as f32 * 18.0, tw, 16.0),
                    TypeRole::Control,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            p.draw_text_role(
                &format!("http://{}:7742", d.local_ip),
                RectF::new(tx, body.bottom() - 18.0, tw, 15.0),
                TypeRole::MicroBadge,
                ctx.theme.text_muted,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            true
        }
        "compact" => {
            let pill = RectF::new(body.x, body.y + 4.0, body.w, 30.0);
            p.fill_rounded_rect(pill, 9.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(pill, 9.0, accent.with_alpha(0.45), 1.0, true);
            p.draw_icon(IconKind::Qr, pill.x + 16.0, pill.center_y(), 13.0, accent);
            p.draw_text_role(
                if ctx.locale_tr {
                    "Dosya bırak · QR paylaş"
                } else {
                    "Drop files · Share QR"
                },
                RectF::new(pill.x + 32.0, pill.y, pill.w - 40.0, pill.h),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let chips = d
                .drop_shelf_files
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>();
            if !chips.is_empty() {
                let gap = 6.0;
                let cw = (body.w - gap * (chips.len() as f32 - 1.0)) / chips.len() as f32;
                for (i, file) in chips.iter().enumerate() {
                    let c = RectF::new(
                        body.x + i as f32 * (cw + gap),
                        pill.bottom() + 8.0,
                        cw,
                        26.0,
                    );
                    p.fill_rounded_rect(c, 8.0, ctx.theme.surface_recessed.with_alpha(0.45));
                    p.draw_text_role(
                        file,
                        c.inset(8.0, 0.0),
                        TypeRole::MicroBadge,
                        ctx.theme.text_secondary,
                        TextAlign::Left,
                        true,
                        false,
                        ctx.dpi_scale,
                        tc,
                    );
                }
            }
            true
        }
        _ => false,
    }
}
