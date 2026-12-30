//! Calm, plain-Turkish **Dock ve Kabuk** Studio page:
//! - Top Active Status Ribbon (`Aktif Stil · Düzen · Konum · Ölçek` + green `✓ Canlı Uygulandı`)
//! - 3 spacious sub-tabs:
//!   1. `Tasarım Stili (21)` (Live Preview Stage + 3-way Dock Bölme Düzeni + 21 bespoke cards)
//!   2. `Yerleşim ve Davranış` (`shell_behavior_tab.rs`)
//!   3. `Fare ve Hareketler` (`shell_behavior_tab.rs`)

use aurora_design::{DockSilhouetteKind, DockStyleSpec, InteractionState, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::model::DockSubTab;
use crate::pages::config_flow_bar::render_config_flow_bar;
use crate::pages::dock_arch_previews::draw_mini_dock_architecture_card;
pub use crate::pages::island_page::render_dynamic_island_page;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::shell_behavior_tab::{render_dock_layout_tab, render_dock_mouse_tab};
use crate::pages::turkish_copy::{
    dock_arch_desc_tr, dock_arch_name_tr, dock_bar_layout_name_tr, dock_edge_name_tr,
};
use crate::studio_palette::{
    draw_atelier_selected_card, draw_elevated_card, draw_frosted_checkmark_badge, draw_pill_chip,
    StudioRadii,
};

const ARCH_FILTERS: [(&str, u8); 5] = [
    ("Öne Çıkanlar", 0),
    ("Yüzen Cam", 2),
    ("Tam Şerit", 3),
    ("Özel Tasarım", 4),
    ("Tümü (21)", 1),
];

const BAR_LAYOUT_DESC: &str = "Tek gövde içinde bölümlerle (Widget | Uygulamalar | Saat), 3 ayrı yüzen adayla veya tam genişlikte kullanın.";

const BAR_LAYOUT_OPTIONS: [(&str, StudioHitTarget, &str); 3] = [
    (
        "3 Ayrı Ada (Widget | Uyg | Saat)",
        StudioHitTarget::SetDockBarLayout(0),
        "Split3Zone",
    ),
    (
        "Tek Gövde Bölmeli",
        StudioHitTarget::SetDockBarLayout(1),
        "Unified",
    ),
    (
        "Tam Genişlik",
        StudioHitTarget::SetDockBarLayout(2),
        "FullWidth",
    ),
];

/// Renders the **Dock ve Kabuk** page and returns total content height in DIPs.
pub fn render_dock_and_shell_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Dock ve Kabuk",
        "Görev çubuğunun görünümünü, bölme düzenini, ekran konumunu ve fare hareketlerini ayarlayın.",
        true,
    );

    y = render_config_flow_bar(ctx, y);

    let active_arch = DockStyleSpec::canonical_id(&ctx.state.prefs.shell_architecture);
    let (_, eff_ico) = aurora_core::dock_resolved_dimensions_dip(
        active_arch,
        ctx.state.prefs.effective_dock_density(),
        ctx.state.prefs.dock_scale_percent,
        ctx.state.prefs.dock_icon_size_percent,
    );
    let ico_label = if ctx.state.prefs.dock_icon_size_percent <= 0 {
        format!("Oto ({:.0} px)", eff_ico)
    } else {
        format!(
            "{:.0} px (%{})",
            eff_ico,
            ctx.state.prefs.dock_icon_size_percent.clamp(44, 92)
        )
    };
    let summary = format!(
        "Aktif Stil: {}  ·  Düzen: {}  ·  Konum: {}  ·  Simge: {}  ·  Ölçek: %{}",
        dock_arch_name_tr(active_arch),
        dock_bar_layout_name_tr(&ctx.state.dock_bar_layout),
        dock_edge_name_tr(ctx.state.prefs.effective_dock_edge()),
        ico_label,
        ctx.state.prefs.dock_scale_percent.clamp(75, 135),
    );
    y = ctx.draw_status_ribbon(y, &summary);

    let tabs: Vec<(&str, StudioHitTarget, bool)> = DockSubTab::ALL
        .iter()
        .map(|&t| {
            (
                t.label_tr(),
                StudioHitTarget::SetDockSubTab(t),
                ctx.state.dock_sub_tab == t,
            )
        })
        .collect();
    y = ctx.draw_sub_tabs(y, &tabs);

    let end_y = match ctx.state.dock_sub_tab {
        DockSubTab::DesignStyle => render_dock_style_tab(ctx, y),
        DockSubTab::LayoutAndBehavior => render_dock_layout_tab(ctx, y),
        DockSubTab::MouseAndGestures => render_dock_mouse_tab(ctx, y),
    };
    end_y + 18.0
}

fn render_dock_style_tab(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let mut y = render_live_preview_stage(ctx, y, 148.0);
    y = render_dock_bar_layout_bar(ctx, y);

    let pal = ctx.palette();
    let x = ctx.content_x();
    let w = ctx.content_w();
    let all = DockStyleSpec::all();

    let mut fx = x;
    let mut fy = y;
    let max_x = x + w;
    for &(label, fid) in &ARCH_FILTERS {
        let fw = (label.chars().count() as f32 * 7.2 + 28.0).clamp(86.0, 148.0);
        if fx + fw > max_x && fx > x {
            fx = x;
            fy += 35.0;
        }
        let fr = RectF::new(fx, fy, fw, 28.0);
        let active = ctx.state.arch_filter == fid;
        let target = StudioHitTarget::SetArchFilter(fid);
        let st = ctx.interaction(target, active);
        draw_pill_chip(
            ctx.painter,
            fr,
            label,
            active,
            st,
            &pal,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, fr, A11yRole::TabItem, label, None, active);
        fx += fw + 8.0;
    }

    let indices = filtered_arch_indices(all, ctx.state.arch_filter);
    let cols = ctx.layout.gallery_columns.max(1);
    let gap = 12.0_f32;
    let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 112.0_f32;
    y = fy + 40.0;

    for (pos, &arch_idx) in indices.iter().enumerate() {
        let Some(spec) = all.get(arch_idx) else {
            continue;
        };
        let col = pos % cols;
        let row = pos / cols;
        let card = RectF::new(
            x + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        draw_dock_arch_card(ctx, card, arch_idx as u16, spec);
    }

    let rows = indices.len().div_ceil(cols);
    y + rows as f32 * (card_h + gap)
}

/// Renders the prominent **"Dock Bölme Düzeni"** segmented bar right above the 21 architectures:
/// `3 Ayrı Ada (Widget | Uyg | Saat)` | `Tek Gövde Bölmeli` | `Tam Genişlik`.
fn render_dock_bar_layout_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let pal = ctx.palette();
    let x = ctx.content_x();
    let w = ctx.content_w();
    let pad_x = 16.0_f32;
    let inner_w = (w - pad_x * 2.0).max(160.0);
    let hdr_h = PageCtx::card_header_height(inner_w, BAR_LAYOUT_DESC);
    let card_h = 12.0 + hdr_h + 32.0 + 14.0;
    let card = RectF::new(x, y, w, card_h);

    if ctx.state.highlighted_setting_id.as_deref() == Some("dock-bar-layout") {
        let hl = card.outset(3.0, 2.0);
        ctx.painter
            .fill_rounded_rect(hl, StudioRadii::CARD_OUTER + 2.0, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hl, StudioRadii::CARD_OUTER + 2.0, pal.primary, 1.2, false);
    }

    draw_elevated_card(ctx.painter, card, StudioRadii::CARD_OUTER, &pal, false);
    let bar_y = ctx.draw_card_header(
        x + pad_x,
        y + 12.0,
        inner_w,
        "Dock Bölme Düzeni",
        BAR_LAYOUT_DESC,
    );

    let bar = RectF::new(x + pad_x, bar_y, inner_w, 32.0);
    let bar_rad = bar.h * 0.5;
    ctx.painter
        .fill_rounded_rect(bar, bar_rad, pal.surface_track);
    ctx.painter.stroke_rounded_rect(
        bar,
        bar_rad,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 0.9 },
        false,
    );

    let inner = bar.inset(3.0, 3.0);
    let cap_rad = inner.h * 0.5;
    let gap = 4.0_f32;
    // Give the first option extra width so "3 Ayrı Ada (Widget | Uyg | Saat)" never clips.
    let weights = [1.45_f32, 0.90_f32, 0.75_f32];
    let weight_sum: f32 = weights.iter().sum();
    let usable_w = inner.w - gap * 2.0;
    let mut sx = inner.x;

    for (idx, &(label, target, mode_id)) in BAR_LAYOUT_OPTIONS.iter().enumerate() {
        let seg_w = usable_w * (weights[idx] / weight_sum);
        let sr = RectF::new(sx, inner.y, seg_w, inner.h);
        let selected = ctx.state.dock_bar_layout == mode_id;
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(sr, cap_rad, pal.chip_selected_fill);
            ctx.painter.stroke_rounded_rect(
                sr,
                cap_rad,
                pal.chip_selected_border,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
                false,
            );
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, cap_rad, pal.surface_card_inset.with_alpha(0.75));
        } else if st == InteractionState::Pressed {
            ctx.painter.fill_rounded_rect(sr, cap_rad, pal.surface_card);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, cap_rad, ctx.theme);
        }
        let ink = if selected {
            pal.chip_selected_ink
        } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        ctx.painter.draw_text_role(
            label,
            sr.inset(6.0, 0.0),
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, sr, A11yRole::TabItem, label, None, selected);
        sx += seg_w + gap;
    }

    card.bottom() + 14.0
}

fn filtered_arch_indices(all: &[DockStyleSpec], filter: u8) -> Vec<usize> {
    match filter {
        0 => [
            "tahoe-glass",
            "tri-island",
            "leica-dial",
            "keycap-deck",
            "neon-monorail",
            "origami-prism",
        ]
        .iter()
        .filter_map(|id| all.iter().position(|s| s.id == *id))
        .collect(),
        2 => all
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                matches!(
                    s.silhouette,
                    DockSilhouetteKind::FloatingCapsule
                        | DockSilhouetteKind::FloatingIslands
                        | DockSilhouetteKind::MinimalGhost
                )
            })
            .map(|(i, _)| i)
            .collect(),
        3 => all
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                matches!(
                    s.silhouette,
                    DockSilhouetteKind::FlushBar
                        | DockSilhouetteKind::FlushPeninsula
                        | DockSilhouetteKind::RailStrip
                )
            })
            .map(|(i, _)| i)
            .collect(),
        4 => all
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                matches!(
                    s.silhouette,
                    DockSilhouetteKind::ChamferedPrism | DockSilhouetteKind::PedestalShelf
                ) || matches!(
                    s.id,
                    "braun-atelier"
                        | "leica-dial"
                        | "keycap-deck"
                        | "vinyl-deck"
                        | "bento-bricks"
                        | "neon-monorail"
                        | "magnetic-beads"
                )
            })
            .map(|(i, _)| i)
            .collect(),
        _ => (0..all.len()).collect(),
    }
}

fn draw_dock_arch_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    arch_idx: u16,
    spec: &DockStyleSpec,
) {
    let pal = ctx.palette();
    let selected = DockStyleSpec::canonical_id(&ctx.state.prefs.shell_architecture) == spec.id;
    let target = StudioHitTarget::SelectDockArch(arch_idx);
    let st = ctx.interaction(target, selected);
    let hovered = st == InteractionState::Hover;

    if selected {
        draw_atelier_selected_card(ctx.painter, card, StudioRadii::NESTED_CARD, &pal, false);
    } else {
        draw_elevated_card(ctx.painter, card, StudioRadii::NESTED_CARD, &pal, false);
        if hovered {
            ctx.painter.stroke_rounded_rect(
                card,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.1,
                false,
            );
        }
    }

    let sketch = RectF::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 42.0);
    let sketch_fill = if selected {
        pal.surface_card_inset
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.72 })
    } else {
        pal.surface_card_inset
    };
    let sketch_border = if selected && !pal.is_high_contrast {
        pal.outline_variant
    } else {
        pal.outline_variant
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.80 })
    };
    ctx.painter
        .fill_rounded_rect(sketch, StudioRadii::CONTROL, sketch_fill);
    ctx.painter.stroke_rounded_rect(
        sketch,
        StudioRadii::CONTROL,
        sketch_border,
        if pal.is_high_contrast { 1.25 } else { 0.8 },
        false,
    );
    draw_mini_dock_architecture_card(ctx, sketch, spec);

    if selected {
        draw_frosted_checkmark_badge(
            ctx.painter,
            sketch.right() - 12.0,
            sketch.y + 12.0,
            8.5,
            &pal,
        );
    }

    let name = dock_arch_name_tr(spec.id);
    let desc = dock_arch_desc_tr(spec.id);
    ctx.painter.draw_text_role(
        name,
        RectF::new(card.x + 11.0, sketch.bottom() + 6.0, card.w - 22.0, 18.0),
        TypeRole::RowTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        desc,
        RectF::new(card.x + 11.0, sketch.bottom() + 25.0, card.w - 22.0, 32.0),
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
