use std::path::Path;

use anyhow::Result;
use aurora_core::ColorMode;
use aurora_design::{
    resolve_theme_by_id, IconBakeContext, IconLook, InteractionState, MaterialKind, MaterialSpec,
    SurfaceRadii, TypeRole, WindowsSystemPalette,
};

use crate::capture::render_offscreen_to_png;
use crate::showcase::{draw_atmospheric_wallpaper, synth_app_icon_bgra};
use crate::{GpuContext, IconAtlas, IconKind, RectF, TextAlign, TextLayoutCache};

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

        // 4-Tab Bar (`Canlı Sahne` active · `Süper Raf` · `Araçlar` · `Telemetri`)
        let tabs = [
            (IconKind::Headphones, "Canlı Sahne", true),
            (IconKind::Clip, "Süper Raf", false),
            (IconKind::Bolt, "Araçlar", false),
            (IconKind::Activity, "Telemetri", false),
        ];
        let tab_x = cc_r.x + 22.0;
        let tab_y = cc_r.y + 11.0;
        let tab_gap = 8.0;
        let tab_w = ((cc_r.w - 44.0) - tab_gap * 3.0) / 4.0;
        let tab_rad = (cc_radii.control - 1.0).max(7.0);
        for (i, (ico, label, active)) in tabs.iter().enumerate() {
            let tr = RectF::new(tab_x + i as f32 * (tab_w + tab_gap), tab_y, tab_w, 28.0);
            let style =
                p.draw_interaction_frame(tr, tab_rad, InteractionState::Default, *active, &theme);
            let ink = if *active { theme.accent_ink } else { style.ink };
            p.draw_icon(*ico, tr.x + 18.0, tr.center_y(), 13.0, ink);
            p.draw_text_role(
                label,
                RectF::new(tr.x + 32.0, tr.y, tr.w - 38.0, tr.h),
                TypeRole::Control,
                ink,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
        }

        let by = cc_r.y + 52.0;
        p.draw_hairline_divider(
            cc_r.x + 22.0,
            by - 6.0,
            cc_r.right() - 22.0,
            by - 6.0,
            &theme,
            scale,
        );

        let mid_x = cc_r.center_x();
        p.draw_hairline_divider(mid_x, by + 2.0, mid_x, cc_r.bottom() - 16.0, &theme, scale);

        // Left column: Media Stage + Quick Toggles + Privacy/BT Status
        let lx = cc_r.x + 22.0;
        let lw = mid_x - lx - 20.0;
        p.draw_text_role(
            "Medya ve Hızlı Kontroller",
            RectF::new(lx, by, lw, 16.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        let big_art = RectF::new(lx, by + 22.0, 56.0, 56.0);
        if let Some(ref key) = art_key {
            let _ = p.draw_atlas_icon(&mut atlas, dev_gen, key, big_art, 11.0);
        }
        p.draw_text_role(
            "Aurora Nocturne",
            RectF::new(big_art.right() + 14.0, big_art.y + 1.0, lw - 74.0, 20.0),
            TypeRole::SectionTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_text_role(
            "Hans Zimmer · Live Spatial Mix",
            RectF::new(big_art.right() + 14.0, big_art.y + 21.0, lw - 74.0, 15.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        let prev_r = RectF::new(big_art.right() + 14.0, big_art.y + 39.0, 28.0, 24.0);
        let play_r = RectF::new(prev_r.right() + 6.0, big_art.y + 39.0, 30.0, 24.0);
        let next_r = RectF::new(play_r.right() + 6.0, big_art.y + 39.0, 28.0, 24.0);
        for (r, ico, pri) in [
            (prev_r, IconKind::Prev, false),
            (play_r, IconKind::Pause, true),
            (next_r, IconKind::Next, false),
        ] {
            p.draw_interaction_frame(r, 7.0, InteractionState::Default, pri, &theme);
            let col = if pri {
                theme.accent_ink
            } else {
                theme.text_primary
            };
            p.draw_icon(ico, r.center_x(), r.center_y(), 12.5, col);
        }

        p.draw_slider(
            RectF::new(lx, by + 92.0, lw, 16.0),
            0.42,
            InteractionState::Default,
            &theme,
        );
        p.draw_text_role(
            "1:42",
            RectF::new(lx, by + 109.0, 60.0, 15.0),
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
            RectF::new(lx + lw - 60.0, by + 109.0, 60.0, 15.0),
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            scale,
            &mut text_cache,
        );

        p.draw_hairline_divider(lx, by + 132.0, lx + lw, by + 132.0, &theme, scale);

        let toggles = [
            (IconKind::Wifi, "Wi-Fi", InteractionState::Selected),
            (IconKind::Bluetooth, "Bluetooth", InteractionState::Selected),
            (IconKind::Moon, "Odak", InteractionState::Default),
            (IconKind::Coffee, "Uyanık", InteractionState::FocusVisible),
        ];
        let btn_w = (lw - 24.0) / 4.0;
        for (i, (ico, lbl, st)) in toggles.iter().enumerate() {
            let br = RectF::new(lx + i as f32 * (btn_w + 8.0), by + 144.0, btn_w, 52.0);
            let style = p.draw_interaction_frame(br, cc_radii.control, *st, false, &theme);
            p.draw_icon(*ico, br.center_x(), br.y + 18.0, 15.0, style.ink);
            p.draw_text_role(
                lbl,
                RectF::new(br.x + 2.0, br.y + 33.0, br.w - 4.0, 15.0),
                TypeRole::ChipSecondary,
                style.ink,
                TextAlign::Center,
                true,
                false,
                scale,
                &mut text_cache,
            );
        }

        p.draw_hairline_divider(lx, by + 208.0, lx + lw, by + 208.0, &theme, scale);
        p.fill_circle(lx + 7.0, by + 229.0, 4.2, theme.state_success);
        p.draw_text_role(
            "Kamera ve Mikrofon Kapalı · Gizlilik Koruması Aktif",
            RectF::new(lx + 20.0, by + 220.0, lw - 20.0, 18.0),
            TypeRole::Caption,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        p.draw_icon(
            IconKind::Headphones,
            lx + 7.0,
            by + 254.0,
            14.0,
            theme.text_secondary,
        );
        p.draw_text_role(
            "Sony WH-1000XM5 · Stereo · %82",
            RectF::new(lx + 22.0, by + 245.0, lw - 22.0, 18.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        // Right column: Master/Mic/DDC-CI Sliders + Per-App Audio Mixer
        let rx = mid_x + 22.0;
        let rw = cc_r.right() - 22.0 - rx;
        p.draw_text_role(
            "Ses, DDC/CI Parlaklık ve Mikser",
            RectF::new(rx, by, rw, 16.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        for (i, (ico, label, val, pct)) in [
            (IconKind::Volume, "Ana Ses", 0.74f32, "74%"),
            (IconKind::Mic, "Mikrofon", 0.60, "60%"),
            (IconKind::Sun, "Dell U2723QE (DDC/CI)", 0.82, "82%"),
        ]
        .iter()
        .enumerate()
        {
            let y = by + 22.0 + i as f32 * 40.0;
            p.draw_icon(*ico, rx + 8.0, y + 8.0, 14.0, theme.text_primary);
            p.draw_text_role(
                label,
                RectF::new(rx + 24.0, y, rw - 72.0, 17.0),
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
                RectF::new(rx + rw - 46.0, y, 46.0, 17.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_slider(
                RectF::new(rx, y + 18.0, rw, 15.0),
                *val,
                InteractionState::Default,
                &theme,
            );
        }

        p.draw_hairline_divider(rx, by + 146.0, rx + rw, by + 146.0, &theme, scale);

        for (i, (name, val, pct, active)) in [
            ("Spotify", 0.88f32, "88%", true),
            ("Firefox", 0.64, "64%", true),
            ("Discord", 0.0, "0%", false),
        ]
        .iter()
        .enumerate()
        {
            let y = by + 156.0 + i as f32 * 38.0;
            p.draw_text_role(
                name,
                RectF::new(rx, y, 100.0, 16.0),
                TypeRole::Control,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_text_role(
                pct,
                RectF::new(rx + rw - 92.0, y, 42.0, 16.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_toggle_switch(
                RectF::new(rx + rw - 40.0, y - 1.0, 38.0, 18.0),
                *active,
                InteractionState::Default,
                &theme,
            );
            p.draw_slider(
                RectF::new(rx, y + 18.0, rw - 52.0, 14.0),
                *val,
                if *active {
                    InteractionState::Default
                } else {
                    InteractionState::Disabled
                },
                &theme,
            );
        }
    })
}
