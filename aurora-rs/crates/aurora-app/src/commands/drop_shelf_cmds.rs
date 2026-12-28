//! Dynamic Island 3-Option Drop Zones (`Shelf` / `QrShare` / `Convert`), COM `IDropTarget`
//! live drag-over handling, and SuperShelf row micro-actions (`Open`, `QR`, `Convert`,
//! `CopyPath`, `Reveal`, `Remove`, `ClearAll`).

use std::path::Path;

use aurora_render::RectF;
use aurora_ui::{CrownTab, DropActionZone};
use aurora_win32::set_clipboard_text;

use crate::shell::surfaces::ShellSurfaces;
use crate::state::AppState;
use crate::workers::file_convert::{is_convertible_image_path, reveal_path_in_explorer};
use crate::workers::BgCommand;

use super::{widget_cmds, CommandContext};

const MAX_DROP_SHELF_ITEMS: usize = 24;

/// Computes the active Island shell rect in local DIPs for 3-zone `drop_zone_at_x` mapping.
fn crown_drop_bounds_dip(surfaces: &ShellSurfaces) -> RectF {
    let (w_dip, h_dip) = surfaces.crown.window.dip_size();
    surfaces
        .crown
        .window
        .current_frame()
        .opaque_shells()
        .first()
        .copied()
        .filter(|r| r.w >= 120.0)
        .unwrap_or_else(|| RectF::new(0.0, 0.0, w_dip.max(120.0), h_dip.max(40.0)))
}

/// Handles live COM `IDropTarget` hover over `CROWN_WIN_ID`, morphing the Island into the
/// glowing 3-slot drop bar and highlighting the hovered third.
pub fn handle_crown_drag_hover(surfaces: &mut ShellSurfaces, state: &mut AppState, x_dip: f32) {
    let bounds = crown_drop_bounds_dip(surfaces);
    let prev_active = surfaces.crown.state.drag_hover_active;
    let prev_zone = surfaces.crown.state.drag_hover_zone;
    let next_zone = surfaces.crown.state.set_drag_hover_at(x_dip, bounds);
    if !prev_active || prev_zone != Some(next_zone) {
        surfaces.crown.window.scheduler.mark_dirty();
        surfaces.crown.window.surface.invalidate_full();
        state.bump_crown();
    }
}

/// Clears live drag-over state when the dragged cursor leaves `CROWN_WIN_ID`.
pub fn handle_crown_drag_leave(surfaces: &mut ShellSurfaces, state: &mut AppState) {
    if surfaces.crown.state.drag_hover_active || surfaces.crown.state.drag_hover_zone.is_some() {
        surfaces.crown.state.clear_drag_hover();
        surfaces.crown.window.scheduler.mark_dirty();
        surfaces.crown.window.surface.invalidate_full();
        state.bump_crown();
    }
}

/// Opens the interactive 3-option Drop Chooser inside the expanded Dynamic Island (`WM_DROPFILES`
/// fallback or image dropped onto the Convert slot).
pub fn open_crown_drop_chooser(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    paths: Vec<String>,
) -> bool {
    let clean: Vec<String> = paths
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if clean.is_empty() {
        return false;
    }
    state.shell.pending_drop_paths = clean.clone();
    surfaces.crown.state.open_drop_chooser(clean);
    state.crown_expanded = true;
    surfaces.crown.window.scheduler.mark_dirty();
    surfaces.crown.window.surface.invalidate_full();
    state.bump_crown();
    true
}

/// Handles a live COM `IDropTarget` drop at `(x_dip, y_dip)` on `CROWN_WIN_ID`.
/// Returns `Some(UiAction::DropChooserSelect { .. })` to execute the highlighted drop zone
/// immediately, or opens the interactive 3-option chooser when picking an image format.
pub fn handle_crown_files_dropped_at(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    paths: Vec<String>,
    x_dip: f32,
) -> Option<aurora_ui::UiAction> {
    let clean: Vec<String> = paths
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if clean.is_empty() {
        handle_crown_drag_leave(surfaces, state);
        return None;
    }
    let was_hover = surfaces.crown.state.drag_hover_active;
    let bounds = crown_drop_bounds_dip(surfaces);
    let zone = surfaces.crown.state.set_drag_hover_at(x_dip, bounds);
    surfaces.crown.state.clear_drag_hover();
    state.bump_crown();

    if !was_hover {
        let _ = open_crown_drop_chooser(surfaces, state, clean);
        return None;
    }

    // Dropping a single image onto the Convert slot opens the expanded chooser so the user can
    // click PNG / JPG / WebP / ICO / ZIP cleanly in 1 tap; folders & multi-files ZIP immediately!
    if zone == DropActionZone::Convert
        && clean.len() == 1
        && is_convertible_image_path(Path::new(&clean[0]))
    {
        let _ = open_crown_drop_chooser(surfaces, state, clean);
        return None;
    }

    state.shell.pending_drop_paths = clean;
    Some(aurora_ui::UiAction::DropChooserSelect {
        zone,
        format: (zone == DropActionZone::Convert).then(|| "zip".to_string()),
    })
}

/// Executes the chosen 3-option Drop Chooser zone (`Shelf`, `QrShare`, or `Convert`).
pub fn handle_drop_chooser_select(
    ctx: &mut CommandContext<'_>,
    zone: DropActionZone,
    format: Option<String>,
) {
    let paths = std::mem::take(&mut ctx.state.shell.pending_drop_paths);
    ctx.effects.dismiss_drop_chooser = true;
    if paths.is_empty() {
        return;
    }
    match zone {
        DropActionZone::Shelf => stash_paths_to_super_shelf(ctx, &paths),
        DropActionZone::QrShare => share_paths_via_lan_qr(ctx, paths),
        DropActionZone::Convert => dispatch_convert_paths(ctx, paths, format),
    }
}

/// Dismisses the interactive Drop Chooser cleanly without modifying shelf or files.
pub fn handle_drop_chooser_dismiss(ctx: &mut CommandContext<'_>) {
    ctx.state.shell.pending_drop_paths.clear();
    ctx.effects.dismiss_drop_chooser = true;
    ctx.effects.set_island_expanded = Some(false);
    ctx.state.bump_crown();
}

/// Opens a stashed SuperShelf item with its default associated Windows application.
pub fn shelf_item_open(ctx: &mut CommandContext<'_>, index: usize) {
    let Some(path) = ctx.state.shell.drop_shelf_paths.get(index).cloned() else {
        return;
    };
    widget_cmds::open_local_path(ctx, &path, false);
}

/// Immediately shares a stashed SuperShelf file (or auto-zips a folder) via LAN QR AirDrop.
pub fn shelf_item_qr(ctx: &mut CommandContext<'_>, index: usize) {
    let Some(path) = ctx.state.shell.drop_shelf_paths.get(index).cloned() else {
        return;
    };
    share_paths_via_lan_qr(ctx, vec![path]);
}

/// Converts or ZIP-packages a stashed SuperShelf item. Clicking `Çevir` without an explicit
/// format on an image opens the interactive 5-format (`PNG/JPG/WebP/ICO/ZIP`) chooser.
pub fn shelf_item_convert(ctx: &mut CommandContext<'_>, index: usize, format: Option<String>) {
    let Some(path) = ctx.state.shell.drop_shelf_paths.get(index).cloned() else {
        return;
    };
    if format.is_none() && is_convertible_image_path(Path::new(&path)) {
        ctx.effects.open_drop_chooser_paths = Some(vec![path]);
        return;
    }
    dispatch_convert_paths(ctx, vec![path], format);
}

/// Copies the full local path of a stashed SuperShelf item to the Windows clipboard.
pub fn shelf_item_copy_path(ctx: &mut CommandContext<'_>, index: usize) {
    let Some(path) = ctx.state.shell.drop_shelf_paths.get(index).cloned() else {
        return;
    };
    if set_clipboard_text(&path) {
        let name = Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&path);
        ctx.toast("Dosya Yolu Kopyalandı", name);
    }
}

/// Opens Windows Explorer with the stashed SuperShelf item selected.
pub fn shelf_item_reveal(ctx: &mut CommandContext<'_>, index: usize) {
    let Some(path) = ctx.state.shell.drop_shelf_paths.get(index).cloned() else {
        return;
    };
    if let Err(err) = reveal_path_in_explorer(Path::new(&path)) {
        ctx.toast("Klasörde Açılamadı", &err);
    }
}

/// Removes a single stashed item from SuperShelf and persists atomically.
pub fn shelf_item_remove(ctx: &mut CommandContext<'_>, index: usize) {
    if index >= ctx.state.shell.drop_shelf_paths.len() {
        return;
    }
    ctx.state.shell.drop_shelf_paths.remove(index);
    ctx.state.shell.refresh_shelf_meta();
    ctx.stores
        .aux
        .save_drop_shelf(&ctx.state.shell.drop_shelf_paths);
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
    ctx.state.bump_widgets();
}

/// Clears all stashed items from SuperShelf and persists atomically.
pub fn shelf_clear_all(ctx: &mut CommandContext<'_>) {
    if ctx.state.shell.drop_shelf_paths.is_empty() {
        return;
    }
    ctx.state.shell.drop_shelf_paths.clear();
    ctx.state.shell.refresh_shelf_meta();
    ctx.stores
        .aux
        .save_drop_shelf(&ctx.state.shell.drop_shelf_paths);
    ctx.toast(
        "Süper Raf Temizlendi",
        "Tüm geçici dosyalar raftan kaldırıldı.",
    );
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
    ctx.state.bump_widgets();
}

fn stash_paths_to_super_shelf(ctx: &mut CommandContext<'_>, paths: &[String]) {
    let mut added = 0usize;
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() || !Path::new(trimmed).exists() {
            continue;
        }
        if !ctx
            .state
            .shell
            .drop_shelf_paths
            .iter()
            .any(|p| p.eq_ignore_ascii_case(trimmed))
        {
            ctx.state
                .shell
                .drop_shelf_paths
                .insert(0, trimmed.to_string());
            added += 1;
        }
    }
    ctx.state
        .shell
        .drop_shelf_paths
        .truncate(MAX_DROP_SHELF_ITEMS);
    ctx.state.shell.refresh_shelf_meta();
    ctx.stores
        .aux
        .save_drop_shelf(&ctx.state.shell.drop_shelf_paths);
    ctx.effects.switch_crown_tab = Some(CrownTab::SuperShelf);
    ctx.effects.set_island_expanded = Some(true);
    let body = if added <= 1 {
        "Dosya Süper Rafa eklendi."
    } else {
        "Dosyalar Süper Rafa eklendi."
    };
    ctx.toast("Süper Raf", body);
    ctx.state.bump_crown();
    ctx.state.bump_flyout();
    ctx.state.bump_widgets();
}

fn share_paths_via_lan_qr(ctx: &mut CommandContext<'_>, paths: Vec<String>) {
    ctx.effects.switch_crown_tab = Some(CrownTab::SuperShelf);
    ctx.effects.set_island_expanded = Some(true);
    if paths.len() == 1 && Path::new(&paths[0]).is_file() {
        widget_cmds::start_lan_qr_share(ctx, &paths[0]);
    } else {
        ctx.toast(
            "Arşivleniyor...",
            "Klasör/dosyalar QR AirDrop için ZIP paketine hazırlanıyor.",
        );
        let _ = ctx.bg_tx.try_send(BgCommand::ZipAndSharePaths { paths });
    }
}

fn dispatch_convert_paths(
    ctx: &mut CommandContext<'_>,
    paths: Vec<String>,
    format: Option<String>,
) {
    let effective_fmt = match format {
        Some(f) if !f.trim().is_empty() => Some(f.trim().to_ascii_lowercase()),
        _ if paths.len() == 1 && is_convertible_image_path(Path::new(&paths[0])) => {
            let is_png = Path::new(&paths[0])
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
            Some(if is_png { "jpg" } else { "png" }.to_string())
        }
        _ => Some("zip".to_string()),
    };
    let is_zip = effective_fmt.as_deref() == Some("zip");
    ctx.effects.switch_crown_tab = Some(CrownTab::SuperShelf);
    ctx.toast(
        "Hızlı Dönüştür",
        if is_zip {
            "ZIP arşivi hazırlanıyor..."
        } else {
            "Görsel dönüştürülüyor..."
        },
    );
    let _ = ctx.bg_tx.try_send(BgCommand::ConvertPaths {
        paths,
        format: effective_fmt,
        reveal: true,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{dispatch_ui_action, CommandStores};
    use crate::state::AppState;
    use crate::workers::BgSender;
    use aurora_core::ShellRuntimePreferences;
    use aurora_storage::{
        AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger, ShellPreferencesStore,
        WidgetsLayoutStore,
    };
    use aurora_ui::UiAction;
    use aurora_win32::{CoreAudioController, LanQrShareServer};
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn drop_chooser_and_super_shelf_actions_wire_shelf_qr_convert_and_clear_cleanly() {
        let dir =
            std::env::temp_dir().join(format!("aurora_drop_shelf_cmds_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("foto.png");
        let doc = dir.join("rapor.txt");
        std::fs::write(&img, b"dummy").unwrap();
        std::fs::write(&doc, b"hello").unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let mut state = AppState::in_memory_default(ShellRuntimePreferences::default());
        let (tx, rx) = crossbeam_channel::unbounded();
        let bg_tx = BgSender {
            fast: tx.clone(),
            slow: tx.clone(),
            search: tx,
        };
        let mut audio = CoreAudioController::new();
        let mut qr_server = LanQrShareServer::new();
        let mut dwm_preview = None;
        let pending = Arc::new(AtomicUsize::new(0));

        macro_rules! run_act {
            ($act:expr) => {{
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
                dispatch_ui_action(&mut ctx, $act);
                ctx.effects
            }};
        }

        // 1. DropChooserSelect(Shelf) stashes both paths & switches to SuperShelf
        state.shell.pending_drop_paths = vec![
            img.to_string_lossy().to_string(),
            doc.to_string_lossy().to_string(),
        ];
        let eff_sh = run_act!(UiAction::DropChooserSelect {
            zone: DropActionZone::Shelf,
            format: None,
        });
        assert!(eff_sh.dismiss_drop_chooser);
        assert_eq!(eff_sh.switch_crown_tab, Some(CrownTab::SuperShelf));
        assert_eq!(state.shell.drop_shelf_paths.len(), 2);

        // 2. ShelfItemConvert on image with format=None opens Drop Chooser for format selection
        let img_idx = state
            .shell
            .drop_shelf_paths
            .iter()
            .position(|p| p.ends_with("foto.png"))
            .unwrap();
        let eff_conv_img = run_act!(UiAction::ShelfItemConvert {
            index: img_idx,
            format: None,
        });
        assert_eq!(
            eff_conv_img.open_drop_chooser_paths.as_deref(),
            Some(&[img.to_string_lossy().to_string()][..])
        );

        // 3. DropChooserSelect(Convert, Some("webp")) queues BgCommand::ConvertPaths
        state.shell.pending_drop_paths = vec![img.to_string_lossy().to_string()];
        let eff_webp = run_act!(UiAction::DropChooserSelect {
            zone: DropActionZone::Convert,
            format: Some("webp".into()),
        });
        assert!(eff_webp.dismiss_drop_chooser);
        assert!(matches!(
            rx.try_recv(),
            Ok(BgCommand::ConvertPaths { format: Some(ref f), reveal: true, .. }) if f == "webp"
        ));

        // 4. ShelfItemRemove & ShelfClearAll persist cleanly
        run_act!(UiAction::ShelfItemRemove { index: 0 });
        assert_eq!(state.shell.drop_shelf_paths.len(), 1);
        run_act!(UiAction::ShelfClearAll);
        assert!(state.shell.drop_shelf_paths.is_empty());
        assert!(aux_store.load().drop_shelf_paths.is_empty());

        // 5. DropChooserDismiss clears pending paths & collapses
        state.shell.pending_drop_paths = vec![doc.to_string_lossy().to_string()];
        let eff_dis = run_act!(UiAction::DropChooserDismiss);
        assert!(eff_dis.dismiss_drop_chooser);
        assert_eq!(eff_dis.set_island_expanded, Some(false));
        assert!(state.shell.pending_drop_paths.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
