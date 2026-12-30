//! Pure Native Multi-Window Hover Hubs supporting all 4 canonical layouts (`cards`, `fan3d`,
//! `dendritic`, `radial`) with exact physical-pixel `DwmThumbnailSlot` coordinates for live
//! `DwmRegisterThumbnail` previews and complete per-window actions.

use aurora_core::{AppWindowEntry, Color, ColorMode, PhysicalRect, ShellRuntimePreferences};
use aurora_design::{IconLook, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrame, LayoutFrameBuilder,
    LayoutNode, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

pub use crate::dock_events::{window_hub_action, window_hub_hovered_hwnd};
use crate::icon_draw::draw_atlas_icon_with_fallback;
use crate::snapshot::DockAppView;
pub use crate::snapshot::WindowHubStyle;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::{pick as sel, rf};

pub const WINDOW_HUB_CARD_BASE: u64 = 8_000;
pub const WINDOW_HUB_CARD_STRIDE: u64 = 8;
pub const NODE_WINDOW_HUB_NEW_WINDOW: NodeId = NodeId(8_901);
pub const NODE_WINDOW_HUB_CLOSE_ALL: NodeId = NodeId(8_902);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DwmThumbnailSlot {
    pub hwnd: isize,
    pub card_rect_dip: RectF,
    pub preview_rect_dip: RectF,
    pub preview_rect_px: PhysicalRect,
    pub jump_rect_dip: RectF,
    pub minimize_rect_dip: RectF,
    pub maximize_rect_dip: RectF,
    pub close_rect_dip: RectF,
    pub opacity: u8,
}

#[derive(Debug, Clone)]
pub struct WindowHubLayout {
    pub style: WindowHubStyle,
    pub shell_rect: RectF,
    pub anchor_dip: (f32, f32),
    pub slots: Vec<DwmThumbnailSlot>,
    pub new_window_rect_dip: RectF,
    pub close_all_rect_dip: RectF,
}

/// Computes exact DIP and physical-pixel thumbnail slot geometry for all 4 hub styles.
pub fn compute_window_hub_layout(
    style: WindowHubStyle,
    windows: &[AppWindowEntry],
    anchor: (f32, f32),
    vp: RectF,
    dpi_scale: f32,
) -> WindowHubLayout {
    let (scale, n, z) = (dpi_scale.max(1.0), windows.len().min(6), RectF::default());
    if n == 0 {
        return WindowHubLayout {
            style,
            shell_rect: z,
            anchor_dip: anchor,
            slots: Vec::new(),
            new_window_rect_dip: z,
            close_all_rect_dip: z,
        };
    }
    let (fh, pad) = (30.0_f32, 10.0_f32);
    let (bw, bh, rg) = match style {
        WindowHubStyle::Dendritic => (196.0_f32, 132.0_f32, 10.0_f32),
        WindowHubStyle::Fan3D => (190.0, 132.0, 4.0),
        WindowHubStyle::Cards => (202.0, 134.0, 10.0),
        WindowHubStyle::Radial => (176.0, 118.0, 10.0),
    };
    let ch = bh.min((vp.h - pad * 2.0 - fh - 10.0).clamp(96.0, 142.0));
    let avail = (vp.w - pad * 2.0 - 8.0).max(160.0);
    let gaps = rg.max(0.0) * (n.saturating_sub(1)) as f32;
    let fit_w = ((avail - gaps) / n as f32).clamp(124.0, bw);
    let cw = sel(
        n <= 1,
        bw.min(avail),
        sel(bw * n as f32 + gaps > avail, fit_w, bw),
    );
    let (x0, y0) = (vp.x + pad + 4.0, vp.y + pad + 2.0);
    let (x1, y1) = (
        (vp.right() - pad - 4.0).max(x0 + cw),
        (vp.bottom() - pad - fh - 4.0).max(y0 + ch),
    );
    let rects = layout_cards(style, n, anchor, (cw, ch, rg, avail, fh), (x0, x1, y0, y1));
    let bb = bbox(&rects);
    let sw = (bb.w + pad * 2.0).max(248.0).min(vp.w - 4.0);
    let sx = (bb.center_x() - sw * 0.5).clamp(vp.x + 2.0, (vp.right() - sw - 2.0).max(vp.x + 2.0));
    let sy = (bb.y - pad).max(vp.y + 2.0);
    let sh = (bb.bottom() - sy + fh + pad).min((vp.bottom() - sy - 2.0).max(ch + fh));
    let (sr, fy) = (rf(sx, sy, sw, sh), sy + sh - fh + 4.0);
    let slots = windows
        .iter()
        .take(n)
        .zip(rects)
        .map(|(w, c)| {
            let pv = rf(
                c.x + 7.0,
                c.y + 28.0,
                (c.w - 14.0).max(20.0),
                (c.h - 35.0).max(20.0),
            );
            let by = c.y + 5.0;
            let (cl, mx) = (
                rf(c.right() - 23.0, by, 18.0, 18.0),
                rf(c.right() - 43.0, by, 18.0, 18.0),
            );
            let (mn, jp) = (
                rf(c.right() - 63.0, by, 18.0, 18.0),
                rf(c.right() - 83.0, by, 18.0, 18.0),
            );
            DwmThumbnailSlot {
                hwnd: w.hwnd,
                card_rect_dip: c,
                preview_rect_dip: pv,
                preview_rect_px: pv.to_physical_rect(scale),
                jump_rect_dip: jp,
                minimize_rect_dip: mn,
                maximize_rect_dip: mx,
                close_rect_dip: cl,
                opacity: sel(w.is_minimized, 215, 255),
            }
        })
        .collect();
    WindowHubLayout {
        style,
        shell_rect: sr,
        anchor_dip: anchor,
        slots,
        new_window_rect_dip: rf(sr.x + 10.0, fy, 114.0, 22.0),
        close_all_rect_dip: rf(sr.right() - 114.0, fy, 104.0, 22.0),
    }
}

fn layout_cards(
    style: WindowHubStyle,
    n: usize,
    anchor: (f32, f32),
    (cw, ch, gap, avail, fh): (f32, f32, f32, f32, f32),
    (x0, x1, y0, y1): (f32, f32, f32, f32),
) -> Vec<RectF> {
    let (max_y, max_x) = ((y1 - ch).max(y0), (x1 - cw).max(x0));
    let mut out = Vec::with_capacity(n);
    if style == WindowHubStyle::Radial {
        let rx = ((avail - cw) * 0.48).clamp(48.0, 188.0);
        let ry = ((y1 - y0 - ch) * 0.85).clamp(10.0, 52.0);
        let cx = anchor
            .0
            .clamp(x0 + rx + cw * 0.5, (x1 - rx - cw * 0.5).max(x0 + cw * 0.5));
        let bot = (anchor.1 - fh - 24.0).clamp(y0 + ch + ry, y1);
        let (a0, a1) = (-std::f32::consts::PI * 0.86, -std::f32::consts::PI * 0.14);
        for i in 0..n {
            let ang = a0 + (a1 - a0) * sel(n == 1, 0.5, i as f32 / (n.max(2) - 1) as f32);
            let px = (cx + ang.cos() * rx - cw * 0.5).clamp(x0, max_x);
            let py = (bot - ch + (ang.sin() + 0.42) * ry).clamp(y0, max_y);
            out.push(rf(px, py, cw, ch));
        }
        return out;
    }
    let (step, tot) = (cw + gap, cw + (cw + gap) * (n.saturating_sub(1) as f32));
    let sx = (anchor.0 - tot * 0.5).clamp(x0, (x1 - tot).max(x0));
    let (mid, room) = ((n as f32 - 1.0) * 0.5, (y1 - y0 - ch).max(0.0));
    let arch = match style {
        WindowHubStyle::Fan3D => 10.0_f32.min(room),
        WindowHubStyle::Dendritic => 5.0_f32.min(room),
        _ => 0.0,
    };
    let by = (anchor.1 - ch - fh - 26.0).clamp(y0, (max_y - arch).max(y0));
    for i in 0..n {
        let norm = sel(mid > 0.01, (i as f32 - mid).abs() / mid.max(0.01), 0.0);
        out.push(rf(
            sx + i as f32 * step,
            (by + norm * arch).clamp(y0, max_y),
            cw,
            ch,
        ));
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn render_window_hub(
    p: &Painter<'_>,
    style: WindowHubStyle,
    app_name: &str,
    windows: &[AppWindowEntry],
    anchor: (f32, f32),
    vp: RectF,
    dpi: f32,
    rev: u64,
    tok: u64,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    tc: &mut TextLayoutCache,
) -> (LayoutFrame, WindowHubLayout) {
    let prefs = ShellRuntimePreferences::default();
    let b = LayoutFrame::builder(rev, tok, vp, dpi);
    let ctx = HubCtx {
        p,
        t,
        dpi,
        tc,
        tok,
        hov,
        b,
    };
    ctx.render(style, app_name, windows, None, &prefs, anchor, vp)
}

#[allow(clippy::too_many_arguments)]
pub fn render_window_hub_with_icons(
    p: &Painter<'_>,
    style: WindowHubStyle,
    app: &DockAppView,
    look: IconLook,
    prefs: &ShellRuntimePreferences,
    anchor: (f32, f32),
    vp: RectF,
    dpi: f32,
    rev: u64,
    tok: u64,
    hov: Option<NodeId>,
    t: &ThemeSnapshot,
    atlas: &mut IconAtlas,
    dev_gen: u64,
    tc: &mut TextLayoutCache,
) -> (LayoutFrame, WindowHubLayout) {
    let b = LayoutFrame::builder(rev, tok, vp, dpi);
    let src = Some((app, look, atlas, dev_gen));
    let ctx = HubCtx {
        p,
        t,
        dpi,
        tc,
        tok,
        hov,
        b,
    };
    let (name, wins) = (&app.group.display_name, &app.group.windows);
    ctx.render(style, name, wins, src, prefs, anchor, vp)
}

type IconSrc<'a> = (&'a DockAppView, IconLook, &'a mut IconAtlas, u64);

struct HubCtx<'a, 'b> {
    p: &'a Painter<'b>,
    t: &'a ThemeSnapshot,
    dpi: f32,
    tc: &'a mut TextLayoutCache,
    tok: u64,
    hov: Option<NodeId>,
    b: LayoutFrameBuilder,
}

impl HubCtx<'_, '_> {
    fn txt(&mut self, s: &str, r: RectF, role: TypeRole, col: Color, align: TextAlign) {
        self.p
            .draw_text_role(s, r, role, col, align, true, false, self.dpi, self.tc);
    }

    fn push(
        &mut self,
        id: NodeId,
        bounds: RectF,
        (z, ord): (i32, Option<u32>),
        action: HitAction,
        a11y: A11yNode,
        tip: &str,
    ) {
        self.b.push_node(LayoutNode {
            id,
            bounds,
            clip: None,
            z_index: z,
            interactive: true,
            focusable: true,
            focus_order: ord,
            action,
            a11y,
            tooltip: Some(tip.into()),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render(
        mut self,
        style: WindowHubStyle,
        app_name: &str,
        wins: &[AppWindowEntry],
        mut ico: Option<IconSrc<'_>>,
        prefs: &ShellRuntimePreferences,
        anchor: (f32, f32),
        vp: RectF,
    ) -> (LayoutFrame, WindowHubLayout) {
        let hub = compute_window_hub_layout(style, wins, anchor, vp, self.dpi);
        if hub.slots.is_empty() {
            return (self.b.build(), hub);
        }
        let rad = SurfaceRadii::for_flyout();
        let mat = resolve_surface_material(MaterialKind::FrostedMica, self.t, prefs);
        let sr = hub.shell_rect;
        self.b.push_opaque_shell(sr);
        self.p
            .draw_crystal_surface(sr, rad.outer, self.t, &mat, true);
        self.ornaments(style, &hub, rad.card);
        for (i, (w, s)) in wins.iter().zip(hub.slots.iter()).enumerate() {
            self.card(i, w, s, app_name, rad, ico.as_mut());
        }
        let dy = sr.bottom() - 30.0;
        self.p
            .draw_hairline_divider(sr.x + 10.0, dy, sr.right() - 10.0, dy, self.t, self.dpi);
        let (nw, ca) = (hub.new_window_rect_dip, hub.close_all_rect_dip);
        self.footer(nw, "+ Yeni Pencere", NODE_WINDOW_HUB_NEW_WINDOW, false);
        self.footer(ca, "Tümünü Kapat", NODE_WINDOW_HUB_CLOSE_ALL, true);
        (self.b.build(), hub)
    }

    fn ornaments(&self, style: WindowHubStyle, hub: &WindowHubLayout, cr: f32) {
        let (p, sr, acc) = (self.p, hub.shell_rect, self.t.accent_primary);
        match style {
            WindowHubStyle::Dendritic => {
                let (rx, ry, lc) = (sr.center_x(), sr.bottom() - 32.0, acc.with_alpha(0.45));
                p.fill_circle(rx, ry, 3.2, acc.with_alpha(0.75));
                for s in &hub.slots {
                    let c = s.card_rect_dip;
                    p.draw_line(rx, ry, c.center_x(), c.bottom(), lc, 1.4, false);
                }
            }
            WindowHubStyle::Radial => {
                p.stroke_circle(
                    sr.center_x(),
                    sr.bottom() + 26.0,
                    sr.w * 0.36,
                    acc.with_alpha(0.18),
                    1.2,
                    true,
                );
            }
            WindowHubStyle::Fan3D => {
                for s in &hub.slots {
                    p.draw_soft_shadow(s.card_rect_dip, cr, 0.45, 4.0, 6.0);
                }
            }
            WindowHubStyle::Cards => {}
        }
    }

    fn card(
        &mut self,
        i: usize,
        w: &AppWindowEntry,
        s: &DwmThumbnailSlot,
        app: &str,
        rad: SurfaceRadii,
        mut ico: Option<&mut IconSrc<'_>>,
    ) {
        let (p, t, light) = (self.p, self.t, self.t.color_mode == ColorMode::Light);
        let base = WINDOW_HUB_CARD_BASE + i as u64 * WINDOW_HUB_CARD_STRIDE;
        let ids = [0, 1, 2, 3, 4].map(|o| NodeId(base + o));
        let (hov, cr) = (self.hov == Some(ids[0]), s.card_rect_dip);
        let bg = if t.is_high_contrast {
            t.surface1
        } else if hov {
            t.surface_elevated
                .lerp(Color::WHITE, sel(light, 0.24, 0.06))
        } else if w.is_active {
            t.surface_elevated
                .lerp(t.accent_primary, sel(light, 0.08, 0.10))
        } else {
            t.surface_elevated.with_alpha(sel(light, 0.62, 0.44))
        };
        let rim = if t.is_high_contrast {
            sel(hov || w.is_active, t.focus_indicator, t.border_strong)
        } else if hov || w.is_active {
            t.accent_primary.with_alpha(0.46)
        } else {
            sel(light, Color::BLACK, Color::WHITE).with_alpha(0.08)
        };
        if hov && !t.is_high_contrast {
            p.draw_soft_shadow(cr, rad.card, 0.26, 2.5, 5.0);
        }
        p.fill_rounded_rect(cr, rad.card, bg);
        p.stroke_rounded_rect(cr, rad.card, rim, 0.85, false);
        if !t.is_high_contrast {
            let hl = Color::WHITE.with_alpha(sel(light, 0.65, 0.14));
            p.draw_line(
                cr.x + rad.card,
                cr.y + 0.75,
                cr.right() - rad.card,
                cr.y + 0.75,
                hl,
                0.75,
                false,
            );
        }
        let ir = rf(cr.x + 8.0, cr.y + 6.0, 16.0, 16.0);
        if !draw_hub_icon(p, t, ir, ico.as_deref_mut()) {
            p.draw_icon(
                IconKind::Monitor,
                ir.center_x(),
                ir.center_y(),
                12.0,
                t.accent_primary,
            );
        }
        let title = sel(w.title.is_empty(), app, w.title.as_str());
        let tr = rf(
            ir.right() + 6.0,
            cr.y + 5.0,
            (s.jump_rect_dip.x - ir.right() - 8.0).max(20.0),
            18.0,
        );
        self.txt(
            title,
            tr,
            TypeRole::ChipPrimary,
            t.text_primary,
            TextAlign::Left,
        );
        self.micro(s.jump_rect_dip, None, ids[4], false);
        self.micro(s.minimize_rect_dip, Some(IconKind::Minimize), ids[2], false);
        self.micro(s.maximize_rect_dip, Some(IconKind::Maximize), ids[3], false);
        self.micro(s.close_rect_dip, Some(IconKind::Close), ids[1], true);
        let (pv, fb_r) = draw_wireframe_preview(
            p,
            s.preview_rect_dip,
            rad.control,
            hov || w.is_active,
            w.is_minimized,
            t,
            light,
        );
        if !draw_hub_icon(p, t, fb_r, ico) {
            let ic = sel(light, Color::BLACK, Color::WHITE).with_alpha(0.38);
            p.draw_icon(
                IconKind::Monitor,
                fb_r.center_x(),
                fb_r.center_y(),
                13.0,
                ic,
            );
        }
        if w.is_minimized {
            let mb = rf(pv.x + 7.0, pv.bottom() - 20.0, 96.0, 14.0);
            p.fill_rounded_rect(mb, 7.0, Color::BLACK.with_alpha(sel(light, 0.60, 0.56)));
            self.txt(
                "Simge Durumunda",
                mb,
                TypeRole::MicroBadge,
                Color::WHITE.with_alpha(0.86),
                TextAlign::Center,
            );
        }

        let ca = A11yNode::new(A11yRole::ListItem, title, self.tok).with_state(A11yState {
            selected: w.is_active,
            ..Default::default()
        });
        let (cz, act0) = (10 + i as i32 * 2, HitAction::Invoke(ids[0].0));
        self.push(ids[0], cr, (cz, Some(10 + i as u32)), act0, ca, title);
        for (nid, r, tag, tip) in [
            (ids[1], s.close_rect_dip, 1u32, "Pencereyi Kapat"),
            (ids[2], s.minimize_rect_dip, 2, "Simge Durumuna Küçült"),
            (ids[3], s.maximize_rect_dip, 3, "Ekranı Kapla / Geri Yükle"),
            (ids[4], s.jump_rect_dip, 4, "Atlama Listesi"),
        ] {
            let a = A11yNode::new(A11yRole::Button, format!("{title} — {tip}"), self.tok);
            let act = HitAction::Custom {
                tag,
                id: w.hwnd as u64,
            };
            self.push(nid, r.outset(1.0, 1.0), (cz + 1, None), act, a, tip);
        }
    }

    fn hover_ink(&self, r: RectF, rad: f32, nid: NodeId, danger: bool, accent: bool) -> Color {
        let (t, hov) = (self.t, self.hov == Some(nid));
        let coral = Color::from_hex("#FB7185");
        if hov {
            let bg = sel(danger, coral.with_alpha(0.24), t.control_hover);
            self.p.fill_rounded_rect(r, rad, bg);
        }
        let idle = sel(accent, t.accent_primary, t.text_secondary);
        sel(
            hov && danger,
            coral,
            sel(hov && !accent, t.text_primary, idle),
        )
    }
    fn micro(&self, r: RectF, ico: Option<IconKind>, nid: NodeId, danger: bool) {
        let (ink, cx, cy) = (
            self.hover_ink(r, 6.0, nid, danger, false),
            r.center_x(),
            r.center_y(),
        );
        if let Some(k) = ico {
            self.p.draw_icon(k, cx, cy, 9.2, ink);
        } else {
            for dx in [-3.4_f32, 0.0, 3.4] {
                self.p.fill_circle(cx + dx, cy, 1.15, ink);
            }
        }
    }
    fn footer(&mut self, r: RectF, lbl: &str, nid: NodeId, danger: bool) {
        let ink = self.hover_ink(r, 6.0, nid, danger, !danger);
        self.txt(lbl, r, TypeRole::ChipSecondary, ink, TextAlign::Center);
        let a = A11yNode::new(A11yRole::Button, lbl, self.tok);
        self.push(nid, r, (40, None), HitAction::Invoke(nid.0), a, lbl);
    }
}

fn draw_hub_icon(
    p: &Painter<'_>,
    t: &ThemeSnapshot,
    r: RectF,
    ico: Option<&mut IconSrc<'_>>,
) -> bool {
    ico.is_some_and(|(a, lk, atl, g)| {
        let ks = [
            a.icon_key.as_str(),
            a.group.group_key.as_str(),
            a.group.executable_path.as_str(),
        ];
        draw_atlas_icon_with_fallback(p, atl, *g, &ks, a.effective_icon_look(*lk), t, r)
    })
}

fn draw_wireframe_preview(
    p: &Painter<'_>,
    pv: RectF,
    rad: f32,
    hi: bool,
    is_min: bool,
    t: &ThemeSnapshot,
    light: bool,
) -> (RectF, RectF) {
    let bg = if t.is_high_contrast {
        t.surface_recessed
    } else {
        Color::from_hex(sel(light, "#E9EEF6", "#0E1421")).with_alpha(sel(light, 0.92, 0.86))
    };
    let ink = sel(light, Color::BLACK, Color::WHITE);
    let rim = if t.is_high_contrast {
        t.border_strong
    } else if hi {
        t.accent_primary.with_alpha(0.36)
    } else {
        ink.with_alpha(sel(light, 0.09, 0.07))
    };
    p.fill_rounded_rect(pv, rad, bg);
    p.stroke_rounded_rect(pv, rad, rim, 0.8, false);
    let (wf, bar) = (pv.inset(10.0, 9.0), ink.with_alpha(sel(light, 0.10, 0.12)));
    p.fill_rounded_rect(wf, 5.5, ink.with_alpha(0.042));
    p.stroke_rounded_rect(wf, 5.5, ink.with_alpha(0.115), 0.75, false);
    p.draw_line(
        wf.x + 1.0,
        wf.y + 11.0,
        wf.right() - 1.0,
        wf.y + 11.0,
        bar,
        0.75,
        false,
    );
    for (di, dx) in [6.0_f32, 11.0, 16.0].iter().enumerate() {
        p.fill_circle(
            wf.x + dx,
            wf.y + 5.5,
            1.5,
            ink.with_alpha(sel(di == 0, 0.34, 0.18)),
        );
    }
    p.fill_rounded_rect(
        rf(wf.x + 24.0, wf.y + 4.0, (wf.w * 0.36).max(16.0), 3.0),
        1.5,
        bar,
    );
    for (li, frac) in [0.68_f32, 0.48, 0.58, 0.36].iter().enumerate() {
        let ly = wf.y + 18.0 + li as f32 * 9.5;
        if ly + 4.0 < wf.bottom() - sel(is_min, 14.0, 4.0) {
            p.fill_rounded_rect(
                rf(wf.x + 8.0, ly, ((wf.w - 36.0) * frac).max(14.0), 3.2),
                1.6,
                bar,
            );
        }
    }
    let fb_r = rf(wf.right() - 27.0, wf.y + 17.0, 20.0, 20.0);
    p.fill_rounded_rect(fb_r.outset(4.0, 4.0), 7.0, ink.with_alpha(0.065));
    (pv, fb_r)
}

fn bbox(rects: &[RectF]) -> RectF {
    let Some(f) = rects.first() else {
        return RectF::default();
    };
    let (mut x0, mut y0, mut x1, mut y1) = (f.x, f.y, f.right(), f.bottom());
    for r in &rects[1..] {
        (x0, y0) = (x0.min(r.x), y0.min(r.y));
        (x1, y1) = (x1.max(r.right()), y1.max(r.bottom()));
    }
    rf(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::UiAction;

    fn sample_windows() -> Vec<AppWindowEntry> {
        (1..=4)
            .map(|i| AppWindowEntry {
                hwnd: i * 100,
                process_id: 1000,
                process_name: "code.exe".into(),
                executable_path: "code.exe".into(),
                title: format!("ProjectAurora — pencere {i}"),
                monitor_device_id: "DISPLAY1".into(),
                is_active: i == 1,
                is_minimized: i == 4,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            })
            .collect()
    }

    #[test]
    fn all_four_window_hubs_compute_non_empty_dwm_thumbnail_slots_and_actions() {
        let wins = sample_windows();
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        for style in WindowHubStyle::ALL {
            let lay = compute_window_hub_layout(style, &wins, (720.0, 840.0), vp, 1.5);
            assert_eq!(lay.slots.len(), 4);
            assert!(!lay.shell_rect.is_empty());
            for slot in &lay.slots {
                assert!(slot.preview_rect_px.width > 100 && slot.preview_rect_px.height > 60);
            }
            assert_eq!(lay.slots[3].opacity, 215);
            assert_eq!(
                window_hub_action(
                    NodeId(WINDOW_HUB_CARD_BASE),
                    "vscode",
                    &lay,
                    (100, 200),
                    1.5
                ),
                Some(UiAction::FocusWindow { hwnd: 100 })
            );
            assert_eq!(
                window_hub_action(
                    NodeId(WINDOW_HUB_CARD_BASE + 1),
                    "vscode",
                    &lay,
                    (100, 200),
                    1.5
                ),
                Some(UiAction::CloseWindow { hwnd: 100 })
            );
            assert_eq!(
                window_hub_action(
                    NodeId(WINDOW_HUB_CARD_BASE + 2),
                    "vscode",
                    &lay,
                    (100, 200),
                    1.5
                ),
                Some(UiAction::MinimizeWindow { hwnd: 100 })
            );
            assert_eq!(
                window_hub_action(
                    NodeId(WINDOW_HUB_CARD_BASE + 3),
                    "vscode",
                    &lay,
                    (100, 200),
                    1.5
                ),
                Some(UiAction::ToggleMaximizeWindow { hwnd: 100 })
            );
            assert!(
                matches!(window_hub_action(NodeId(WINDOW_HUB_CARD_BASE + 4), "vscode", &lay, (100, 200), 1.5), Some(UiAction::OpenAppContextMenu { ref group_key, .. }) if group_key == "vscode")
            );
            assert_eq!(
                window_hub_action(NODE_WINDOW_HUB_NEW_WINDOW, "vscode", &lay, (100, 200), 1.5),
                Some(UiAction::LaunchNewInstance {
                    group_key: "vscode".into()
                })
            );
            assert_eq!(
                window_hub_action(NODE_WINDOW_HUB_CLOSE_ALL, "vscode", &lay, (100, 200), 1.5),
                Some(UiAction::CloseAllAppWindows {
                    group_key: "vscode".into()
                })
            );
            assert_eq!(
                window_hub_hovered_hwnd(Some(NodeId(WINDOW_HUB_CARD_BASE + 8)), &lay),
                Some(200)
            );
        }
        let compact = RectF::new(0.0, 0.0, 680.0, 210.0);
        for style in WindowHubStyle::ALL {
            let lay = compute_window_hub_layout(style, &wins[..3], (340.0, 230.0), compact, 1.5);
            assert!(lay.shell_rect.x >= 0.0 && lay.shell_rect.y >= 0.0);
            assert!(lay.shell_rect.right() <= compact.right() + 0.5);
            assert!(lay.shell_rect.bottom() <= compact.bottom() + 0.5);
        }
    }

    #[test]
    fn opera_two_window_hub_card_center_hits_focus_window_and_micro_buttons_outrank_body() {
        use crate::anchor::AnchorRectPx;
        use crate::flyouts::{FlyoutKind, FlyoutSurface};
        use crate::focus::FocusManager;
        use crate::snapshot::{DockAppView, ShellViewModel};
        use aurora_core::{DockAppGroup, PhysicalRect};
        use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
        use aurora_render::{render_offscreen_to_png, GpuContext, IconAtlas};

        let gpu = GpuContext::new()
            .or_else(|_| GpuContext::new_warp())
            .expect("gpu");
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut atlas = IconAtlas::new();
        let mut tc = TextLayoutCache::new();

        let opera_windows = vec![
            AppWindowEntry {
                hwnd: 0x001A_4401,
                process_id: 4201,
                process_name: "opera.exe".into(),
                executable_path: r"C:\Apps\Opera\opera.exe".into(),
                title: "Opera GX — GitHub".into(),
                monitor_device_id: "DISPLAY1".into(),
                is_active: false,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
            AppWindowEntry {
                hwnd: 0x001A_4402,
                process_id: 4201,
                process_name: "opera.exe".into(),
                executable_path: r"C:\Apps\Opera\opera.exe".into(),
                title: "Opera GX — YouTube".into(),
                monitor_device_id: "DISPLAY1".into(),
                is_active: true,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
        ];

        let mut vm = ShellViewModel::default();
        vm.dock_apps.push(DockAppView {
            group: DockAppGroup {
                group_key: "opera".into(),
                display_name: "Opera GX".into(),
                executable_path: r"C:\Apps\Opera\opera.exe".into(),
                is_pinned: true,
                pin_id: Some("pin-opera".into()),
                has_active: true,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid: None,
                audio_volume: None,
                audio_muted: false,
                windows: opera_windows.clone(),
            },
            icon_key: "opera".into(),
            icon_look_override: None,
            unread: Default::default(),
            presence: None,
            has_jump_list: true,
        });

        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let anc = AnchorRectPx::new(720, 1012, 776, 1068);
        let tmp = std::env::temp_dir().join(format!("aurora_opera_hub_{}.png", std::process::id()));

        for style in WindowHubStyle::ALL {
            let mut flyout = FlyoutSurface::new();
            let win_px = flyout.open_anchored(
                FlyoutKind::WindowHub {
                    group_key: "opera".into(),
                    style,
                },
                anc,
                mon,
                crate::dock_layout::DockEdge::Bottom,
                1.0,
                &vm,
            );
            let mut frame = None;
            render_offscreen_to_png(
                &gpu,
                win_px.width as u32,
                win_px.height as u32,
                96.0,
                &tmp,
                |p, w, h| {
                    frame = Some(flyout.render(
                        p,
                        RectF::new(0.0, 0.0, w, h),
                        1.0,
                        1,
                        1,
                        &vm,
                        &theme,
                        &focus,
                        &mut atlas,
                        gpu.device_generation(),
                        &mut tc,
                    ));
                },
            )
            .expect("render opera hub");
            let frame = frame.expect("frame built");
            let hub = flyout.last_window_hub.clone().expect("hub layout");
            assert_eq!(hub.slots.len(), 2);

            for (idx, slot) in hub.slots.iter().enumerate() {
                let expected_card_id =
                    NodeId(WINDOW_HUB_CARD_BASE + idx as u64 * WINDOW_HUB_CARD_STRIDE);
                let expected_focus = Some(UiAction::FocusWindow { hwnd: slot.hwnd });

                // Exact center of card, center of thumbnail preview stage, and title bar left
                // must ALWAYS hit the card body and resolve to UiAction::FocusWindow { hwnd }.
                let sample_pts = [
                    (slot.card_rect_dip.center_x(), slot.card_rect_dip.center_y()),
                    (
                        slot.preview_rect_dip.center_x(),
                        slot.preview_rect_dip.center_y(),
                    ),
                    (slot.card_rect_dip.x + 32.0, slot.card_rect_dip.y + 14.0),
                ];
                for (px, py) in sample_pts {
                    let hit = frame
                        .hit_test(px, py)
                        .expect("card body must be hit-testable");
                    assert_eq!(
                        hit.id, expected_card_id,
                        "style={style:?} card={idx} pt=({px},{py}) hit wrong node"
                    );
                    assert_eq!(
                        flyout.resolve_panel_action(hit.id, &vm, (win_px.x, win_px.y), 1.0),
                        expected_focus
                    );
                }

                // Micro-buttons must have strictly higher z_index and resolve to their own actions.
                let card_z = frame
                    .node_by_id(expected_card_id)
                    .expect("card node")
                    .z_index;
                let close_hit = frame
                    .hit_test(
                        slot.close_rect_dip.center_x(),
                        slot.close_rect_dip.center_y(),
                    )
                    .expect("close button hit");
                assert!(close_hit.z_index > card_z);
                assert_eq!(
                    flyout.resolve_panel_action(close_hit.id, &vm, (win_px.x, win_px.y), 1.0),
                    Some(UiAction::CloseWindow { hwnd: slot.hwnd })
                );

                let min_hit = frame
                    .hit_test(
                        slot.minimize_rect_dip.center_x(),
                        slot.minimize_rect_dip.center_y(),
                    )
                    .expect("minimize button hit");
                assert!(min_hit.z_index > card_z);
                assert_eq!(
                    flyout.resolve_panel_action(min_hit.id, &vm, (win_px.x, win_px.y), 1.0),
                    Some(UiAction::MinimizeWindow { hwnd: slot.hwnd })
                );

                let max_hit = frame
                    .hit_test(
                        slot.maximize_rect_dip.center_x(),
                        slot.maximize_rect_dip.center_y(),
                    )
                    .expect("maximize button hit");
                assert!(max_hit.z_index > card_z);
                assert_eq!(
                    flyout.resolve_panel_action(max_hit.id, &vm, (win_px.x, win_px.y), 1.0),
                    Some(UiAction::ToggleMaximizeWindow { hwnd: slot.hwnd })
                );
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
}
