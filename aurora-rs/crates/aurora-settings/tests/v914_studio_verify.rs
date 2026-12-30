//! Tests & 150% DPI GPU verification for v9.1.4 Settings Studio additions:
//! - `DockStatusStyle` (5 Dock Status Cluster styles) in Dock -> Yerleşim ve Davranış
//! - `NotificationToastStyle` (5 Top Notification Toast styles) in Dynamic Island

use std::path::PathBuf;

use anyhow::Result;
use aurora_render::{render_offscreen_to_png, GpuContext, IconAtlas, RectF, TextLayoutCache};
use aurora_settings::{
    render_studio_frame, search_settings, DockSubTab, StudioCommand, StudioHitTarget,
    StudioSection, StudioState,
};

fn proof_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join(".reports")
        .join("verify_v914");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn dock_status_and_toast_styles_roundtrip_search_and_reset() {
    let mut state = StudioState::default();
    let r = RectF::new(0.0, 0.0, 100.0, 28.0);

    let status_ids = [
        "glass-capsule",
        "minimal-glyph",
        "segmented-bento",
        "braun-telemetry",
        "aurora-pill",
    ];
    for (idx, expected) in status_ids.iter().enumerate() {
        let _ = state.drain_commands();
        state.apply_hit_action(
            StudioHitTarget::SetDockStatusStyle(idx as u8).to_hit_action(),
            0.0,
            0.0,
            r,
        );
        assert_eq!(state.dock_status_style, *expected);
        assert_eq!(state.prefs.dock_status_style, *expected);
        let cmds = state.drain_commands();
        assert!(cmds
            .iter()
            .any(|c| matches!(c, StudioCommand::SetDockStatusStyle(s) if s == expected)));
    }

    let toast_ids = [
        "aurora-island",
        "porcelain-card",
        "minimal-ticker",
        "braun-signal",
        "neon-prism",
    ];
    for (idx, expected) in toast_ids.iter().enumerate() {
        let _ = state.drain_commands();
        state.apply_hit_action(
            StudioHitTarget::SetNotificationToastStyle(idx as u8).to_hit_action(),
            0.0,
            0.0,
            r,
        );
        assert_eq!(state.notification_toast_style, *expected);
        assert_eq!(state.prefs.notification_toast_style, *expected);
        let cmds = state.drain_commands();
        assert!(cmds
            .iter()
            .any(|c| matches!(c, StudioCommand::SetNotificationToastStyle(s) if s == expected)));
    }

    let status_hits = search_settings("dock durum alani");
    assert!(status_hits
        .iter()
        .any(|m| m.entry.setting_id == "dock-status-style"));
    let toast_hits = search_settings("bildirim stili");
    assert!(toast_hits
        .iter()
        .any(|m| m.entry.setting_id == "notification-toast-style"));

    state.active_section = StudioSection::DockAndShell;
    state.apply_hit_action(
        StudioHitTarget::ResetSectionDefaults.to_hit_action(),
        0.0,
        0.0,
        r,
    );
    assert_eq!(state.prefs.dock_status_style, "glass-capsule");

    state.active_section = StudioSection::DynamicIsland;
    state.apply_hit_action(
        StudioHitTarget::ResetSectionDefaults.to_hit_action(),
        0.0,
        0.0,
        r,
    );
    assert_eq!(state.prefs.notification_toast_style, "aurora-island");
}

#[test]
fn render_studio_island_and_dock_layout_pages_150dpi() -> Result<()> {
    let gpu = GpuContext::new_warp()?;
    let mut atlas = IconAtlas::new();
    let mut tc = TextLayoutCache::new();
    let out = proof_dir();
    let (w, h) = (1280.0_f32, 820.0_f32);

    // 1. Dynamic Island page showing 5 new Notification Toast mini-preview cards
    let mut state = StudioState::default();
    state.active_section = StudioSection::DynamicIsland;
    state.prefs.notification_toast_style = "neon-prism".into();
    state.notification_toast_style = "neon-prism".into();
    state.scroll_y = 280.0;
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("studio_island_toasts_150dpi.png"),
        |p, _, _| {
            let _ = render_studio_frame(
                p,
                w,
                h,
                1.5,
                gpu.device_generation(),
                false,
                &mut state,
                &mut tc,
                &mut atlas,
            );
        },
    )?;

    // 2. Dock -> Yerleşim ve Davranış scrolled to show Kontrol Merkezi Stili + Dock Durum Alanı Stili
    let mut state2 = StudioState::default();
    state2.active_section = StudioSection::DockAndShell;
    state2.dock_sub_tab = DockSubTab::LayoutAndBehavior;
    state2.dock_status_style = "aurora-pill".into();
    state2.prefs.dock_status_style = "aurora-pill".into();
    state2.scroll_y = 560.0;
    render_offscreen_to_png(
        &gpu,
        (w * 1.5).round() as u32,
        (h * 1.5).round() as u32,
        144.0,
        &out.join("studio_dock_status_pills_150dpi.png"),
        |p, _, _| {
            let _ = render_studio_frame(
                p,
                w,
                h,
                1.5,
                gpu.device_generation(),
                false,
                &mut state2,
                &mut tc,
                &mut atlas,
            );
        },
    )?;
    Ok(())
}
