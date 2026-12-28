use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, ColorMode};
use aurora_design::{IconBakeContext, IconLook, InteractionState, SurfaceRadii, TypeRole};

use crate::capture::render_offscreen_to_png;
use crate::showcase::{
    draw_atmospheric_wallpaper, resolve_showcase_theme, synth_app_icon_bgra, theme_badge_label,
};
use crate::{GpuContext, IconAtlas, IconKind, RectF, TextAlign, TextLayoutCache};

const COMPARISON_THEME_IDS: [(&str, &str); 5] = [
    ("aurora-glass-light", "Porcelain Silk (Light)"),
    ("aurora-glass-dark", "Tahoe Liquid Glass (Dark)"),
    ("oled-obsidian-dark", "OLED Carbon"),
    ("braun-atelier-theme", "Braun Atelier"),
    ("aurora-high-contrast", "High Contrast (WCAG AAA)"),
];

/// Renders the 5-theme Aurora Crystal v9 comparison strip (Porcelain Light vs Tahoe Dark vs
/// OLED Carbon vs Braun Atelier vs High Contrast) at the requested DPI (`96.0` = 100%, `144.0` = 150%).
pub(crate) fn render_theme_comparison_strip(
    gpu: &GpuContext,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1200.0_f32;
    let h_dip = 620.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let themes: Vec<_> = COMPARISON_THEME_IDS
        .iter()
        .map(|&(id, title)| (title, resolve_showcase_theme(id)))
        .collect();

    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let dev_gen = gpu.device_generation();

    let base_icons = [
        (
            "term",
            synth_app_icon_bgra(48, (30, 41, 59), (15, 23, 42), 0),
        ),
        (
            "code",
            synth_app_icon_bgra(48, (14, 165, 233), (37, 99, 235), 1),
        ),
        (
            "web",
            synth_app_icon_bgra(48, (99, 102, 241), (139, 92, 246), 2),
        ),
    ];

    let mut row_icon_keys = Vec::with_capacity(themes.len());
    for (row_idx, (_, theme)) in themes.iter().enumerate() {
        let ctx = IconBakeContext::from_theme(theme);
        let look = if theme.is_high_contrast {
            IconLook::Original
        } else if row_idx == 1 {
            IconLook::LiquidGlass
        } else {
            IconLook::Original
        };
        let mut keys = Vec::with_capacity(base_icons.len());
        for (name, surf) in &base_icons {
            if let Some(k) = atlas.insert_with_look(format!("{row_idx}-{name}"), surf, look, &ctx) {
                keys.push(k);
            }
        }
        row_icon_keys.push(keys);
    }

    let dpi_pct = (scale * 100.0).round() as u32;
    let header_title = format!(
        "Aurora Crystal v9 · 5-Theme Optical Comparison Strip · {dpi_pct}% DPI ({w_px}x{h_px} px)"
    );

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        // Neutral studio stage background
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#0B0E14"));

        p.draw_text_role(
            &header_title,
            RectF::new(28.0, 14.0, w - 56.0, 22.0),
            TypeRole::SectionTitle,
            Color::from_hex("#F8FAFC"),
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        let row_h = 104.0_f32;
        let gap = 10.0_f32;
        for (idx, ((title, theme), icon_keys)) in
            themes.iter().zip(row_icon_keys.iter()).enumerate()
        {
            let y = 46.0 + idx as f32 * (row_h + gap);
            let stage_r = RectF::new(28.0, y, w - 56.0, row_h);

            // Contrasting wallpaper backdrop behind each theme row
            let clipped = p.push_rounded_clip(stage_r, 14.0);
            draw_atmospheric_wallpaper(p, w, h, theme.color_mode == ColorMode::Light);
            if clipped {
                p.pop_rounded_clip();
            }

            // Outer Aurora Crystal v9 surface shell
            let shell = stage_r.inset(14.0, 14.0);
            let radii = SurfaceRadii::for_dock(shell.h, theme.radius_profile);
            p.draw_crystal_surface(shell, radii.outer, theme, &theme.material, true);

            // Column 1: Theme Title + Material + Live Computed WCAG Badge
            p.draw_text_role(
                title,
                RectF::new(shell.x + 18.0, shell.y + 13.0, 236.0, 20.0),
                TypeRole::RowTitle,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            let mat_line = format!(
                "{} · {}",
                theme.material.kind.as_str(),
                theme.radius_profile.as_preset_str()
            );
            p.draw_text_role(
                &mat_line,
                RectF::new(shell.x + 18.0, shell.y + 36.0, 152.0, 16.0),
                TypeRole::Caption,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            let badge_r = RectF::new(shell.x + 174.0, shell.y + 35.0, 74.0, 20.0);
            p.fill_rounded_rect(badge_r, 6.0, theme.accent_soft);
            p.stroke_rounded_rect(badge_r, 6.0, theme.accent_primary, 1.0, false);
            p.draw_text_role(
                &theme_badge_label(theme),
                badge_r,
                TypeRole::ControlNumeric,
                theme.text_primary,
                TextAlign::Center,
                true,
                false,
                scale,
                &mut text_cache,
            );

            let d1 = shell.x + 266.0;
            p.draw_hairline_divider(d1, shell.y + 14.0, d1, shell.bottom() - 14.0, theme, scale);

            // Column 2: Mini Dock App Icons
            let mut ix = d1 + 16.0;
            for (k_idx, key) in icon_keys.iter().enumerate() {
                let ir = RectF::new(ix, shell.center_y() - 18.0, 36.0, 36.0);
                let _ = p.draw_atlas_icon(&mut atlas, dev_gen, key, ir, 0.0);
                p.fill_circle(
                    ir.center_x(),
                    shell.bottom() - 8.0,
                    if k_idx == 1 { 2.4 } else { 1.7 },
                    if k_idx == 1 {
                        theme.accent_primary
                    } else {
                        theme.text_secondary
                    },
                );
                ix += 46.0;
            }

            let d2 = ix + 8.0;
            p.draw_hairline_divider(d2, shell.y + 14.0, d2, shell.bottom() - 14.0, theme, scale);

            // Column 3: 2-Line Tabular Chip (Law 5)
            let chip_r = RectF::new(d2 + 10.0, shell.center_y() - 21.0, 152.0, 42.0);
            p.draw_dock_chip_2line(
                chip_r,
                Some(IconKind::Clock),
                "14:28:09",
                Some("İstanbul · 19°C"),
                true,
                InteractionState::Default,
                theme,
                scale,
                &mut text_cache,
            );

            let d3 = chip_r.right() + 10.0;
            p.draw_hairline_divider(d3, shell.y + 14.0, d3, shell.bottom() - 14.0, theme, scale);

            // Column 4: Progress Ring + Precision Slider + Readout
            let ring_cx = d3 + 28.0;
            p.draw_progress_ring(
                ring_cx,
                shell.center_y(),
                15.0,
                3.0,
                0.78,
                theme.surface3,
                theme.accent_primary,
            );
            p.draw_text_role(
                "78",
                RectF::new(ring_cx - 14.0, shell.center_y() - 8.0, 28.0, 16.0),
                TypeRole::MicroBadge,
                theme.text_primary,
                TextAlign::Center,
                true,
                false,
                scale,
                &mut text_cache,
            );

            let slider_r = RectF::new(ring_cx + 30.0, shell.center_y() - 10.0, 134.0, 20.0);
            p.draw_slider(slider_r, 0.68, InteractionState::Default, theme);
            p.draw_text_role(
                "68%",
                RectF::new(slider_r.right() + 8.0, shell.center_y() - 9.0, 38.0, 18.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );

            // Column 5: Tactile Toggle Switches + FocusVisible Primary CTA (Law 4)
            let sw1 = RectF::new(slider_r.right() + 58.0, shell.center_y() - 10.0, 38.0, 20.0);
            p.draw_toggle_switch(sw1, true, InteractionState::Default, theme);
            let sw2 = RectF::new(sw1.right() + 10.0, shell.center_y() - 10.0, 38.0, 20.0);
            p.draw_toggle_switch(sw2, false, InteractionState::Default, theme);

            let cta_r = RectF::new(shell.right() - 104.0, shell.center_y() - 16.0, 86.0, 32.0);
            let cta_style = p.draw_interaction_frame(
                cta_r,
                radii.control,
                InteractionState::FocusVisible,
                true,
                theme,
            );
            p.draw_text_role(
                "Uygula",
                cta_r,
                TypeRole::Control,
                cta_style.ink,
                TextAlign::Center,
                true,
                false,
                scale,
                &mut text_cache,
            );
        }
    })
}
