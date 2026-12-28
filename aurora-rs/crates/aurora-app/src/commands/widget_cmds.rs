//! Widget interactions, Drop Shelf, LAN QR AirDrop, OCR/Eyedropper/GIF snip tools,
//! Folder Stacks, Clipboard copy, and Quick Wheel commands.

use std::path::Path;

use aurora_core::SnipMode;
use aurora_storage::is_rejected_launch_path;
use aurora_ui::{FlyoutTarget, QuickWheelOperation};
use aurora_win32::{launch_target, lock_workstation, reveal_local_path, set_clipboard_text};

use crate::watchdog::spawn_settings_studio_process;

use super::CommandContext;

pub fn open_local_path(ctx: &mut CommandContext<'_>, path: &str, reveal_parent: bool) {
    let trimmed = path.trim();
    if trimmed.is_empty() || is_rejected_launch_path(trimmed) {
        return;
    }
    if reveal_parent {
        let _ = reveal_local_path(trimmed);
    } else {
        let _ = launch_target(trimmed);
    }
    ctx.effects.close_overlay = true;
    ctx.effects.close_omni = true;
}

pub fn remove_drop_shelf_item(ctx: &mut CommandContext<'_>, id: &str) {
    if let Some(idx_str) = id.strip_prefix("shelf-") {
        if let Ok(idx) = idx_str.parse::<usize>() {
            if idx < ctx.state.shell.drop_shelf_paths.len() {
                ctx.state.shell.drop_shelf_paths.remove(idx);
                ctx.state.shell.refresh_shelf_meta();
                ctx.stores
                    .aux
                    .save_drop_shelf(&ctx.state.shell.drop_shelf_paths);
                ctx.state.bump_flyout();
                ctx.state.bump_widgets();
            }
        }
    }
}

pub fn start_lan_qr_share(ctx: &mut CommandContext<'_>, path: &str) {
    ctx.state.shell.cleanup_qr_temp_zip();
    match ctx.qr_server.start_sharing(Path::new(path)) {
        Ok(info) => {
            ctx.state.shell.qr_download_counter = ctx.qr_server.download_counter();
            ctx.state.shell.qr_share = Some(info);
            ctx.toast(
                "QR AirDrop Hazır",
                "Telefonunuzla okutup anında indirebilirsiniz.",
            );
            ctx.state.bump_flyout();
            ctx.state.bump_crown();
        }
        Err(e) => {
            ctx.stores.logger.warn("QR", "START_FAIL", &e.to_string());
            ctx.toast("QR Hatası", "Paylaşım başlatılamadı.");
        }
    }
}

pub fn stop_lan_qr_share(ctx: &mut CommandContext<'_>) {
    ctx.qr_server.stop();
    ctx.state.shell.cleanup_qr_temp_zip();
    ctx.state.shell.qr_share = None;
    ctx.state.bump_flyout();
    ctx.state.bump_crown();
}

pub fn select_calendar_day(ctx: &mut CommandContext<'_>, _year: i32, _month: u32, _day: u32) {
    ctx.state.bump_flyout();
}

pub fn copy_text_to_clipboard(ctx: &mut CommandContext<'_>, text: &str) {
    if !text.is_empty() && set_clipboard_text(text) {
        ctx.toast("Panoya Kopyalandı", text);
    }
    ctx.effects.close_omni = true;
}

pub fn start_snip_tool(ctx: &mut CommandContext<'_>, mode: SnipMode) {
    ctx.state.shell.active_snip_mode = Some(mode);
    ctx.effects.close_overlay = true;
    ctx.effects.close_omni = true;
}

pub fn invoke_quick_wheel(ctx: &mut CommandContext<'_>, op: QuickWheelOperation) {
    ctx.effects.close_overlay = true;
    match op {
        QuickWheelOperation::OmniSearch => ctx.effects.toggle_omni = true,
        QuickWheelOperation::OcrSnip => start_snip_tool(ctx, SnipMode::Ocr),
        QuickWheelOperation::Eyedropper => start_snip_tool(ctx, SnipMode::Eyedropper),
        QuickWheelOperation::GifRegion => start_snip_tool(ctx, SnipMode::GifRegion),
        QuickWheelOperation::ClipboardVault => {
            ctx.state.widgets.clipboard_entries = ctx.stores.clip_db.list("all", "", 24);
            ctx.effects.open_flyout = Some((FlyoutTarget::ClipboardVault, None));
        }
        QuickWheelOperation::DropShelf => {
            ctx.effects.open_flyout = Some((FlyoutTarget::DropShelf, None));
        }
        QuickWheelOperation::LockScreen => lock_workstation(),
        QuickWheelOperation::ToggleDesktopWidgetsEdit => {
            crate::shell::widgets_input::toggle_desktop_widgets_edit_mode(ctx.state, &ctx.stores);
            ctx.effects.needs_widgets_sync = true;
        }
        QuickWheelOperation::ToggleFocusMode => {
            ctx.state.media_audio.focus_mode_enabled = !ctx.state.media_audio.focus_mode_enabled;
            ctx.save_user_prefs();
            ctx.state.bump_crown();
        }
        QuickWheelOperation::SettingsStudio => {
            let _ = spawn_settings_studio_process(None);
        }
    }
}
