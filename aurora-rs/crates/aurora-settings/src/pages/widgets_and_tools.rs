//! **Tools & Privacy** (Clipboard Vault, LAN QR AirDrop, OmniSearch, Notification History,
//! Per-App Mute, Workspace Profiles) Studio page + re-export of **Widgets Gallery** and
//! **System / Onboarding** renderers.

use aurora_core::ColorMode;
use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::rows::PageCtx;

pub use crate::pages::system_and_onboarding::{
    render_onboarding_page, render_overview_page, render_system_and_recovery_page,
};
pub use crate::pages::widgets_gallery_page::render_widgets_gallery_page;

/// Renders the **Tools & Privacy** page (Workspace Profiles, OmniSearch, Clipboard Vault,
/// LAN QR AirDrop, Notification History, Per-App Mute, Snap Zones & Alt+Drag).
pub fn render_tools_and_privacy_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Araçlar, Profiller ve Gizlilik",
        "Sıfır telemetri · Yerel SQLite Pano Kasası, LAN QR AirDrop, OmniSearch ve Çalışma Profilleri",
        false,
    );

    // Workspace Profiles 4-column selector
    y = ctx.draw_kicker(y, "Çalışma Profilleri (Tek Tıkla Tema + Odak + Düzen)");
    let prof_count = ctx.state.profiles.len().min(4);
    let cols = if ctx.content_w() >= 600.0 {
        prof_count.max(1)
    } else {
        2
    };
    let gap = 10.0_f32;
    let cw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = 64.0_f32;
    let profiles_snapshot = ctx.state.profiles.clone();
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    for (idx, prof) in profiles_snapshot.iter().take(4).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let r = RectF::new(
            ctx.content_x() + col as f32 * (cw + gap),
            y + row as f32 * (ch + gap),
            cw,
            ch,
        );
        let active = ctx.state.active_profile_id == prof.id;
        let target = StudioHitTarget::SelectProfile(idx as u8);
        let st = ctx.interaction(target, active);
        let bg = if is_light {
            ctx.theme.surface_elevated
        } else {
            ctx.theme.surface2.with_alpha(0.72)
        };
        ctx.painter.fill_rounded_rect(r, 10.0, bg);
        let (bc, bw) = if active {
            (ctx.theme.accent_primary, 1.6)
        } else if st == InteractionState::Hover {
            (ctx.theme.border_strong, 1.1)
        } else {
            (ctx.theme.border_subtle, 1.0)
        };
        ctx.painter.stroke_rounded_rect(r, 10.0, bc, bw, false);
        ctx.painter.draw_icon(
            if prof.focus_mode_enabled {
                IconKind::Moon
            } else {
                IconKind::Sparkles
            },
            r.x + 16.0,
            r.y + 18.0,
            14.0,
            if active {
                ctx.theme.accent_primary
            } else {
                ctx.theme.text_secondary
            },
        );
        ctx.painter.draw_text_role(
            &prof.name,
            RectF::new(r.x + 30.0, r.y + 9.0, r.w - 40.0, 18.0),
            TypeRole::RowTitle,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            &prof.description,
            RectF::new(r.x + 12.0, r.y + 30.0, r.w - 24.0, 28.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Left,
            false,
            true,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, r, A11yRole::Button, &prof.name, None, active);
    }

    let prof_rows = prof_count.div_ceil(cols);
    y += prof_rows as f32 * (ch + gap) + 12.0;

    y = ctx.draw_kicker(y, "Üretkenlik, Pano Gizliliği ve Bildirim Denetimi");

    y = ctx.draw_toggle_row(
        y,
        "tool-omnisearch",
        "Win Tuşu ile OmniSearch Aç (Alt+Space her zaman etkin)",
        "AST hesap makinesi, döviz/birim çevirici, 300+ uygulama ve > komut paleti.",
        ctx.state.pref_value(PrefToggleId::WinKeyOmni),
        StudioHitTarget::TogglePref(PrefToggleId::WinKeyOmni),
        true,
    );
    let clip_desc = format!(
        "Parola yöneticilerini otomatik dışlar (ExcludeClipboardContent) · {} kayıt yerel SQLite kasada.",
        ctx.state.preview.clipboard_count
    );
    y = ctx.draw_toggle_row(
        y,
        "tool-clipboard",
        "Pano Kasası Otomatik Yapıştırma",
        &clip_desc,
        ctx.state.pref_value(PrefToggleId::ClipboardAutoPaste),
        StudioHitTarget::TogglePref(PrefToggleId::ClipboardAutoPaste),
        true,
    );
    let notif_desc = format!(
        "WPN yerel bildirim köprüsü ({} kayıt), arama ve {} susturulmuş uygulama.",
        ctx.state.preview.notification_count,
        ctx.state.prefs.muted_notification_apps.len()
    );
    y = ctx.draw_toggle_row(
        y,
        "tool-notifications",
        "Bildirim Geçmişi ve Uygulama Bazlı Susturma",
        &notif_desc,
        ctx.state.pref_value(PrefToggleId::NotificationBridge),
        StudioHitTarget::TogglePref(PrefToggleId::NotificationBridge),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "tool-snap-altdrag",
        "Shift+Sürükle Pencere Yapıştırma Bölgeleri",
        "Paylaşımlı GpuContext üzerinde sıfır gecikmeli 4 pencere bölme ön ayarı.",
        ctx.state.pref_value(PrefToggleId::SnapZones),
        StudioHitTarget::TogglePref(PrefToggleId::SnapZones),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "tool-altdrag",
        "Sol-Alt + Sürükle Pencere Taşıma (Türkçe AltGr Korumalı)",
        "VK_RMENU (AltGr) tuşunu kesinlikle dışlayarak @ ve € karakterlerini korur.",
        ctx.state.pref_value(PrefToggleId::AltDrag),
        StudioHitTarget::TogglePref(PrefToggleId::AltDrag),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "per-app-audio",
        "Uygulama Bazlı Ses Göstergesi ve Hızlı Susturma",
        "Bluetooth HFP stereo koruması ve CoreAudio oturum ses denetimi.",
        ctx.state.pref_value(PrefToggleId::PerAppAudio),
        StudioHitTarget::TogglePref(PrefToggleId::PerAppAudio),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "tool-airdrop",
        "LAN QR AirDrop ve Bırakma Rafı (128-bit Geçici Oturum)",
        "Yerel ağda telefonlara anlık dosya paylaşımı; internete hiçbir veri gönderilmez.",
        ctx.state.pref_value(PrefToggleId::WidgetsSnapGrid),
        StudioHitTarget::TogglePref(PrefToggleId::WidgetsSnapGrid),
        false,
    );

    y + 18.0
}
