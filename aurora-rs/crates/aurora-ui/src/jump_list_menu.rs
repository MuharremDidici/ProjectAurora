//! Pure Native Dock App Context Menu combining Windows Jump Lists (`Tasks`/`Pinned`/`Recent`/`Frequent`),
//! an inline 6-variant `IconLook` picker, and Pin/New Window/Close All actions.
//!
//! Uses a single shared geometry model (`measure_app_context_height` / `compute_app_context_layout`)
//! across both flyout window sizing and Direct2D rendering so `Simge Görünümü` and the bottom
//! action footer (`Kaldır / + Yeni / × Kapat`) can NEVER overlap regardless of Jump List length.

use aurora_core::{AppJumpListSnapshot, Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{
    IconLook, InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::controls::accessible_hit_rect;
use crate::focus::FocusManager;
use crate::icon_draw::{draw_atlas_icon_with_fallback, draw_icon_monogram_fallback};
use crate::snapshot::DockAppView;
use crate::surface_material::resolve_surface_material;

/// Canonical logical DIP width for the Dock App Context + Jump List popup.
pub const APP_CONTEXT_MENU_WIDTH_DIP: f32 = 316.0;

const HEADER_H: f32 = 40.0;
const CAT_TITLE_H: f32 = 17.0;
const ITEM_H: f32 = 28.0;
const ITEM_STEP: f32 = 29.0;
const CAT_FOOTER_H: f32 = 10.0;
const SIMGE_KICKER_H: f32 = 19.0;
const SIMGE_ROWS_H: f32 = 56.0;
const SIMGE_ROW_STRIDE: f32 = 28.0;
const SIMGE_CHIP_H: f32 = 24.0;
const SIMGE_FOOTER_GAP: f32 = 12.0;
const FOOTER_H: f32 = 38.0;
const BOTTOM_PAD: f32 = 10.0;
const MAX_JUMP_CATS: usize = 3;
const MAX_ITEMS_PER_CAT: usize = 4;
const MAX_TOTAL_JUMP_ITEMS: usize = 8;

/// Exact bottom stacked reservation strictly below the last Jump List row:
/// `simge_kicker (19) + 2_rows (56) + gap (12) + footer (38) + bottom_pad (10) = 135 DIP`.
pub const APP_CONTEXT_BOTTOM_RESERVE_DIP: f32 =
    SIMGE_KICKER_H + SIMGE_ROWS_H + SIMGE_FOOTER_GAP + FOOTER_H + BOTTOM_PAD;

/// Shared vertical layout metrics for `AppContextMenu`, guaranteeing zero overlap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppContextVerticalMetrics {
    pub jump_list_end_y: f32,
    pub simge_kicker_y: f32,
    pub simge_chips_y: f32,
    pub simge_row2_bottom: f32,
    pub footer_divider_y: f32,
    pub footer_top: f32,
    pub footer_btn_h: f32,
    pub visible_items: usize,
}

fn collect_visible_jump_counts(
    jump_list: Option<&AppJumpListSnapshot>,
    max_jump_h: Option<f32>,
) -> (Vec<(usize, Vec<usize>)>, f32) {
    let Some(jl) = jump_list else {
        return (Vec::new(), 0.0);
    };
    let mut plan = Vec::new();
    let mut used_h = 0.0_f32;
    let mut total_items = 0usize;

    for (cat_idx, cat) in jl.categories.iter().enumerate().take(MAX_JUMP_CATS) {
        if total_items >= MAX_TOTAL_JUMP_ITEMS {
            break;
        }
        let non_sep: Vec<usize> = cat
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.is_separator)
            .map(|(i, _)| i)
            .take(MAX_ITEMS_PER_CAT)
            .collect();
        if non_sep.is_empty() {
            continue;
        }
        let min_cat_h = CAT_TITLE_H + ITEM_STEP + CAT_FOOTER_H;
        if let Some(limit) = max_jump_h {
            if used_h + min_cat_h > limit + 0.01 {
                break;
            }
        }
        let mut chosen = Vec::new();
        let mut cat_h = CAT_TITLE_H;
        for item_idx in non_sep {
            if total_items >= MAX_TOTAL_JUMP_ITEMS {
                break;
            }
            if let Some(limit) = max_jump_h {
                if used_h + cat_h + ITEM_STEP + CAT_FOOTER_H > limit + 0.01 {
                    break;
                }
            }
            chosen.push(item_idx);
            cat_h += ITEM_STEP;
            total_items += 1;
        }
        if !chosen.is_empty() {
            used_h += cat_h + CAT_FOOTER_H;
            plan.push((cat_idx, chosen));
        }
    }
    (plan, used_h)
}

/// Canonical shared height calculator used by BOTH `FlyoutSurface` (`preferred_size_for_kind` /
/// `popup_size`) AND [`render_app_context_jumplist_menu_with_prefs`].
pub fn measure_app_context_height(jump_list: Option<&AppJumpListSnapshot>) -> f32 {
    let (_, jump_h) = collect_visible_jump_counts(jump_list, None);
    HEADER_H + jump_h + APP_CONTEXT_BOTTOM_RESERVE_DIP
}

/// Computes exact non-overlapping vertical sections for `rect` and `jump_list`.
pub fn compute_app_context_metrics(
    rect: RectF,
    jump_list: Option<&AppJumpListSnapshot>,
) -> AppContextVerticalMetrics {
    let max_jump_h = (rect.h - HEADER_H - APP_CONTEXT_BOTTOM_RESERVE_DIP).max(0.0);
    let (plan, jump_h) = collect_visible_jump_counts(jump_list, Some(max_jump_h));
    let visible_items: usize = plan.iter().map(|(_, items)| items.len()).sum();
    let jump_list_end_y = rect.y + HEADER_H + jump_h;
    let simge_kicker_y = jump_list_end_y;
    let simge_chips_y = simge_kicker_y + SIMGE_KICKER_H;
    let simge_row2_bottom = simge_chips_y + SIMGE_ROW_STRIDE + SIMGE_CHIP_H;
    let min_footer_top = simge_kicker_y + SIMGE_KICKER_H + SIMGE_ROWS_H + SIMGE_FOOTER_GAP;
    let footer_top = (rect.bottom() - (FOOTER_H + BOTTOM_PAD)).max(min_footer_top);
    let footer_divider_y = (simge_row2_bottom + footer_top) * 0.5;
    AppContextVerticalMetrics {
        jump_list_end_y,
        simge_kicker_y,
        simge_chips_y,
        simge_row2_bottom,
        footer_divider_y,
        footer_top,
        footer_btn_h: 32.0,
        visible_items,
    }
}

/// Renders the Dock App Context Menu with Windows Jump Lists + inline 6-variant `IconLook` picker.
// Public entrypoint accepts app state, jump list, pointer state, theme, atlas, and layout builder.
#[allow(clippy::too_many_arguments)]
pub fn render_app_context_jumplist_menu(
    painter: &Painter<'_>,
    rect: RectF,
    app: &DockAppView,
    global_look: IconLook,
    jump_list: Option<&AppJumpListSnapshot>,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    render_app_context_jumplist_menu_with_prefs(
        painter,
        rect,
        app,
        global_look,
        &ShellRuntimePreferences::default(),
        jump_list,
        (hovered, pressed),
        (theme, focus),
        (atlas, device_generation),
        dpi_scale,
        text_cache,
        builder,
    );
}

// Internal entrypoint additionally receives runtime preferences for material resolution.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_app_context_jumplist_menu_with_prefs(
    painter: &Painter<'_>,
    rect: RectF,
    app: &DockAppView,
    global_look: IconLook,
    prefs: &ShellRuntimePreferences,
    jump_list: Option<&AppJumpListSnapshot>,
    (hovered, pressed): (Option<NodeId>, Option<NodeId>),
    (theme, focus): (&ThemeSnapshot, &FocusManager),
    (atlas, device_generation): (&mut IconAtlas, u64),
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_context_menu();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);

    let icon_r = RectF::new(rect.x + 12.0, rect.y + 9.0, 20.0, 20.0);
    let look = app.effective_icon_look(global_look);
    if !draw_atlas_icon_with_fallback(
        painter,
        atlas,
        device_generation,
        &[
            app.icon_key.as_str(),
            app.group.group_key.as_str(),
            app.group.executable_path.as_str(),
        ],
        look,
        theme,
        icon_r,
    ) {
        draw_icon_monogram_fallback(
            painter,
            icon_r,
            6.0,
            &app.group.display_name,
            "A",
            TypeRole::ChipPrimary,
            theme.accent_primary,
            theme,
            dpi_scale,
            text_cache,
        );
    }

    painter.draw_text_role(
        &app.group.display_name,
        RectF::new(rect.x + 38.0, rect.y + 9.0, rect.w - 120.0, 20.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    let win_count_lbl = format!("{} pencere", app.group.windows.len());
    painter.draw_text_role(
        &win_count_lbl,
        RectF::new(rect.right() - 88.0, rect.y + 12.0, 74.0, 16.0),
        TypeRole::ControlNumeric,
        theme.text_muted,
        TextAlign::Right,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let mut y = rect.y + 34.0;
    painter.draw_hairline_divider(rect.x + 10.0, y, rect.right() - 10.0, y, theme, dpi_scale);
    y += 6.0;

    let max_jump_h = (rect.h - HEADER_H - APP_CONTEXT_BOTTOM_RESERVE_DIP).max(0.0);
    let (plan, _) = collect_visible_jump_counts(jump_list, Some(max_jump_h));
    let metrics = compute_app_context_metrics(rect, jump_list);

    let mut item_seq = 0u64;
    if let Some(jl) = jump_list {
        for (cat_idx, item_indices) in &plan {
            let Some(cat) = jl.categories.get(*cat_idx) else {
                continue;
            };
            painter.draw_text_role(
                &cat.title,
                RectF::new(rect.x + 14.0, y, rect.w - 28.0, 15.0),
                TypeRole::SectionKicker,
                theme.text_muted,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            y += CAT_TITLE_H;
            for &idx in item_indices {
                let Some(item) = cat.items.get(idx) else {
                    continue;
                };
                let row_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, ITEM_H);
                let nid = NodeId(6_500 + item_seq);
                let st = focus.resolve_state(nid, hovered, pressed, false, false, false);
                if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                    let hf = if st == InteractionState::Pressed {
                        theme.accent_primary.with_alpha(0.18)
                    } else {
                        theme.control_hover
                    };
                    painter.fill_rounded_rect(row_r, 7.5, hf);
                }
                if st.shows_focus_ring() {
                    painter.draw_focus_ring(row_r, 7.5, theme);
                }
                let ico = if cat.kind.eq_ignore_ascii_case("tasks") {
                    IconKind::Bolt
                } else if cat.kind.eq_ignore_ascii_case("pinned") {
                    IconKind::Pin
                } else {
                    IconKind::Folder
                };
                painter.draw_icon(
                    ico,
                    row_r.x + 14.0,
                    row_r.center_y(),
                    12.5,
                    theme.accent_primary.lerp(theme.text_secondary, 0.25),
                );
                painter.draw_text_role(
                    &item.title,
                    RectF::new(row_r.x + 28.0, row_r.y, row_r.w - 36.0, row_r.h),
                    TypeRole::Control,
                    theme.text_primary.with_alpha(0.94),
                    TextAlign::Left,
                    true,
                    false,
                    dpi_scale,
                    text_cache,
                );
                builder.push_node(LayoutNode {
                    id: nid,
                    bounds: row_r,
                    clip: Some(rect),
                    z_index: 7,
                    interactive: true,
                    focusable: true,
                    focus_order: Some(20 + item_seq as u32),
                    action: HitAction::Invoke(nid.0),
                    a11y: A11yNode::new(A11yRole::MenuItem, item.title.clone(), 0),
                    tooltip: None,
                });
                item_seq += 1;
                y += ITEM_STEP;
            }
            y += 4.0;
            painter.draw_hairline_divider(
                rect.x + 12.0,
                y,
                rect.right() - 12.0,
                y,
                theme,
                dpi_scale,
            );
            y += 6.0;
        }
    }

    // Inline Per-App IconLook Picker (6 calm frosted pills) strictly above the footer divider
    painter.draw_text_role(
        "Simge Görünümü",
        RectF::new(rect.x + 14.0, metrics.simge_kicker_y, rect.w - 28.0, 15.0),
        TypeRole::SectionKicker,
        theme.text_muted,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let active_look = app.effective_icon_look(global_look);
    let is_light = theme.color_mode == ColorMode::Light;
    let cols = 3usize;
    let chip_w = (rect.w - 28.0 - 10.0) / cols as f32;
    for (idx, look) in IconLook::ALL.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cr = RectF::new(
            rect.x + 14.0 + col as f32 * (chip_w + 5.0),
            metrics.simge_chips_y + row as f32 * SIMGE_ROW_STRIDE,
            chip_w,
            SIMGE_CHIP_H,
        );
        let nid = NodeId(6_600 + idx as u64);
        let selected = *look == active_look;
        let st = focus.resolve_state(nid, hovered, pressed, selected, false, false);
        let chip_rad = 8.0;

        if selected {
            let fill = if theme.is_high_contrast {
                theme.accent_primary
            } else {
                theme
                    .accent_primary
                    .with_alpha(if is_light { 0.14 } else { 0.18 })
            };
            painter.fill_rounded_rect(cr, chip_rad, fill);
            if !theme.is_high_contrast {
                painter.fill_rect(
                    RectF::new(cr.x + 8.0, cr.y + 0.6, cr.w - 16.0, 0.8),
                    Color::WHITE.with_alpha(if is_light { 0.45 } else { 0.13 }),
                );
                painter.stroke_rounded_rect(
                    cr,
                    chip_rad,
                    theme.accent_primary.with_alpha(0.42),
                    0.95,
                    false,
                );
            }
        } else {
            let bg = match st {
                InteractionState::Pressed => theme.control_pressed,
                InteractionState::Hover => theme.control_hover,
                _ => theme.surface_recessed.with_alpha(0.44),
            };
            painter.fill_rounded_rect(cr, chip_rad, bg);
            painter.stroke_rounded_rect(
                cr,
                chip_rad,
                theme.border_subtle.with_alpha(0.30),
                0.8,
                false,
            );
        }
        if st.shows_focus_ring() {
            painter.draw_focus_ring(cr, chip_rad, theme);
        }
        let ink = if selected {
            if theme.is_high_contrast {
                theme.accent_ink
            } else {
                theme.text_primary
            }
        } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        painter.draw_text_role(
            look.display_name(),
            cr.inset(3.0, 0.0),
            TypeRole::ChipSecondary,
            ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: accessible_hit_rect(cr),
            clip: Some(rect),
            z_index: 8,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, look.display_name(), 0).with_state(
                A11yState {
                    checked: selected,
                    selected,
                    focused: focus.focused() == Some(nid),
                    pressed: st == InteractionState::Pressed,
                    ..Default::default()
                },
            ),
            tooltip: None,
        });
    }

    painter.draw_hairline_divider(
        rect.x + 12.0,
        metrics.footer_divider_y,
        rect.right() - 12.0,
        metrics.footer_divider_y,
        theme,
        dpi_scale,
    );
    let pin_label = if app.group.is_pinned {
        "Kaldır"
    } else {
        "Sabitle"
    };
    let bw = (rect.w - 36.0) / 3.0;
    let coral = Color::from_hex("#FB7185");
    for (i, (nid, ico, lbl, is_quit)) in [
        (NodeId(6_701), IconKind::Pin, pin_label, false),
        (NodeId(6_702), IconKind::Plus, "Yeni", false),
        (NodeId(6_703), IconKind::Close, "Kapat", true),
    ]
    .iter()
    .enumerate()
    {
        let br = RectF::new(
            rect.x + 12.0 + i as f32 * (bw + 6.0),
            metrics.footer_top,
            bw,
            metrics.footer_btn_h,
        );
        let st = focus.resolve_state(*nid, hovered, pressed, false, false, false);
        let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let (fill, bd, ink) = if *is_quit && hot {
            (
                coral.with_alpha(if st == InteractionState::Pressed {
                    0.24
                } else {
                    0.16
                }),
                coral.with_alpha(0.42),
                coral,
            )
        } else {
            let f = if st == InteractionState::Pressed {
                theme.control_pressed
            } else if hot {
                theme.control_hover
            } else {
                theme.surface_recessed.with_alpha(0.48)
            };
            (
                f,
                theme
                    .border_subtle
                    .with_alpha(if hot { 0.48 } else { 0.30 }),
                if hot {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
            )
        };
        painter.fill_rounded_rect(br, 8.5, fill);
        painter.stroke_rounded_rect(br, 8.5, bd, 0.85, false);
        if st.shows_focus_ring() {
            painter.draw_focus_ring(br, 8.5, theme);
        }
        painter.draw_icon(*ico, br.x + 18.0, br.center_y(), 12.5, ink);
        painter.draw_text_role(
            lbl,
            RectF::new(br.x + 28.0, br.y, (br.w - 34.0).max(16.0), br.h),
            TypeRole::Control,
            ink,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: *nid,
            bounds: accessible_hit_rect(br),
            clip: Some(rect),
            z_index: 8,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(nid.0),
            a11y: A11yNode::new(A11yRole::Button, *lbl, 0),
            tooltip: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{JumpListCategory, JumpListItem};

    fn make_jump_list(total_items: usize) -> Option<AppJumpListSnapshot> {
        if total_items == 0 {
            return None;
        }
        let mut categories = Vec::new();
        let mut remaining = total_items;
        let defs = [
            ("Görevler", "tasks"),
            ("Sabitlenenler", "pinned"),
            ("Son Kullanılanlar", "recent"),
            ("Sık Kullanılanlar", "frequent"),
        ];
        for (cat_idx, &(title, kind)) in defs.iter().enumerate() {
            if remaining == 0 {
                break;
            }
            let per_cat = if cat_idx == defs.len() - 1 {
                remaining
            } else {
                (remaining.div_ceil(defs.len() - cat_idx)).min(remaining)
            };
            let items = (0..per_cat)
                .map(|i| JumpListItem {
                    id: format!("jl-{cat_idx}-{i}"),
                    title: format!("Öğe {cat_idx}-{i}"),
                    ..Default::default()
                })
                .collect();
            categories.push(JumpListCategory {
                title: title.into(),
                kind: kind.into(),
                items,
            });
            remaining -= per_cat;
        }
        Some(AppJumpListSnapshot {
            app_id: "vscode".into(),
            categories,
        })
    }

    #[test]
    fn jump_list_simge_rows_never_overlap_footer_across_0_3_12_and_30_items() {
        for count in [0usize, 3, 12, 30] {
            let jl = make_jump_list(count);
            let h = measure_app_context_height(jl.as_ref());
            let rect = RectF::new(0.0, 0.0, APP_CONTEXT_MENU_WIDTH_DIP, h);
            let m = compute_app_context_metrics(rect, jl.as_ref());
            assert!(
                m.simge_row2_bottom + 8.0 <= m.footer_top,
                "count={count}: simge_row2_bottom={} + 8.0 > footer_top={}",
                m.simge_row2_bottom,
                m.footer_top
            );
            assert!(
                m.footer_top + m.footer_btn_h <= rect.bottom() - 4.0,
                "count={count}: footer overflows menu bottom ({} > {})",
                m.footer_top + m.footer_btn_h,
                rect.bottom()
            );

            // Even if monitor clamping forces a tighter menu height (e.g. 320 DIP), zero overlap!
            let tight = RectF::new(0.0, 0.0, APP_CONTEXT_MENU_WIDTH_DIP, 320.0);
            let mt = compute_app_context_metrics(tight, jl.as_ref());
            assert!(
                mt.simge_row2_bottom + 8.0 <= mt.footer_top,
                "tight count={count}: simge_row2_bottom={} + 8.0 > footer_top={}",
                mt.simge_row2_bottom,
                mt.footer_top
            );
            assert!(mt.footer_top + mt.footer_btn_h <= tight.bottom() - 4.0);
        }
    }
}
