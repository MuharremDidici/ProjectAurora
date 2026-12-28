//! Pure Native Dynamic Island **3-Option Drop Zones** (`Item #2`):
//! - **State A:** Live COM `IDropTarget` drag-over 3-slot glowing bar (`Süper Rafa Ekle` |
//!   `QR ile Gönder` | `Dönüştür / ZIP`) with exact third-width zone resolution (`drop_zone_at_x`).
//! - **State B:** Post-drop interactive 3-option chooser inside the Expanded Island with
//!   file/folder summary header, `×` dismiss button, 3 tactile action cards, and clickable inline
//!   `PNG · JPG · WebP · ICO · ZIP` format pills when a convertible image is dropped.

use aurora_core::Color;
use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, Painter, RectF,
    TextAlign, TextLayoutCache,
};

use crate::actions::DropActionZone;
use crate::controls::{Button, ControlCtx};
use crate::crown::CrownState;
use crate::crown_control_center::{draw_txt, rf, txt_p, txt_s};
use crate::crown_hit::file_name_from_path;
pub use crate::crown_hit::{
    crown_drop_node_action, drop_zone_at_x, is_convertible_image_path, DROP_IMAGE_FORMATS,
    DROP_IMAGE_FORMAT_LABELS, NODE_CROWN_DROP_DISMISS, NODE_CROWN_DROP_FMT_BASE,
    NODE_CROWN_DROP_ZONE_CONVERT, NODE_CROWN_DROP_ZONE_QR, NODE_CROWN_DROP_ZONE_SHELF,
};

/// **State A:** Renders the live drag-over 3-slot drop bar inside the expanded Dynamic Island
/// pill (`436 x 62 DIP`), illuminating `active_zone` with theme accent glow.
pub(crate) fn draw_drop_3zone_hover_bar(
    p: &Painter<'_>,
    r: RectF,
    active_zone: Option<DropActionZone>,
    theme: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let (pad_x, pad_y, gap) = (5.0, 6.0, 5.0);
    let slot_w = ((r.w - pad_x * 2.0 - gap * 2.0) / 3.0).max(60.0);
    let slot_h = (r.h - pad_y * 2.0).max(32.0);
    let slots = [
        (
            DropActionZone::Shelf,
            IconKind::Inbox,
            "Süper Rafa Ekle",
            "Geçici rafa tut",
        ),
        (
            DropActionZone::QrShare,
            IconKind::Qr,
            "QR ile Gönder",
            "LAN AirDrop",
        ),
        (
            DropActionZone::Convert,
            IconKind::Zip,
            "Dönüştür / ZIP",
            "Görsel veya arşiv",
        ),
    ];

    for (i, (zone, ico, title, sub)) in slots.iter().enumerate() {
        let sr = rf(
            r.x + pad_x + i as f32 * (slot_w + gap),
            r.y + pad_y,
            slot_w,
            slot_h,
        );
        let active = active_zone == Some(*zone);
        let rad = 13.0_f32.min(sr.h * 0.5);
        if active {
            p.fill_radial_glow(
                sr.center_x(),
                sr.center_y(),
                sr.w * 0.62,
                sr.h * 0.88,
                theme.accent_primary.with_alpha(0.32),
            );
            p.fill_rounded_rect(sr, rad, theme.accent_primary.with_alpha(0.24));
            p.stroke_rounded_rect(sr, rad, theme.accent_primary, 1.5, false);
        } else {
            p.fill_rounded_rect(sr, rad, theme.surface_elevated.with_alpha(0.54));
            p.stroke_rounded_rect(sr, rad, theme.border_subtle, 1.0, false);
        }

        let bsz = (sr.h - 24.0).clamp(22.0, 24.0);
        let br = rf(sr.x + 6.0, sr.center_y() - bsz * 0.5, bsz, bsz);
        let brad = (bsz * 0.34).clamp(6.0, 8.0);
        if active {
            p.fill_rounded_rect(br, brad, theme.accent_primary);
            p.draw_icon(*ico, br.center_x(), br.center_y(), 12.5, theme.accent_ink);
        } else {
            p.fill_rounded_rect(br, brad, theme.accent_primary.with_alpha(0.16));
            p.draw_icon(
                *ico,
                br.center_x(),
                br.center_y(),
                12.5,
                theme.accent_primary,
            );
        }

        let tx = br.right() + 5.5;
        let tw = (sr.right() - 5.0 - tx).max(24.0);
        let ty = sr.y + ((sr.h - 30.0) * 0.5).max(4.0);
        let title_col = theme.text_primary;
        let sub_col = if active {
            theme.accent_primary
        } else {
            theme.text_secondary
        };
        p.draw_text_role(
            title,
            rf(tx, ty, tw, 16.0),
            TypeRole::ChipPrimary,
            title_col,
            TextAlign::Left,
            true,
            false,
            dpi,
            cache,
        );
        p.draw_text_role(
            sub,
            rf(tx, ty + 15.0, tw, 14.0),
            TypeRole::ChipSecondary,
            sub_col,
            TextAlign::Left,
            true,
            false,
            dpi,
            cache,
        );
    }
}

/// **State B:** Renders the interactive 3-option Drop Chooser inside the expanded Dynamic Island.
pub(crate) fn render_crown_drop_chooser(
    ctx: &mut ControlCtx<'_, '_>,
    target_r: RectF,
    radii: SurfaceRadii,
    state: &CrownState,
) {
    let t = ctx.theme;
    let inner = rf(
        target_r.x + 16.0,
        target_r.y + 10.0,
        (target_r.w - 32.0).max(260.0),
        (target_r.h - 20.0).max(160.0),
    );
    let paths = &state.pending_drop_paths;
    let is_single_image = paths.len() == 1 && is_convertible_image_path(&paths[0]);
    let (hdr_title, hdr_badge) = drop_header_summary(paths, is_single_image);

    // Header: icon medallion + file summary + type badge + `×` dismiss button
    let badge_r = rf(inner.x, inner.y + 3.0, 28.0, 28.0);
    ctx.painter
        .fill_rounded_rect(badge_r, 8.0, t.accent_primary.with_alpha(0.18));
    ctx.painter
        .stroke_rounded_rect(badge_r, 8.0, t.accent_primary.with_alpha(0.40), 1.0, false);
    let hdr_ico = if paths.len() > 1 {
        IconKind::Layers
    } else if is_single_image {
        IconKind::Sparkles
    } else {
        IconKind::Inbox
    };
    ctx.painter.draw_icon(
        hdr_ico,
        badge_r.center_x(),
        badge_r.center_y(),
        14.0,
        t.accent_primary,
    );

    let close_r = rf(inner.right() - 28.0, inner.y + 3.0, 28.0, 28.0);
    let mut close_btn = Button::new(
        NODE_CROWN_DROP_DISMISS,
        "",
        HitAction::Invoke(NODE_CROWN_DROP_DISMISS.0),
    );
    close_btn.icon = Some(IconKind::Close);
    close_btn.radius = 8.0;
    close_btn.focus_order = Some(20);
    close_btn.draw(ctx, close_r);

    let tag_w = 56.0;
    let tag_r = rf(close_r.x - tag_w - 8.0, inner.y + 7.0, tag_w, 20.0);
    ctx.painter.fill_rounded_rect(tag_r, 6.0, t.accent_soft);
    ctx.painter
        .stroke_rounded_rect(tag_r, 6.0, t.accent_primary.with_alpha(0.45), 1.0, false);
    draw_txt(
        ctx,
        tag_r,
        hdr_badge,
        TypeRole::MicroBadge,
        t.accent_primary,
        TextAlign::Center,
        true,
    );

    let tx = badge_r.right() + 10.0;
    let tw = (tag_r.x - 8.0 - tx).max(80.0);
    txt_p(
        ctx,
        rf(tx, inner.y + 1.0, tw, 18.0),
        &hdr_title,
        TypeRole::RowTitle,
    );
    txt_s(
        ctx,
        rf(tx, inner.y + 18.0, tw, 14.0),
        "Bırakılan öğe için işlem seçin",
        TypeRole::Caption,
    );

    let div_y = inner.y + 38.0;
    ctx.painter
        .draw_hairline_divider(inner.x, div_y, inner.right(), div_y, t, ctx.dpi_scale);

    // 3 Large Tactile Option Cards
    let cards_y = div_y + 10.0;
    let cards_h = (inner.bottom() - cards_y).max(160.0);
    let gap = 10.0;
    let cw = ((inner.w - gap * 2.0) / 3.0).max(110.0);

    let c1 = rf(inner.x, cards_y, cw, cards_h);
    let c2 = rf(inner.x + cw + gap, cards_y, cw, cards_h);
    let c3 = rf(inner.x + (cw + gap) * 2.0, cards_y, cw, cards_h);

    draw_chooser_card(
        ctx,
        c1,
        radii,
        NODE_CROWN_DROP_ZONE_SHELF,
        IconKind::Inbox,
        t.accent_primary,
        "Süper Rafa Ekle",
        "Geçici rafa tut, sonra sürükle veya paylaş",
        Some("Rafa Ekle"),
        1,
    );
    draw_chooser_card(
        ctx,
        c2,
        radii,
        NODE_CROWN_DROP_ZONE_QR,
        IconKind::Qr,
        t.state_success,
        "QR ile Telefona Gönder",
        "Aynı Wi-Fi'den telefona anında AirDrop",
        Some("QR Başlat"),
        2,
    );
    draw_chooser_card(
        ctx,
        c3,
        radii,
        NODE_CROWN_DROP_ZONE_CONVERT,
        IconKind::Zip,
        t.state_warning,
        "Hızlı Dönüştür / ZIP",
        "Görseli PNG/JPG/WebP/ICO'ya çevir veya ZIP'le",
        (!is_single_image).then_some("ZIP Oluştur"),
        3,
    );
    if is_single_image {
        draw_inline_format_pills(ctx, c3, radii);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_chooser_card(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    radii: SurfaceRadii,
    nid: NodeId,
    ico: IconKind,
    tint: Color,
    title: &str,
    sub: &str,
    cta: Option<&str>,
    ord: u32,
) {
    let t = ctx.theme;
    let st = ctx
        .focus
        .resolve_state(nid, ctx.hovered, ctx.pressed, false, false, false);
    let rad = radii.card.min(14.0);
    ctx.painter
        .fill_rounded_rect(r, rad, t.surface_elevated.with_alpha(0.60));
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    if hov {
        ctx.painter.fill_radial_glow(
            r.center_x(),
            r.y + 34.0,
            r.w * 0.65,
            r.h * 0.45,
            tint.with_alpha(0.20),
        );
    }
    let sty = ctx.painter.draw_interaction_frame(r, rad, st, false, t);
    let border = if hov {
        tint.with_alpha(0.75)
    } else {
        t.border_subtle
    };
    ctx.painter.stroke_rounded_rect(r, rad, border, 1.0, false);

    let pad = 12.0;
    let med = rf(r.x + pad, r.y + pad, 38.0, 38.0);
    ctx.painter
        .fill_rounded_rect(med, 11.0, tint.with_alpha(0.18));
    ctx.painter
        .stroke_rounded_rect(med, 11.0, tint.with_alpha(0.42), 1.0, false);
    ctx.painter
        .draw_icon(ico, med.center_x(), med.center_y(), 18.0, tint);

    let tw = (r.w - pad * 2.0).max(40.0);
    ctx.painter.draw_text_role(
        title,
        rf(r.x + pad, med.bottom() + 10.0, tw, 22.0),
        TypeRole::RowTitle,
        sty.ink,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        sub,
        rf(r.x + pad, med.bottom() + 34.0, tw, 56.0),
        TypeRole::Caption,
        t.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    if let Some(cta_lbl) = cta {
        let cta_r = rf(r.x + pad, r.bottom() - pad - 26.0, tw, 26.0);
        let fill = if hov { tint } else { tint.with_alpha(0.18) };
        let ink = if hov { t.accent_ink } else { tint };
        ctx.painter.fill_rounded_rect(cta_r, 8.0, fill);
        ctx.painter
            .stroke_rounded_rect(cta_r, 8.0, tint.with_alpha(0.48), 1.0, false);
        draw_txt(
            ctx,
            cta_r,
            cta_lbl,
            TypeRole::ChipPrimary,
            ink,
            TextAlign::Center,
            true,
        );
    }

    let a11y = A11yNode::new(A11yRole::Button, title, 0).with_state(A11yState {
        focused: ctx.focus.focused() == Some(nid),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    ctx.frame.push_node(LayoutNode {
        id: nid,
        bounds: r,
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: HitAction::Invoke(nid.0),
        a11y,
        tooltip: Some(sub.to_string()),
    });
}

fn draw_inline_format_pills(ctx: &mut ControlCtx<'_, '_>, card: RectF, radii: SurfaceRadii) {
    let t = ctx.theme;
    let pad = 10.0;
    let gap = 5.0;
    let pill_h = 24.0;
    let row2_y = card.bottom() - pad - pill_h;
    let row1_y = row2_y - gap - pill_h;
    let inner_w = (card.w - pad * 2.0).max(90.0);
    let w3 = (inner_w - gap * 2.0) / 3.0;
    let w2 = (inner_w - gap) * 0.5;
    let pill_rad = (radii.control - 2.0).clamp(5.0, 8.0);

    for (i, label) in DROP_IMAGE_FORMAT_LABELS.iter().enumerate() {
        let pr = if i < 3 {
            rf(card.x + pad + i as f32 * (w3 + gap), row1_y, w3, pill_h)
        } else {
            rf(
                card.x + pad + (i - 3) as f32 * (w2 + gap),
                row2_y,
                w2,
                pill_h,
            )
        };
        let nid = NodeId(NODE_CROWN_DROP_FMT_BASE + i as u64);
        let st = ctx
            .focus
            .resolve_state(nid, ctx.hovered, ctx.pressed, false, false, false);
        let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let fill = if hov {
            t.accent_primary
        } else {
            t.accent_primary.with_alpha(0.16)
        };
        let ink = if hov { t.accent_ink } else { t.text_primary };
        ctx.painter.fill_rounded_rect(pr, pill_rad, fill);
        ctx.painter.stroke_rounded_rect(
            pr,
            pill_rad,
            t.accent_primary.with_alpha(if hov { 0.95 } else { 0.45 }),
            1.0,
            false,
        );
        draw_txt(
            ctx,
            pr,
            label,
            TypeRole::ChipPrimary,
            ink,
            TextAlign::Center,
            true,
        );
        let a11y = A11yNode::new(A11yRole::Button, format!("{label} formatına dönüştür"), 0)
            .with_state(A11yState {
                focused: ctx.focus.focused() == Some(nid),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            });
        ctx.frame.push_node(LayoutNode {
            id: nid,
            bounds: pr,
            clip: ctx.clip,
            // Strictly above the parent Card 3 (`ctx.z_index`) so clicks hit the exact pill.
            z_index: ctx.z_index + 2,
            interactive: true,
            focusable: true,
            focus_order: Some(10 + i as u32),
            action: HitAction::Invoke(nid.0),
            a11y,
            tooltip: Some(format!("{label} olarak dönüştür")),
        });
    }
}

fn drop_header_summary(paths: &[String], is_single_image: bool) -> (String, &'static str) {
    match paths.len() {
        0 => ("Bırakılan Öğe".into(), "DOSYA"),
        1 => {
            let name = file_name_from_path(&paths[0]).to_string();
            let badge = if is_single_image {
                "GÖRSEL"
            } else if !name.contains('.') {
                "KLASÖR"
            } else {
                "DOSYA"
            };
            (name, badge)
        }
        n => {
            let first = file_name_from_path(&paths[0]);
            (format!("{n} öğe · {first} +{}", n - 1), "ÇOKLU")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::UiAction;
    use crate::crown::{crown_node_action, render_crown, CrownTab};
    use crate::crown_shelf::{NODE_CROWN_SHELF_CLEAR, NODE_CROWN_SHELF_ROW_BASE};
    use crate::focus::FocusManager;
    use crate::snapshot::{DropShelfItemView, ShellViewModel};
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{render_offscreen_to_png, GpuContext};

    #[test]
    fn drop_zone_at_x_splits_bounds_into_three_exact_thirds() {
        let b = RectF::new(100.0, 8.0, 436.0, 62.0);
        assert_eq!(drop_zone_at_x(50.0, b), DropActionZone::Shelf);
        assert_eq!(drop_zone_at_x(100.0, b), DropActionZone::Shelf);
        assert_eq!(drop_zone_at_x(240.0, b), DropActionZone::Shelf);
        assert_eq!(drop_zone_at_x(250.0, b), DropActionZone::QrShare);
        assert_eq!(drop_zone_at_x(318.0, b), DropActionZone::QrShare);
        assert_eq!(drop_zone_at_x(389.0, b), DropActionZone::QrShare);
        assert_eq!(drop_zone_at_x(392.0, b), DropActionZone::Convert);
        assert_eq!(drop_zone_at_x(536.0, b), DropActionZone::Convert);
        assert_eq!(drop_zone_at_x(700.0, b), DropActionZone::Convert);
    }

    #[test]
    fn image_extension_detector_recognizes_common_raster_formats() {
        for ok in [
            r"C:\Photos\hero.PNG",
            r"C:\Photos\photo.jpg",
            r"C:\Photos\pic.jpeg",
            r"C:\Photos\ui.webp",
            r"C:\Photos\app.ico",
            r"C:\Photos\scan.bmp",
        ] {
            assert!(is_convertible_image_path(ok), "{ok} should be an image");
        }
        for no in [
            r"C:\Docs\report.pdf",
            r"C:\Docs\archive.zip",
            r"C:\Projects\v9.0\folder",
            r"C:\Projects\v9.0\folder\",
        ] {
            assert!(!is_convertible_image_path(no), "{no} is not an image");
        }
    }

    #[test]
    fn gpu_hit_testing_covers_all_3_drop_cards_all_5_format_pills_and_all_supershelf_actions(
    ) -> anyhow::Result<()> {
        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_crown_drop_hit_{}.png", std::process::id()));

        let vm = ShellViewModel {
            drop_shelf_items: vec![
                DropShelfItemView {
                    id: "shelf-0".into(),
                    file_name: "Aurora_Wallpaper.png".into(),
                    path: r"C:\Users\Demo\Pictures\Aurora_Wallpaper.png".into(),
                    size_label: "4.2 MB".into(),
                },
                DropShelfItemView {
                    id: "shelf-1".into(),
                    file_name: "Sunum_v9.pdf".into(),
                    path: r"C:\Users\Demo\Documents\Sunum_v9.pdf".into(),
                    size_label: "1.8 MB".into(),
                },
            ],
            ..Default::default()
        };

        // 1. State B: 3-Option Drop Chooser with an image -> hit-test all 3 cards + 5 format pills + dismiss
        let mut crown = CrownState::new();
        crown.open_drop_chooser(vec![r"C:\Users\Demo\Pictures\hero_banner.png".into()]);
        let _ = crown.step_springs(1.0, &vm, true);
        let mut chooser_frame = None;
        render_offscreen_to_png(&gpu, 652, 360, 96.0, &tmp, |p, w, h| {
            chooser_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let cf = chooser_frame.ok_or_else(|| anyhow::anyhow!("chooser frame"))?;

        for (nid, expected) in [
            (NODE_CROWN_DROP_DISMISS, UiAction::DropChooserDismiss),
            (
                NODE_CROWN_DROP_ZONE_SHELF,
                UiAction::DropChooserSelect {
                    zone: DropActionZone::Shelf,
                    format: None,
                },
            ),
            (
                NODE_CROWN_DROP_ZONE_QR,
                UiAction::DropChooserSelect {
                    zone: DropActionZone::QrShare,
                    format: None,
                },
            ),
            (
                NODE_CROWN_DROP_ZONE_CONVERT,
                UiAction::DropChooserSelect {
                    zone: DropActionZone::Convert,
                    format: None,
                },
            ),
        ] {
            let node = cf
                .node_by_id(nid)
                .ok_or_else(|| anyhow::anyhow!("missing drop node {nid:?}"))?;
            // Click near top of card (away from inline pills on Card 3)
            let hit = cf
                .hit_test(node.bounds.center_x(), node.bounds.y + 12.0)
                .ok_or_else(|| anyhow::anyhow!("failed hit_test for {nid:?}"))?;
            assert_eq!(hit.id, nid);
            assert_eq!(crown_node_action(hit.id, &vm), Some(expected));
        }

        // All 5 inline format pills outrank Card 3 via higher z_index
        for (i, fmt) in DROP_IMAGE_FORMATS.iter().enumerate() {
            let pid = NodeId(NODE_CROWN_DROP_FMT_BASE + i as u64);
            let node = cf
                .node_by_id(pid)
                .ok_or_else(|| anyhow::anyhow!("missing format pill {fmt}"))?;
            let hit = cf
                .hit_test(node.bounds.center_x(), node.bounds.center_y())
                .ok_or_else(|| anyhow::anyhow!("failed hit_test for pill {fmt}"))?;
            assert_eq!(hit.id, pid);
            assert_eq!(
                crown_node_action(hit.id, &vm),
                Some(UiAction::DropChooserSelect {
                    zone: DropActionZone::Convert,
                    format: Some((*fmt).to_string()),
                })
            );
        }

        // 2. State C: SuperShelf tab -> hit-test Temizle + all 6 row actions per stashed file
        crown.dismiss_drop_chooser();
        crown.set_active_tab(CrownTab::SuperShelf);
        crown.set_expanded(true);
        let _ = crown.step_springs(1.0, &vm, true);
        let mut shelf_frame = None;
        render_offscreen_to_png(&gpu, 652, 360, 96.0, &tmp, |p, w, h| {
            shelf_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                2,
                2,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let sf = shelf_frame.ok_or_else(|| anyhow::anyhow!("shelf frame"))?;
        let clr_node = sf
            .node_by_id(NODE_CROWN_SHELF_CLEAR)
            .ok_or_else(|| anyhow::anyhow!("missing Temizle node"))?;
        assert_eq!(
            sf.hit_test(clr_node.bounds.center_x(), clr_node.bounds.center_y())
                .map(|n| n.id),
            Some(NODE_CROWN_SHELF_CLEAR)
        );
        assert_eq!(
            crown_node_action(NODE_CROWN_SHELF_CLEAR, &vm),
            Some(UiAction::ShelfClearAll)
        );

        for idx in 0..2usize {
            let base = NODE_CROWN_SHELF_ROW_BASE + idx as u64 * 8;
            let expected = [
                (base, UiAction::ShelfItemOpen { index: idx }),
                (base + 1, UiAction::ShelfItemQr { index: idx }),
                (
                    base + 2,
                    UiAction::ShelfItemConvert {
                        index: idx,
                        format: None,
                    },
                ),
                (base + 3, UiAction::ShelfItemCopyPath { index: idx }),
                (base + 4, UiAction::ShelfItemReveal { index: idx }),
                (base + 5, UiAction::ShelfItemRemove { index: idx }),
            ];
            for (raw_id, act) in expected {
                let nid = NodeId(raw_id);
                let node = sf
                    .node_by_id(nid)
                    .ok_or_else(|| anyhow::anyhow!("missing shelf node {raw_id}"))?;
                let hit = sf
                    .hit_test(node.bounds.center_x(), node.bounds.center_y())
                    .ok_or_else(|| anyhow::anyhow!("failed hit_test for shelf node {raw_id}"))?;
                assert_eq!(hit.id, nid);
                assert_eq!(crown_node_action(hit.id, &vm), Some(act));
            }
        }
        // Out-of-range shelf row returns None
        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_SHELF_ROW_BASE + 5 * 8), &vm),
            None
        );

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn golden_render_crown_drop_3zones_150dpi() -> anyhow::Result<()> {
        use crate::crown_paint::draw_collapsed_silhouette_with_mode;
        use crate::snapshot::DropShelfItemView;
        use aurora_core::ClipboardVaultEntry;
        use aurora_design::IslandStyleSpec;
        use std::path::PathBuf;

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();

        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_dir = manifest
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .unwrap_or(&manifest)
            .join(".reports")
            .join("golden");
        std::fs::create_dir_all(&out_dir)?;
        let out_path = out_dir.join("crown-drop-3zones-150dpi.png");

        let mut vm = ShellViewModel {
            clock_hhmm: "14:28".into(),
            ..Default::default()
        };
        vm.drop_shelf_items = vec![
            DropShelfItemView {
                id: "shelf-0".into(),
                file_name: "Aurora_Hero_v9.png".into(),
                path: r"C:\Users\Demo\Pictures\Aurora_Hero_v9.png".into(),
                size_label: "3.8 MB".into(),
            },
            DropShelfItemView {
                id: "shelf-1".into(),
                file_name: "Mimari_Sunum.pdf".into(),
                path: r"C:\Users\Demo\Documents\Mimari_Sunum.pdf".into(),
                size_label: "2.4 MB".into(),
            },
            DropShelfItemView {
                id: "shelf-2".into(),
                file_name: "Tasarım_Paketi".into(),
                path: r"C:\Users\Demo\Desktop\Tasarım_Paketi".into(),
                size_label: "18.6 MB".into(),
            },
        ];
        vm.qr_share_active = true;
        vm.qr_share_file_name = "Aurora_Hero_v9.png".into();
        vm.qr_share_url = "http://192.168.1.42:8421/dl".into();
        vm.qr_share_size = 5;
        vm.qr_share_matrix = vec![
            true, true, true, false, true, true, false, true, true, false, true, true, true, false,
            true, false, true, false, true, true, true, false, true, true, true,
        ];
        vm.clipboard_entries.push(ClipboardVaultEntry {
            id: 1,
            kind: "text".into(),
            text_content: "cargo test -p aurora-ui -p aurora-win32".into(),
            preview_text: "cargo test -p aurora-ui -p aurora-win32".into(),
            image_path: None,
            thumb_base64: None,
            image_width: 0,
            image_height: 0,
            source_app: "Windows Terminal".into(),
            is_pinned: true,
            last_copied_utc: "2026-12-28T17:00:00Z".into(),
        });

        let mut chooser_crown = CrownState::new();
        chooser_crown.open_drop_chooser(vec![r"C:\Users\Demo\Pictures\Aurora_Hero_v9.png".into()]);
        chooser_crown.hovered_node = Some(NodeId(NODE_CROWN_DROP_FMT_BASE + 2)); // WebP pill hovered
        let _ = chooser_crown.step_springs(1.0, &vm, true);

        let mut shelf_crown = CrownState::new();
        shelf_crown.set_expanded(true);
        shelf_crown.set_active_tab(CrownTab::SuperShelf);
        let _ = shelf_crown.step_springs(1.0, &vm, true);

        let spec = IslandStyleSpec::by_id("liquid-pill");
        // 150% DPI (144 DPI): logical 740 x 860 DIP -> 1110 x 1290 px
        render_offscreen_to_png(&gpu, 1110, 1290, 144.0, &out_path, |p, w, h| {
            p.fill_linear_gradient_rounded(
                rf(0.0, 0.0, w, h),
                0.0,
                Color::from_hex("#081022"),
                Color::from_hex("#122240"),
                true,
            );
            p.fill_radial_glow(
                w * 0.20,
                h * 0.16,
                w * 0.42,
                h * 0.28,
                Color::from_hex("#0EA5E9").with_alpha(0.28),
            );
            p.fill_radial_glow(
                w * 0.80,
                h * 0.56,
                w * 0.44,
                h * 0.34,
                Color::from_hex("#6366F1").with_alpha(0.22),
            );

            // Top section: State A — Live 3-slot drag-over Island with middle slot glowing
            p.draw_text_role(
                "1. CANLI SÜRÜKLEME (COM IDropTarget) — 3 Bölge · Orta Slot (QR) Vurgulu",
                rf(36.0, 14.0, w - 72.0, 16.0),
                TypeRole::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                1.5,
                &mut cache,
            );
            let hover_r = rf((w - 436.0) * 0.5, 38.0, 436.0, 62.0);
            let mut b = aurora_render::LayoutFrame::builder(1, 1, rf(0.0, 0.0, w, h), 1.5);
            draw_collapsed_silhouette_with_mode(
                p,
                hover_r,
                spec,
                crate::crown::IslandViewMode::DropAirDrop,
                &vm.preferences,
                &theme,
                &mut b,
            );
            draw_drop_3zone_hover_bar(
                p,
                hover_r,
                Some(DropActionZone::QrShare),
                &theme,
                1.5,
                &mut cache,
            );

            // Middle section: State B — Expanded 3-Option Drop Chooser with 5 image format pills
            p.draw_text_role(
                "2. BIRAKMA SONRASI SEÇİCİ — 3 Kart + Görsel Format Hapları (PNG · JPG · WebP · ICO · ZIP)",
                rf(36.0, 122.0, w - 72.0, 16.0),
                TypeRole::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                1.5,
                &mut cache,
            );
            let _ = render_crown(
                p,
                rf(0.0, 142.0, w, 340.0),
                1.5,
                2,
                2,
                &vm,
                &mut chooser_crown,
                &theme,
                &focus,
                &mut cache,
            );

            // Bottom section: State C — SuperShelf with stashed files & 5 quick action buttons
            p.draw_text_role(
                "3. SÜPER RAF SEKMESİ — Kaydedilen Dosyalar & 5 Hızlı Aksiyon (QR · Çevir/ZIP · Yol · Aç · Sil)",
                rf(36.0, 496.0, w - 72.0, 16.0),
                TypeRole::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                1.5,
                &mut cache,
            );
            let _ = render_crown(
                p,
                rf(0.0, 516.0, w, 340.0),
                1.5,
                3,
                3,
                &vm,
                &mut shelf_crown,
                &theme,
                &focus,
                &mut cache,
            );
        })?;
        assert!(std::fs::metadata(&out_path)?.len() > 20_000);
        Ok(())
    }
}
