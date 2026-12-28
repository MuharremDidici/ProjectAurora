//! Calm, plain-Turkish **Dynamic Island (Üst Ada)** Studio page (Bug #4 redesign):
//! - Top Active Status Ribbon (`Aktif Ada: ... · Hover ile Aç: ... · Görünürlük: ...` + green `✓ Canlı Uygulandı`)
//! - Live interactive preview stage
//! - 8 clean visual silhouette cards with plain-Turkish names & 1-line explanations
//! - Prominent **"Fare Üzerine Gelince Otomatik Aç (Hover)"** toggle + Boşta Görünüm + Görünürlük
//!   + Gizlilik / Bluetooth / Donanım OSD controls

use aurora_core::ColorMode;
use aurora_design::{
    pick_readable_ink_color, InteractionState, IslandSilhouetteShape, IslandStyleSpec, TypeRole,
};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::{island_desc_tr, island_name_tr, island_visibility_name_tr};

/// Renders the redesigned **Dynamic Island** page and returns total content height in DIPs.
pub fn render_dynamic_island_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Dynamic Island (Üst Ada)",
        "Ekranın üstündeki canlı medya, gizlilik ve hızlı kontrol adasını sade seçeneklerle düzenleyin.",
        true,
    );

    let active_id = IslandStyleSpec::canonical_id(&ctx.state.prefs.island_style);
    let hover_txt = if ctx.state.prefs.island_hover_open {
        "Açık"
    } else {
        "Kapalı"
    };
    let summary = format!(
        "Aktif Ada: {}  ·  Hover ile Aç: {}  ·  Görünürlük: {}",
        island_name_tr(active_id),
        hover_txt,
        island_visibility_name_tr(ctx.state.prefs.effective_crown_visibility_mode()),
    );
    y = ctx.draw_status_ribbon(y, &summary);
    y = render_live_preview_stage(ctx, y, 138.0);
    y = ctx.draw_kicker(y + 2.0, "Üst Ada Görünümü Seçin (8 Stil)");

    let styles = IslandStyleSpec::all();
    let cols = if ctx.content_w() >= 660.0 { 4 } else { 2 };
    let gap = 12.0_f32;
    let card_w = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 92.0_f32;

    for (idx, spec) in styles.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let card = RectF::new(
            ctx.content_x() + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        draw_island_style_card(ctx, card, idx as u16, spec);
    }

    let rows = styles.len().div_ceil(cols);
    y += rows as f32 * (card_h + gap) + 10.0;
    y = ctx.draw_kicker(y, "Açılma, Görünürlük ve Akıllı Uyarılar");

    // Prominent Hover-to-Open toggle (Bug #2 & #4)
    y = ctx.draw_toggle_row(
        y,
        "island-hover-open",
        "Fare Üzerine Gelince Otomatik Aç (Hover)",
        "Fareyi üst adanın üzerine getirdiğinizde Kontrol Merkezi otomatik açılır; dışarı tıklayınca kapanır.",
        ctx.state.pref_value(PrefToggleId::IslandHoverOpen),
        StudioHitTarget::TogglePref(PrefToggleId::IslandHoverOpen),
        true,
    );

    let idle_idx = match ctx.state.prefs.effective_island_idle_mode() {
        "auto-stealth" => 1,
        "glance-weather" => 2,
        "system-pulse" => 3,
        _ => 0,
    };
    y = ctx.draw_segmented_row(
        y,
        "island-idle",
        "Boşta Görünüm",
        "Müzik çalmıyorken veya bildirim yokken üst adada sakin olarak ne görünsün?",
        &[
            ("Medya", StudioHitTarget::SetIslandIdleMode(0)),
            ("Gizlen", StudioHitTarget::SetIslandIdleMode(1)),
            ("Hava", StudioHitTarget::SetIslandIdleMode(2)),
            ("Sistem", StudioHitTarget::SetIslandIdleMode(3)),
        ],
        idle_idx,
        true,
    );

    let vis_idx = match ctx.state.prefs.effective_crown_visibility_mode() {
        "AlertsOnly" => 1,
        "Hidden" => 2,
        _ => 0,
    };
    y = ctx.draw_segmented_row(
        y,
        "island-visibility",
        "Görünürlük",
        "Üst adanın her zaman mı, yoksa yalnızca uyarı ve medyada mı görüneceğini seçin.",
        &[
            ("Akıllı", StudioHitTarget::SetIslandVisibility(0)),
            ("Uyarılar", StudioHitTarget::SetIslandVisibility(1)),
            ("Gizli", StudioHitTarget::SetIslandVisibility(2)),
        ],
        vis_idx,
        true,
    );

    y = ctx.draw_toggle_row(
        y,
        "island-pin",
        "Kontrol Merkezini Sabitle",
        "Genişletilmiş ses, parlaklık ve medya panelini kendiliğinden kapanmadan açık tutar.",
        ctx.state.pref_value(PrefToggleId::CrownPinned),
        StudioHitTarget::TogglePref(PrefToggleId::CrownPinned),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "island-bt-popin",
        "Bluetooth Pil Uyarıları",
        "Kablosuz kulaklık, fare veya klavye bağlandığında anlık pil yüzdesini üstte gösterir.",
        ctx.state.pref_value(PrefToggleId::IslandBtPopin),
        StudioHitTarget::TogglePref(PrefToggleId::IslandBtPopin),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "island-privacy",
        "Kamera ve Mikrofon Gizlilik Uyarısı",
        "Bir uygulama kamera veya mikrofon açtığında üst adada canlı güvenlik ışığı yakar.",
        ctx.state.pref_value(PrefToggleId::IslandPrivacyGuard),
        StudioHitTarget::TogglePref(PrefToggleId::IslandPrivacyGuard),
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "hardware-osd",
        "Ses ve Parlaklık Ekran Göstergesi (OSD)",
        "Klavyeden ses, parlaklık, CapsLock veya NumLock değiştirdiğinizde yumuşak görsel çubuk gösterir.",
        ctx.state.pref_value(PrefToggleId::HardwareOsd),
        StudioHitTarget::TogglePref(PrefToggleId::HardwareOsd),
        false,
    );

    y + 18.0
}

fn draw_island_style_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    idx: u16,
    spec: &IslandStyleSpec,
) {
    let selected = IslandStyleSpec::canonical_id(&ctx.state.prefs.island_style) == spec.id;
    let target = StudioHitTarget::SelectIslandStyle(idx);
    let st = ctx.interaction(target, selected);
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let bg = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);

    let stage = RectF::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 30.0);
    ctx.painter.fill_rounded_rect(
        stage,
        7.0,
        if is_light {
            ctx.theme.surface2
        } else {
            ctx.theme.surface_recessed
        },
    );
    let fill = ctx.theme.surface1;
    let acc = ctx.theme.accent_primary;
    match spec.shape {
        IslandSilhouetteShape::SplitPills => {
            let l = RectF::new(stage.center_x() - 38.0, stage.y + 8.0, 42.0, 12.0);
            let r = RectF::new(l.right() + 5.0, stage.y + 8.0, 28.0, 12.0);
            ctx.painter.fill_rounded_rect(l, 6.0, fill);
            ctx.painter.fill_rounded_rect(r, 6.0, fill);
            ctx.painter.fill_circle(l.x + 6.5, l.center_y(), 2.3, acc);
        }
        IslandSilhouetteShape::TopNotch => {
            let n = RectF::new(stage.center_x() - 30.0, stage.y, 60.0, 13.0);
            ctx.painter.fill_rounded_rect(n, 4.5, fill);
            ctx.painter
                .fill_circle(n.center_x(), n.center_y(), 2.3, acc);
        }
        IslandSilhouetteShape::EdgeHairline => {
            let h = RectF::new(stage.center_x() - 28.0, stage.y + 3.0, 56.0, 4.5);
            ctx.painter.fill_rounded_rect(h, 2.2, acc);
        }
        _ => {
            let w = if spec.shape == IslandSilhouetteShape::SlimBar {
                stage.w - 16.0
            } else {
                70.0
            };
            let pill = RectF::new(stage.center_x() - w * 0.5, stage.y + 8.0, w, 13.0);
            ctx.painter.fill_rounded_rect(pill, 6.5, fill);
            ctx.painter
                .stroke_rounded_rect(pill, 6.5, acc.with_alpha(0.72), 1.0, false);
            ctx.painter
                .fill_circle(pill.x + 8.0, pill.center_y(), 2.3, acc);
        }
    }

    if selected {
        let chk = RectF::new(stage.right() - 18.0, stage.y + 4.0, 15.0, 15.0);
        ctx.painter.fill_circle(
            chk.center_x(),
            chk.center_y(),
            7.5,
            ctx.theme.accent_primary,
        );
        ctx.painter.draw_icon(
            IconKind::Check,
            chk.center_x(),
            chk.center_y(),
            9.0,
            pick_readable_ink_color(ctx.theme.accent_primary),
        );
    }

    let name = island_name_tr(spec.id);
    let desc = island_desc_tr(spec.id);
    ctx.painter.draw_text_role(
        name,
        RectF::new(card.x + 10.0, stage.bottom() + 6.0, card.w - 20.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        desc,
        RectF::new(card.x + 10.0, stage.bottom() + 24.0, card.w - 20.0, 26.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let (b_col, b_w) = if selected {
        (ctx.theme.accent_primary, 2.0)
    } else if st == InteractionState::Hover {
        (ctx.theme.border_strong, 1.2)
    } else {
        (ctx.theme.border_subtle, 1.0)
    };
    ctx.painter
        .stroke_rounded_rect(card, 11.0, b_col, b_w, false);
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(card, 11.0, ctx.theme);
    }
    ctx.push_node(
        target,
        card,
        A11yRole::ListItem,
        name,
        Some(desc.to_string()),
        selected,
    );
}
