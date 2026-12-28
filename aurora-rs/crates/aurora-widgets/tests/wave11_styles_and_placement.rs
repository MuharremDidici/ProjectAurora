//! Comprehensive Wave 11 integration & GPU tests verifying:
//! 1. Dock `media` always stays visible when idle (`!has_session`), is enabled by default in
//!    `aurora_core::default_dock_widgets()`, offers 6 museum-grade styles with live `IconAtlas`
//!    album covers, and exposes exact `dock_media_controls_sub_hit` transport hit zones.
//! 2. All 23 `SUPPORTED_DESKTOP_WIDGET_KINDS` offer 3–5 distinct styles, render cleanly across
//!    EVERY variant on GPU, and Edit Mode `[Stil]` cycles every variant cleanly.
//! 3. `place_new_desktop_widget_without_moving_existing` NEVER moves existing user widgets,
//!    avoids overlap across real viewports, and cascades without ever piling up at `(12, 36)`.

use std::collections::HashSet;

use anyhow::Result;
use aurora_core::{default_dock_widgets, DesktopWidgetInstance, SUPPORTED_DESKTOP_WIDGET_KINDS};
use aurora_design::{
    resolve_theme_by_id, BgraSurface, IconBakeContext, IconLook, InteractionState,
    WindowsSystemPalette,
};
use aurora_render::{GpuContext, IconAtlas, RectF, TextLayoutCache};
use aurora_widgets::{
    desktop_widget_variant_label_tr, desktop_widget_variants, dock_media_controls_sub_hit,
    dock_widget_variants, normalize_desktop_widget_variant, normalize_dock_widget_variant,
    place_new_desktop_widget_without_moving_existing, preferred_dock_widget_width_dip_variant,
    render_dock_widget_in_slot_with_atlas, DesktopCanvas, VisibilityCondition, WidgetDataSnapshot,
    WidgetRegistry,
};

fn mk_desktop(id: &str, kind: &str, variant: &str, x: i32, y: i32) -> DesktopWidgetInstance {
    DesktopWidgetInstance {
        id: id.into(),
        kind: kind.into(),
        variant: variant.into(),
        skin: "clear-crystal".into(),
        size: "M".into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes").then(|| "Aurora Wave 11 notu".into()),
        photo_path: None,
        countdown_title: (kind == "countdown").then(|| "v9.0 Lansman".into()),
        countdown_date: (kind == "countdown").then(|| "2027-01-15".into()),
    }
}

#[test]
fn dock_media_is_always_visible_enabled_by_default_and_supports_6_styles_with_sub_hits(
) -> Result<()> {
    // 1. Default dock widgets enable `media` in `before-apps` (`apps-left`).
    let defaults = default_dock_widgets();
    let media_cfg = defaults
        .iter()
        .find(|w| w.kind == "media")
        .ok_or_else(|| anyhow::anyhow!("media must exist in default_dock_widgets"))?;
    assert!(
        media_cfg.enabled,
        "media dock widget must be enabled by default"
    );
    assert_eq!(media_cfg.effective_zone(), "before-apps");

    // 2. VisibilityCondition is Always -> stays visible when idle (`!has_session && !is_playing`).
    let reg = WidgetRegistry::new();
    let media_widget = reg
        .dock_widget("media")
        .ok_or_else(|| anyhow::anyhow!("media dock widget must be registered"))?;
    assert_eq!(
        media_widget.meta().default_visibility,
        VisibilityCondition::Always
    );
    let mut idle_data = WidgetDataSnapshot::sample_showcase();
    idle_data.media.has_session = false;
    idle_data.media.is_playing = false;
    idle_data.media.title.clear();
    idle_data.media.artist.clear();
    assert!(
        media_widget.is_visible(&media_widget.meta().default_visibility, &idle_data),
        "Dock media must stay visible when idle"
    );

    // 3. Exact 10 canonical Dock Media variants & backward-compatible normalization.
    let vars = dock_widget_variants("media");
    assert_eq!(
        vars,
        &[
            ("default", "Stüdyo Kapsül"),
            ("vinyl", "Vinil Disk"),
            ("controls", "Tam Kontrollü"),
            ("waveform", "Canlı Dalga"),
            ("cassette", "Braun Kaset"),
            ("compact", "Minimal Rozet"),
            ("cd-jewel", "Kristal CD Kutusu"),
            ("beo-wheel", "B&O Kadran"),
            ("vu-analog", "Analog VU Metre"),
            ("stage-glass", "Sahne Camı"),
        ]
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "studio-bar"),
        "default"
    );
    assert_eq!(normalize_dock_widget_variant("media", "vinyl"), "vinyl");
    assert_eq!(
        normalize_dock_widget_variant("media", "controls"),
        "controls"
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "waveform"),
        "waveform"
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "cassette"),
        "cassette"
    );
    assert_eq!(normalize_dock_widget_variant("media", "compact"), "compact");
    assert_eq!(
        normalize_dock_widget_variant("media", "cd-jewel"),
        "cd-jewel"
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "beo-wheel"),
        "beo-wheel"
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "vu-analog"),
        "vu-analog"
    );
    assert_eq!(
        normalize_dock_widget_variant("media", "stage-glass"),
        "stage-glass"
    );

    // 4. `dock_media_controls_sub_hit` hits cleanly across ALL interactive Dock Media styles.
    for style in ["controls", "stage-glass"] {
        let slot = RectF::new(10.0, 4.0, 220.0, 44.0);
        assert_eq!(
            dock_media_controls_sub_hit(slot, style, slot.x + 28.0, slot.center_y()),
            None
        );
        let next_cx = slot.right() - 6.0 - 11.0;
        let play_cx = slot.right() - 6.0 - 22.0 - 3.5 - 12.0;
        let prev_cx = slot.right() - 6.0 - 22.0 - 3.5 - 24.0 - 3.5 - 11.0;
        assert_eq!(
            dock_media_controls_sub_hit(slot, style, prev_cx, slot.center_y()),
            Some("prev")
        );
        assert_eq!(
            dock_media_controls_sub_hit(slot, style, play_cx, slot.center_y()),
            Some("play_pause")
        );
        assert_eq!(
            dock_media_controls_sub_hit(slot, style, next_cx, slot.center_y()),
            Some("next")
        );
    }
    // B&O wheel exposes play_pause + next circular micro controls on right; wheel/body opens flyout.
    let beo_slot = RectF::new(10.0, 4.0, 198.0, 44.0);
    assert_eq!(
        dock_media_controls_sub_hit(
            beo_slot,
            "beo-wheel",
            beo_slot.x + 30.0,
            beo_slot.center_y()
        ),
        None
    );
    let beo_next_cx = beo_slot.right() - 6.5 - 10.5;
    let beo_play_cx = beo_slot.right() - 6.5 - 21.0 - 4.0 - 10.5;
    assert_eq!(
        dock_media_controls_sub_hit(beo_slot, "beo-wheel", beo_play_cx, beo_slot.center_y()),
        Some("play_pause")
    );
    assert_eq!(
        dock_media_controls_sub_hit(beo_slot, "beo-wheel", beo_next_cx, beo_slot.center_y()),
        Some("next")
    );
    // Single right circular Play/Pause badge styles return Some("play_pause"); body returns None.
    for style in ["default", "vinyl", "cd-jewel", "vu-analog"] {
        let def_slot = RectF::new(10.0, 4.0, 188.0, 44.0);
        assert_eq!(
            dock_media_controls_sub_hit(def_slot, style, def_slot.x + 40.0, def_slot.center_y()),
            None
        );
        assert_eq!(
            dock_media_controls_sub_hit(
                def_slot,
                style,
                def_slot.right() - 16.0,
                def_slot.center_y()
            ),
            Some("play_pause")
        );
    }

    // 5. GPU verification: ALL 6 Dock Media styles render crisply with live IconAtlas artwork AND idle!
    let gpu = GpuContext::new()?;
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let playing_data = WidgetDataSnapshot::sample_showcase();
    let mut atlas = IconAtlas::new();
    let mut px = vec![0u8; 64 * 64 * 4];
    for chunk in px.as_chunks_mut::<4>().0 {
        chunk[0] = 240;
        chunk[1] = 120;
        chunk[2] = 60;
        chunk[3] = 255;
    }
    let _ = atlas.insert_with_look(
        "__media_art__",
        &BgraSurface {
            width: 64,
            height: 64,
            pixels: px,
        },
        IconLook::Original,
        &IconBakeContext::from_theme(&dark),
    );
    let dev_gen = gpu.device_generation();
    let mut tc = TextLayoutCache::new();

    for (label, snap) in [("playing", &playing_data), ("idle", &idle_data)] {
        let mut shots: Vec<(&str, Vec<u8>)> = Vec::new();
        for &(var_id, _) in vars {
            let w = preferred_dock_widget_width_dip_variant("media", var_id, snap);
            let rgba = aurora_render::render_offscreen_rgba(&gpu, 240, 56, 96.0, |p, _, _| {
                render_dock_widget_in_slot_with_atlas(
                    p,
                    RectF::new(8.0, 6.0, w, 44.0),
                    "media",
                    Some(var_id),
                    InteractionState::Default,
                    snap,
                    &dark,
                    1.0,
                    true,
                    &mut tc,
                    Some(&mut atlas),
                    dev_gen,
                );
            })?;
            let lit = rgba.pixels().filter(|px| px[3] > 60).count();
            assert!(
                lit > 120,
                "Dock media `{var_id}` ({label}) rendered too few pixels ({lit})"
            );
            shots.push((var_id, rgba.into_raw()));
        }
        for i in 0..shots.len() {
            for j in (i + 1)..shots.len() {
                let diff = shots[i]
                    .1
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(shots[j].1.as_chunks::<4>().0.iter())
                    .filter(|(a, b)| {
                        a[0].abs_diff(b[0]) > 4
                            || a[1].abs_diff(b[1]) > 4
                            || a[2].abs_diff(b[2]) > 4
                            || a[3].abs_diff(b[3]) > 4
                    })
                    .count();
                assert!(
                    diff > 80,
                    "Dock media `{}` vs `{}` ({label}) must render distinctly (only {diff} diff px)",
                    shots[i].0,
                    shots[j].0
                );
            }
        }
    }
    assert!(
        atlas.gpu_uploads() >= 1,
        "Live IconAtlas __media_art__ cover must upload and draw on GPU"
    );
    Ok(())
}

#[test]
fn all_23_desktop_widgets_render_cleanly_and_cycle_every_variant() -> Result<()> {
    assert_eq!(SUPPORTED_DESKTOP_WIDGET_KINDS.len(), 23);
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();

    for &kind in SUPPORTED_DESKTOP_WIDGET_KINDS {
        let variants = desktop_widget_variants(kind);
        assert!(
            variants.len() >= 3,
            "Desktop widget `{kind}` should offer >= 3 distinct styles, got {}",
            variants.len()
        );

        // Verify Edit Mode `cycle_widget_variant` visits EVERY variant cleanly and wraps back.
        let mut cycle_canvas = DesktopCanvas::new(1280.0, 720.0);
        cycle_canvas.widgets = vec![mk_desktop("w-cyc", kind, variants[0].0, 40, 40)];
        let mut visited: Vec<String> = Vec::new();
        for _ in 0..variants.len() {
            let norm = normalize_desktop_widget_variant(kind, &cycle_canvas.widgets[0].variant);
            assert!(!desktop_widget_variant_label_tr(kind, norm).is_empty());
            visited.push(norm.to_string());
            assert!(
                cycle_canvas.cycle_widget_variant("w-cyc"),
                "cycle_widget_variant stuck on {kind}"
            );
        }
        let uniq: HashSet<&String> = visited.iter().collect();
        assert_eq!(
            uniq.len(),
            variants.len(),
            "Edit Mode [Stil] must visit all {} variants for `{kind}` (visited: {visited:?})",
            variants.len()
        );
        assert_eq!(
            normalize_desktop_widget_variant(kind, &cycle_canvas.widgets[0].variant),
            variants[0].0
        );

        // Render every single variant on GPU and verify non-empty + pairwise distinct pixels!
        let mut renders: Vec<(&str, Vec<u8>)> = Vec::new();
        for &(var_id, _) in variants {
            let mut canvas = DesktopCanvas::new(420.0, 240.0);
            canvas.widgets = vec![mk_desktop("w-v", kind, var_id, 20, 20)];
            let rgba = aurora_render::render_offscreen_rgba(&gpu, 420, 240, 96.0, |p, _, _| {
                let _ = canvas.paint(p, &mut tc, &reg, &dark, 1.0, &data, 1, 1, true);
            })?;
            let lit = rgba.pixels().filter(|px| px[3] > 60).count();
            assert!(
                lit > 500,
                "Desktop widget `{kind}:{var_id}` rendered too few pixels ({lit})"
            );
            renders.push((var_id, rgba.into_raw()));
        }
        for i in 0..renders.len() {
            for j in (i + 1)..renders.len() {
                let diff = renders[i]
                    .1
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(renders[j].1.as_chunks::<4>().0.iter())
                    .filter(|(a, b)| {
                        a[0].abs_diff(b[0]) > 4
                            || a[1].abs_diff(b[1]) > 4
                            || a[2].abs_diff(b[2]) > 4
                    })
                    .count();
                assert!(
                    diff > 180,
                    "Desktop widget `{kind}` styles `{}` vs `{}` must render distinctly (only {diff} diff px)",
                    renders[i].0,
                    renders[j].0
                );
            }
        }
    }
    Ok(())
}

#[test]
fn zero_shift_placement_never_moves_existing_widgets_and_never_piles_at_origin() {
    let vw = 1920;
    let vh = 1080;

    // User manually positioned 3 widgets in arbitrary custom locations.
    let mut existing = vec![
        mk_desktop("u-1", "clock", "default", 120, 96),
        mk_desktop("u-2", "media", "vinyl", -384, 64),
        mk_desktop("u-3", "notes", "sticky-amber", 640, 320),
    ];
    let snapshot_before: Vec<(String, i32, i32)> =
        existing.iter().map(|w| (w.id.clone(), w.x, w.y)).collect();

    // Add 8 new widgets one-by-one using zero-shift placement.
    let to_add = [
        "weather",
        "system",
        "battery",
        "pomodoro",
        "calendar",
        "todo",
        "world-clock-desk",
        "storage-desk",
    ];
    for (idx, kind) in to_add.iter().enumerate() {
        let mut nw = mk_desktop(&format!("new-{idx}"), kind, "default", -376, 40);
        place_new_desktop_widget_without_moving_existing(&existing, &mut nw, vw, vh);
        existing.push(nw);

        // Existing user widgets MUST NEVER have moved by even 1 DIP!
        for (i, (id, ox, oy)) in snapshot_before.iter().enumerate() {
            assert_eq!(&existing[i].id, id);
            assert_eq!(existing[i].x, *ox, "existing widget {id} x shifted!");
            assert_eq!(existing[i].y, *oy, "existing widget {id} y shifted!");
        }
    }

    // Verify strictly zero overlap among ALL 11 widgets on 1920x1080.
    let mut canvas = DesktopCanvas::new(vw as f32, vh as f32);
    canvas.widgets = existing.clone();
    let rects: Vec<RectF> = canvas
        .widgets
        .iter()
        .map(|w| canvas.resolve_widget_rect(w))
        .collect();
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            assert!(
                !rects[i].intersects(rects[j]),
                "Zero-shift placement overlapped widget {i} ({}) and {j} ({}): {:?} vs {:?}",
                canvas.widgets[i].kind,
                canvas.widgets[j].kind,
                rects[i],
                rects[j]
            );
        }
    }

    // Even when a small viewport (900x640) is completely saturated, new widgets cascade cleanly
    // instead of piling up at `(12, 36)`.
    let mut crowded: Vec<DesktopWidgetInstance> = Vec::new();
    let mut positions = Vec::new();
    for i in 0..10 {
        let mut w = mk_desktop(&format!("c-{i}"), "weather", "default", -376, 40);
        place_new_desktop_widget_without_moving_existing(&crowded, &mut w, 900, 640);
        positions.push((w.x, w.y));
        crowded.push(w);
    }
    let at_origin_pile = positions
        .iter()
        .filter(|&&(x, y)| x == 12 && y == 36)
        .count();
    assert!(
        at_origin_pile <= 1,
        "Widgets must never pile up at (12, 36): {positions:?}"
    );
    let uniq_pos: HashSet<(i32, i32)> = positions.iter().copied().collect();
    assert!(
        uniq_pos.len() >= 8,
        "Cascading must spread widgets across distinct positions: {positions:?}"
    );
}

#[test]
fn ten_horological_desktop_clocks_render_distinctly_in_dark_and_porcelain_light() -> Result<()> {
    let clock_vars = desktop_widget_variants("clock");
    assert_eq!(
        clock_vars,
        &[
            ("default", "Editoryal"),
            ("analog", "Braun AW10"),
            ("word-clock", "Kelime Saati"),
            ("flip", "Mekanik Flip"),
            ("orbital", "Yörünge Kronograf"),
            ("swiss-railway", "İsviçre Garı (SBB)"),
            ("chronograph", "Mekanik Kronograf"),
            ("nixie-tube", "Nixie Vakum Tüpü"),
            ("dot-matrix", "LED Matris"),
            ("solar-horizon", "Güneş Ufku"),
        ]
    );

    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light = resolve_theme_by_id("aurora-glass-light", &win, None);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();

    for (theme_name, theme) in [("dark", &dark), ("porcelain-light", &light)] {
        let mut renders: Vec<(&str, Vec<u8>)> = Vec::new();
        for &(var_id, _) in clock_vars {
            let mut canvas = DesktopCanvas::new(420.0, 240.0);
            canvas.widgets = vec![mk_desktop("w-clk", "clock", var_id, 20, 20)];
            let rgba = aurora_render::render_offscreen_rgba(&gpu, 420, 240, 144.0, |p, _, _| {
                let _ = canvas.paint(p, &mut tc, &reg, theme, 1.5, &data, 1, 1, true);
            })?;
            let lit = rgba.pixels().filter(|px| px[3] > 60).count();
            assert!(
                lit > 1200,
                "Desktop clock `{var_id}` ({theme_name}) rendered too few pixels ({lit})"
            );
            renders.push((var_id, rgba.into_raw()));
        }
        for i in 0..renders.len() {
            for j in (i + 1)..renders.len() {
                let diff = renders[i]
                    .1
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(renders[j].1.as_chunks::<4>().0.iter())
                    .filter(|(a, b)| {
                        a[0].abs_diff(b[0]) > 4
                            || a[1].abs_diff(b[1]) > 4
                            || a[2].abs_diff(b[2]) > 4
                    })
                    .count();
                assert!(
                    diff > 400,
                    "Desktop clocks `{}` vs `{}` ({theme_name}) must be visually distinct (only {diff} diff px)",
                    renders[i].0,
                    renders[j].0
                );
            }
        }
    }
    Ok(())
}
