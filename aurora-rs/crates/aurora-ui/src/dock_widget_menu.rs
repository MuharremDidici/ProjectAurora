//! Right-click Context Menu for live 4-zone Dock Widgets (`FlyoutKind::DockWidgetMenu`).
//!
//! Offers instant 1-click **Stil / Varyant** selection (matching `aurora-widgets` canonical
//! variant IDs), 4-zone **Bölge** placement (`En Sol` / `Uyg. Solu` / `Uyg. Sağı` / `En Sağ`),
//! and **Dock'tan Kaldır**.

use aurora_core::ShellRuntimePreferences;
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
use crate::controls::{Button, ControlCtx};
use crate::dock::{DockDragState, DockState, WIDGET_DRAG_THRESHOLD_DIP};
use crate::dock_layout::{DockComputedLayout, NODE_DOCK_WIDGET_BASE};
use crate::focus::FocusManager;
use crate::snapshot::{DockWidgetSlotView, DockWidgetZone};
use crate::surface_material::resolve_surface_material;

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
    let txt = |tc: &mut TextLayoutCache, s: &str, r: RectF, role: TypeRole, col| {
        painter.draw_text_role(s, r, role, col, TextAlign::Left, true, false, dpi_scale, tc);
    };
    let radii = SurfaceRadii::for_context_menu();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);
    painter.draw_icon(
        IconKind::Sliders,
        rect.x + 20.0,
        rect.y + 18.0,
        13.5,
        theme.accent_primary,
    );
    txt(
        text_cache,
        dock_widget_display_title(kind),
        RectF::new(rect.x + 34.0, rect.y + 8.0, rect.w - 48.0, 20.0),
        TypeRole::RowTitle,
        theme.text_primary,
    );
    let mut y = rect.y + 32.0;
    painter.draw_hairline_divider(rect.x + 10.0, y, rect.right() - 10.0, y, theme, dpi_scale);
    y += 6.0;
    txt(
        text_cache,
        "Stil / Varyant",
        RectF::new(rect.x + 14.0, y, rect.w - 28.0, 15.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
    );
    y += 18.0;

    let variants = dock_widget_variant_options(kind);
    let tv = current_variant.trim();
    let active_var = if variants.iter().any(|&(id, _)| id.eq_ignore_ascii_case(tv)) {
        tv
    } else {
        "default"
    };
    let two_col = variants.len() > 5;
    let cell_vw = (rect.w - 16.0 - 6.0) * 0.5;
    for (idx, &(var_id, label)) in variants.iter().enumerate() {
        let row_r = if two_col {
            RectF::new(
                rect.x + 8.0 + (idx % 2) as f32 * (cell_vw + 6.0),
                y + (idx / 2) as f32 * 30.0,
                cell_vw,
                28.0,
            )
        } else {
            RectF::new(rect.x + 8.0, y + idx as f32 * 30.0, rect.w - 16.0, 28.0)
        };
        let nid = NodeId(NODE_DW_MENU_VARIANT_BASE + idx as u64);
        let selected = active_var.eq_ignore_ascii_case(var_id);
        let st = focus.resolve_state(nid, hovered, pressed, selected, false, false);
        let style = if st == InteractionState::Default {
            aurora_design::InteractionStyle::resolve(st, false, theme)
        } else {
            painter.draw_interaction_frame(row_r, radii.card, st, false, theme)
        };
        let ink = if selected {
            theme.accent_primary
        } else {
            style.ink
        };
        let tr = RectF::new(row_r.x + 12.0, row_r.y, row_r.w - 30.0, row_r.h);
        txt(text_cache, label, tr, TypeRole::Control, ink);
        if selected {
            painter.draw_icon(
                IconKind::Check,
                row_r.right() - 12.0,
                row_r.center_y(),
                12.0,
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
    let rows = if two_col {
        variants.len().div_ceil(2)
    } else {
        variants.len()
    };
    y += rows as f32 * 30.0 + 4.0;
    painter.draw_hairline_divider(rect.x + 10.0, y, rect.right() - 10.0, y, theme, dpi_scale);
    y += 8.0;
    let kr2 = RectF::new(rect.x + 14.0, y, rect.w - 28.0, 15.0);
    txt(
        text_cache,
        "Dock Bölgesi",
        kr2,
        TypeRole::SectionKicker,
        theme.text_secondary,
    );
    y += 18.0;

    let active_zone = DockWidgetZone::from_str_zone(current_zone);
    let cell_w = (rect.w - 24.0 - 6.0) * 0.5;
    let mut ctx = ControlCtx {
        painter,
        theme,
        dpi_scale,
        text_cache,
        frame: builder,
        focus,
        hovered,
        pressed,
        clip: Some(rect),
        z_index: 8,
    };
    for (idx, &(zone_id, label)) in DOCK_WIDGET_ZONE_OPTIONS.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let br = RectF::new(
            rect.x + 12.0 + col as f32 * (cell_w + 6.0),
            y + row as f32 * 30.0,
            cell_w,
            26.0,
        );
        let nid = NodeId(NODE_DW_MENU_ZONE_BASE + idx as u64);
        let selected = DockWidgetZone::from_str_zone(zone_id) == active_zone;
        let mut btn = Button::new(nid, label, HitAction::Toggle(nid.0));
        btn.selected = selected;
        btn.is_primary = selected;
        btn.radius = 6.0;
        btn.draw(&mut ctx, br);
    }

    y += 62.0;
    ctx.painter
        .draw_hairline_divider(rect.x + 10.0, y, rect.right() - 10.0, y, theme, dpi_scale);
    y += 8.0;

    let mut rm_btn = Button::new(
        NODE_DW_MENU_REMOVE,
        "Dock'tan Kaldır",
        HitAction::Invoke(NODE_DW_MENU_REMOVE.0),
    );
    rm_btn.icon = Some(IconKind::Trash);
    rm_btn.radius = radii.card;
    rm_btn.draw(&mut ctx, RectF::new(rect.x + 10.0, y, rect.w - 20.0, 30.0));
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
