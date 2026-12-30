//! Calm, plain-Turkish **Dynamic Island (Üst Ada)** Studio page:
//! - Top Active Status Ribbon (`Aktif Ada: ... · Hover ile Aç: ... · Görünürlük: ...` + green `✓ Canlı Uygulandı`)
//! - Live interactive preview stage
//! - 8 framed Material 3 silhouette cards with plain-Turkish names & 1-line explanations
//! - Single elevated `CARD_OUTER` settings card grouping Hover, Boşta Görünüm, Görünürlük,
//!   Sabitle, Bluetooth, Gizlilik, and Donanım OSD controls

use aurora_design::{
    crisp_hairline_dip, InteractionState, IslandSilhouetteShape, IslandStyleSpec, TypeRole,
};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::{island_desc_tr, island_name_tr, island_visibility_name_tr};
use crate::studio_palette::{draw_elevated_card, draw_inset_tile, StudioRadii};

const CARD_INSET: f32 = 16.0;
const CARD_TOP: f32 = 14.0;
const CARD_BOT: f32 = 8.0;

const DESC_HOVER: &str = "Fareyi üst adanın üzerine getirdiğinizde Kontrol Merkezi otomatik açılır; dışarı tıklayınca kapanır.";
const DESC_IDLE: &str =
    "Müzik çalmıyorken veya bildirim yokken üst adada sakin olarak ne görünsün?";
const DESC_VIS: &str =
    "Üst adanın her zaman mı, yoksa yalnızca uyarı ve medyada mı görüneceğini seçin.";
const DESC_PIN: &str =
    "Genişletilmiş ses, parlaklık ve medya panelini kendiliğinden kapanmadan açık tutar.";
const DESC_BT: &str =
    "Kablosuz kulaklık, fare veya klavye bağlandığında anlık pil yüzdesini üstte gösterir.";
const DESC_PRIVACY: &str =
    "Bir uygulama kamera veya mikrofon açtığında üst adada canlı güvenlik ışığı yakar.";
const DESC_OSD: &str = "Klavyeden ses, parlaklık, CapsLock veya NumLock değiştirdiğinizde yumuşak görsel çubuk gösterir.";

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
    let active_toast_id = ctx.state.prefs.effective_notification_toast_style();
    let toast_name = toast_style_name_tr(active_toast_id);
    let summary = format!(
        "Aktif Ada: {}  ·  Hover: {}  ·  Bildirim: {}  ·  Görünürlük: {}",
        island_name_tr(active_id),
        hover_txt,
        toast_name,
        island_visibility_name_tr(ctx.state.prefs.effective_crown_visibility_mode()),
    );
    y = ctx.draw_status_ribbon(y, &summary);
    y = render_live_preview_stage(ctx, y, 138.0);
    y = ctx.draw_kicker(y + 4.0, "Üst Ada Görünümü Seçin (8 Stil)");

    let styles = IslandStyleSpec::all();
    let cols = if ctx.content_w() >= 660.0 { 4 } else { 2 };
    let gap = 12.0_f32;
    let card_w = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 96.0_f32;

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
    let toast_kicker_y = y + rows as f32 * (card_h + gap) + 6.0;
    let toast_y = ctx.draw_kicker(toast_kicker_y, "Üst Bildirim Tarzı Seçin (5 Stil)");
    let toast_cols = if ctx.content_w() >= 760.0 { 5 } else { 3 };
    let toast_gap = 10.0_f32;
    let toast_w = (ctx.content_w() - toast_gap * (toast_cols as f32 - 1.0)) / toast_cols as f32;
    let toast_h = 108.0_f32;
    for (idx, &(id, title, desc)) in TOAST_STYLE_OPTIONS.iter().enumerate() {
        let col = idx % toast_cols;
        let row = idx / toast_cols;
        let tc = RectF::new(
            ctx.content_x() + col as f32 * (toast_w + toast_gap),
            toast_y + row as f32 * (toast_h + toast_gap),
            toast_w,
            toast_h,
        );
        draw_toast_style_card(ctx, tc, idx as u8, id, title, desc);
    }
    let toast_rows = TOAST_STYLE_OPTIONS.len().div_ceil(toast_cols);
    let settings_y = toast_y + toast_rows as f32 * (toast_h + toast_gap) + 8.0;
    let pal = ctx.palette();
    let inner_w = (ctx.content_w() - CARD_INSET * 2.0).max(160.0);
    let hdr_h = PageCtx::card_header_height(inner_w, "");
    let body_h = ctx.setting_row_height(DESC_HOVER, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_IDLE, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_VIS, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_PIN, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_BT, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_PRIVACY, 54.0, CARD_INSET)
        + ctx.setting_row_height(DESC_OSD, 54.0, CARD_INSET);
    let settings_card = RectF::new(
        ctx.content_x(),
        settings_y,
        ctx.content_w(),
        CARD_TOP + hdr_h + 2.0 + body_h + CARD_BOT,
    );
    ctx.draw_grouped_card_bg(settings_card);
    let div_y = ctx.draw_card_header(
        settings_card.x + CARD_INSET,
        settings_card.y + CARD_TOP,
        inner_w,
        "Açılma, Görünürlük ve Akıllı Uyarılar",
        "",
    );
    ctx.painter.draw_line(
        settings_card.x + CARD_INSET,
        div_y,
        settings_card.right() - CARD_INSET,
        div_y,
        pal.outline_variant,
        crisp_hairline_dip(ctx.dpi_scale),
        false,
    );

    ctx.with_inset(CARD_INSET, |c| {
        let mut ry = c.draw_toggle_row(
            div_y + 2.0,
            "island-hover-open",
            "Fare Üzerine Gelince Otomatik Aç (Hover)",
            DESC_HOVER,
            c.state.pref_value(PrefToggleId::IslandHoverOpen),
            StudioHitTarget::TogglePref(PrefToggleId::IslandHoverOpen),
            true,
        );

        let idle_idx = match c.state.prefs.effective_island_idle_mode() {
            "auto-stealth" => 1,
            "glance-weather" => 2,
            "system-pulse" => 3,
            _ => 0,
        };
        ry = c.draw_segmented_row(
            ry,
            "island-idle",
            "Boşta Görünüm",
            DESC_IDLE,
            &[
                ("Medya", StudioHitTarget::SetIslandIdleMode(0)),
                ("Gizlen", StudioHitTarget::SetIslandIdleMode(1)),
                ("Hava", StudioHitTarget::SetIslandIdleMode(2)),
                ("Sistem", StudioHitTarget::SetIslandIdleMode(3)),
            ],
            idle_idx,
            true,
        );

        let vis_idx = match c.state.prefs.effective_crown_visibility_mode() {
            "AlertsOnly" => 1,
            "Hidden" => 2,
            _ => 0,
        };
        ry = c.draw_segmented_row(
            ry,
            "island-visibility",
            "Görünürlük",
            DESC_VIS,
            &[
                ("Akıllı", StudioHitTarget::SetIslandVisibility(0)),
                ("Uyarılar", StudioHitTarget::SetIslandVisibility(1)),
                ("Gizli", StudioHitTarget::SetIslandVisibility(2)),
            ],
            vis_idx,
            true,
        );

        ry = c.draw_toggle_row(
            ry,
            "island-pin",
            "Kontrol Merkezini Sabitle",
            DESC_PIN,
            c.state.pref_value(PrefToggleId::CrownPinned),
            StudioHitTarget::TogglePref(PrefToggleId::CrownPinned),
            true,
        );
        ry = c.draw_toggle_row(
            ry,
            "island-bt-popin",
            "Bluetooth Pil Uyarıları",
            DESC_BT,
            c.state.pref_value(PrefToggleId::IslandBtPopin),
            StudioHitTarget::TogglePref(PrefToggleId::IslandBtPopin),
            true,
        );
        ry = c.draw_toggle_row(
            ry,
            "island-privacy",
            "Kamera ve Mikrofon Gizlilik Uyarısı",
            DESC_PRIVACY,
            c.state.pref_value(PrefToggleId::IslandPrivacyGuard),
            StudioHitTarget::TogglePref(PrefToggleId::IslandPrivacyGuard),
            true,
        );
        c.draw_toggle_row(
            ry,
            "hardware-osd",
            "Ses ve Parlaklık Ekran Göstergesi (OSD)",
            DESC_OSD,
            c.state.pref_value(PrefToggleId::HardwareOsd),
            StudioHitTarget::TogglePref(PrefToggleId::HardwareOsd),
            false,
        )
    });

    settings_card.bottom() + 18.0
}

fn draw_island_style_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    idx: u16,
    spec: &IslandStyleSpec,
) {
    let pal = ctx.palette();
    let selected = IslandStyleSpec::canonical_id(&ctx.state.prefs.island_style) == spec.id;
    let target = StudioHitTarget::SelectIslandStyle(idx);
    let st = ctx.interaction(target, selected);
    let hovered = st == InteractionState::Hover;

    if selected {
        draw_inset_tile(
            ctx.painter,
            card,
            StudioRadii::NESTED_CARD,
            true,
            false,
            &pal,
        );
    } else {
        draw_elevated_card(ctx.painter, card, StudioRadii::NESTED_CARD, &pal, false);
        if hovered {
            ctx.painter.stroke_rounded_rect(
                card,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.2,
                false,
            );
        }
    }

    let stage = RectF::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 32.0);
    let stage_fill = if selected {
        pal.surface_card
    } else {
        pal.surface_card_inset
    };
    let stage_border = if selected && !pal.is_high_contrast {
        pal.primary.with_alpha(0.32)
    } else {
        pal.outline_variant
    };
    ctx.painter.fill_rounded_rect(stage, 7.0, stage_fill);
    ctx.painter.stroke_rounded_rect(
        stage,
        7.0,
        stage_border,
        if pal.is_high_contrast { 1.25 } else { 0.85 },
        false,
    );

    let fill = if pal.is_high_contrast {
        pal.surface_card
    } else if pal.is_light {
        pal.text_primary.lerp(pal.surface_card, 0.14)
    } else {
        ctx.theme.surface1
    };
    let acc = pal.primary;
    let shape_stroke = if pal.is_high_contrast {
        pal.outline_strong
    } else {
        acc.with_alpha(0.72)
    };
    match spec.shape {
        IslandSilhouetteShape::SplitPills => {
            let l = RectF::new(stage.center_x() - 38.0, stage.y + 9.0, 42.0, 12.0);
            let r = RectF::new(l.right() + 5.0, stage.y + 9.0, 28.0, 12.0);
            ctx.painter.fill_rounded_rect(l, 6.0, fill);
            ctx.painter.fill_rounded_rect(r, 6.0, fill);
            if pal.is_high_contrast {
                ctx.painter
                    .stroke_rounded_rect(l, 6.0, shape_stroke, 1.0, false);
                ctx.painter
                    .stroke_rounded_rect(r, 6.0, shape_stroke, 1.0, false);
            }
            ctx.painter.fill_circle(l.x + 6.5, l.center_y(), 2.3, acc);
        }
        IslandSilhouetteShape::TopNotch => {
            let n = RectF::new(stage.center_x() - 30.0, stage.y, 60.0, 13.0);
            ctx.painter.fill_rounded_rect(n, 4.5, fill);
            if pal.is_high_contrast {
                ctx.painter
                    .stroke_rounded_rect(n, 4.5, shape_stroke, 1.0, false);
            }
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
            let pill = RectF::new(stage.center_x() - w * 0.5, stage.y + 9.0, w, 13.0);
            ctx.painter.fill_rounded_rect(pill, 6.5, fill);
            ctx.painter
                .stroke_rounded_rect(pill, 6.5, shape_stroke, 1.0, false);
            ctx.painter
                .fill_circle(pill.x + 8.0, pill.center_y(), 2.3, acc);
        }
    }

    if selected {
        let chk = RectF::new(stage.right() - 18.0, stage.y + 4.0, 15.0, 15.0);
        ctx.painter
            .fill_circle(chk.center_x(), chk.center_y(), 7.5, pal.primary);
        ctx.painter.draw_icon(
            IconKind::Check,
            chk.center_x(),
            chk.center_y(),
            9.0,
            pal.on_primary,
        );
    }

    let name = island_name_tr(spec.id);
    let desc = island_desc_tr(spec.id);
    let title_ink = if selected {
        pal.primary
    } else {
        pal.text_primary
    };
    ctx.painter.draw_text_role(
        name,
        RectF::new(card.x + 10.0, stage.bottom() + 6.0, card.w - 20.0, 18.0),
        TypeRole::RowTitle,
        title_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        desc,
        RectF::new(card.x + 10.0, stage.bottom() + 24.0, card.w - 20.0, 28.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    if st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(card, StudioRadii::NESTED_CARD, ctx.theme);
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

const TOAST_STYLE_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "aurora-island",
        "Dinamik Ada",
        "Akışkan cam kapsül ve alt ilerleme çizgisi.",
    ),
    (
        "porcelain-card",
        "Editoryal Kart",
        "Sol vurgu şeritli zarif bildirim kartı.",
    ),
    (
        "minimal-ticker",
        "Minimal Şerit",
        "Tek satır, kompakt üst şerit bildirimi.",
    ),
    (
        "braun-signal",
        "Braun Sinyal",
        "LED noktalı endüstriyel hassas çerçeve.",
    ),
    (
        "neon-prism",
        "Prizma Vurgu",
        "Çift ton üst ışık çizgili modern kart.",
    ),
];

fn toast_style_name_tr(id: &str) -> &'static str {
    TOAST_STYLE_OPTIONS
        .iter()
        .find(|&&(k, _, _)| k == id)
        .map(|&(_, n, _)| n)
        .unwrap_or("Dinamik Ada")
}

fn draw_toast_style_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    idx: u8,
    id: &str,
    name: &str,
    desc: &str,
) {
    let pal = ctx.palette();
    let selected = ctx.state.prefs.effective_notification_toast_style() == id;
    let target = StudioHitTarget::SetNotificationToastStyle(idx);
    let st = ctx.interaction(target, selected);
    if selected {
        draw_inset_tile(
            ctx.painter,
            card,
            StudioRadii::NESTED_CARD,
            true,
            false,
            &pal,
        );
    } else {
        draw_elevated_card(ctx.painter, card, StudioRadii::NESTED_CARD, &pal, false);
        if st == InteractionState::Hover {
            ctx.painter.stroke_rounded_rect(
                card,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.2,
                false,
            );
        }
    }

    let stage = RectF::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 34.0);
    let stage_fill = if selected {
        pal.surface_card
    } else {
        pal.surface_card_inset
    };
    ctx.painter.fill_rounded_rect(stage, 7.0, stage_fill);
    ctx.painter
        .stroke_rounded_rect(stage, 7.0, pal.outline_variant, 0.85, false);

    let box_bg = if pal.is_high_contrast || pal.is_light {
        pal.surface_card
    } else {
        ctx.theme.surface2
    };
    let acc = pal.primary;
    match id {
        "porcelain-card" => {
            let mr = RectF::new(stage.x + 6.0, stage.y + 5.0, stage.w - 12.0, 24.0);
            ctx.painter.fill_rounded_rect(mr, 5.0, box_bg);
            ctx.painter
                .stroke_rounded_rect(mr, 5.0, pal.outline_variant, 0.8, false);
            ctx.painter
                .fill_rounded_rect(RectF::new(mr.x + 3.0, mr.y + 4.0, 2.5, 16.0), 1.2, acc);
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 9.0, mr.y + 6.0, mr.w * 0.45, 3.0),
                1.5,
                pal.text_primary.with_alpha(0.75),
            );
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 9.0, mr.y + 13.0, mr.w * 0.65, 2.5),
                1.2,
                pal.text_secondary.with_alpha(0.55),
            );
        }
        "minimal-ticker" => {
            let mr = RectF::new(stage.x + 5.0, stage.center_y() - 7.5, stage.w - 10.0, 15.0);
            ctx.painter.fill_rounded_rect(mr, 7.5, box_bg);
            ctx.painter
                .stroke_rounded_rect(mr, 7.5, acc.with_alpha(0.55), 0.9, false);
            ctx.painter.fill_circle(mr.x + 8.0, mr.center_y(), 2.5, acc);
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 15.0, mr.center_y() - 1.5, mr.w - 30.0, 3.0),
                1.5,
                pal.text_primary.with_alpha(0.75),
            );
        }
        "braun-signal" => {
            let mr = RectF::new(stage.x + 6.0, stage.y + 5.0, stage.w - 12.0, 24.0);
            ctx.painter.fill_rounded_rect(mr, 3.5, box_bg);
            ctx.painter
                .stroke_rounded_rect(mr, 3.5, pal.outline_strong, 1.0, false);
            ctx.painter.fill_circle(mr.x + 7.0, mr.y + 6.0, 2.0, acc);
            ctx.painter.draw_line(
                mr.x + 3.0,
                mr.y + 10.5,
                mr.right() - 3.0,
                mr.y + 10.5,
                pal.outline_variant,
                0.75,
                false,
            );
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 5.0, mr.y + 14.0, mr.w * 0.6, 2.8),
                1.4,
                pal.text_primary.with_alpha(0.8),
            );
        }
        "neon-prism" => {
            let mr = RectF::new(stage.x + 6.0, stage.y + 5.0, stage.w - 12.0, 24.0);
            ctx.painter.fill_rounded_rect(mr, 6.0, box_bg);
            ctx.painter.fill_linear_gradient_rounded(
                RectF::new(mr.x + 6.0, mr.y + 0.5, mr.w - 12.0, 2.2),
                1.1,
                acc,
                ctx.theme.accent_secondary,
                false,
            );
            ctx.painter
                .fill_circle(mr.x + 11.0, mr.center_y() + 1.0, 5.0, acc.with_alpha(0.28));
            ctx.painter
                .fill_circle(mr.x + 11.0, mr.center_y() + 1.0, 2.6, acc);
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 20.0, mr.y + 9.0, mr.w * 0.45, 3.0),
                1.5,
                pal.text_primary.with_alpha(0.8),
            );
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.right() - 5.0, mr.y + 6.0, 2.2, 12.0),
                1.1,
                ctx.theme.accent_secondary,
            );
        }
        _ => {
            let mr = RectF::new(stage.x + 6.0, stage.y + 5.0, stage.w - 12.0, 24.0);
            ctx.painter.fill_rounded_rect(mr, 11.0, box_bg);
            ctx.painter
                .stroke_rounded_rect(mr, 11.0, pal.outline_variant, 0.85, false);
            ctx.painter
                .fill_circle(mr.x + 11.0, mr.center_y() - 1.0, 5.0, acc.with_alpha(0.22));
            ctx.painter
                .fill_circle(mr.x + 11.0, mr.center_y() - 1.0, 2.5, acc);
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 20.0, mr.y + 7.5, mr.w * 0.46, 3.0),
                1.5,
                pal.text_primary.with_alpha(0.8),
            );
            ctx.painter.fill_rounded_rect(
                RectF::new(mr.x + 12.0, mr.bottom() - 3.5, (mr.w - 24.0) * 0.65, 2.0),
                1.0,
                acc,
            );
        }
    }

    let title_ink = if selected {
        pal.primary
    } else {
        pal.text_primary
    };
    let title_w = if selected {
        card.w - 38.0
    } else {
        card.w - 20.0
    };
    ctx.painter.draw_text_role(
        name,
        RectF::new(card.x + 10.0, stage.bottom() + 7.0, title_w, 18.0),
        TypeRole::RowTitle,
        title_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if selected {
        let chk = RectF::new(card.right() - 24.0, stage.bottom() + 8.5, 14.0, 14.0);
        ctx.painter
            .fill_circle(chk.center_x(), chk.center_y(), 7.0, pal.primary);
        ctx.painter.draw_icon(
            IconKind::Check,
            chk.center_x(),
            chk.center_y(),
            8.5,
            pal.on_primary,
        );
    }
    ctx.painter.draw_text_role(
        desc,
        RectF::new(card.x + 10.0, stage.bottom() + 27.0, card.w - 20.0, 34.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(card, StudioRadii::NESTED_CARD, ctx.theme);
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
