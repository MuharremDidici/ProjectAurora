//! **Tools & Privacy** (Clipboard Vault, LAN QR AirDrop, OmniSearch, Notification History,
//! Per-App Mute, Workspace Profiles) Studio page + re-export of **Widgets Gallery** and
//! **System / Onboarding** renderers.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::rows::PageCtx;
use crate::studio_palette::{
    draw_atelier_selected_card, draw_elevated_card, draw_frosted_checkmark_badge,
    draw_icon_medallion, MedallionHue, StudioRadii,
};

pub use crate::pages::system_and_onboarding::{
    render_onboarding_page, render_overview_page, render_system_and_recovery_page,
};
pub use crate::pages::widgets_gallery_page::render_widgets_gallery_page;

/// Renders the **Tools & Privacy** page (Workspace Profiles, OmniSearch, Clipboard Vault,
/// LAN QR AirDrop, Notification History, Per-App Mute, Snap Zones & Alt+Drag).
pub fn render_tools_and_privacy_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let pal = ctx.palette();
    let mut y = ctx.draw_page_header(
        start_y,
        "Araçlar, Profiller ve Gizlilik",
        "Sıfır telemetri · Yerel SQLite Pano Kasası, LAN QR AirDrop, OmniSearch ve Çalışma Profilleri",
        false,
    );

    // Workspace Profiles 4-column elevated card selector
    y = ctx.draw_kicker(y, "Çalışma Profilleri (Tek Tıkla Tema + Odak + Düzen)");
    let prof_count = ctx.state.profiles.len().min(4);
    let cols = if ctx.content_w() >= 600.0 {
        prof_count.max(1)
    } else {
        2
    };
    let gap = 10.0_f32;
    let cw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = 78.0_f32;
    let profiles_snapshot = ctx.state.profiles.clone();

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
        if active {
            draw_atelier_selected_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
            draw_frosted_checkmark_badge(ctx.painter, r.right() - 15.0, r.y + 15.0, 7.5, &pal);
        } else {
            draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
            if st == InteractionState::Hover {
                ctx.painter.stroke_rounded_rect(
                    r,
                    StudioRadii::NESTED_CARD,
                    pal.outline_strong,
                    1.1,
                    false,
                );
            }
        }
        if st == InteractionState::FocusVisible {
            ctx.painter
                .draw_focus_ring(r, StudioRadii::NESTED_CARD, ctx.theme);
        }
        let hue = match (prof.focus_mode_enabled, idx % 4) {
            (true, _) => MedallionHue::Violet,
            (_, 0) => MedallionHue::Primary,
            (_, 1) => MedallionHue::Sky,
            (_, 2) => MedallionHue::Emerald,
            _ => MedallionHue::Amber,
        };
        draw_icon_medallion(
            ctx.painter,
            r.x + 25.0,
            r.y + 24.0,
            26.0,
            if prof.focus_mode_enabled {
                IconKind::Moon
            } else {
                IconKind::Sparkles
            },
            hue,
            active,
            &pal,
        );
        let title_w = if active { r.w - 72.0 } else { r.w - 56.0 };
        ctx.painter.draw_text_role(
            &prof.name,
            RectF::new(r.x + 46.0, r.y + 15.0, title_w.max(40.0), 18.0),
            TypeRole::RowTitle,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            &prof.description,
            RectF::new(r.x + 14.0, r.y + 42.0, r.w - 28.0, 28.0),
            TypeRole::Caption,
            pal.text_secondary,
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

    let clip_desc = format!(
        "Parola yöneticilerini otomatik dışlar (ExcludeClipboardContent) · {} kayıt yerel SQLite kasada.",
        ctx.state.preview.clipboard_count
    );
    let notif_desc = format!(
        "WPN yerel bildirim köprüsü ({} kayıt), arama ve {} susturulmuş uygulama.",
        ctx.state.preview.notification_count,
        ctx.state.prefs.muted_notification_apps.len()
    );
    let rows: [(&str, &str, &str, PrefToggleId); 7] = [
        (
            "tool-omnisearch",
            "Win Tuşu ile OmniSearch Aç (Alt+Space her zaman etkin)",
            "AST hesap makinesi, döviz/birim çevirici, 300+ uygulama ve > komut paleti.",
            PrefToggleId::WinKeyOmni,
        ),
        (
            "tool-clipboard",
            "Pano Kasası Otomatik Yapıştırma",
            &clip_desc,
            PrefToggleId::ClipboardAutoPaste,
        ),
        (
            "tool-notifications",
            "Bildirim Geçmişi ve Uygulama Bazlı Susturma",
            &notif_desc,
            PrefToggleId::NotificationBridge,
        ),
        (
            "tool-snap-altdrag",
            "Shift+Sürükle Pencere Yapıştırma Bölgeleri",
            "Paylaşımlı GpuContext üzerinde sıfır gecikmeli 4 pencere bölme ön ayarı.",
            PrefToggleId::SnapZones,
        ),
        (
            "tool-altdrag",
            "Sol-Alt + Sürükle Pencere Taşıma (Türkçe AltGr Korumalı)",
            "VK_RMENU (AltGr) tuşunu kesinlikle dışlayarak @ ve € karakterlerini korur.",
            PrefToggleId::AltDrag,
        ),
        (
            "per-app-audio",
            "Uygulama Bazlı Ses Göstergesi ve Hızlı Susturma",
            "Bluetooth HFP stereo koruması ve CoreAudio oturum ses denetimi.",
            PrefToggleId::PerAppAudio,
        ),
        (
            "tool-airdrop",
            "LAN QR AirDrop ve Bırakma Rafı (128-bit Geçici Oturum)",
            "Yerel ağda telefonlara anlık dosya paylaşımı; internete hiçbir veri gönderilmez.",
            PrefToggleId::WidgetsSnapGrid,
        ),
    ];

    let inset = 16.0_f32;
    let card_pad_v = 8.0_f32;
    let body_h: f32 = rows
        .iter()
        .map(|(_, _, desc, _)| ctx.setting_row_height(desc, 54.0, inset))
        .sum();
    ctx.draw_grouped_card_bg(RectF::new(
        ctx.content_x(),
        y,
        ctx.content_w(),
        card_pad_v * 2.0 + body_h,
    ));

    let last = rows.len().saturating_sub(1);
    let end_y = ctx.with_inset(inset, |c| {
        let mut ry = y + card_pad_v;
        for (i, &(id, title, desc, pref)) in rows.iter().enumerate() {
            ry = c.draw_toggle_row(
                ry,
                id,
                title,
                desc,
                c.state.pref_value(pref),
                StudioHitTarget::TogglePref(pref),
                i < last,
            );
        }
        ry + card_pad_v
    });

    end_y + 18.0
}
