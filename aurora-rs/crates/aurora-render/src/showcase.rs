use std::path::{Path, PathBuf};

use anyhow::Result;
use aurora_core::{Color, ColorMode};
use aurora_design::{
    resolve_theme_by_id, BgraSurface, IconBakeContext, IconLook, InteractionState, MaterialKind,
    MaterialSpec, RadiusProfile, SurfaceRadii, ThemeSnapshot, TypeRole, UserOverrides,
    WindowsSystemPalette,
};

use crate::capture::render_offscreen_to_png;
use crate::showcase_island::render_dynamic_island_showcase;
use crate::showcase_strip::render_theme_comparison_strip;
use crate::{GpuContext, IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

/// Generates all Aurora Crystal v9 headless GPU golden PNG showcases into `out_dir`.
/// Returns the exact paths of every generated PNG for visual audit and regression testing.
pub fn generate_golden_showcases(out_dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out_dir)?;
    let gpu = GpuContext::new()?;
    let mut outputs = Vec::with_capacity(4);

    let dock_path = out_dir.join("floating-dock-tahoe-dark-150dpi.png");
    render_floating_dock_showcase(&gpu, &dock_path, 144.0)?;
    outputs.push(dock_path);

    let island_path = out_dir.join("dynamic-island-expanded-150dpi.png");
    render_dynamic_island_showcase(&gpu, &island_path, 144.0)?;
    outputs.push(island_path);

    let strip_100 = out_dir.join("theme-comparison-strip-100dpi.png");
    render_theme_comparison_strip(&gpu, &strip_100, 96.0)?;
    outputs.push(strip_100);

    let strip_150 = out_dir.join("theme-comparison-strip-150dpi.png");
    render_theme_comparison_strip(&gpu, &strip_150, 144.0)?;
    outputs.push(strip_150);

    Ok(outputs)
}

pub(crate) fn draw_atmospheric_wallpaper(p: &Painter<'_>, w: f32, h: f32, light: bool) {
    let full = RectF::new(0.0, 0.0, w, h);
    if light {
        p.fill_linear_gradient_rounded(
            full,
            0.0,
            Color::from_hex("#DCE6F2"),
            Color::from_hex("#EDE9E1"),
            true,
        );
        p.fill_radial_glow(
            w * 0.20,
            h * 0.25,
            w * 0.36,
            h * 0.55,
            Color::from_hex("#93C5FD").with_alpha(0.32),
        );
        p.fill_radial_glow(
            w * 0.78,
            h * 0.72,
            w * 0.38,
            h * 0.55,
            Color::from_hex("#FDBA74").with_alpha(0.24),
        );
    } else {
        p.fill_linear_gradient_rounded(
            full,
            0.0,
            Color::from_hex("#091124"),
            Color::from_hex("#13233F"),
            true,
        );
        p.fill_radial_glow(
            w * 0.22,
            h * 0.22,
            w * 0.35,
            h * 0.65,
            Color::from_hex("#0EA5E9").with_alpha(0.30),
        );
        p.fill_radial_glow(
            w * 0.76,
            h * 0.34,
            w * 0.32,
            h * 0.60,
            Color::from_hex("#6366F1").with_alpha(0.26),
        );
        p.fill_radial_glow(
            w * 0.52,
            h * 0.85,
            w * 0.45,
            h * 0.40,
            Color::from_hex("#14B8A6").with_alpha(0.20),
        );
    }
}

/// Synthesizes crisp premultiplied BGRA app-icon artwork for deterministic headless golden renders.
pub(crate) fn synth_app_icon_bgra(
    dim: u32,
    top_rgb: (u8, u8, u8),
    bot_rgb: (u8, u8, u8),
    glyph_kind: u8,
) -> BgraSurface {
    let mut pixels = vec![0u8; (dim as usize) * (dim as usize) * 4];
    let fdim = dim as f32;
    let half = fdim * 0.5;
    for y in 0..dim {
        let ny = ((y as f32 + 0.5) - half) / (half * 0.88);
        let ty = y as f32 / fdim;
        for x in 0..dim {
            let nx = ((x as f32 + 0.5) - half) / (half * 0.88);
            let d = (nx.abs().powf(4.5) + ny.abs().powf(4.5)).powf(1.0 / 4.5);
            let cov = (1.0 - (d - 0.96) * (fdim * 0.22)).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            let mut r = (top_rgb.0 as f32 * (1.0 - ty) + bot_rgb.0 as f32 * ty) / 255.0;
            let mut g = (top_rgb.1 as f32 * (1.0 - ty) + bot_rgb.1 as f32 * ty) / 255.0;
            let mut b = (top_rgb.2 as f32 * (1.0 - ty) + bot_rgb.2 as f32 * ty) / 255.0;

            let hl = ((-nx * 0.5 - ny * 0.86).clamp(0.0, 1.0)).powf(2.2) * 0.16;
            r = (r + hl).min(1.0);
            g = (g + hl).min(1.0);
            b = (b + hl).min(1.0);

            let ga = glyph_coverage(nx, ny, glyph_kind, 2.2 / fdim);
            if ga > 0.0 {
                let tint = if glyph_kind == 3 && ny < -0.14 {
                    0.88
                } else {
                    1.0
                };
                r = r + (0.97 * tint - r) * ga;
                g = g + (0.98 * tint - g) * ga;
                b = b + (1.0 * tint - b) * ga;
            }

            let idx = ((y as usize) * (dim as usize) + (x as usize)) * 4;
            pixels[idx] = (b * cov * 255.0).round() as u8;
            pixels[idx + 1] = (g * cov * 255.0).round() as u8;
            pixels[idx + 2] = (r * cov * 255.0).round() as u8;
            pixels[idx + 3] = (cov * 255.0).round() as u8;
        }
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    let (dx, dy) = (pax - bax * h, pay - bay * h);
    (dx * dx + dy * dy).sqrt()
}

fn sd_round_box(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - hw + r;
    let qy = py.abs() - hh + r;
    let out = ((qx.max(0.0)).powi(2) + (qy.max(0.0)).powi(2)).sqrt();
    out + qx.max(qy).min(0.0) - r
}

fn glyph_coverage(nx: f32, ny: f32, glyph_kind: u8, aa: f32) -> f32 {
    let d = match glyph_kind {
        // 0: Terminal prompt (`>_`)
        0 => {
            let c1 = sd_segment(nx, ny, -0.40, -0.24, -0.10, 0.0) - 0.075;
            let c2 = sd_segment(nx, ny, -0.40, 0.24, -0.10, 0.0) - 0.075;
            let under = sd_segment(nx, ny, 0.04, 0.24, 0.42, 0.24) - 0.070;
            c1.min(c2).min(under)
        }
        // 1: Code brackets (`</>`)
        1 => {
            let l1 = sd_segment(nx, ny, -0.24, -0.26, -0.50, 0.0) - 0.068;
            let l2 = sd_segment(nx, ny, -0.24, 0.26, -0.50, 0.0) - 0.068;
            let r1 = sd_segment(nx, ny, 0.24, -0.26, 0.50, 0.0) - 0.068;
            let r2 = sd_segment(nx, ny, 0.24, 0.26, 0.50, 0.0) - 0.068;
            let sl = sd_segment(nx, ny, 0.10, -0.34, -0.10, 0.34) - 0.060;
            l1.min(l2).min(r1).min(r2).min(sl)
        }
        // 2: Browser globe & tilted orbital ring
        2 => {
            let rad = (nx * nx + ny * ny).sqrt();
            let outer = (rad - 0.36).abs() - 0.056;
            let eq = (sd_segment(nx, ny, -0.34, 0.0, 0.34, 0.0) - 0.036).max(rad - 0.35);
            let tilt_x = nx * 0.88 + ny * 0.47;
            let tilt_y = -nx * 0.47 + ny * 0.88;
            let ring = (((tilt_x / 0.60).powi(2) + (tilt_y / 0.21).powi(2)).sqrt() - 1.0).abs()
                * 0.24
                - 0.044;
            outer.min(eq).min(ring)
        }
        // 3: Folder tab
        3 => {
            let body = sd_round_box(nx, ny - 0.08, 0.50, 0.34, 0.09);
            let tab = sd_round_box(nx + 0.22, ny + 0.24, 0.24, 0.14, 0.07);
            let crease = (ny + 0.10).abs() - 0.025;
            body.min(tab)
                .max(if nx.abs() < 0.42 && ny > -0.14 && ny < -0.06 {
                    -crease
                } else {
                    -1.0
                })
        }
        // 4: Calendar grid
        4 => {
            let frame = sd_round_box(nx, ny - 0.05, 0.46, 0.40, 0.10);
            let hdr = sd_round_box(nx, ny + 0.23, 0.46, 0.12, 0.06);
            let ring_l = sd_segment(nx, ny, -0.22, -0.46, -0.22, -0.26) - 0.055;
            let ring_r = sd_segment(nx, ny, 0.22, -0.46, 0.22, -0.26) - 0.055;
            let mut dot = 1.0_f32;
            for gy in [0.02_f32, 0.24] {
                for gx in [-0.24_f32, 0.0, 0.24] {
                    dot = dot.min(sd_round_box(nx - gx, ny - gy, 0.068, 0.068, 0.025));
                }
            }
            let body_shell = frame.abs() - 0.045;
            body_shell.min(hdr).min(ring_l).min(ring_r).min(dot)
        }
        // 5: Media note (beamed double eighth note)
        _ => {
            let h1 = ((nx + 0.24).powi(2) * 0.72 + (ny - 0.26).powi(2) * 1.15).sqrt() - 0.16;
            let h2 = ((nx - 0.22).powi(2) * 0.72 + (ny - 0.18).powi(2) * 1.15).sqrt() - 0.16;
            let s1 = sd_segment(nx, ny, -0.10, 0.24, -0.10, -0.34) - 0.048;
            let s2 = sd_segment(nx, ny, 0.36, 0.16, 0.36, -0.42) - 0.048;
            let beam = sd_segment(nx, ny, -0.10, -0.34, 0.36, -0.42) - 0.068;
            h1.min(h2).min(s1).min(s2).min(beam)
        }
    };
    (0.5 - d / aa.max(0.01)).clamp(0.0, 1.0)
}

fn render_floating_dock_showcase(gpu: &GpuContext, out_path: &Path, dpi: f32) -> Result<()> {
    let scale = dpi / 96.0;
    let w_px = (1180.0_f32 * scale).round() as u32;
    let h_px = (280.0_f32 * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let material = MaterialSpec::resolve(
        MaterialKind::LiquidGlass,
        ColorMode::Dark,
        theme.surface1,
        theme.border_strong,
        false,
        true,
    );
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let bake_ctx = IconBakeContext::from_theme(&theme);
    let dev_gen = gpu.device_generation();

    let app_defs = [
        ("terminal", (34, 42, 58), (15, 23, 42), 0u8),
        ("vscode", (14, 165, 233), (37, 99, 235), 1u8),
        ("browser", (56, 189, 248), (99, 102, 241), 2u8),
        ("explorer", (251, 191, 36), (217, 119, 6), 3u8),
        ("teams", (99, 102, 241), (79, 70, 229), 4u8),
        ("music", (16, 185, 129), (5, 150, 105), 5u8),
    ];
    let mut dock_keys = Vec::with_capacity(app_defs.len());
    for &(id, c1, c2, g) in &app_defs {
        let src = synth_app_icon_bgra(64, c1, c2, g);
        if let Some(key) = atlas.insert_with_look(id, &src, IconLook::Original, &bake_ctx) {
            dock_keys.push(key);
        }
    }
    let look_sample = synth_app_icon_bgra(64, (14, 165, 233), (99, 102, 241), 1);
    let mut look_keys = Vec::with_capacity(IconLook::ALL.len());
    for look in IconLook::ALL {
        if let Some(key) = atlas.insert_with_look("look-demo", &look_sample, look, &bake_ctx) {
            look_keys.push((look, key));
        }
    }

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        draw_atmospheric_wallpaper(p, w, h, false);
        p.draw_text_role(
            "Aurora Crystal v9 · Floating Dock (Tahoe Liquid Glass · Snell n=1.5 Rim · 150% DPI)",
            RectF::new(36.0, 18.0, w - 72.0, 20.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        let dock_r = RectF::new(36.0, 52.0, w - 72.0, 62.0);
        let radii = SurfaceRadii::for_dock(dock_r.h, RadiusProfile::Squircle);
        p.draw_crystal_surface(dock_r, radii.outer, &theme, &material, true);

        let start_r = RectF::new(dock_r.x + 12.0, dock_r.center_y() - 19.0, 38.0, 38.0);
        p.draw_interaction_frame(
            start_r,
            radii.control,
            InteractionState::Default,
            false,
            &theme,
        );
        p.draw_icon(
            IconKind::Grid,
            start_r.center_x(),
            start_r.center_y(),
            17.0,
            theme.accent_primary,
        );

        let search_r = RectF::new(start_r.right() + 6.0, dock_r.center_y() - 19.0, 38.0, 38.0);
        p.draw_interaction_frame(
            search_r,
            radii.control,
            InteractionState::Hover,
            false,
            &theme,
        );
        p.draw_icon(
            IconKind::Search,
            search_r.center_x(),
            search_r.center_y(),
            16.0,
            theme.text_primary,
        );

        let div1_x = search_r.right() + 12.0;
        p.draw_hairline_divider(
            div1_x,
            dock_r.y + 14.0,
            div1_x,
            dock_r.bottom() - 14.0,
            &theme,
            scale,
        );

        let mut x = div1_x + 14.0;
        for (idx, key) in dock_keys.iter().enumerate() {
            let hovered = idx == 1;
            let icon_sz = if hovered { 42.0 } else { 38.0 };
            let icon_y = dock_r.center_y() - icon_sz * 0.5 - if hovered { 3.0 } else { 1.0 };
            let icon_r = RectF::new(x, icon_y, icon_sz, icon_sz);
            if hovered {
                p.fill_rounded_rect(icon_r.outset(4.0, 3.0), radii.control, theme.control_hover);
            }
            let _ = p.draw_atlas_icon(&mut atlas, dev_gen, key, icon_r, 0.0);
            if idx != 3 {
                let dot_col = if hovered {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                };
                p.fill_circle(
                    icon_r.center_x(),
                    dock_r.bottom() - 6.0,
                    if hovered { 2.5 } else { 1.8 },
                    dot_col,
                );
            }
            if idx == 4 {
                p.draw_presence_jewel(
                    icon_r.right() - 4.0,
                    icon_r.bottom() - 4.0,
                    theme.state_success,
                    theme.surface1,
                );
                p.draw_unread_badge(
                    icon_r.right() - 2.0,
                    icon_r.y + 4.0,
                    3,
                    &theme,
                    scale,
                    &mut text_cache,
                );
            }
            x += 50.0;
        }

        let div2_x = x + 6.0;
        p.draw_hairline_divider(
            div2_x,
            dock_r.y + 14.0,
            div2_x,
            dock_r.bottom() - 14.0,
            &theme,
            scale,
        );

        let spark_box = RectF::new(div2_x + 12.0, dock_r.y + 13.0, 58.0, 34.0);
        p.draw_sparkline(
            &[18.0, 22.0, 35.0, 29.0, 44.0, 38.0, 27.0, 31.0, 24.0],
            spark_box,
            theme.accent_primary,
            0.22,
        );
        let cpu_chip = RectF::new(spark_box.right() + 2.0, dock_r.y + 10.0, 92.0, 42.0);
        p.draw_dock_chip_2line(
            cpu_chip,
            None,
            "CPU 24%",
            Some("GPU 18%"),
            true,
            InteractionState::Default,
            &theme,
            scale,
            &mut text_cache,
        );

        let media_chip = RectF::new(cpu_chip.right() + 8.0, dock_r.y + 10.0, 150.0, 42.0);
        p.draw_dock_chip_2line(
            media_chip,
            Some(IconKind::Headphones),
            "Midnight City",
            Some("M83 · 2:14"),
            false,
            InteractionState::Hover,
            &theme,
            scale,
            &mut text_cache,
        );

        let ring_cx = media_chip.right() + 22.0;
        p.draw_progress_ring(
            ring_cx,
            dock_r.center_y(),
            12.5,
            2.6,
            0.86,
            theme.surface3,
            theme.state_success,
        );
        let bat_chip = RectF::new(ring_cx + 14.0, dock_r.y + 10.0, 102.0, 42.0);
        p.draw_dock_chip_2line(
            bat_chip,
            None,
            "86%",
            Some("XM5 · 79%"),
            true,
            InteractionState::Default,
            &theme,
            scale,
            &mut text_cache,
        );

        let div3_x = bat_chip.right() + 6.0;
        p.draw_hairline_divider(
            div3_x,
            dock_r.y + 14.0,
            div3_x,
            dock_r.bottom() - 14.0,
            &theme,
            scale,
        );
        let clk_chip = RectF::new(div3_x + 6.0, dock_r.y + 10.0, 114.0, 42.0);
        p.draw_dock_chip_2line(
            clk_chip,
            None,
            "14:28:09",
            Some("28 Ara Pzt"),
            true,
            InteractionState::Default,
            &theme,
            scale,
            &mut text_cache,
        );

        let looks_bar = RectF::new(36.0, 146.0, w - 72.0, 104.0);
        p.draw_crystal_surface(looks_bar, 16.0, &theme, &theme.material, true);
        p.draw_text_role(
            "Bounded GPU IconAtlas · Off-Thread Baked App Icon Looks (6 Variants)",
            RectF::new(
                looks_bar.x + 18.0,
                looks_bar.y + 10.0,
                looks_bar.w - 36.0,
                16.0,
            ),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        let col_w = (looks_bar.w - 36.0) / 6.0;
        for (i, (look, key)) in look_keys.iter().enumerate() {
            let cx = looks_bar.x + 18.0 + col_w * (i as f32 + 0.5);
            let ir = RectF::new(cx - 21.0, looks_bar.y + 32.0, 42.0, 42.0);
            let _ = p.draw_atlas_icon(&mut atlas, dev_gen, key, ir, 0.0);
            p.draw_text_role(
                look.display_name(),
                RectF::new(cx - col_w * 0.45, looks_bar.y + 78.0, col_w * 0.9, 16.0),
                TypeRole::ChipSecondary,
                theme.text_primary,
                TextAlign::Center,
                true,
                false,
                scale,
                &mut text_cache,
            );
        }
    })
}

pub(crate) fn theme_badge_label(theme: &ThemeSnapshot) -> String {
    let report = theme.contrast_report();
    let tier = if report.primary_on_surface1 >= 7.0 {
        "AAA"
    } else {
        "AA"
    };
    format!("{tier} {:.1}:1", report.primary_on_surface1)
}

pub(crate) fn resolve_showcase_theme(id: &str) -> ThemeSnapshot {
    let mut win = WindowsSystemPalette::default();
    if id == "aurora-high-contrast" {
        win.forced_high_contrast = true;
    }
    let overrides: Option<&UserOverrides> = None;
    resolve_theme_by_id(id, &win, overrides)
}
