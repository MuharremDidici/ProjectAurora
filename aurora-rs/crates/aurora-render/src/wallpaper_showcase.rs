use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use aurora_core::{Color, ColorMode};
use aurora_design::{
    pick_readable_ink_color, resolve_theme_by_id, scene_for_theme, scene_subtitle_tr,
    theme_pack_by_id, RadiusProfile, ThemeSnapshot, TypeRole, WindowsSystemPalette,
    SIGNATURE_THEME_IDS,
};

use crate::capture::render_offscreen_rgba;
use crate::wallpaper_scenes::draw_aurora_scene;
use crate::{FontFamily, GpuContext, Painter, RectF, TextAlign, TextLayoutCache};

static ATOMIC_NONCE: AtomicU64 = AtomicU64::new(1);

/// Renders an ultra-clean floating capsule dock nestled at the bottom of `stage`, adapting
/// seamlessly to BOTH Dark and Light (e.g. `SolarCeramic`) themes across Studio cards (`~220 px`)
/// and full high-DPI showcase posters (`~560+ px`) with zero text clipping.
pub fn draw_aurora_mini_dock(
    painter: &Painter<'_>,
    stage: RectF,
    snap: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    if stage.w < 48.0 || stage.h < 28.0 {
        return;
    }
    let is_light = snap.color_mode == ColorMode::Light;
    let dock_h = (stage.h * 0.138).clamp(11.0, 44.0);
    let dock_w = (stage.w * 0.90).min(stage.w - 8.0).max(36.0);
    let bottom_inset = (stage.h * 0.052).max(4.5);
    let dock = RectF::new(
        stage.x + (stage.w - dock_w) * 0.5,
        stage.bottom() - bottom_inset - dock_h,
        dock_w,
        dock_h,
    );
    let radius = match snap.radius_profile {
        RadiusProfile::Sharp => (dock_h * 0.28).max(3.0),
        RadiusProfile::Squircle => dock_h * 0.44,
        RadiusProfile::Capsule => dock_h * 0.50,
    };

    // Grounded shadow + porcelain/glass capsule shell + crisp 1 DIP optical rim
    let sh = RectF::new(
        dock.x - 1.0,
        dock.y + dock_h * 0.14,
        dock.w + 2.0,
        dock.h + 1.5,
    );
    let sh_col = if is_light {
        Color::rgba(20, 23, 31, 0.16)
    } else {
        Color::BLACK.with_alpha(0.40)
    };
    painter.fill_rounded_rect(sh, radius + 1.0, sh_col);

    let shell_fill = if is_light {
        snap.surface_elevated.with_alpha(0.94)
    } else {
        snap.surface1.with_alpha(0.92)
    };
    painter.fill_rounded_rect(dock, radius, shell_fill);
    painter.fill_rounded_rect(
        RectF::new(
            dock.x + 1.0,
            dock.y + 1.0,
            dock.w - 2.0,
            (dock.h * 0.36).max(2.0),
        ),
        (radius - 0.5).max(1.0),
        Color::WHITE.with_alpha(if is_light { 0.52 } else { 0.08 }),
    );
    painter.stroke_rounded_rect(
        dock,
        radius,
        snap.border_strong
            .with_alpha(if is_light { 0.80 } else { 0.88 }),
        1.0,
        false,
    );

    let pad_x = (dock_h * 0.32).clamp(4.0, 11.0);
    let gap = (dock_h * 0.16).clamp(2.0, 5.5);
    let cy = dock.center_y();
    let icon_sz = (dock_h * 0.56).clamp(6.0, 21.0);
    let icon_rad = (icon_sz * 0.26).clamp(1.5, 5.0);
    let mut x = dock.x + pad_x;

    // Left zone: 4-dot launcher emblem + 4 keynote colorful app squircles with crisp symbols
    let launch_cx = x + icon_sz * 0.42;
    let d_off = icon_sz * 0.20;
    let d_r = (icon_sz * 0.13).clamp(0.9, 2.6);
    for &(dx, dy) in &[
        (-d_off, -d_off),
        (d_off, -d_off),
        (-d_off, d_off),
        (d_off, d_off),
    ] {
        painter.fill_circle(launch_cx + dx, cy + dy, d_r, snap.accent_primary);
    }
    x += icon_sz + gap;

    let is_titanium = snap.id == "obsidian-silk";
    // Rich vertical gradient app squircles (browser sky-blue, terminal obsidian-mint,
    // music rose-coral, files emerald-amber); ObsidianSilk stays pure brushed titanium.
    let tiles: [(Color, Color); 4] = if is_titanium {
        [
            (Color::from_hex("#64748B"), Color::from_hex("#334155")),
            (Color::from_hex("#334155"), Color::from_hex("#0F172A")),
            (Color::from_hex("#CBD5E1"), Color::from_hex("#64748B")),
            (Color::from_hex("#94A3B8"), Color::from_hex("#475569")),
        ]
    } else {
        [
            (Color::from_hex("#38BDF8"), Color::from_hex("#1D4ED8")),
            (Color::from_hex("#334155"), Color::from_hex("#0F172A")),
            (Color::from_hex("#FB7185"), Color::from_hex("#BE123C")),
            (Color::from_hex("#FBBF24"), Color::from_hex("#D97706")),
        ]
    };
    for (idx, &(c_top, c_bot)) in tiles.iter().enumerate() {
        let tr = RectF::new(x, cy - icon_sz * 0.5, icon_sz, icon_sz);
        painter.fill_linear_gradient_rounded(tr, icon_rad, c_top, c_bot, true);
        // Subtle glossy top specular lip + crisp optical outer rim
        let lip_h = (icon_sz * 0.34).max(1.8);
        painter.fill_rounded_rect(
            RectF::new(tr.x + 1.0, tr.y + 0.8, (tr.w - 2.0).max(1.0), lip_h),
            (icon_rad - 0.8).max(0.8),
            Color::WHITE.with_alpha(if is_light { 0.30 } else { 0.22 }),
        );
        painter.stroke_rounded_rect(
            tr,
            icon_rad,
            if is_light {
                Color::BLACK.with_alpha(0.10)
            } else {
                Color::WHITE.with_alpha(0.24)
            },
            0.75,
            false,
        );
        draw_mini_app_symbol(painter, tr, idx, is_titanium);
        if idx == 1 {
            let dot_y = dock.bottom() - (dock_h * 0.095).max(1.2);
            painter.fill_circle(
                tr.center_x(),
                dot_y,
                (dock_h * 0.055).clamp(0.8, 1.8),
                snap.accent_primary,
            );
        }
        x += icon_sz + gap;
    }

    // Center zone: compact media pill + crisp accent status/weather pill
    let pill_h = (dock_h * 0.58).clamp(6.5, 21.0);
    let pill_r = pill_h * 0.5;
    let media_w = (dock_w * 0.138).clamp(15.0, 58.0);
    let status_w = (dock_w * 0.122).clamp(14.0, 52.0);
    let center_x = (dock.x + dock_w * 0.455 - (media_w + gap + status_w) * 0.5).max(x + gap);
    let pill_bg = if is_light {
        snap.surface2.with_alpha(0.98)
    } else {
        snap.surface2.with_alpha(0.95)
    };

    let media_r = RectF::new(center_x, cy - pill_h * 0.5, media_w, pill_h);
    painter.fill_rounded_rect(media_r, pill_r, pill_bg);
    painter.stroke_rounded_rect(
        media_r,
        pill_r,
        snap.border_subtle.with_alpha(0.82),
        0.75,
        false,
    );
    let px = media_r.x + pill_h * 0.42;
    let pr = pill_h * 0.21;
    painter.fill_triangle(
        (px - pr * 0.6, cy - pr),
        (px + pr * 0.9, cy),
        (px - pr * 0.6, cy + pr),
        snap.text_primary.with_alpha(0.90),
    );
    let bx = px + pr * 1.8;
    let bw = (media_r.right() - bx - pill_h * 0.30).max(3.0);
    let bh = (pill_h * 0.15).max(1.2);
    painter.fill_rounded_rect(
        RectF::new(bx, cy - bh * 1.15, bw, bh),
        bh * 0.5,
        snap.text_primary.with_alpha(0.68),
    );
    painter.fill_rounded_rect(
        RectF::new(bx, cy + bh * 0.35, bw * 0.62, bh),
        bh * 0.5,
        snap.text_secondary.with_alpha(0.58),
    );

    let status_r = RectF::new(media_r.right() + gap, cy - pill_h * 0.5, status_w, pill_h);
    let ink = pick_readable_ink_color(snap.accent_primary);
    painter.fill_rounded_rect(status_r, pill_r, snap.accent_primary);
    let sx = status_r.x + pill_h * 0.42;
    painter.fill_circle(sx, cy, (pill_h * 0.19).clamp(1.2, 3.8), ink);
    if dock_h >= 18.0 {
        let lr = RectF::new(
            sx + pill_h * 0.24,
            status_r.y,
            (status_r.right() - sx - pill_h * 0.30).max(4.0),
            status_r.h,
        );
        draw_mini_label(painter, "22°", lr, dock_h, ink, dpi_scale, text_cache);
    } else {
        let dx = sx + pill_h * 0.36;
        let dw = (status_r.right() - dx - pill_h * 0.26).max(3.0);
        painter.fill_rounded_rect(
            RectF::new(dx, cy - bh * 0.5, dw, bh),
            bh * 0.5,
            ink.with_alpha(0.88),
        );
    }

    // Right zone: 3 compact circular quick-action glyphs + crisp time pill
    let time_w = if dock_h >= 18.0 {
        (dock_w * 0.150).clamp(36.0, 66.0)
    } else {
        (dock_w * 0.125).clamp(14.0, 38.0)
    };
    let time_r = RectF::new(
        dock.right() - pad_x - time_w,
        cy - pill_h * 0.5,
        time_w,
        pill_h,
    );
    painter.fill_rounded_rect(time_r, pill_r, pill_bg);
    painter.stroke_rounded_rect(
        time_r,
        pill_r,
        snap.border_subtle.with_alpha(0.82),
        0.75,
        false,
    );
    if dock_h >= 18.0 {
        draw_mini_label(
            painter,
            "10:00",
            time_r.inset(2.5, 0.0),
            dock_h,
            snap.text_primary,
            dpi_scale,
            text_cache,
        );
    } else {
        painter.fill_rounded_rect(
            RectF::new(time_r.x + time_w * 0.20, cy - bh * 0.5, time_w * 0.60, bh),
            bh * 0.5,
            snap.text_primary.with_alpha(0.78),
        );
    }

    let btn_r = (pill_h * 0.41).clamp(2.2, 8.2);
    let mut rx = time_r.x - gap * 1.1 - btn_r;
    for i in 0..3 {
        if rx - btn_r <= status_r.right() + gap * 0.6 {
            break;
        }
        painter.fill_circle(rx, cy, btn_r, snap.surface3.with_alpha(0.92));
        let col = if i == 0 {
            snap.accent_primary
        } else {
            snap.text_secondary
        };
        if btn_r >= 4.2 {
            draw_mini_quick_glyph(painter, rx, cy, btn_r, i, col);
        } else {
            painter.fill_circle(rx, cy, (btn_r * 0.36).max(1.0), col);
        }
        rx -= btn_r * 2.0 + gap * 0.70;
    }
}

/// Draws crisp miniature vector symbol strokes inside each showcase app squircle.
fn draw_mini_app_symbol(painter: &Painter<'_>, tr: RectF, idx: usize, is_titanium: bool) {
    let (cx, cy) = (tr.center_x(), tr.center_y());
    let s = tr.w;
    let sw = (s * 0.082).clamp(0.8, 1.65);
    let ink = Color::WHITE.with_alpha(0.94);

    match idx {
        // 0: Compass / Browser (ring + diagonal diamond pointer)
        0 => {
            let r = s * 0.28;
            painter.stroke_circle(cx, cy, r, ink.with_alpha(0.90), sw * 0.9, false);
            painter.fill_triangle(
                (cx + r * 0.56, cy - r * 0.56),
                (cx + r * 0.16, cy + r * 0.16),
                (cx - r * 0.16, cy - r * 0.16),
                ink,
            );
            painter.fill_triangle(
                (cx - r * 0.56, cy + r * 0.56),
                (cx + r * 0.16, cy + r * 0.16),
                (cx - r * 0.16, cy - r * 0.16),
                if is_titanium {
                    Color::from_hex("#CBD5E1").with_alpha(0.85)
                } else {
                    Color::from_hex("#BAE6FD").with_alpha(0.92)
                },
            );
        }
        // 1: Terminal (`>_` prompt in crisp emerald/silver)
        1 => {
            let prompt = if is_titanium {
                Color::from_hex("#E2E8F0")
            } else {
                Color::from_hex("#34D399")
            };
            let px = cx - s * 0.22;
            painter.draw_line(
                px,
                cy - s * 0.16,
                px + s * 0.17,
                cy,
                prompt,
                sw * 1.1,
                false,
            );
            painter.draw_line(
                px + s * 0.17,
                cy,
                px,
                cy + s * 0.16,
                prompt,
                sw * 1.1,
                false,
            );
            painter.draw_line(
                cx + s * 0.04,
                cy + s * 0.16,
                cx + s * 0.25,
                cy + s * 0.16,
                ink,
                sw * 1.05,
                false,
            );
        }
        // 2: Music / Media (twin beamed eighth note)
        2 => {
            let head_r = (s * 0.105).max(1.1);
            let lx = cx - s * 0.14;
            let rx = cx + s * 0.14;
            let by = cy + s * 0.17;
            let ty = cy - s * 0.18;
            painter.fill_circle(lx, by, head_r, ink);
            painter.fill_circle(rx, by - s * 0.04, head_r, ink);
            painter.draw_line(
                lx + head_r * 0.72,
                by,
                lx + head_r * 0.72,
                ty,
                ink,
                sw,
                false,
            );
            painter.draw_line(
                rx + head_r * 0.72,
                by - s * 0.04,
                rx + head_r * 0.72,
                ty - s * 0.04,
                ink,
                sw,
                false,
            );
            painter.draw_line(
                lx + head_r * 0.68,
                ty,
                rx + head_r * 0.76,
                ty - s * 0.04,
                ink,
                sw * 1.45,
                false,
            );
        }
        // 3: Files / Folder (crisp tabbed rounded folder silhouette)
        _ => {
            let fw = s * 0.56;
            let fh = s * 0.36;
            let fx = cx - fw * 0.5;
            let fy = cy - fh * 0.38;
            painter.fill_rounded_rect(
                RectF::new(fx, fy - fh * 0.20, fw * 0.44, fh * 0.36),
                (s * 0.05).max(0.6),
                ink.with_alpha(0.86),
            );
            painter.fill_rounded_rect(RectF::new(fx, fy, fw, fh), (s * 0.075).max(0.8), ink);
            painter.draw_line(
                fx + fw * 0.18,
                fy + fh * 0.32,
                fx + fw * 0.82,
                fy + fh * 0.32,
                if is_titanium {
                    Color::from_hex("#475569").with_alpha(0.42)
                } else {
                    Color::from_hex("#D97706").with_alpha(0.46)
                },
                (sw * 0.75).max(0.6),
                false,
            );
        }
    }
}

/// Tiny crisp vector glyphs for the 3 right-side quick-action circles in the mini-dock.
fn draw_mini_quick_glyph(painter: &Painter<'_>, cx: f32, cy: f32, r: f32, idx: usize, col: Color) {
    let sw = (r * 0.19).clamp(0.7, 1.3);
    match idx {
        // 0: Search magnifier (accented)
        0 => {
            let lr = r * 0.30;
            painter.stroke_circle(cx - r * 0.08, cy - r * 0.08, lr, col, sw, false);
            painter.draw_line(
                cx + lr * 0.46,
                cy + lr * 0.46,
                cx + r * 0.42,
                cy + r * 0.42,
                col,
                sw,
                false,
            );
        }
        // 1: Audio/volume dot + wave arc
        1 => {
            painter.fill_circle(cx - r * 0.16, cy, r * 0.18, col);
            painter.stroke_arc(cx - r * 0.08, cy, r * 0.34, -0.75, 0.75, col, sw * 0.9);
        }
        // 2: Control sliders (two mini horizontal tracks)
        _ => {
            let off = r * 0.22;
            painter.draw_line(
                cx - r * 0.40,
                cy - off,
                cx + r * 0.40,
                cy - off,
                col,
                sw * 0.85,
                false,
            );
            painter.draw_line(
                cx - r * 0.40,
                cy + off,
                cx + r * 0.40,
                cy + off,
                col,
                sw * 0.85,
                false,
            );
            painter.fill_circle(cx + r * 0.14, cy - off, r * 0.15, col);
            painter.fill_circle(cx - r * 0.16, cy + off, r * 0.15, col);
        }
    }
}

fn draw_mini_label(
    painter: &Painter<'_>,
    text: &str,
    r: RectF,
    dock_h: f32,
    color: Color,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    if dock_h >= 24.0 {
        painter.draw_text_role(
            text,
            r,
            TypeRole::MicroBadge,
            color,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else {
        painter.draw_text(
            text,
            r,
            (dock_h * 0.40).clamp(7.0, 9.5),
            600,
            color,
            FontFamily::Ui,
            TextAlign::Center,
            true,
            false,
        );
    }
}

/// Renders a full-resolution procedural Direct2D Aurora wallpaper PNG at `width_px × height_px`
/// and commits it atomically (`temp + sync + rename`) to `out_path`.
pub fn render_aurora_wallpaper_png(
    gpu: &GpuContext,
    theme_id: &str,
    width_px: u32,
    height_px: u32,
    out_path: &Path,
) -> Result<()> {
    let pack = theme_pack_by_id(theme_id);
    let scene = scene_for_theme(&pack.id);
    let accent = Color::from_hex(&pack.colors.accent_primary);
    let is_light = pack.color_mode == ColorMode::Light;

    let img = render_offscreen_rgba(gpu, width_px.max(1), height_px.max(1), 96.0, |p, w, h| {
        draw_aurora_scene(p, RectF::new(0.0, 0.0, w, h), scene, accent, is_light);
    })?;
    save_png_atomic(&img, out_path)
}

/// Renders the museum-grade **4×2 Project Aurora Signature Themes Showcase Poster**
/// (`2400×1040` px @ 150% DPI = `1600×693.33` DIP) showcasing all 8 original Project Aurora
/// procedural GPU suites with light/dark coordinated floating mini-docks.
pub fn render_signature_showcase_poster(gpu: &GpuContext, out_path: &Path) -> Result<()> {
    const W_PX: u32 = 2400;
    const H_PX: u32 = 1040;
    const DPI: f32 = 144.0;
    const SCALE: f32 = DPI / 96.0;

    let win = WindowsSystemPalette::default();
    let entries: Vec<_> = SIGNATURE_THEME_IDS
        .iter()
        .map(|&id| {
            let pack = theme_pack_by_id(id);
            let snap = resolve_theme_by_id(id, &win, None);
            let scene = scene_for_theme(&pack.id);
            let accent = Color::from_hex(&pack.colors.accent_primary);
            let is_light = pack.color_mode == ColorMode::Light;
            (
                pack.display_name,
                scene_subtitle_tr(scene),
                scene,
                accent,
                is_light,
                snap,
            )
        })
        .collect();

    let mut text_cache = TextLayoutCache::new();
    let img = render_offscreen_rgba(gpu, W_PX, H_PX, DPI, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#080A10"));
        p.fill_radial_glow(
            w * 0.50,
            h * 0.06,
            w * 0.68,
            h * 0.44,
            Color::from_hex("#1E293B").with_alpha(0.28),
        );

        let margin_x = 46.0_f32;
        let gap_x = 26.0_f32;
        let gap_y = 34.0_f32;
        let card_w = (w - margin_x * 2.0 - gap_x * 3.0) / 4.0;
        let art_h = (card_w * 9.0 / 16.0).round();
        let row_h = art_h + 56.0;
        let start_y = ((h - (row_h * 2.0 + gap_y)) * 0.5 + 14.0).max(58.0);

        p.draw_text_role(
            "PROJECT AURORA · İMZA TASARIM PAKETLERİ",
            RectF::new(margin_x, 22.0, w * 0.55, 18.0),
            TypeRole::SectionKicker,
            Color::from_hex("#CBD5E1"),
            TextAlign::Left,
            true,
            false,
            SCALE,
            &mut text_cache,
        );
        p.draw_text_role(
            "8 Özgün Pure Native Direct2D Prosedürel Duvar Kağıdı · Sıfır WebView2",
            RectF::new(w * 0.40, 22.0, w * 0.60 - margin_x, 18.0),
            TypeRole::Caption,
            Color::from_hex("#64748B"),
            TextAlign::Right,
            true,
            false,
            SCALE,
            &mut text_cache,
        );

        for (idx, (title, subtitle, scene, accent, is_light, snap)) in entries.iter().enumerate() {
            let x = margin_x + (idx % 4) as f32 * (card_w + gap_x);
            let y = start_y + (idx / 4) as f32 * (row_h + gap_y);
            let art_r = RectF::new(x, y, card_w, art_h);

            p.draw_soft_shadow(art_r, 14.0, 0.55, 6.0, 12.0);
            let clipped = p.push_rounded_clip(art_r, 14.0);
            draw_aurora_scene(p, art_r, *scene, *accent, *is_light);
            draw_aurora_mini_dock(p, art_r, snap, SCALE, &mut text_cache);
            if clipped {
                p.pop_rounded_clip();
            }
            let rim_a = if *is_light { 0.30 } else { 0.14 };
            p.stroke_rounded_rect(art_r, 14.0, Color::WHITE.with_alpha(rim_a), 1.0, false);

            let title_r = RectF::new(x + 2.0, art_r.bottom() + 11.0, card_w - 58.0, 22.0);
            p.draw_text_role(
                title,
                title_r,
                TypeRole::SectionTitle,
                Color::from_hex("#F8FAFC"),
                TextAlign::Left,
                true,
                false,
                SCALE,
                &mut text_cache,
            );
            // Palette swatch dots aligned right of each signature title
            let dot_y = title_r.center_y();
            for (di, &swatch) in [snap.surface2, snap.accent_primary, snap.accent_secondary]
                .iter()
                .enumerate()
            {
                let dx = art_r.right() - 28.0 + di as f32 * 11.0;
                p.fill_circle(dx, dot_y, 3.8, swatch);
                p.stroke_circle(dx, dot_y, 3.8, Color::WHITE.with_alpha(0.26), 0.75, false);
            }

            let sub_r = RectF::new(x + 2.0, title_r.bottom() + 2.0, card_w - 4.0, 18.0);
            p.draw_text_role(
                subtitle,
                sub_r,
                TypeRole::Body,
                Color::from_hex("#94A3B8"),
                TextAlign::Left,
                true,
                false,
                SCALE,
                &mut text_cache,
            );
        }
    })?;
    save_png_atomic(&img, out_path)
}

fn save_png_atomic(img: &image::RgbaImage, out_path: &Path) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }
    }
    let nonce = ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let name = out_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("wallpaper.png");
    let tmp = out_path.with_file_name(format!(".{name}.{pid}.{nonce}.tmp"));

    let res = (|| -> Result<()> {
        let file = File::create(&tmp).with_context(|| format!("create {}", tmp.display()))?;
        let mut writer = BufWriter::new(file);
        img.write_to(&mut writer, image::ImageFormat::Png)
            .context("encode PNG")?;
        writer.flush().context("flush temp PNG")?;
        writer
            .into_inner()
            .map_err(|e| anyhow::anyhow!("unwrap PNG writer: {e}"))?
            .sync_all()
            .context("sync temp PNG")?;
        Ok(())
    })();
    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp, out_path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err)
            .with_context(|| format!("rename {} -> {}", tmp.display(), out_path.display()));
    }
    Ok(())
}
