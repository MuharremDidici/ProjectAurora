//! Headless high-DPI GPU golden PNG showcase for ALL 10 Luxury Museum-Grade Dock Media Styles
//! (`dock-media-styles-150dpi.png`): rendered in BOTH Playing (live `IconAtlas` `__media_art__`)
//! AND Idle/Paused (`has_session = false`) states across Dark (Tahoe Liquid Glass) and
//! Porcelain Light (Porcelain Silk) at 150% DPI (`2520 x 1890 px`).

use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, ColorMode};
use aurora_design::{
    resolve_theme_by_id, InteractionState, MaterialKind, MaterialSpec, RadiusProfile, SurfaceRadii,
    TypeRole, WindowsSystemPalette,
};
use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_slot_render::render_dock_widget_in_slot_with_atlas;
use crate::dock_variants::{dock_widget_variants, preferred_dock_widget_width_dip_variant};
use crate::showcase_atelier::draw_studio_wallpaper;
use crate::showcase_media::build_demo_album_atlas;

/// Renders ALL 10 Luxury Dock Media styles in BOTH Playing (live album art) & Idle states across
/// Dark & Porcelain Light (`dock-media-styles-150dpi.png`, `2520 x 1890 px` at `144 DPI`).
pub fn render_dock_media_styles_showcase(
    gpu: &GpuContext,
    playing_data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 1260.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let dark_theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light_theme = resolve_theme_by_id("aurora-glass-light", &win, None);
    let mut dark_atlas = build_demo_album_atlas(&dark_theme);
    let mut light_atlas = build_demo_album_atlas(&light_theme);
    let dev_gen = gpu.device_generation();

    let mut idle_data = playing_data.clone();
    idle_data.media.has_session = false;
    idle_data.media.is_playing = false;
    idle_data.media.title.clear();
    idle_data.media.artist.clear();
    idle_data.media.position_secs = 0;

    let variants = dock_widget_variants("media");
    let mut tc = TextLayoutCache::new();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#090C12"));
        p.draw_text_role(
            "Aurora Crystal v9 · 10 Luxury Museum-Grade Dock Media Styles — Playing (Live IconAtlas Art) & Idle · Dark & Porcelain Light (150% DPI)",
            RectF::new(28.0, 14.0, w - 56.0, 26.0),
            TypeRole::SectionTitle,
            Color::from_hex("#F8FAFC"),
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );

        let panel_w = 804.0_f32;
        let panel_h = 1190.0_f32;
        let left_stage = RectF::new(28.0, 50.0, panel_w, panel_h);
        let right_stage = RectF::new(w - 28.0 - panel_w, 50.0, panel_w, panel_h);

        let stages = [
            (
                left_stage,
                false,
                "Tahoe Liquid Glass (Dark) · 10 Luxury Styles · Playing vs Idle",
                &dark_theme,
                &mut dark_atlas,
            ),
            (
                right_stage,
                true,
                "Porcelain Silk (Light) · 10 Luxury Styles · Playing vs Idle",
                &light_theme,
                &mut light_atlas,
            ),
        ];

        for (stage, light, hdr, theme, atlas) in stages {
            let clipped = p.push_rounded_clip(stage, 18.0);
            draw_studio_wallpaper(p, stage, light);
            p.draw_text_role(
                hdr,
                RectF::new(stage.x + 20.0, stage.y + 12.0, stage.w - 40.0, 20.0),
                TypeRole::SectionKicker,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );

            let glass = MaterialSpec::resolve(
                MaterialKind::LiquidGlass,
                if light {
                    ColorMode::Light
                } else {
                    ColorMode::Dark
                },
                theme.surface1,
                theme.border_strong,
                false,
                true,
            );

            let col_playing_x = stage.x + 20.0;
            let col_idle_x = stage.x + 412.0;
            let col_w = 372.0_f32;
            p.draw_text_role(
                "ÇALIYOR · LIVE GSMTC ALBÜM KAPAĞI",
                RectF::new(col_playing_x, stage.y + 36.0, col_w, 16.0),
                TypeRole::MicroBadge,
                theme.accent_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            p.draw_text_role(
                "BOŞTA / DURAKLATILDI · HER ZAMAN GÖRÜNÜR",
                RectF::new(col_idle_x, stage.y + 36.0, col_w, 16.0),
                TypeRole::MicroBadge,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );

            let row_start_y = stage.y + 58.0;
            let row_step = 111.0_f32;
            for (idx, &(var_id, label_tr)) in variants.iter().enumerate() {
                let ry = row_start_y + idx as f32 * row_step;
                p.draw_text_role(
                    &format!("{}. {}  (`{}`)", idx + 1, label_tr, var_id),
                    RectF::new(col_playing_x, ry, stage.w - 40.0, 17.0),
                    TypeRole::ChipPrimary,
                    theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    scale,
                    &mut tc,
                );

                for (cx, snap, state_tag) in [
                    (col_playing_x, playing_data, "Playing"),
                    (col_idle_x, &idle_data, "Idle"),
                ] {
                    let bar_r = RectF::new(cx, ry + 21.0, col_w, 60.0);
                    let radii = SurfaceRadii::for_dock(bar_r.h, RadiusProfile::Squircle);
                    p.draw_crystal_surface(bar_r, radii.outer, theme, &glass, true);

                    let slot_w = preferred_dock_widget_width_dip_variant("media", var_id, snap)
                        .min(bar_r.w - 28.0);
                    let slot_r = RectF::new(bar_r.x + 14.0, bar_r.y + 9.0, slot_w, 42.0);
                    render_dock_widget_in_slot_with_atlas(
                        p,
                        slot_r,
                        "media",
                        Some(var_id),
                        InteractionState::Default,
                        snap,
                        theme,
                        scale,
                        true,
                        &mut tc,
                        Some(atlas),
                        dev_gen,
                    );

                    p.draw_text_role(
                        &format!("{state_tag} · {:.0} DIP", slot_w),
                        RectF::new(
                            slot_r.right() + 8.0,
                            bar_r.y,
                            (bar_r.right() - 14.0 - slot_r.right() - 8.0).max(40.0),
                            bar_r.h,
                        ),
                        TypeRole::MicroBadge,
                        theme.text_muted,
                        TextAlign::Right,
                        true,
                        false,
                        scale,
                        &mut tc,
                    );
                }
            }

            if clipped {
                p.pop_rounded_clip();
            }
            p.stroke_rounded_rect(
                stage,
                18.0,
                theme.border_strong.with_alpha(0.55),
                1.0,
                false,
            );
        }
    })
}
