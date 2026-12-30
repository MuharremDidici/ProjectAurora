//! Right-click Context Menu for live 4-zone Dock Widgets (`FlyoutKind::DockWidgetMenu`).
//!
//! Styled to macOS Sequoia / visionOS popover craft: recessed pill troughs for both **Stil /
//! Varyant** and the 4-zone **Bölge** selector (`En Sol` / `Uyg. Solu` / `Uyg. Sağı` / `En Sağ`),
//! pure-white elevated active capsules in Light Mode, soft luminous tinted capsules in Dark Mode,
//! and a calm soft-coral **Dock'tan Kaldır** danger row.

use aurora_core::ShellRuntimePreferences;
use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
use crate::dock::{DockDragState, DockState, WIDGET_DRAG_THRESHOLD_DIP};
use crate::dock_layout::{DockComputedLayout, NODE_DOCK_WIDGET_BASE};
use crate::focus::FocusManager;
use crate::snapshot::{DockWidgetSlotView, DockWidgetZone};
use crate::surface_material::{
    draw_active_segment_pill, draw_icon_medallion, draw_menu_row_bg, draw_popover_divider,
    draw_recessed_trough, paint_popover_shell, popover_danger_ink, popover_hover_fill,
};

/// Hit-testable live 4-zone Dock widget slot emitted by `compute_dock_layout`.
#[derive(Debug, Clone, PartialEq)]
pub struct DockWidgetHitSlot {
    pub widget_id: String,
    pub kind: String,
    pub variant: String,
    pub zone: DockWidgetZone,
    pub slot_index: usize,
    pub node_id: NodeId,
    pub bounds: RectF,
}

impl DockWidgetHitSlot {
    pub(crate) fn from_view(
        idx: usize,
        s: &DockWidgetSlotView,
        zone: DockWidgetZone,
        bounds: RectF,
    ) -> Self {
        let v = s.variant.trim();
        let variant = if v.is_empty() { "default" } else { v }.into();
        let node_id = NodeId(NODE_DOCK_WIDGET_BASE + idx as u64);
        Self {
            widget_id: s.id.clone(),
            kind: s.kind.clone(),
            variant,
            zone,
            slot_index: idx,
            node_id,
            bounds,
        }
    }
}

/// Base [`NodeId`] for visual variant entries inside `FlyoutKind::DockWidgetMenu`.
pub const NODE_DW_MENU_VARIANT_BASE: u64 = 6_900;
/// Base [`NodeId`] for the 4 zone pills (`far-left`, `apps-left`, `apps-right`, `far-right`).
pub const NODE_DW_MENU_ZONE_BASE: u64 = 6_920;
/// [`NodeId`] for the danger `Dock'tan Kaldır` button.
pub const NODE_DW_MENU_REMOVE: NodeId = NodeId(6_940);

/// Preferred width of `FlyoutKind::DockWidgetMenu` in logical DIP.
pub const DOCK_WIDGET_MENU_WIDTH_DIP: f32 = 292.0;
/// Expanded 2-column width when a widget exposes more than 5 visual variants (e.g. Media).
pub const DOCK_WIDGET_MENU_WIDE_WIDTH_DIP: f32 = 368.0;

/// Canonical 4 Dock widget zone options `(zone_id, Turkish label)`.
pub const DOCK_WIDGET_ZONE_OPTIONS: [(&str, &str); 4] = [
    ("far-left", "En Sol"),
    ("apps-left", "Uyg. Solu"),
    ("apps-right", "Uyg. Sağı"),
    ("far-right", "En Sağ"),
];

/// Canonical selectable visual variant options `(variant_id, Turkish label)` per Dock widget kind.
pub fn dock_widget_variant_options(kind: &str) -> &'static [(&'static str, &'static str)] {
    let k = kind.trim().to_ascii_lowercase();
    match k.as_str() {
        "brightness-slider" | "volume-slider" | "volume" | "audio-volume" | "brightness"
        | "display-brightness" => &[
            ("default", "Sürgülü Çubuk"),
            ("compact", "Kompakt %"),
            ("pill", "Dolgulu Hap"),
        ],
        "clock" | "clock-date" | "date-time" => &[
            ("default", "Saat + Tarih"),
            ("seconds", "Saniyeli"),
            ("minimal", "Yalnız Saat"),
            ("large", "Büyük Tipografi"),
        ],
        "media" => &[
            ("default", "Stüdyo Kapsül"),
            ("vinyl", "Vinil Disk"),
            ("controls", "Tam Kontrollü"),
            ("waveform", "Canlı Dalga"),
            ("cassette", "Braun Kaset"),
            ("compact", "Minimal Rozet"),
            ("cd-jewel", "Kristal CD Kutusu"),
            ("beo-wheel", "B&O Kadran"),
            ("vu-analog", "Analog VU Metre"),
            ("stage-glass", "Sahne Camı"),
        ],
        "system" | "cpu" | "cpu-ram" | "telemetry" => &[
            ("default", "CPU + RAM"),
            ("sparkline", "Grafikli"),
            ("compact", "Kompakt CPU"),
        ],
        "battery" => &[
            ("default", "Halka + BT"),
            ("compact", "Kompakt %"),
            ("bar", "Yatay Çubuk"),
        ],
        "weather" => &[("default", "Şehir + Derece"), ("compact", "Kompakt")],
        "mic-privacy" | "mic" | "privacy" | "privacy-guard" => {
            &[("default", "Durum + Etiket"), ("compact", "Kompakt LED")]
        }
        "quick-tools" | "quicktools" | "tools" => {
            &[("default", "3 Hızlı Araç"), ("compact", "Kompakt")]
        }
        s if s.starts_with("ai-") || matches!(s, "ai" | "ai-quota" | "ai-quotas" | "ai-hub") => {
            &[("default", "Çubuk + %"), ("compact", "Logo + %")]
        }
        _ => &[("default", "Standart"), ("compact", "Kompakt")],
    }
}

/// Plain Turkish header title for a Dock widget kind.
pub fn dock_widget_display_title(kind: &str) -> &'static str {
    match kind.trim().to_ascii_lowercase().as_str() {
        "brightness-slider" => "Parlaklık",
        "volume-slider" => "Ses Düzeyi",
        "clock" => "Saat & Tarih",
        "media" => "Medya Oynatıcı",
        "system" => "Sistem Monitörü",
        "battery" => "Pil & Bluetooth",
        "weather" => "Hava Durumu",
        "mic-privacy" => "Mikrofon Gizliliği",
        "quick-tools" => "Hızlı Araçlar",
        "clipboard" => "Pano Kasası",
        "pomodoro" => "Pomodoro",
        "keyboard-layout" => "Klavye Düzeni",
        "desktops" => "Masaüstleri",
        k if k.starts_with("ai-") || k == "ai-quota" => "AI Kotası",
        _ => "Dock Widget'ı",
    }
}

/// Exact preferred `(width_dip, height_dip)` for `FlyoutKind::DockWidgetMenu`.
pub fn measure_dock_widget_menu_size(kind: &str) -> (f32, f32) {
    let count = dock_widget_variant_options(kind).len();
    if count > 5 {
        (
            DOCK_WIDGET_MENU_WIDE_WIDTH_DIP,
            196.0 + count.div_ceil(2) as f32 * 30.0,
        )
    } else {
        (DOCK_WIDGET_MENU_WIDTH_DIP, 196.0 + count as f32 * 30.0)
    }
}

/// Renders the right-click Dock Widget customization menu inside `rect`.
// Public Direct2D entrypoint wires painter, widget metadata, pointer state, theme, and builder.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_menu(
    p: &Painter<'_>,
    rect: RectF,
    _widget_id: &str,
    kind: &str,
    variant: &str,
    zone: &str,
    hov: Option<NodeId>,
    prs: Option<NodeId>,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let prefs = ShellRuntimePreferences::default();
    render_dock_widget_menu_with_prefs(
        p,
        rect,
        (kind, variant, zone),
        &prefs,
        (hov, prs),
        (t, focus),
        dpi,
        tc,
        b,
    );
}

// Internal Direct2D entrypoint carries live ShellRuntimePreferences for material overrides.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_dock_widget_menu_with_prefs(
    painter: &Painter<'_>,
    rect: RectF,
    (kind, current_variant, current_zone): (&str, &str, &str),
    prefs: &ShellRuntimePreferences,
    (hovered, pressed): (Option<NodeId>, Option<NodeId>),
    (theme, focus): (&ThemeSnapshot, &FocusManager),
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let txt = |tc: &mut TextLayoutCache, s: &str, r: RectF, role: TypeRole, col, align| {
        painter.draw_text_role(s, r, role, col, align, true, false, dpi_scale, tc);
    };
    let radii = SurfaceRadii::for_context_menu();
    paint_popover_shell(painter, rect, radii.outer, theme, prefs, builder);

    draw_icon_medallion(
        painter,
        rect.x + 22.0,
        rect.y + 19.0,
        22.0,
        6.5,
        IconKind::Sliders,
        12.5,
        true,
        false,
        theme.accent_primary,
        theme,
    );
    txt(
        text_cache,
        dock_widget_display_title(kind),
        RectF::new(rect.x + 40.0, rect.y + 9.0, rect.w - 54.0, 20.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
    );
    let mut y = rect.y + 34.0;
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        y,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );
    y += 5.0;
    txt(
        text_cache,
        "Stil / Varyant",
        RectF::new(rect.x + 14.0, y, rect.w - 28.0, 15.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
    );
    y += 17.0;

    let variants = dock_widget_variant_options(kind);
    let tv = current_variant.trim();
    let active_var = if variants.iter().any(|&(id, _)| id.eq_ignore_ascii_case(tv)) {
        tv
    } else {
        "default"
    };
    let two_col = variants.len() > 5;
    let rows = if two_col {
        variants.len().div_ceil(2)
    } else {
        variants.len()
    };
    let v_row_h = 26.0;
    let v_step = 28.5;
    let well_h = rows as f32 * v_step + 4.5;
    let well_r = RectF::new(rect.x + 10.0, y, rect.w - 20.0, well_h);
    draw_recessed_trough(painter, well_r, 10.0, theme);
    let v_inner = well_r.inset(3.0, 3.0);
    let cell_vw = (v_inner.w - 4.0) * 0.5;

    for (idx, &(var_id, label)) in variants.iter().enumerate() {
        let row_r = if two_col {
            RectF::new(
                v_inner.x + (idx % 2) as f32 * (cell_vw + 4.0),
                v_inner.y + (idx / 2) as f32 * v_step,
                cell_vw,
                v_row_h,
            )
        } else {
            RectF::new(
                v_inner.x,
                v_inner.y + idx as f32 * v_step,
                v_inner.w,
                v_row_h,
            )
        };
        let nid = NodeId(NODE_DW_MENU_VARIANT_BASE + idx as u64);
        let selected = active_var.eq_ignore_ascii_case(var_id);
        let st = focus.resolve_state(nid, hovered, pressed, selected, false, false);
        let ink = if selected {
            let active_ink = draw_active_segment_pill(painter, row_r, 7.0, theme);
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(row_r, 7.0, theme);
            }
            active_ink
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                painter.fill_rounded_rect(
                    row_r,
                    7.0,
                    popover_hover_fill(theme, st == InteractionState::Pressed),
                );
            }
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(row_r, 7.0, theme);
            }
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                theme.text_primary
            } else {
                theme.text_secondary
            }
        };
        let tr = RectF::new(row_r.x + 10.0, row_r.y, (row_r.w - 28.0).max(20.0), row_r.h);
        txt(
            text_cache,
            label,
            tr,
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            ink,
            TextAlign::Left,
        );
        if selected {
            painter.fill_circle(
                row_r.right() - 11.0,
                row_r.center_y(),
                2.5,
                theme.accent_primary,
            );
        }
        let a11y = A11yNode::new(A11yRole::MenuItem, label, 0).with_state(A11yState {
            checked: selected,
            selected,
            focused: focus.focused() == Some(nid),
            ..Default::default()
        });
        builder.push_node(LayoutNode {
            id: nid,
            bounds: row_r,
            clip: Some(rect),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(1 + idx as u32),
            action: HitAction::Toggle(nid.0),
            a11y,
            tooltip: None,
        });
    }

    y = well_r.bottom() + 6.0;
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        y,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );
    y += 5.0;
    txt(
        text_cache,
        "Dock Bölgesi",
        RectF::new(rect.x + 14.0, y, rect.w - 28.0, 15.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
    );
    y += 17.0;

    let active_zone = DockWidgetZone::from_str_zone(current_zone);
    let zone_trough = RectF::new(rect.x + 10.0, y, rect.w - 20.0, 58.0);
    draw_recessed_trough(painter, zone_trough, 10.0, theme);
    let z_inner = zone_trough.inset(3.0, 3.0);
    let cell_w = (z_inner.w - 4.0) * 0.5;
    let cell_h = (z_inner.h - 3.0) * 0.5;
    for (idx, &(zone_id, label)) in DOCK_WIDGET_ZONE_OPTIONS.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let br = RectF::new(
            z_inner.x + col as f32 * (cell_w + 4.0),
            z_inner.y + row as f32 * (cell_h + 3.0),
            cell_w,
            cell_h,
        );
        let nid = NodeId(NODE_DW_MENU_ZONE_BASE + idx as u64);
        let selected = DockWidgetZone::from_str_zone(zone_id) == active_zone;
        let st = focus.resolve_state(nid, hovered, pressed, selected, false, false);
        let ink = if selected {
            let active_ink = draw_active_segment_pill(painter, br, 7.0, theme);
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(br, 7.0, theme);
            }
            active_ink
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                painter.fill_rounded_rect(
                    br,
                    7.0,
                    popover_hover_fill(theme, st == InteractionState::Pressed),
                );
            }
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(br, 7.0, theme);
            }
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                theme.text_primary
            } else {
                theme.text_secondary
            }
        };
        txt(
            text_cache,
            label,
            br,
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            ink,
            TextAlign::Center,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: br,
            clip: Some(rect),
            z_index: 8,
            interactive: true,
            focusable: true,
            focus_order: Some(20 + idx as u32),
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, label, 0).with_state(A11yState {
                checked: selected,
                selected,
                focused: focus.focused() == Some(nid),
                ..Default::default()
            }),
            tooltip: None,
        });
    }

    y = zone_trough.bottom() + 6.0;
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        y,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );
    y += 6.0;

    let rm_r = RectF::new(
        rect.x + 8.0,
        y,
        rect.w - 16.0,
        (rect.bottom() - y - 6.0).clamp(26.0, 32.0),
    );
    let rm_st = focus.resolve_state(NODE_DW_MENU_REMOVE, hovered, pressed, false, false, false);
    draw_menu_row_bg(painter, rm_r, 8.0, rm_st, true, theme);
    let danger_ink = popover_danger_ink(theme);
    draw_icon_medallion(
        painter,
        rm_r.x + 16.0,
        rm_r.center_y(),
        21.0,
        6.0,
        IconKind::Trash,
        12.0,
        false,
        true,
        danger_ink,
        theme,
    );
    txt(
        text_cache,
        "Dock'tan Kaldır",
        RectF::new(rm_r.x + 34.0, rm_r.y, (rm_r.w - 42.0).max(40.0), rm_r.h),
        TypeRole::Control,
        danger_ink,
        TextAlign::Left,
    );
    builder.push_node(LayoutNode {
        id: NODE_DW_MENU_REMOVE,
        bounds: rm_r,
        clip: Some(rect),
        z_index: 8,
        interactive: true,
        focusable: true,
        focus_order: Some(30),
        action: HitAction::Invoke(NODE_DW_MENU_REMOVE.0),
        a11y: A11yNode::new(A11yRole::MenuItem, "Dock'tan Kaldır", 0).with_state(A11yState {
            focused: focus.focused() == Some(NODE_DW_MENU_REMOVE),
            ..Default::default()
        }),
        tooltip: None,
    });
}

/// Maps a clicked [`NodeId`] inside `FlyoutKind::DockWidgetMenu` to its typed [`UiAction`].
pub fn dock_widget_menu_action(nid: NodeId, widget_id: &str, kind: &str) -> Option<UiAction> {
    let wid = widget_id.to_string();
    match nid.0 {
        id if id == NODE_DW_MENU_REMOVE.0 => {
            Some(UiAction::RemoveDockWidgetLive { widget_id: wid })
        }
        id if (NODE_DW_MENU_VARIANT_BASE..NODE_DW_MENU_ZONE_BASE).contains(&id) => {
            let &(v, _) =
                dock_widget_variant_options(kind).get((id - NODE_DW_MENU_VARIANT_BASE) as usize)?;
            Some(UiAction::SetDockWidgetVariantLive {
                widget_id: wid,
                variant: v.into(),
            })
        }
        id if (NODE_DW_MENU_ZONE_BASE..NODE_DW_MENU_ZONE_BASE + 4).contains(&id) => {
            let &(z, _) = DOCK_WIDGET_ZONE_OPTIONS.get((id - NODE_DW_MENU_ZONE_BASE) as usize)?;
            Some(UiAction::SetDockWidgetZoneLive {
                widget_id: wid,
                zone: z.into(),
            })
        }
        _ => None,
    }
}

/// Maps a pointer drag coordinate `ptr` onto one of the 4 Dock widget zones (`far-left`,
/// `apps-left`, `apps-right`, `far-right`) and a 0-based `target_order` within that zone.
pub fn resolve_widget_drop_target(
    ptr: (f32, f32),
    lay: &DockComputedLayout,
    dragged_id: &str,
) -> (DockWidgetZone, i32) {
    let vert = lay.edge.is_vertical();
    let a = if vert { ptr.1 } else { ptr.0 };
    let start_c = if vert {
        lay.start_rect.center_y()
    } else {
        lay.start_rect.center_x()
    };
    let mid_c = if vert {
        lay.shell_rect.center_y()
    } else {
        let a_l = lay
            .app_slots
            .first()
            .map_or(lay.search_rect.right() + 12.0, |s| s.base_rect.x);
        let a_r = lay
            .folder_slots
            .last()
            .map(|f| f.rect.right())
            .or_else(|| lay.app_slots.last().map(|s| s.base_rect.right()))
            .unwrap_or(a_l + 48.0);
        (a_l + a_r) * 0.5
    };
    let far_r_cut = match (vert, lay.status_rect.is_empty()) {
        (true, true) => lay.shell_rect.bottom() - 48.0,
        (true, false) => lay.status_rect.center_y(),
        (false, true) => lay.shell_rect.right() - 48.0,
        (false, false) => lay.status_rect.center_x(),
    };
    let zone = if a < start_c {
        DockWidgetZone::FarLeft
    } else if a < mid_c {
        DockWidgetZone::AppsLeft
    } else if a > far_r_cut {
        DockWidgetZone::FarRight
    } else {
        DockWidgetZone::AppsRight
    };
    let order = lay
        .widget_slots
        .iter()
        .filter(|w| w.widget_id != dragged_id && w.zone == zone)
        .filter(|w| {
            if vert {
                w.bounds.center_y() < ptr.1
            } else {
                w.bounds.center_x() < ptr.0
            }
        })
        .count() as i32;
    (zone, order)
}

impl DockState {
    pub fn begin_widget_drag(
        &mut self,
        widget_id: impl Into<String>,
        zone: DockWidgetZone,
        ptr: (f32, f32),
    ) {
        self.clear_hover_hub();
        self.drag = DockDragState::ReorderingWidget {
            widget_id: widget_id.into(),
            origin_zone: zone,
            origin_dip: ptr,
            pointer_dip: ptr,
            target_zone: zone,
            target_order: 0,
            activated: false,
        };
    }

    pub fn update_widget_drag(&mut self, ptr: (f32, f32), lay: &DockComputedLayout) -> bool {
        let DockDragState::ReorderingWidget {
            widget_id,
            origin_dip,
            pointer_dip,
            target_zone,
            target_order,
            activated,
            ..
        } = &mut self.drag
        else {
            return false;
        };
        *pointer_dip = ptr;
        let d = if lay.edge.is_vertical() {
            (ptr.1 - origin_dip.1).abs()
        } else {
            (ptr.0 - origin_dip.0).abs()
        };
        if d >= WIDGET_DRAG_THRESHOLD_DIP {
            *activated = true;
        }
        if *activated {
            (*target_zone, *target_order) = resolve_widget_drop_target(ptr, lay, widget_id);
        }
        *activated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_widget_menu_resolves_variants_zones_and_remove_cleanly() {
        assert_eq!(
            dock_widget_menu_action(
                NodeId(NODE_DW_MENU_VARIANT_BASE + 2),
                "vol-1",
                "volume-slider"
            ),
            Some(UiAction::SetDockWidgetVariantLive {
                widget_id: "vol-1".into(),
                variant: "pill".into(),
            })
        );
        assert_eq!(
            dock_widget_menu_action(NodeId(NODE_DW_MENU_ZONE_BASE), "vol-1", "volume-slider"),
            Some(UiAction::SetDockWidgetZoneLive {
                widget_id: "vol-1".into(),
                zone: "far-left".into(),
            })
        );
        assert_eq!(
            dock_widget_menu_action(NODE_DW_MENU_REMOVE, "vol-1", "volume-slider"),
            Some(UiAction::RemoveDockWidgetLive {
                widget_id: "vol-1".into(),
            })
        );
        let (w, h) = measure_dock_widget_menu_size("clock");
        assert_eq!(w, DOCK_WIDGET_MENU_WIDTH_DIP);
        assert!(h >= 280.0);

        assert_eq!(dock_widget_variant_options("media").len(), 10);
        assert_eq!(
            measure_dock_widget_menu_size("media"),
            (DOCK_WIDGET_MENU_WIDE_WIDTH_DIP, 346.0)
        );
        for (idx, expected) in [
            (0, "default"),
            (6, "cd-jewel"),
            (7, "beo-wheel"),
            (8, "vu-analog"),
            (9, "stage-glass"),
        ] {
            assert_eq!(
                dock_widget_menu_action(
                    NodeId(NODE_DW_MENU_VARIANT_BASE + idx),
                    "dw-media",
                    "media"
                ),
                Some(UiAction::SetDockWidgetVariantLive {
                    widget_id: "dw-media".into(),
                    variant: expected.into(),
                })
            );
        }
    }
}
