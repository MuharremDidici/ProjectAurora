//! Live 4-zone Dock widget click dispatch, studio persistence helpers, and Pinned Folder
//! Stack directory enumeration (`std::fs::read_dir`, bounded & sorted folders-first).

use aurora_core::{DockWidgetConfig, ShellRuntimePreferences, SnipMode};
use aurora_storage::{WidgetsPersistenceDoc, CURRENT_DOCK_WIDGETS_SCHEMA_VER};
use aurora_ui::{AnchorRectPx, FlyoutTarget, QuickControlKind};
use aurora_widgets::normalize_dock_widget_variant;
use aurora_win32::{get_active_keyboard_layout, list_keyboard_layouts, query_disk_usages};

use crate::commands::widget_detail_cmds::detect_local_ipv4;
use crate::shell::widgets_input::persist_widgets_doc;
use crate::workers::BgCommand;

pub use super::productivity_cmds::open_folder_stack;
#[cfg(test)]
pub use super::productivity_cmds::read_folder_stack_bounded;
use super::{media_cmds, widget_cmds, CommandContext};

/// Toggles a Dock widget's enabled state inside `WidgetsPersistenceDoc` and mirrors the
/// enabled ID list into `ShellRuntimePreferences`.
pub fn toggle_dock_widget_entry(
    wdoc: &mut WidgetsPersistenceDoc,
    prefs: &mut ShellRuntimePreferences,
    widget_id: &str,
    enabled: bool,
) {
    if let Some(existing) = wdoc
        .dock_widgets
        .iter_mut()
        .find(|w| w.kind.eq_ignore_ascii_case(widget_id))
    {
        existing.enabled = enabled;
    } else if enabled {
        wdoc.dock_widgets.push(DockWidgetConfig {
            id: format!("dw-{widget_id}"),
            kind: widget_id.to_string(),
            enabled: true,
            slot: "right".into(),
            zone: "far-right".into(),
            order: wdoc.dock_widgets.len() as i32,
            variant: "default".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
        });
    }
    wdoc.dock_widgets_schema_ver = CURRENT_DOCK_WIDGETS_SCHEMA_VER;
    let enabled_ids: Vec<String> = wdoc
        .dock_widgets
        .iter()
        .filter(|w| w.enabled)
        .map(|w| w.kind.clone())
        .collect();
    prefs.enabled_dock_widget_ids = Some(enabled_ids);
}

fn normalize_zone_and_slot(zone: &str) -> (&'static str, &'static str) {
    match zone.trim().to_ascii_lowercase().as_str() {
        "far-left" | "left" => ("far-left", "left"),
        "apps-left" | "before-apps" => ("before-apps", "left"),
        "apps-right" | "after-apps" => ("after-apps", "right"),
        _ => ("far-right", "right"),
    }
}

/// Assigns a Dock widget to one of the 4 canonical zones (`far-left` / `before-apps` /
/// `after-apps` / `far-right`), preserving round-trip compatibility with `aurora-core`
/// normalization (`apps-left` -> `before-apps`, `apps-right` -> `after-apps`).
pub fn set_dock_widget_zone_entry(wdoc: &mut WidgetsPersistenceDoc, widget_id: &str, zone: &str) {
    let (norm_zone, norm_slot) = normalize_zone_and_slot(zone);
    if let Some(existing) = wdoc
        .dock_widgets
        .iter_mut()
        .find(|w| w.kind.eq_ignore_ascii_case(widget_id) || w.id.eq_ignore_ascii_case(widget_id))
    {
        existing.zone = norm_zone.into();
        existing.slot = norm_slot.into();
    } else {
        wdoc.dock_widgets.push(DockWidgetConfig {
            id: format!("dw-{widget_id}"),
            kind: widget_id.to_string(),
            enabled: true,
            slot: norm_slot.into(),
            zone: norm_zone.into(),
            order: wdoc.dock_widgets.len() as i32,
            variant: "default".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
        });
    }
    wdoc.dock_widgets_schema_ver = CURRENT_DOCK_WIDGETS_SCHEMA_VER;
}

/// Updates a Dock widget's visual `variant` inside `WidgetsPersistenceDoc`.
pub fn set_dock_widget_variant_entry(
    wdoc: &mut WidgetsPersistenceDoc,
    widget_id: &str,
    variant: &str,
) {
    if let Some(existing) = wdoc
        .dock_widgets
        .iter_mut()
        .find(|w| w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id))
    {
        existing.variant = normalize_dock_widget_variant(&existing.kind, variant).to_string();
    } else {
        let norm = normalize_dock_widget_variant(widget_id, variant);
        wdoc.dock_widgets.push(DockWidgetConfig {
            id: format!("dw-{widget_id}"),
            kind: widget_id.to_string(),
            enabled: true,
            slot: "right".into(),
            zone: "far-right".into(),
            order: wdoc.dock_widgets.len() as i32,
            variant: norm.to_string(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
        });
    }
    wdoc.dock_widgets_schema_ver = CURRENT_DOCK_WIDGETS_SCHEMA_VER;
}

/// Moves a Dock widget left (`delta < 0`) or right (`delta > 0`) within its active zone.
pub fn move_dock_widget_order_entry(wdoc: &mut WidgetsPersistenceDoc, widget_id: &str, delta: i32) {
    let Some(target_idx) = wdoc.dock_widgets.iter().position(|w| {
        w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id)
    }) else {
        return;
    };
    let zone = wdoc.dock_widgets[target_idx].effective_zone().to_string();
    let mut zone_indices: Vec<usize> = wdoc
        .dock_widgets
        .iter()
        .enumerate()
        .filter(|(_, w)| w.effective_zone() == zone)
        .map(|(i, _)| i)
        .collect();
    zone_indices.sort_by_key(|&i| (wdoc.dock_widgets[i].order, wdoc.dock_widgets[i].id.clone()));
    let Some(pos) = zone_indices.iter().position(|&i| i == target_idx) else {
        return;
    };
    let next_pos =
        (pos as i32 + delta).clamp(0, zone_indices.len().saturating_sub(1) as i32) as usize;
    let moved = zone_indices.remove(pos);
    zone_indices.insert(next_pos, moved);
    for (ord, idx) in zone_indices.into_iter().enumerate() {
        wdoc.dock_widgets[idx].order = ord as i32;
    }
    wdoc.dock_widgets_schema_ver = CURRENT_DOCK_WIDGETS_SCHEMA_VER;
}

/// Moves a Dock widget to `(target_zone, target_order)` (used by direct Dock drag-to-reorder).
pub fn reorder_dock_widget_in_slice(
    dock_widgets: &mut [DockWidgetConfig],
    widget_id: &str,
    target_zone: &str,
    target_order: i32,
) -> bool {
    let Some(target_idx) = dock_widgets.iter().position(|w| {
        w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id)
    }) else {
        return false;
    };
    let (norm_zone, norm_slot) = normalize_zone_and_slot(target_zone);
    dock_widgets[target_idx].zone = norm_zone.into();
    dock_widgets[target_idx].slot = norm_slot.into();

    let mut others: Vec<usize> = dock_widgets
        .iter()
        .enumerate()
        .filter(|&(i, w)| i != target_idx && w.effective_zone() == norm_zone)
        .map(|(i, _)| i)
        .collect();
    others.sort_by_key(|&i| (dock_widgets[i].order, dock_widgets[i].id.clone()));
    let insert_at = (target_order.max(0) as usize).min(others.len());
    others.insert(insert_at, target_idx);
    for (ord, idx) in others.into_iter().enumerate() {
        dock_widgets[idx].order = ord as i32;
    }
    true
}

/// Executes a live left-click with horizontal `rel_x` (`0.0..=1.0`) for direct click-seek sliders
/// (clicking icon zone `< 0.22` opens dedicated `WidgetDetail`!), 3-zone `quick-tools`, and
/// dedicated `WidgetDetail` flyouts anchored directly above the clicked Dock widget.
pub fn invoke_dock_widget_at(
    ctx: &mut CommandContext<'_>,
    widget_id: &str,
    kind: &str,
    rel_x: f32,
    anchor: AnchorRectPx,
) {
    let resolved =
        ctx.state.widgets.dock_widgets.iter().find(|w| {
            w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id)
        });
    let k = if !kind.trim().is_empty() {
        kind.trim().to_ascii_lowercase()
    } else if let Some(w) = resolved {
        w.kind.trim().to_ascii_lowercase()
    } else {
        widget_id.trim().to_ascii_lowercase()
    };
    let rel = rel_x.clamp(0.0, 1.0);

    if k.contains("bright") || k == "brightness-slider" {
        if rel < 0.22 {
            open_widget_detail_flyout(ctx, &k, anchor);
            return;
        }
        let pct = (rel * 100.0).round().clamp(0.0, 100.0) as u8;
        let mon_id = ctx
            .state
            .media_audio
            .monitors_brightness
            .first()
            .map(|m| m.id.clone())
            .unwrap_or_else(|| "internal".into());
        media_cmds::set_monitor_brightness(ctx, &mon_id, pct);
        return;
    }
    if k.contains("volume") || k == "volume-slider" {
        if rel < 0.22 {
            open_widget_detail_flyout(ctx, &k, anchor);
            return;
        }
        let pct = (rel * 100.0).round().clamp(0.0, 100.0) as u8;
        media_cmds::set_master_volume(ctx, pct);
        return;
    }
    if k == "quick-tools" {
        let mode = if rel < 0.34 {
            SnipMode::Ocr
        } else if rel <= 0.67 {
            SnipMode::Eyedropper
        } else {
            SnipMode::GifRegion
        };
        widget_cmds::start_snip_tool(ctx, mode);
        return;
    }
    invoke_dock_widget(ctx, widget_id, &k, anchor);
}

/// Executes a direct Dock Media transport sub-button click (`"prev"` / `"play_pause"` / `"next"`).
pub fn handle_dock_widget_transport(ctx: &mut CommandContext<'_>, _widget_id: &str, command: &str) {
    media_cmds::media_cmd(ctx, command);
    ctx.state.bump_dock();
}

/// Applies direct Dock widget drag-to-reorder and saves `widgets_layout.json` atomically.
pub fn reorder_dock_widget_live(
    ctx: &mut CommandContext<'_>,
    widget_id: &str,
    target_zone: &str,
    target_order: i32,
) {
    if reorder_dock_widget_in_slice(
        &mut ctx.state.widgets.dock_widgets,
        widget_id,
        target_zone,
        target_order,
    ) {
        persist_widgets_doc(ctx.state, &ctx.stores);
        crate::commands::system_cmds::broadcast_widgets_changed();
        ctx.state.bump_dock();
    }
}

/// Switches a Dock widget's visual style/variant live from the right-click menu.
pub fn set_dock_widget_variant_live(ctx: &mut CommandContext<'_>, widget_id: &str, variant: &str) {
    if let Some(existing) =
        ctx.state.widgets.dock_widgets.iter_mut().find(|w| {
            w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id)
        })
    {
        existing.variant = normalize_dock_widget_variant(&existing.kind, variant).to_string();
        persist_widgets_doc(ctx.state, &ctx.stores);
        crate::commands::system_cmds::broadcast_widgets_changed();
        ctx.state.bump_dock();
    }
    ctx.effects.close_overlay = true;
}

/// Moves a Dock widget to another of the 4 canonical zones live from the right-click menu.
pub fn set_dock_widget_zone_live(ctx: &mut CommandContext<'_>, widget_id: &str, zone: &str) {
    let (norm_zone, norm_slot) = normalize_zone_and_slot(zone);
    if let Some(existing) =
        ctx.state.widgets.dock_widgets.iter_mut().find(|w| {
            w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id)
        })
    {
        existing.zone = norm_zone.into();
        existing.slot = norm_slot.into();
        persist_widgets_doc(ctx.state, &ctx.stores);
        crate::commands::system_cmds::broadcast_widgets_changed();
        ctx.state.bump_dock();
    }
    ctx.effects.close_overlay = true;
}

/// Removes (disables) a Dock widget live from the right-click menu and persists atomically.
pub fn remove_dock_widget_live(ctx: &mut CommandContext<'_>, widget_id: &str) {
    let mut changed = false;
    for w in &mut ctx.state.widgets.dock_widgets {
        if w.id.eq_ignore_ascii_case(widget_id) || w.kind.eq_ignore_ascii_case(widget_id) {
            w.enabled = false;
            changed = true;
        }
    }
    if changed {
        let enabled_ids: Vec<String> = ctx
            .state
            .widgets
            .dock_widgets
            .iter()
            .filter(|w| w.enabled)
            .map(|w| w.kind.clone())
            .collect();
        ctx.state.shell.prefs.enabled_dock_widget_ids = Some(enabled_ids);
        ctx.save_prefs();
        persist_widgets_doc(ctx.state, &ctx.stores);
        crate::commands::system_cmds::broadcast_widgets_changed();
        ctx.state.bump_dock();
        ctx.effects.needs_demand_sync = true;
    }
    ctx.effects.close_overlay = true;
}

/// Executes a live left-click on any enabled 4-zone Dock widget chip.
/// Routes EVERY Dock widget cleanly to its bespoke local action or dedicated `WidgetDetail`
/// flyout anchored directly above the clicked widget — NEVER randomly opens the top Island!
pub fn invoke_dock_widget(
    ctx: &mut CommandContext<'_>,
    widget_id: &str,
    kind: &str,
    anchor: AnchorRectPx,
) {
    let k = if kind.trim().is_empty() {
        widget_id.trim().to_ascii_lowercase()
    } else {
        kind.trim().to_ascii_lowercase()
    };

    if matches!(k.as_str(), "clock" | "calendar" | "agenda")
        || (k.contains("clock") && !k.contains("world"))
        || k.contains("calendar")
    {
        ctx.effects.open_flyout = Some((FlyoutTarget::CalendarAgenda, Some(anchor)));
    } else if k.contains("clipboard") || k.contains("clip") {
        ctx.state.widgets.clipboard_entries = ctx.stores.clip_db.list("all", "", 24);
        ctx.effects.open_flyout = Some((FlyoutTarget::ClipboardVault, Some(anchor)));
    } else if k.contains("notif") {
        ctx.effects.open_flyout = Some((FlyoutTarget::Notifications, Some(anchor)));
    } else if k == "quick-tools" || k.contains("snip") || k == "quick-wheel" {
        ctx.effects.open_flyout = Some((FlyoutTarget::QuickWheel, Some(anchor)));
    } else if matches!(k.as_str(), "mic-privacy" | "mic" | "privacy") {
        media_cmds::toggle_mic_mute(ctx);
    } else if k.contains("drop") || k.contains("airdrop") || k.contains("qr") {
        ctx.effects.open_flyout = Some((FlyoutTarget::DropShelf, Some(anchor)));
    } else if k == "focus" || k == "focus-mode" {
        media_cmds::toggle_quick_control(ctx, QuickControlKind::FocusMode);
    } else if k.contains("awake") || k.contains("caffeine") {
        media_cmds::toggle_quick_control(ctx, QuickControlKind::KeepAwake);
    } else {
        open_widget_detail_flyout(ctx, &k, anchor);
    }
}

fn open_widget_detail_flyout(ctx: &mut CommandContext<'_>, kind: &str, anchor: AnchorRectPx) {
    let k = kind.trim().to_ascii_lowercase();
    if k.starts_with("ai")
        || k.contains("gemini")
        || k.contains("claude")
        || k.contains("codex")
        || k.contains("local-ai")
    {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshAiQuota(
            ctx.state.widgets.ai_configs.clone(),
        ));
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
    } else if k.contains("disk") || k.contains("storage") {
        if ctx.state.telemetry.disks.is_empty() {
            ctx.state.telemetry.disks = query_disk_usages();
        }
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
    } else if k.contains("market") || k.contains("currency") || k.contains("crypto") {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshMarket);
    } else if k.contains("battery")
        || k.contains("bt-")
        || k.contains("bright")
        || k.contains("weather")
    {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshSlowHardware);
    } else if k.contains("volume") || k.contains("audio") || k.contains("media") {
        let _ = ctx.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
            include_sessions: true,
            allow_bt_hfp_mic: ctx.state.media_audio.privacy.mic_active,
        });
    } else if k.contains("keyboard") || k.contains("kbd") || k.contains("lang") {
        ctx.state.telemetry.keyboard_layouts = list_keyboard_layouts();
        ctx.state.telemetry.keyboard_layout =
            get_active_keyboard_layout(ctx.state.shell.last_external_hwnd);
    } else if (k.contains("net")
        || k.contains("wifi")
        || k.contains("vpn")
        || k.contains("ip")
        || k.contains("ping")
        || k.contains("dns"))
        && ctx.state.telemetry.local_ip.is_empty()
    {
        ctx.state.telemetry.local_ip = detect_local_ipv4();
    }
    ctx.effects.needs_demand_sync = true;
    ctx.effects.open_flyout = Some((FlyoutTarget::WidgetDetail { kind: k }, Some(anchor)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_folder_stack_bounded_sorts_folders_first_and_caps_entries() {
        let dir = std::env::temp_dir().join(format!("aurora_folder_stack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ZetaFolder")).unwrap();
        std::fs::create_dir_all(dir.join("AlphaFolder")).unwrap();
        std::fs::write(dir.join("beta.txt"), b"hello").unwrap();
        std::fs::write(dir.join("alpha.txt"), b"world!").unwrap();

        let view = read_folder_stack_bounded(&dir.to_string_lossy(), 10);
        assert_eq!(view.entries.len(), 4);
        assert!(view.entries[0].is_dir);
        assert_eq!(view.entries[0].name, "AlphaFolder");
        assert!(view.entries[1].is_dir);
        assert_eq!(view.entries[1].name, "ZetaFolder");
        assert!(!view.entries[2].is_dir);
        assert_eq!(view.entries[2].name, "alpha.txt");
        assert_eq!(view.entries[3].name, "beta.txt");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_dock_widget_zone_persists_all_four_canonical_zones() {
        let mut wdoc = WidgetsPersistenceDoc::default();
        set_dock_widget_zone_entry(&mut wdoc, "weather", "far-left");
        set_dock_widget_zone_entry(&mut wdoc, "media", "apps-left");
        set_dock_widget_zone_entry(&mut wdoc, "quick-tools", "apps-right");
        set_dock_widget_zone_entry(&mut wdoc, "clock", "far-right");

        let find_zone = |kind: &str| {
            wdoc.dock_widgets
                .iter()
                .find(|w| w.kind == kind)
                .map(|w| (w.zone.as_str(), w.slot.as_str()))
        };
        assert_eq!(find_zone("weather"), Some(("far-left", "left")));
        assert_eq!(find_zone("media"), Some(("before-apps", "left")));
        assert_eq!(find_zone("quick-tools"), Some(("after-apps", "right")));
        assert_eq!(find_zone("clock"), Some(("far-right", "right")));

        // Wave 8 Bug #6: variant persistence, zone order movement, and drag-to-reorder
        set_dock_widget_variant_entry(&mut wdoc, "clock", "seconds");
        assert_eq!(
            wdoc.dock_widgets
                .iter()
                .find(|w| w.kind == "clock")
                .map(|w| w.variant.as_str()),
            Some("seconds")
        );

        assert!(reorder_dock_widget_in_slice(
            &mut wdoc.dock_widgets,
            "weather",
            "far-right",
            0
        ));
        assert_eq!(
            wdoc.dock_widgets
                .iter()
                .find(|w| w.kind == "weather")
                .map(|w| (w.effective_zone(), w.order)),
            Some(("far-right", 0))
        );
        move_dock_widget_order_entry(&mut wdoc, "weather", 1);
        assert_eq!(
            wdoc.dock_widgets
                .iter()
                .find(|w| w.kind == "weather")
                .map(|w| w.order),
            Some(1)
        );
    }

    #[test]
    fn dock_slider_wheel_and_click_seek_update_brightness_volume_and_quick_tools() {
        use crate::commands::{gestures::handle_widget_wheel, CommandStores};
        use crate::state::AppState;
        use crate::workers::BgSender;
        use aurora_core::ShellRuntimePreferences;
        use aurora_storage::{
            AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger,
            ShellPreferencesStore, WidgetsLayoutStore,
        };
        use aurora_win32::{CoreAudioController, LanQrShareServer};
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;

        let dir =
            std::env::temp_dir().join(format!("aurora_dock_slider_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.join("clip.db")));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let mut state = AppState::in_memory_default(ShellRuntimePreferences {
            dock_scrub_gestures_enabled: false,
            ..Default::default()
        });
        let (tx, _rx) = crossbeam_channel::unbounded();
        let bg_tx = BgSender {
            fast: tx.clone(),
            slow: tx.clone(),
            search: tx,
        };
        let mut audio = CoreAudioController::new();
        let mut qr_server = LanQrShareServer::new();
        let mut dwm_preview = None;
        let pending = Arc::new(AtomicUsize::new(0));
        let mut ctx = CommandContext {
            state: &mut state,
            stores: CommandStores {
                prefs: &prefs_store,
                widgets: &widgets_store,
                aurora_db: &aurora_db,
                clip_db: &clip_db,
                aux: &aux_store,
                logger: &logger,
            },
            audio: &mut audio,
            qr_server: &mut qr_server,
            dwm_preview: &mut dwm_preview,
            bg_tx: &bg_tx,
            pending_tray_probes: &pending,
            now_ms: 1000,
            effects: Default::default(),
        };

        // Wheel over brightness-slider adjusts +5% & emits Brightness OSD + bumps dock_revision
        let rev0 = ctx.state.dock_revision;
        let b0 = ctx.state.media_audio.primary_brightness_percent();
        handle_widget_wheel(&mut ctx, "brightness-slider", 120);
        assert_eq!(
            ctx.state.media_audio.primary_brightness_percent(),
            (b0 + 5).min(100)
        );
        assert!(ctx.state.dock_revision > rev0);
        assert_eq!(
            ctx.state
                .media_audio
                .active_osd
                .as_ref()
                .map(|o| o.kind.as_str()),
            Some("brightness")
        );

        // Direct click-seek along brightness-slider sets exact percentage proportional to rel_x
        let anchor = AnchorRectPx::from_point_px(500, 900);
        invoke_dock_widget_at(
            &mut ctx,
            "brightness-slider",
            "brightness-slider",
            0.42,
            anchor,
        );
        assert_eq!(ctx.state.media_audio.primary_brightness_percent(), 42);

        // Quick-tools 3 sub-zones launch OCR / Eyedropper / GIF cleanly
        invoke_dock_widget_at(&mut ctx, "quick-tools", "quick-tools", 0.15, anchor);
        assert_eq!(ctx.state.shell.active_snip_mode, Some(SnipMode::Ocr));
        invoke_dock_widget_at(&mut ctx, "quick-tools", "quick-tools", 0.50, anchor);
        assert_eq!(ctx.state.shell.active_snip_mode, Some(SnipMode::Eyedropper));
        invoke_dock_widget_at(&mut ctx, "quick-tools", "quick-tools", 0.85, anchor);
        assert_eq!(ctx.state.shell.active_snip_mode, Some(SnipMode::GifRegion));

        // Bug #3: Clicking slider icon (< 0.22) and EVERY major Dock widget opens dedicated
        // anchored WidgetDetail flyout and NEVER randomly opens the top Dynamic Island!
        for (kind, rel) in [
            ("volume-slider", 0.10),
            ("brightness-slider", 0.10),
            ("media", 0.50),
            ("weather", 0.50),
            ("battery", 0.50),
            ("bt-battery-chip", 0.50),
            ("power-mode", 0.50),
            ("system", 0.50),
            ("gpu-stats", 0.50),
            ("storage-space", 0.50),
            ("network", 0.50),
            ("wifi-signal", 0.50),
            ("local-ip", 0.50),
            ("ai-gemini", 0.50),
            ("keyboard-layout", 0.50),
            ("desktops", 0.50),
            ("market", 0.50),
            ("pomodoro", 0.50),
        ] {
            ctx.effects = Default::default();
            invoke_dock_widget_at(&mut ctx, kind, kind, rel, anchor);
            assert_eq!(
                ctx.effects.open_flyout,
                Some((
                    FlyoutTarget::WidgetDetail { kind: kind.into() },
                    Some(anchor)
                )),
                "widget '{kind}' must open dedicated anchored WidgetDetail flyout"
            );
            assert_eq!(
                ctx.effects.set_island_expanded, None,
                "widget '{kind}' must NEVER open top Dynamic Island"
            );
            assert!(!ctx.effects.toggle_island_expanded);
        }

        // Wave 11: DockWidgetTransport bumps dock + crown without opening Island/Flyout;
        // EmptyDockGesture::ShowDesktop routes via widget-preserving toggle_show_desktop flag.
        let d_rev_before = ctx.state.dock_revision;
        let c_rev_before = ctx.state.crown_revision;
        ctx.effects = Default::default();
        crate::commands::dispatch_ui_action(
            &mut ctx,
            aurora_ui::UiAction::DockWidgetTransport {
                widget_id: "dw-media".into(),
                command: "play_pause".into(),
            },
        );
        assert!(ctx.state.dock_revision > d_rev_before);
        assert!(ctx.state.crown_revision > c_rev_before);
        assert_eq!(ctx.effects.open_flyout, None);

        ctx.effects = Default::default();
        crate::commands::dispatch_ui_action(
            &mut ctx,
            aurora_ui::UiAction::InvokeEmptyDockGesture {
                gesture: aurora_ui::EmptyDockGesture::ShowDesktop,
            },
        );
        assert!(ctx.effects.toggle_show_desktop);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dock_widget_menu_variants_match_canonical_widget_registry_for_all_66_widgets() {
        let ids = aurora_widgets::all_dock_widget_catalog_ids();
        assert_eq!(ids.len(), 66);
        for id in ids {
            assert_eq!(
                aurora_ui::dock_widget_variant_options(id),
                aurora_widgets::dock_widget_variants(id),
                "Dock right-click menu variants drifted for '{id}'"
            );
        }
    }
}
