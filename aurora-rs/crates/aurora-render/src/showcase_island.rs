use std::path::Path;

use anyhow::Result;
use aurora_core::ColorMode;
use aurora_design::{
    resolve_theme_by_id, IconBakeContext, IconLook, InteractionState, MaterialKind, MaterialSpec,
    SurfaceRadii, TypeRole, WindowsSystemPalette,
};

use crate::capture::render_offscreen_to_png;
use crate::showcase::{draw_atmospheric_wallpaper, synth_app_icon_bgra};
use crate::{GpuContext, IconAtlas, IconKind, RectF, SemanticTileTone, TextAlign, TextLayoutCache};

/// Renders the collapsed Dynamic Island Liquid Pill and 4-Tab Expanded Aurora Crown Control Deck
/// (`Canlı Sahne` · `Süper Raf` · `Araçlar` · `Telemetri`) into a high-DPI PNG showcase.
pub(crate) fn render_dynamic_island_showcase(
    gpu: &GpuContext,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_px = (820.0_f32 * scale).round() as u32;
    let h_px = (468.0_f32 * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let pill_mat = MaterialSpec::resolve(
        MaterialKind::ClearCrystal,
        ColorMode::Dark,
        theme.surface1,
        theme.border_strong,
        false,
        true,
    );
    let panel_mat = MaterialSpec::resolve(
        MaterialKind::FrostedMica,
        ColorMode::Dark,
        theme.surface1,
        theme.border_strong,
        false,
        true,
    );
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let bake_ctx = IconBakeContext::from_theme(&theme);
    let art_src = synth_app_icon_bgra(64, (56, 189, 248), (124, 58, 237), 5);
    let art_key = atlas.insert_with_look("album-art", &art_src, IconLook::Original, &bake_ctx);
    let dev_gen = gpu.device_generation();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        draw_atmospheric_wallpaper(p, w, h, false);

        p.draw_text_role(
            "Aurora Crystal v9 · 4-Sekmeli Dinamik Ada (Canlı Sahne · Süper Raf · Araçlar · Telemetri)",
            RectF::new(36.0, 12.0, w - 72.0, 18.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        // 1. Collapsed Dynamic Island Liquid Pill
        let pill_r = RectF::new((w - 404.0) * 0.5, 36.0, 404.0, 44.0);
        let pill_radii = SurfaceRadii::for_dynamic_island(false);
        p.draw_crystal_surface(pill_r, pill_radii.outer, &theme, &pill_mat, true);

        let mini_art = RectF::new(pill_r.x + 10.0, pill_r.center_y() - 14.0, 28.0, 28.0);
        if let Some(ref key) = art_key {
            let _ = p.draw_atlas_icon(&mut atlas, dev_gen, key, mini_art, 7.0);
        }
        p.draw_text_role(
            "Aurora Nocturne",
            RectF::new(mini_art.right() + 10.0, pill_r.y + 7.0, 148.0, 16.0),
            TypeRole::ChipPrimary,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_text_role(
            "Hans Zimmer · Çalıyor",
            RectF::new(mini_art.right() + 10.0, pill_r.y + 23.0, 148.0, 14.0),
            TypeRole::ChipSecondary,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        for (i, bh) in [8.0f32, 16.0, 11.0, 14.0].iter().enumerate() {
            let bx = pill_r.x + 220.0 + i as f32 * 6.0;
            p.fill_rounded_rect(
                RectF::new(bx, pill_r.center_y() - bh * 0.5, 3.0, *bh),
                1.5,
                theme.accent_primary,
            );
        }
        p.draw_hairline_divider(
            pill_r.x + 258.0,
            pill_r.y + 11.0,
            pill_r.x + 258.0,
            pill_r.bottom() - 11.0,
            &theme,
            scale,
        );
        p.fill_circle(
            pill_r.x + 276.0,
            pill_r.center_y(),
            4.0,
            theme.state_success,
        );
        p.draw_text_role(
            "86%",
            RectF::new(pill_r.x + 288.0, pill_r.y, 40.0, pill_r.h),
            TypeRole::ChipNumeric,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_text_role(
            "14:28",
            RectF::new(pill_r.right() - 68.0, pill_r.y, 54.0, pill_r.h),
            TypeRole::ChipNumeric,
            theme.text_primary,
            TextAlign::Right,
            true,
            false,
            scale,
            &mut text_cache,
        );

        // 2. Expanded 4-Tab Symmetrical Dynamic Island Control Deck
        let cc_r = RectF::new(36.0, 94.0, w - 72.0, 356.0);
        let cc_radii = SurfaceRadii::for_dynamic_island(true);
        p.draw_crystal_surface(cc_r, cc_radii.outer, &theme, &panel_mat, true);

        let tabs = [
            (IconKind::Headphones, "Canlı Sahne"),
            (IconKind::Clip, "Süper Raf"),
            (IconKind::Bolt, "Araçlar"),
            (IconKind::Activity, "Telemetri"),
        ];
        let tab_bar = RectF::new(cc_r.x + 22.0, cc_r.y + 12.0, cc_r.w - 44.0, 34.0);
        p.draw_recessed_tab_strip(tab_bar, &tabs, 0, &theme, scale, &mut text_cache);

        let by = cc_r.y + 58.0;
        let lx = cc_r.x + 22.0;
        let gutter = 18.0;
        let col_w = (cc_r.w - 44.0 - gutter) * 0.5;
        let rx = lx + col_w + gutter;
        let card_fill = theme.surface_elevated.with_alpha(0.46);
        let card_border = theme.border_subtle.with_alpha(0.38);

        // Left column: Sculptural Vinyl Now Playing Card
        let media_card = RectF::new(lx, by, col_w, 122.0);
        p.fill_rounded_rect(media_card, cc_radii.card, card_fill);
        p.stroke_rounded_rect(media_card, cc_radii.card, card_border, 0.9, false);

        let stage_r = RectF::new(media_card.x + 6.0, media_card.y + 8.0, 152.0, 106.0);
        p.draw_vinyl_media_stage(
            stage_r,
            None,
            theme.accent_primary,
            theme.accent_secondary,
            &theme,
            0,
            0.65,
        );

        let mx = stage_r.right() + 10.0;
        let mw = (media_card.right() - 12.0 - mx).max(60.0);
        p.draw_text_role(
            "Aurora Nocturne",
            RectF::new(mx, media_card.y + 12.0, mw, 20.0),
            TypeRole::SectionTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_text_role(
            "Hans Zimmer · Spatial",
            RectF::new(mx, media_card.y + 32.0, mw, 15.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        let prev_r = RectF::new(mx, media_card.y + 53.0, 30.0, 26.0);
        let play_r = RectF::new(prev_r.right() + 8.0, media_card.y + 53.0, 36.0, 26.0);
        let next_r = RectF::new(play_r.right() + 8.0, media_card.y + 53.0, 30.0, 26.0);
        for (r, ico, pri) in [
            (prev_r, IconKind::Prev, false),
            (play_r, IconKind::Pause, true),
            (next_r, IconKind::Next, false),
        ] {
            p.draw_interaction_frame(r, 8.0, InteractionState::Default, pri, &theme);
            let col = if pri {
                theme.accent_ink
            } else {
                theme.text_primary
            };
            p.draw_icon(ico, r.center_x(), r.center_y(), 12.5, col);
        }

        p.draw_slider_toned(
            RectF::new(mx, media_card.y + 86.0, mw, 14.0),
            0.42,
            InteractionState::Default,
            &theme,
            true,
        );
        p.draw_text_role(
            "1:42",
            RectF::new(mx, media_card.y + 100.0, 50.0, 14.0),
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_text_role(
            "4:18",
            RectF::new(mx + mw - 50.0, media_card.y + 100.0, 50.0, 14.0),
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            scale,
            &mut text_cache,
        );

        // Left column: 4 Semantic Tonal Quick-Control Cards (2x2 grid)
        let tiles = [
            (
                IconKind::Wifi,
                "Wi-Fi",
                "Fiber 5G",
                SemanticTileTone::Emerald,
                true,
            ),
            (
                IconKind::Bluetooth,
                "Bluetooth",
                "XM5 · %82",
                SemanticTileTone::Sapphire,
                true,
            ),
            (
                IconKind::Moon,
                "Odak",
                "Çalışma",
                SemanticTileTone::Amethyst,
                true,
            ),
            (
                IconKind::Coffee,
                "Uyanık",
                "Aktif",
                SemanticTileTone::Amber,
                true,
            ),
        ];
        let tile_gap = 10.0;
        let tile_w = (col_w - tile_gap) * 0.5;
        let tile_h = 58.0;
        let tile_y0 = media_card.bottom() + 10.0;
        for (i, &(ico, label, kicker, tone, active)) in tiles.iter().enumerate() {
            let col_i = (i % 2) as f32;
            let row_i = (i / 2) as f32;
            let tr = RectF::new(
                lx + col_i * (tile_w + tile_gap),
                tile_y0 + row_i * (tile_h + tile_gap),
                tile_w,
                tile_h,
            );
            p.draw_semantic_quick_tile(
                tr,
                cc_radii.card - 2.0,
                ico,
                label,
                Some(kicker),
                tone,
                active,
                InteractionState::Default,
                &theme,
                scale,
                &mut text_cache,
            );
        }

        // Calm Privacy & Device Footer
        let fy = tile_y0 + tile_h * 2.0 + tile_gap + 10.0;
        p.fill_circle(lx + 6.0, fy + 8.0, 3.8, theme.state_success);
        p.draw_text_role(
            "Gizlilik Koruması Aktif · Kamera ve Mikrofon Kapalı",
            RectF::new(lx + 16.0, fy, col_w - 16.0, 16.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        // Right column: Grouped Tonal Card 1 — System Sliders (single focal accent)
        let sys_card = RectF::new(rx, by, col_w, 134.0);
        p.fill_rounded_rect(sys_card, cc_radii.card, card_fill);
        p.stroke_rounded_rect(sys_card, cc_radii.card, card_border, 0.9, false);
        p.draw_text_role(
            "SİSTEM VE EKRAN",
            RectF::new(
                sys_card.x + 14.0,
                sys_card.y + 10.0,
                sys_card.w - 28.0,
                14.0,
            ),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        for (i, (ico, label, val, pct, accented)) in [
            (IconKind::Volume, "Ana Ses", 0.74f32, "74%", true),
            (IconKind::Mic, "Mikrofon", 0.60, "60%", false),
            (IconKind::Sun, "Dell U2723QE (DDC/CI)", 0.82, "82%", false),
        ]
        .iter()
        .enumerate()
        {
            let y = sys_card.y + 28.0 + i as f32 * 34.0;
            p.draw_icon(*ico, sys_card.x + 21.0, y + 7.5, 13.0, theme.text_primary);
            p.draw_text_role(
                label,
                RectF::new(sys_card.x + 36.0, y, sys_card.w - 94.0, 15.0),
                TypeRole::RowTitle,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_text_role(
                pct,
                RectF::new(sys_card.right() - 56.0, y, 42.0, 15.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_slider_toned(
                RectF::new(sys_card.x + 14.0, y + 16.0, sys_card.w - 28.0, 14.0),
                *val,
                InteractionState::Default,
                &theme,
                *accented,
            );
        }

        // Right column: Grouped Tonal Card 2 — Calm App Mixer (toned sliders & switches)
        let mix_card = RectF::new(rx, sys_card.bottom() + 12.0, col_w, 136.0);
        p.fill_rounded_rect(mix_card, cc_radii.card, card_fill);
        p.stroke_rounded_rect(mix_card, cc_radii.card, card_border, 0.9, false);
        p.draw_text_role(
            "UYGULAMA MİKSERİ",
            RectF::new(
                mix_card.x + 14.0,
                mix_card.y + 10.0,
                mix_card.w - 28.0,
                14.0,
            ),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        for (i, (name, val, pct, active)) in [
            ("Spotify", 0.88f32, "88%", true),
            ("Firefox", 0.64, "64%", true),
            ("Discord", 0.0, "0%", false),
        ]
        .iter()
        .enumerate()
        {
            let y = mix_card.y + 28.0 + i as f32 * 35.0;
            p.draw_text_role(
                name,
                RectF::new(mix_card.x + 14.0, y, 120.0, 15.0),
                TypeRole::Control,
                if *active {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_text_role(
                pct,
                RectF::new(mix_card.right() - 102.0, y, 42.0, 15.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_toggle_switch_toned(
                RectF::new(mix_card.right() - 50.0, y - 0.5, 36.0, 18.0),
                *active,
                InteractionState::Default,
                &theme,
                false,
            );
            p.draw_slider_toned(
                RectF::new(mix_card.x + 14.0, y + 16.0, mix_card.w - 72.0, 14.0),
                *val,
                if *active {
                    InteractionState::Default
                } else {
                    InteractionState::Disabled
                },
                &theme,
                false,
            );
        }
    })
}
