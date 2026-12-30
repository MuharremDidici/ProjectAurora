//! Pure Native Multi-Monitor Dock layout engine computing exact non-overlapping DIP geometry
//! for all 21 architectures, 3 Bar Layouts (`Split3Zone` / `Unified` / `FullWidth`),
//! 4-Zone Dock Widgets (`far-left` / `apps-left` / `apps-right` / `far-right`), and Folders.

use aurora_core::TidyCategory;
use aurora_design::DockStyleSpec;
use aurora_render::{NodeId, RectF};

/// Returns `true` when `slots` already includes a live `"clock"` Dock widget.
pub fn has_clock_dock_widget(slots: &[DockWidgetSlotView]) -> bool {
    slots
        .iter()
        .any(|s| s.kind.trim().eq_ignore_ascii_case("clock"))
}

use crate::anchor::{dock_item_visual_rect, split_status_cluster_rects};
use crate::dock::DockState;
use crate::dock_events::resolve_visible_apps;
pub use crate::dock_widget_menu::DockWidgetHitSlot;
pub use crate::snapshot::{DockBarLayout, DockEdge, DockWidgetZone};
use crate::snapshot::{DockWidgetSlotView, ShellViewModel};

pub const NODE_DOCK_TRAY_CHEVRON: NodeId = NodeId(200);
pub const NODE_DOCK_CLOCK: NodeId = NodeId(201);
pub const NODE_DOCK_CONTROL_CENTER: NodeId = NodeId(202);
pub const NODE_DOCK_WIDGET_BASE: u64 = 2_000;
pub const NODE_FOLDER_STACK_BASE: u64 = 2_500;
const DIV: f32 = 12.0;
const ISL: f32 = 10.0;

#[inline]
fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}
#[inline]
fn sel<T>(c: bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}

#[derive(Debug, Clone)]
pub struct DockAppSlot {
    pub app_index: usize,
    pub node_id: NodeId,
    pub base_rect: RectF,
    pub visual_rect: RectF,
    pub scale: f32,
    pub group_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockFolderSlot {
    pub folder_index: usize,
    pub node_id: NodeId,
    pub path: String,
    pub label: String,
    pub rect: RectF,
}

#[derive(Debug, Clone)]
pub struct TidyHeaderSlot {
    pub category: TidyCategory,
    pub node_id: NodeId,
    pub rect: RectF,
    pub collapsed: bool,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct DockComputedLayout {
    pub edge: DockEdge,
    pub bar_layout: DockBarLayout,
    pub style: &'static DockStyleSpec,
    pub shell_rect: RectF,
    pub zone_rects: Vec<RectF>,
    pub divider_positions: Vec<f32>,
    pub start_rect: RectF,
    pub search_rect: RectF,
    pub status_rect: RectF,
    pub tray_chevron_rect: RectF,
    pub control_center_rect: RectF,
    pub clock_rect: RectF,
    pub status_tray_only: bool,
    pub app_slots: Vec<DockAppSlot>,
    pub folder_slots: Vec<DockFolderSlot>,
    pub tidy_headers: Vec<TidyHeaderSlot>,
    pub widget_slots: Vec<DockWidgetHitSlot>,
}

type ZList<'a> = Vec<(usize, &'a DockWidgetSlotView)>;
type Ctr = (Vec<TidyHeaderSlot>, Vec<DockAppSlot>, Vec<DockFolderSlot>);

struct LayCtx<'a> {
    vm: &'a ShellViewModel,
    st: &'a DockState,
    style: &'static DockStyleSpec,
    edge: DockEdge,
    bar: DockBarLayout,
    g: [f32; 5],
    show_st: bool,
    tray_only: bool,
}

pub fn compute_dock_layout(vp: RectF, vm: &ShellViewModel, st: &DockState) -> DockComputedLayout {
    let p = &vm.preferences;
    let edge = DockEdge::from_pref(p.effective_dock_edge());
    let bar = DockBarLayout::from_pref(&p.dock_bar_layout);
    let style = DockStyleSpec::by_id(p.effective_shell_architecture());
    let sm = (p.dock_scale_percent.clamp(75, 135) as f32) / 100.0;
    let (thick, ico) = aurora_core::dock_resolved_dimensions_dip(
        style.id,
        p.effective_dock_density(),
        p.dock_scale_percent,
        p.dock_icon_size_percent,
    );
    let gap = if p.dock_icon_size_percent > 0 {
        (style.item_gap_dip * (ico / 36.0).clamp(0.75, 1.35))
            .round()
            .max(4.0)
    } else {
        style.item_gap_dip * sm.clamp(0.85, 1.2)
    };
    let margin = sel(
        bar == DockBarLayout::FullWidth,
        0.0,
        style.floating_margin_dip,
    );
    let pad = style.inner_padding_dip;
    let c = LayCtx {
        vm,
        st,
        style,
        edge,
        bar,
        g: [thick, ico, gap, pad, margin],
        show_st: p.effective_show_dock_status(),
        tray_only: has_clock_dock_widget(&vm.dock_widget_slots),
    };
    let (vis, tidy) = resolve_visible_apps(vm, st);
    if edge.is_vertical() {
        c.compute_v(vp, &vis, &tidy)
    } else {
        c.compute_h(vp, &vis, &tidy)
    }
}

const ZONES: [DockWidgetZone; 4] = [
    DockWidgetZone::FarLeft,
    DockWidgetZone::AppsLeft,
    DockWidgetZone::AppsRight,
    DockWidgetZone::FarRight,
];

impl LayCtx<'_> {
    fn compute_h(
        &self,
        vp: RectF,
        vis: &[usize],
        tidy: &[(TidyCategory, usize)],
    ) -> DockComputedLayout {
        let [thick, ico, gap, pad, margin] = self.g;
        let z = ZONES.map(|zn| collect_zone(&self.vm.dock_widget_slots, zn));
        let has_batt = self.vm.metrics.battery_present;
        let cc_w = sel(has_batt, 156.0, 96.0);
        let st_w = sel(
            self.show_st,
            sel(
                self.tray_only,
                32.0 + 6.0 + cc_w,
                32.0 + 6.0 + cc_w + 6.0 + 96.0,
            ),
            0.0,
        );
        let nf = self.vm.dock_folders.len();
        let f_sep = sel((!vis.is_empty() || !tidy.is_empty()) && nf > 0, DIV, 0.0);
        let avail = (vp.w - margin * 2.0).max(220.0);
        let raw_min: f32 = z.iter().map(|l| zspan(l, gap, 0.45)).sum();
        let icon_units = 2 + vis.len() + nf;
        let gap_units = 1 + vis.len().saturating_sub(1) + nf.saturating_sub(1) + tidy.len();
        let fixed =
            st_w + tidy.len() as f32 * 28.0 + f_sep + pad * 6.0 + DIV * 5.0 + ISL * 2.0 + raw_min;
        let icon_span = icon_units as f32 * ico + gap_units as f32 * gap;
        let (eff_ico, eff_gap) = if icon_units > 0 && icon_span + fixed > avail {
            let budget = (avail - fixed).max(icon_units as f32 * 22.0);
            let scale_fit = (budget / icon_span.max(1.0)).clamp(0.35, 1.0);
            (
                (ico * scale_fit).clamp(22.0, ico),
                (gap * scale_fit).clamp(3.0, gap),
            )
        } else {
            (ico, gap)
        };
        let ss_w = eff_ico * 2.0 + eff_gap;
        let tw = tidy.len() as f32 * (28.0 + eff_gap);
        let cw = (tw + span(vis.len(), eff_ico, eff_gap) + f_sep + span(nf, eff_ico, eff_gap))
            .max(eff_ico);
        let raw: f32 = z.iter().map(|l| zspan(l, eff_gap, 1.0)).sum();
        let over = ss_w + cw + st_w + pad * 6.0 + DIV * 5.0 + ISL * 2.0;
        let ws = if raw > 1.0 && over + raw > avail {
            ((avail - over).max(40.0) / raw.max(1.0)).clamp(0.45, 1.0)
        } else {
            1.0
        };
        let [flw, alw, arw, frw] = z.each_ref().map(|l| zspan(l, eff_gap, ws));
        let dg = |b: bool| sel(b, DIV, 0.0);
        let lw = flw + dg(flw > 0.0) + ss_w + dg(alw > 0.0) + alw;
        let rw_r = dg(frw > 0.0 && (self.show_st || arw > 0.0));
        let rw = arw + dg(arw > 0.0 && self.show_st) + st_w + rw_r + frw;
        let sy = sel(
            self.edge == DockEdge::Top,
            vp.y + margin,
            vp.bottom() - thick - margin,
        );
        let (sr, lx, cx, rx, zones, mut divs) = self.resolve_h(vp, sy, avail, (lw, cw, rw));
        let rem_y = (sr.h - eff_ico).max(2.0);
        let cy = if rem_y < 10.0 {
            if self.edge == DockEdge::Top {
                sr.bottom() - eff_ico - rem_y * 0.34
            } else {
                sr.y + rem_y * 0.34
            }
        } else {
            sr.center_y() - eff_ico * 0.5
        };
        let (wy, wh) = (sr.y + 5.0, (sr.h - 10.0).max(24.0));
        let mut widgets = Vec::with_capacity(self.vm.dock_widget_slots.len());
        let (mut cur, wp) = (lx, (wy, wh, eff_gap, ws));
        place_zone(&z[0], ZONES[0], &mut cur, wp, &mut widgets);
        push_if(!z[0].is_empty(), &mut divs, &mut cur);
        let start = rf(cur, cy, eff_ico, eff_ico);
        let search = rf(start.right() + eff_gap, cy, eff_ico, eff_ico);
        cur = search.right();
        push_if(!z[1].is_empty(), &mut divs, &mut cur);
        place_zone(&z[1], ZONES[1], &mut cur, wp, &mut widgets);
        let (mut cc, ortho) = (cx, cy - self.style.icon_elevation_dip);
        let ctr = self.build_center(
            vis,
            tidy,
            sr,
            ortho,
            (eff_ico, eff_gap),
            &mut cc,
            Some(&mut divs),
        );
        let mut rc = rx;
        place_zone(&z[2], ZONES[2], &mut rc, wp, &mut widgets);
        push_if(!z[2].is_empty() && self.show_st, &mut divs, &mut rc);
        let status = sel(self.show_st, rf(rc, wy, st_w, wh), RectF::default());
        rc = sel(self.show_st, status.right(), rc);
        push_if(
            !z[3].is_empty() && (self.show_st || !z[2].is_empty()),
            &mut divs,
            &mut rc,
        );
        place_zone(&z[3], ZONES[3], &mut rc, wp, &mut widgets);
        self.build_out((sr, zones, divs), (start, search, status), ctr, widgets)
    }

    fn resolve_h(
        &self,
        vp: RectF,
        sy: f32,
        avail: f32,
        (lw, cw, rw): (f32, f32, f32),
    ) -> (RectF, f32, f32, f32, Vec<RectF>, Vec<f32>) {
        let [thick, _, _, pad, margin] = self.g;
        let (has_r, p2) = (rw > 0.5, pad * 2.0);
        match self.bar {
            DockBarLayout::FullWidth => {
                let sr = rf(vp.x, sy, vp.w, thick);
                let (lx, rx) = (sr.x + pad + 4.0, sr.right() - pad - 4.0 - rw);
                let min_c = lx + lw + DIV;
                let max_c = sel(has_r, rx - DIV - cw, sr.right() - pad - cw).max(min_c);
                let cx = (sr.center_x() - cw * 0.5).clamp(min_c, max_c);
                let mut d = vec![(lx + lw + cx) * 0.5];
                if has_r {
                    d.push((cx + cw + rx) * 0.5);
                }
                (sr, lx, cx, rx, vec![sr], d)
            }
            DockBarLayout::Unified => {
                let w = (lw + DIV + cw + sel(has_r, DIV + rw, 0.0) + p2 + 8.0)
                    .clamp(220.0, avail.max(220.0));
                let sr = rf(vp.center_x() - w * 0.5, sy, w, thick);
                let (lx, cx) = (sr.x + pad + 4.0, sr.x + pad + 4.0 + lw + DIV);
                let mut d = vec![lx + lw + DIV * 0.5];
                if has_r {
                    d.push(cx + cw + DIV * 0.5);
                }
                (sr, lx, cx, cx + cw + DIV, vec![sr], d)
            }
            DockBarLayout::Split3Zone => {
                let arc = self.style.id == "arc-split";
                let mut ws = if arc {
                    vec![p2 + lw + DIV + cw + 4.0]
                } else {
                    vec![p2 + lw + 4.0, p2 + cw + 4.0]
                };
                if has_r {
                    ws.push(p2 + rw + 4.0);
                }
                let tot = ws.iter().sum::<f32>() + ISL * ws.len().saturating_sub(1) as f32;
                let mut x = (vp.center_x() - tot * 0.5).max(vp.x + margin);
                let x0 = x;
                let zs: Vec<RectF> = ws
                    .into_iter()
                    .map(|w| {
                        let r = rf(x, sy, w, thick);
                        x = r.right() + ISL;
                        r
                    })
                    .collect();
                let (sr, lx) = (rf(x0, sy, tot, thick), zs[0].x + pad + 2.0);
                let rx_of = |i: usize| zs.get(i).map_or(zs[i - 1].right(), |z| z.x + pad + 2.0);
                if arc {
                    (
                        sr,
                        lx,
                        lx + lw + DIV,
                        rx_of(1),
                        zs,
                        vec![lx + lw + DIV * 0.5],
                    )
                } else {
                    (sr, lx, zs[1].x + pad + 2.0, rx_of(2), zs, Vec::new())
                }
            }
        }
    }

    fn compute_v(
        &self,
        vp: RectF,
        vis: &[usize],
        tidy: &[(TidyCategory, usize)],
    ) -> DockComputedLayout {
        let [thick, ico, gap, pad, margin] = self.g;
        let has_batt = self.vm.metrics.battery_present;
        let st_h = sel(
            self.show_st,
            sel(
                self.tray_only,
                sel(has_batt, 74.0, 62.0),
                sel(has_batt, 108.0, 96.0),
            ),
            0.0,
        );
        let n_items = vis.len() + self.vm.dock_folders.len();
        let n_w = self.vm.dock_widget_slots.len() as f32;
        let max_v = (vp.h - margin * 2.0).max(thick * 2.0);
        let icon_units = 2 + n_items;
        let v_fixed = pad * 2.0 + st_h + tidy.len() as f32 * 24.0;
        let v_gaps = (2.5 + n_items as f32 + tidy.len() as f32) * gap;
        let v_need = v_fixed + icon_units as f32 * ico + v_gaps;
        let (eff_ico, eff_gap) = if icon_units > 0 && v_need > max_v {
            let budget = (max_v - v_fixed).max(icon_units as f32 * 22.0);
            let scale_fit = (budget / (icon_units as f32 * ico + v_gaps).max(1.0)).clamp(0.35, 1.0);
            (
                (ico * scale_fit).clamp(22.0, ico),
                (gap * scale_fit).clamp(3.0, gap),
            )
        } else {
            (ico, gap)
        };
        let wh = eff_ico.min(34.0);
        let raw = pad * 2.0
            + eff_ico * 2.0
            + eff_gap * 2.5
            + n_items as f32 * (eff_ico + eff_gap)
            + st_h
            + n_w * (wh + eff_gap)
            + tidy.len() as f32 * (24.0 + eff_gap);
        let full = self.bar == DockBarLayout::FullWidth;
        let clamped = raw.clamp(thick * 2.0, max_v);
        let (h, y) = if full {
            (vp.h, vp.y)
        } else {
            (clamped, vp.center_y() - clamped * 0.5)
        };
        let x = if self.edge == DockEdge::Left {
            vp.x + margin
        } else {
            vp.right() - thick - margin
        };
        let sr = rf(x, y, thick, h);
        let rem_x = (sr.w - eff_ico).max(2.0);
        let cx = if rem_x < 10.0 {
            if self.edge == DockEdge::Left {
                sr.right() - eff_ico - rem_x * 0.34
            } else {
                sr.x + rem_x * 0.34
            }
        } else {
            sr.center_x() - eff_ico * 0.5
        };
        let start = rf(cx, sr.y + pad, eff_ico, eff_ico);
        let search = rf(cx, start.bottom() + eff_gap, eff_ico, eff_ico);
        let st_box = rf(sr.x + 4.0, sr.bottom() - pad - st_h, sr.w - 8.0, st_h);
        let status = sel(self.show_st, st_box, RectF::default());
        let mut cur = search.bottom() + eff_gap * 1.5;
        let ctr = self.build_center(vis, tidy, sr, cx, (eff_ico, eff_gap), &mut cur, None);
        let mut widgets = Vec::new();
        for (i, w) in self.vm.dock_widget_slots.iter().enumerate() {
            if self.show_st && cur + wh > status.y - 4.0 {
                break;
            }
            let b = rf(sr.x + 4.0, cur, sr.w - 8.0, wh);
            cur = b.bottom() + eff_gap;
            widgets.push(DockWidgetHitSlot::from_view(
                i,
                w,
                DockWidgetZone::from_str_zone(&w.zone),
                b,
            ));
        }
        let sh = (sr, vec![sr], Vec::new());
        self.build_out(sh, (start, search, status), ctr, widgets)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_center(
        &self,
        vis: &[usize],
        tidy: &[(TidyCategory, usize)],
        sr: RectF,
        ortho: f32,
        (ico, gap): (f32, f32),
        cur: &mut f32,
        divs: Option<&mut Vec<f32>>,
    ) -> Ctr {
        let v = self.edge.is_vertical();
        let next = |r: RectF| sel(v, r.bottom(), r.right()) + gap;
        let th: Vec<_> = tidy
            .iter()
            .enumerate()
            .map(|(i, &(category, count))| {
                let rect = if v {
                    rf(sr.x + 6.0, *cur, sr.w - 12.0, 24.0)
                } else {
                    rf(*cur, sr.center_y() - 13.0, 28.0, 26.0)
                };
                *cur = next(rect);
                let node_id = NodeId(3_000 + i as u64);
                let collapsed = self.st.collapsed_tidy.contains(&category);
                TidyHeaderSlot {
                    category,
                    node_id,
                    rect,
                    collapsed,
                    count,
                }
            })
            .collect();
        let hs = self
            .vm
            .preferences
            .dock_hover_style
            .trim()
            .to_ascii_lowercase();
        let apps: Vec<_> = vis
            .iter()
            .enumerate()
            .filter_map(|(i, &app_index)| {
                let app = self.vm.dock_apps.get(app_index)?;
                let base_rect = sel(v, rf(ortho, *cur, ico, ico), rf(*cur, ortho, ico, ico));
                *cur = next(base_rect);
                let scale = self.st.current_item_scale(i);
                let visual_rect = dock_item_visual_rect(base_rect, ico, scale, self.edge, &hs, i);
                let node_id = NodeId(1_000 + app_index as u64);
                let group_key = app.group.group_key.clone();
                Some(DockAppSlot {
                    app_index,
                    node_id,
                    base_rect,
                    visual_rect,
                    scale,
                    group_key,
                })
            })
            .collect();
        if let Some(dv) = divs {
            if !apps.is_empty() {
                *cur -= gap;
            }
            let sep = !self.vm.dock_folders.is_empty() && (!apps.is_empty() || !th.is_empty());
            push_if(sep, dv, cur);
        }
        let flds: Vec<_> = self
            .vm
            .dock_folders
            .iter()
            .enumerate()
            .map(|(folder_index, f)| {
                let rect = sel(v, rf(ortho, *cur, ico, ico), rf(*cur, ortho, ico, ico));
                *cur = next(rect);
                let node_id = NodeId(NODE_FOLDER_STACK_BASE + folder_index as u64);
                let (path, label) = (f.path.clone(), f.label.clone());
                DockFolderSlot {
                    folder_index,
                    node_id,
                    path,
                    label,
                    rect,
                }
            })
            .collect();
        (th, apps, flds)
    }

    fn build_out(
        &self,
        (shell_rect, zone_rects, divider_positions): (RectF, Vec<RectF>, Vec<f32>),
        (start_rect, search_rect, status_rect): (RectF, RectF, RectF),
        (tidy_headers, app_slots, folder_slots): Ctr,
        widget_slots: Vec<DockWidgetHitSlot>,
    ) -> DockComputedLayout {
        let (tray_chevron_rect, control_center_rect, clock_rect) = split_status_cluster_rects(
            status_rect,
            self.tray_only,
            self.vm.metrics.battery_present,
            self.edge.is_vertical(),
        );
        DockComputedLayout {
            edge: self.edge,
            bar_layout: self.bar,
            style: self.style,
            shell_rect,
            zone_rects,
            divider_positions,
            start_rect,
            search_rect,
            status_rect,
            tray_chevron_rect,
            control_center_rect,
            clock_rect,
            status_tray_only: self.tray_only,
            app_slots,
            folder_slots,
            tidy_headers,
            widget_slots,
        }
    }
}

fn place_zone(
    items: &ZList<'_>,
    zn: DockWidgetZone,
    cur: &mut f32,
    (y, h, gap, sc): (f32, f32, f32, f32),
    out: &mut Vec<DockWidgetHitSlot>,
) {
    for (pos, &(idx, s)) in items.iter().enumerate() {
        let b = rf(*cur, y, (s.width_dip.clamp(36.0, 220.0) * sc).max(34.0), h);
        out.push(DockWidgetHitSlot::from_view(idx, s, zn, b));
        *cur = b.right() + sel(pos + 1 < items.len(), gap, 0.0);
    }
}

fn collect_zone(slots: &[DockWidgetSlotView], zn: DockWidgetZone) -> ZList<'_> {
    slots
        .iter()
        .enumerate()
        .filter(|(_, s)| DockWidgetZone::from_str_zone(&s.zone) == zn)
        .collect()
}
fn zspan(items: &ZList<'_>, gap: f32, sc: f32) -> f32 {
    let f = |(_, s): &(usize, &DockWidgetSlotView)| (s.width_dip.clamp(36.0, 220.0) * sc).max(34.0);
    sel(
        items.is_empty(),
        0.0,
        items.iter().map(f).sum::<f32>() + gap * items.len().saturating_sub(1) as f32,
    )
}
fn span(n: usize, sz: f32, gap: f32) -> f32 {
    sel(
        n == 0,
        0.0,
        n as f32 * sz + n.saturating_sub(1) as f32 * gap,
    )
}
fn push_if(cond: bool, divs: &mut Vec<f32>, cur: &mut f32) {
    if cond {
        divs.push(*cur + DIV * 0.5);
        *cur += DIV;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::DockAppView;
    use aurora_core::{DockAppGroup, ShellRuntimePreferences};

    fn mk_apps(n: usize) -> Vec<DockAppView> {
        (0..n)
            .map(|i| DockAppView {
                group: DockAppGroup {
                    group_key: format!("app-{i}"),
                    display_name: format!("Uygulama {i}"),
                    executable_path: format!("C:\\app{i}.exe"),
                    is_pinned: true,
                    pin_id: None,
                    has_active: false,
                    needs_attention: false,
                    progress_percent: None,
                    aumid: None,
                    audio_pid: None,
                    audio_volume: None,
                    audio_muted: false,
                    windows: Vec::new(),
                },
                icon_key: format!("app-{i}"),
                icon_look_override: None,
                unread: crate::snapshot::UnreadBadgeInfo::default(),
                presence: None,
                has_jump_list: false,
            })
            .collect()
    }

    #[test]
    fn dock_layout_scales_icons_inside_fixed_bar_and_fits_narrow_viewports() {
        let vp = RectF::new(0.0, 0.0, 1920.0, 160.0);
        let mut prev_ico = 0.0_f32;
        for pct in [44, 50, 66, 78, 90, 92] {
            let vm = ShellViewModel {
                preferences: ShellRuntimePreferences {
                    shell_architecture: "tahoe-glass".into(),
                    dock_density: "Standard".into(),
                    dock_icon_size_percent: pct,
                    dock_bar_layout: "Unified".into(),
                    ..Default::default()
                },
                dock_apps: mk_apps(5),
                ..Default::default()
            };
            let lay = compute_dock_layout(vp, &vm, &DockState::new());
            assert!(
                (lay.shell_rect.h - 52.0).abs() < 0.01,
                "shell height must stay fixed at 52.0 for pct={pct}, got {}",
                lay.shell_rect.h
            );
            assert!((lay.start_rect.w - lay.app_slots[0].base_rect.w).abs() < 0.01);
            assert!(
                lay.start_rect.w > prev_ico,
                "expected monotonic icon for pct={pct}: {} <= {prev_ico}",
                lay.start_rect.w
            );
            assert!(lay.start_rect.w <= lay.shell_rect.h - 4.0 + 0.01);
            prev_ico = lay.start_rect.w;
        }

        let narrow_vp = RectF::new(0.0, 0.0, 960.0, 160.0);
        let crowded = ShellViewModel {
            preferences: ShellRuntimePreferences {
                shell_architecture: "tahoe-glass".into(),
                dock_icon_size_percent: 92,
                dock_bar_layout: "FullWidth".into(),
                ..Default::default()
            },
            dock_apps: mk_apps(22),
            ..Default::default()
        };
        let clay = compute_dock_layout(narrow_vp, &crowded, &DockState::new());
        assert!((clay.shell_rect.h - 52.0).abs() < 0.01);
        assert!(clay.app_slots[0].base_rect.w < 48.0);
        assert!(clay.app_slots[0].base_rect.w >= 22.0);
        if let Some(last) = clay.app_slots.last() {
            assert!(
                last.base_rect.right() <= narrow_vp.right() + 1.0,
                "last icon clipped: {} > {}",
                last.base_rect.right(),
                narrow_vp.right()
            );
        }

        let v_vp = RectF::new(0.0, 0.0, 160.0, 620.0);
        let v_vm = ShellViewModel {
            preferences: ShellRuntimePreferences {
                dock_edge: "Left".into(),
                dock_icon_size_percent: 90,
                dock_bar_layout: "Unified".into(),
                ..Default::default()
            },
            dock_apps: mk_apps(14),
            ..Default::default()
        };
        let vlay = compute_dock_layout(v_vp, &v_vm, &DockState::new());
        assert!((vlay.shell_rect.w - 52.0).abs() < 0.01);
        assert!(vlay.app_slots[0].base_rect.w < 47.0);
        assert!(vlay.app_slots[0].base_rect.w >= 22.0);
        assert!(vlay.shell_rect.bottom() <= v_vp.bottom() + 1.0);
    }
}
