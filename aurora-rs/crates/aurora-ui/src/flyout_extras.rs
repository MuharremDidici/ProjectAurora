//! Pure Native Folder Stacks, Drop Shelf + GPU LAN QR AirDrop card, and 8-Slice Radial Quick Wheel.

use aurora_core::{Color, LanQrShareInfo, ShellRuntimePreferences};
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::actions::{QuickWheelOperation, UiAction};
use crate::snapshot::{DropShelfItemView, FolderStackView};
use crate::surface_material::resolve_surface_material;

pub const NODE_FOLDER_ENTRY_BASE: u64 = 7_300;
pub const NODE_FOLDER_REMOVE_FROM_DOCK: NodeId = NodeId(7_398);
pub const NODE_FOLDER_OPEN_IN_EXPLORER: NodeId = NodeId(7_399);
pub const NODE_QUICK_WHEEL_BASE: u64 = 7_500;

/// Canonical 8-slice radial Quick Wheel operations.
pub const QUICK_WHEEL_SLICES: [QuickWheelOperation; 8] = [
    QuickWheelOperation::OmniSearch,
    QuickWheelOperation::OcrSnip,
    QuickWheelOperation::Eyedropper,
    QuickWheelOperation::GifRegion,
    QuickWheelOperation::ClipboardVault,
    QuickWheelOperation::ToggleDesktopWidgetsEdit,
    QuickWheelOperation::ToggleFocusMode,
    QuickWheelOperation::SettingsStudio,
];

#[inline]
fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}

/// Resolves a clicked [`NodeId`] inside `FlyoutKind::FolderStack` to its typed [`UiAction`].
pub fn folder_stack_action(node_id: NodeId, stack: &FolderStackView) -> Option<UiAction> {
    if node_id == NODE_FOLDER_OPEN_IN_EXPLORER {
        return (!stack.folder_path.trim().is_empty()).then(|| UiAction::OpenLocalPath {
            path: stack.folder_path.clone(),
            reveal_parent: false,
        });
    }
    if node_id == NODE_FOLDER_REMOVE_FROM_DOCK {
        return (!stack.folder_path.trim().is_empty()).then(|| UiAction::RemoveDockFolder {
            folder_path: stack.folder_path.clone(),
        });
    }
    if (NODE_FOLDER_ENTRY_BASE..NODE_FOLDER_REMOVE_FROM_DOCK.0).contains(&node_id.0) {
        let entry = stack
            .entries
            .get((node_id.0 - NODE_FOLDER_ENTRY_BASE) as usize)?;
        return Some(UiAction::OpenLocalPath {
            path: entry.path.clone(),
            reveal_parent: false,
        });
    }
    None
}

/// Dispatches `FolderStack`, `DropShelf`, or `QuickWheel` rendering for `FlyoutSurface`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_extra_flyout(
    p: &Painter<'_>,
    r: RectF,
    kind: &crate::flyouts::FlyoutKind,
    vm: &crate::snapshot::ShellViewModel,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let pr = &vm.preferences;
    match kind {
        crate::flyouts::FlyoutKind::FolderStack { folder_path } => {
            let fb = crate::anchor::fallback_folder(folder_path);
            let st = crate::anchor::find_folder(vm, folder_path, &fb);
            render_folder_stack_panel_with_prefs(p, r, st, pr, hov, t, dpi, tc, b);
        }
        crate::flyouts::FlyoutKind::DropShelf => {
            let qr = vm.active_qr_share.as_ref();
            render_drop_shelf_panel_with_prefs(p, r, &vm.drop_shelf_items, qr, pr, t, dpi, tc, b);
        }
        crate::flyouts::FlyoutKind::QuickWheel => {
            render_quick_wheel_panel_with_prefs(p, r, pr, hov, t, dpi, tc, b);
        }
        _ => {}
    }
}

/// Resolves a clicked [`NodeId`] inside `FlyoutKind::QuickWheel` (`7_500..7_508`) cleanly.
pub fn quick_wheel_action(node_id: NodeId) -> Option<UiAction> {
    if !(NODE_QUICK_WHEEL_BASE..NODE_QUICK_WHEEL_BASE + 8).contains(&node_id.0) {
        return None;
    }
    let op = *QUICK_WHEEL_SLICES.get((node_id.0 - NODE_QUICK_WHEEL_BASE) as usize)?;
    Some(UiAction::InvokeQuickWheel { op })
}

struct ExtraCtx<'a, 'b> {
    p: &'a Painter<'b>,
    dpi: f32,
    tc: &'a mut TextLayoutCache,
    b: &'a mut LayoutFrameBuilder,
}

impl ExtraCtx<'_, '_> {
    fn txt(&mut self, s: &str, r: RectF, role: TypeRole, col: Color, align: TextAlign) {
        self.p
            .draw_text_role(s, r, role, col, align, true, false, self.dpi, self.tc);
    }

    fn push(
        &mut self,
        id: NodeId,
        bounds: RectF,
        clip: RectF,
        meta: (i32, Option<u32>, A11yRole),
        name: &str,
        tip: &str,
    ) {
        let (z_index, focus_order, role) = meta;
        self.b.push_node(LayoutNode {
            id,
            bounds,
            clip: Some(clip),
            z_index,
            interactive: true,
            focusable: true,
            focus_order,
            action: HitAction::Invoke(id.0),
            a11y: A11yNode::new(role, name, 0),
            tooltip: Some(tip.into()),
        });
    }
}

/// Renders a pinned Dock Folder Stack flyout list with directory entries, `"Klasörde Aç"`,
/// and `"Dock'tan Kaldır"`.
#[allow(clippy::too_many_arguments)]
pub fn render_folder_stack_panel(
    p: &Painter<'_>,
    r: RectF,
    stack: &FolderStackView,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let pr = ShellRuntimePreferences::default();
    render_folder_stack_panel_with_prefs(p, r, stack, &pr, hov, t, dpi, tc, b);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_folder_stack_panel_with_prefs(
    p: &Painter<'_>,
    r: RectF,
    stack: &FolderStackView,
    prefs: &ShellRuntimePreferences,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, t, prefs);
    b.push_opaque_shell(r);
    p.draw_crystal_surface(r, radii.outer, t, &mat, true);
    let mut c = ExtraCtx { p, dpi, tc, b };

    c.p.draw_icon(
        IconKind::Folder,
        r.x + 20.0,
        r.y + 19.0,
        14.0,
        t.accent_primary,
    );
    c.txt(
        &stack.display_name,
        rf(r.x + 34.0, r.y + 9.0, r.w - 46.0, 20.0),
        TypeRole::SectionTitle,
        t.text_primary,
        TextAlign::Left,
    );

    let act_w = (r.w - 26.0) * 0.5;
    let open_r = rf(r.x + 10.0, r.y + 33.0, act_w, 25.0);
    let rem_r = rf(open_r.right() + 6.0, r.y + 33.0, act_w, 25.0);
    let draw_hdr_btn = |c: &mut ExtraCtx<'_, '_>,
                        id: NodeId,
                        br: RectF,
                        ico: IconKind,
                        lbl: &str,
                        col: Color,
                        tip: &str| {
        let is_hov = hov == Some(id);
        let fill = if is_hov {
            col.with_alpha(0.18)
        } else {
            t.surface_recessed
        };
        c.p.fill_rounded_rect(br, radii.control, fill);
        c.p.stroke_rounded_rect(br, radii.control, t.border_subtle, 1.0, false);
        c.p.draw_icon(ico, br.x + 12.0, br.center_y(), 11.5, col);
        c.txt(
            lbl,
            rf(br.x + 22.0, br.y, (br.w - 26.0).max(8.0), br.h),
            TypeRole::ChipPrimary,
            col,
            TextAlign::Left,
        );
        c.push(id, br, r, (7, None, A11yRole::Button), lbl, tip);
    };
    draw_hdr_btn(
        &mut c,
        NODE_FOLDER_OPEN_IN_EXPLORER,
        open_r,
        IconKind::ExtLink,
        "Klasörde Aç",
        t.accent_primary,
        &stack.folder_path,
    );
    draw_hdr_btn(
        &mut c,
        NODE_FOLDER_REMOVE_FROM_DOCK,
        rem_r,
        IconKind::Trash,
        "Dock'tan Kaldır",
        t.state_danger,
        "Klasörü Dock'tan kaldır",
    );
    c.p.draw_hairline_divider(r.x + 10.0, r.y + 64.0, r.right() - 10.0, r.y + 64.0, t, dpi);

    if stack.entries.is_empty() {
        c.txt(
            "Klasörde öğe bulunamadı",
            rf(r.x + 14.0, r.y + 82.0, r.w - 28.0, 24.0),
            TypeRole::Caption,
            t.text_secondary,
            TextAlign::Center,
        );
    } else {
        let mut y = r.y + 70.0;
        for (idx, e) in stack.entries.iter().take(6).enumerate() {
            if y + 30.0 > r.bottom() - 8.0 {
                break;
            }
            let row = rf(r.x + 8.0, y, r.w - 16.0, 30.0);
            let nid = NodeId(NODE_FOLDER_ENTRY_BASE + idx as u64);
            if hov == Some(nid) {
                c.p.fill_rounded_rect(row, radii.card, t.control_hover);
            }
            let (ico, col) = if e.is_dir {
                (IconKind::Folder, t.accent_primary)
            } else {
                (IconKind::Note, t.text_secondary)
            };
            c.p.draw_icon(ico, row.x + 14.0, row.center_y(), 13.0, col);
            c.txt(
                &e.name,
                rf(row.x + 28.0, row.y, row.w - 92.0, row.h),
                TypeRole::Control,
                t.text_primary,
                TextAlign::Left,
            );
            c.txt(
                &e.size_label,
                rf(row.right() - 62.0, row.y, 54.0, row.h),
                TypeRole::ControlNumeric,
                t.text_secondary,
                TextAlign::Right,
            );
            c.push(nid, row, r, (6, None, A11yRole::ListItem), &e.name, &e.path);
            y += 32.0;
        }
    }
}

/// Renders the Drop Shelf + native GPU-rendered LAN QR AirDrop card.
#[allow(clippy::too_many_arguments)]
pub fn render_drop_shelf_panel(
    p: &Painter<'_>,
    r: RectF,
    items: &[DropShelfItemView],
    qr: Option<&LanQrShareInfo>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    render_drop_shelf_panel_with_prefs(
        p,
        r,
        items,
        qr,
        &ShellRuntimePreferences::default(),
        t,
        dpi,
        tc,
        b,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_drop_shelf_panel_with_prefs(
    p: &Painter<'_>,
    r: RectF,
    items: &[DropShelfItemView],
    qr_share: Option<&LanQrShareInfo>,
    prefs: &ShellRuntimePreferences,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, t, prefs);
    b.push_opaque_shell(r);
    p.draw_crystal_surface(r, radii.outer, t, &mat, true);
    let mut c = ExtraCtx { p, dpi, tc, b };

    c.txt(
        "Drop Shelf · LAN QR AirDrop",
        rf(r.x + 14.0, r.y + 12.0, r.w - 28.0, 20.0),
        TypeRole::SectionTitle,
        t.text_primary,
        TextAlign::Left,
    );
    c.p.draw_hairline_divider(r.x + 10.0, r.y + 38.0, r.right() - 10.0, r.y + 38.0, t, dpi);

    if let Some(qr) = qr_share {
        let sz = 148.0_f32.min(r.w - 40.0);
        let qr_r = rf(r.center_x() - sz * 0.5, r.y + 48.0, sz, sz);
        c.p.draw_qr_matrix(
            &qr.modules,
            qr.matrix_size,
            qr_r,
            Color::from_hex("#0F172A"),
            Color::WHITE,
        );
        let title = format!("{} ({})", qr.file_name, qr.size_label);
        c.txt(
            &title,
            rf(r.x + 14.0, qr_r.bottom() + 10.0, r.w - 28.0, 18.0),
            TypeRole::RowTitle,
            t.text_primary,
            TextAlign::Center,
        );
        c.txt(
            &qr.url,
            rf(r.x + 14.0, qr_r.bottom() + 28.0, r.w - 28.0, 16.0),
            TypeRole::ControlNumeric,
            t.text_secondary,
            TextAlign::Center,
        );
    } else {
        let mut y = r.y + 46.0;
        for (i, item) in items.iter().take(5).enumerate() {
            let row = rf(r.x + 10.0, y, r.w - 20.0, 32.0);
            c.p.draw_icon(
                IconKind::Qr,
                row.x + 14.0,
                row.center_y(),
                13.0,
                t.accent_primary,
            );
            c.txt(
                &item.file_name,
                rf(row.x + 28.0, row.y, row.w - 92.0, row.h),
                TypeRole::Control,
                t.text_primary,
                TextAlign::Left,
            );
            c.txt(
                &item.size_label,
                rf(row.right() - 62.0, row.y, 54.0, row.h),
                TypeRole::ControlNumeric,
                t.text_secondary,
                TextAlign::Right,
            );
            c.push(
                NodeId(7_400 + i as u64),
                row,
                r,
                (6, None, A11yRole::Button),
                &item.file_name,
                "QR ile Paylaş",
            );
            y += 34.0;
        }
    }
}

/// Renders the 8-slice radial Quick Wheel for zero-click tool triggering.
#[allow(clippy::too_many_arguments)]
pub fn render_quick_wheel_panel(
    p: &Painter<'_>,
    r: RectF,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    render_quick_wheel_panel_with_prefs(
        p,
        r,
        &ShellRuntimePreferences::default(),
        hov,
        t,
        dpi,
        tc,
        b,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_quick_wheel_panel_with_prefs(
    p: &Painter<'_>,
    r: RectF,
    prefs: &ShellRuntimePreferences,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let mat = resolve_surface_material(MaterialKind::FrostedMica, t, prefs);
    let (cx, cy, outer_r) = (r.center_x(), r.center_y(), r.w.min(r.h) * 0.48);
    b.push_opaque_shell(r);
    p.draw_crystal_surface(r, outer_r, t, &mat, true);
    let mut c = ExtraCtx { p, dpi, tc, b };

    let hub_r = outer_r * 0.24;
    c.p.stroke_circle(
        cx,
        cy,
        outer_r * 0.68,
        t.border_subtle.with_alpha(0.45),
        1.0,
        false,
    );
    c.p.fill_circle(cx, cy, hub_r, t.surface_recessed);
    c.p.stroke_circle(cx, cy, hub_r, t.accent_primary.with_alpha(0.55), 1.2, false);
    c.p.draw_icon(IconKind::Sparkles, cx, cy, 14.0, t.accent_primary);

    let slices = [
        (IconKind::Search, "Omni"),
        (IconKind::Scissors, "OCR"),
        (IconKind::Pipette, "Renk"),
        (IconKind::Record, "GIF"),
        (IconKind::Clip, "Pano"),
        (IconKind::Grid, "Widget"),
        (IconKind::Moon, "Odak"),
        (IconKind::Settings, "Stüdyo"),
    ];
    let ring_r = outer_r * 0.68;
    for (i, &(ico, lbl)) in slices.iter().enumerate() {
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / 8.0) * std::f32::consts::TAU;
        let tile = rf(
            cx + ang.cos() * ring_r - 25.0,
            cy + ang.sin() * ring_r - 20.0,
            50.0,
            40.0,
        );
        let nid = NodeId(NODE_QUICK_WHEEL_BASE + i as u64);
        let is_hov = hov == Some(nid);
        let st = if is_hov {
            InteractionState::Hover
        } else {
            InteractionState::Default
        };
        let sty = c.p.draw_interaction_frame(tile, 10.0, st, false, t);
        let ink = if is_hov { t.accent_primary } else { sty.ink };
        c.p.draw_icon(ico, tile.center_x(), tile.y + 13.0, 14.0, ink);
        c.txt(
            lbl,
            rf(tile.x, tile.y + 24.0, tile.w, 14.0),
            TypeRole::ChipSecondary,
            sty.ink,
            TextAlign::Center,
        );
        c.push(
            nid,
            tile,
            r,
            (7, Some(1 + i as u32), A11yRole::Button),
            lbl,
            lbl,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::FolderStackEntry;

    #[test]
    fn quick_wheel_and_folder_stack_dispatch_all_slices_and_actions() {
        for (i, expected_op) in QUICK_WHEEL_SLICES.iter().enumerate() {
            assert_eq!(
                quick_wheel_action(NodeId(NODE_QUICK_WHEEL_BASE + i as u64)),
                Some(UiAction::InvokeQuickWheel { op: *expected_op })
            );
        }
        assert_eq!(quick_wheel_action(NodeId(NODE_QUICK_WHEEL_BASE + 8)), None);
        let stack = FolderStackView {
            folder_path: r"C:\Users\Demo\Downloads".into(),
            display_name: "İndirilenler".into(),
            entries: vec![FolderStackEntry {
                name: "Rapor.pdf".into(),
                path: r"C:\Users\Demo\Downloads\Rapor.pdf".into(),
                is_dir: false,
                size_label: "2.4 MB".into(),
            }],
        };
        assert_eq!(
            folder_stack_action(NodeId(NODE_FOLDER_ENTRY_BASE), &stack),
            Some(UiAction::OpenLocalPath {
                path: r"C:\Users\Demo\Downloads\Rapor.pdf".into(),
                reveal_parent: false
            })
        );
        assert_eq!(
            folder_stack_action(NODE_FOLDER_OPEN_IN_EXPLORER, &stack),
            Some(UiAction::OpenLocalPath {
                path: r"C:\Users\Demo\Downloads".into(),
                reveal_parent: false
            })
        );
        assert_eq!(
            folder_stack_action(NODE_FOLDER_REMOVE_FROM_DOCK, &stack),
            Some(UiAction::RemoveDockFolder {
                folder_path: r"C:\Users\Demo\Downloads".into(),
            })
        );
    }
}
