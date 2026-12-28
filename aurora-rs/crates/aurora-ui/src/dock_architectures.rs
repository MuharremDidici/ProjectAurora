//! Museum-grade Direct2D visual signatures for all 21 Project Aurora Dock architectures,
//! 3 bar layouts (`Split3Zone` / `Unified` / `FullWidth`), and bespoke per-icon chrome.

use aurora_core::{Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{DockStyleSpec, MaterialSpec, ThemeSnapshot};
use aurora_render::{Painter, RectF};

use crate::dock_layout::{DockBarLayout, DockComputedLayout, DockEdge};
use crate::surface_material::resolve_surface_material;

#[inline]
fn h(hex: &str) -> Color {
    Color::from_hex(hex)
}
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

struct Draw<'a, 'b> {
    p: &'a Painter<'b>,
    t: &'a ThemeSnapshot,
    l: bool,
}

impl<'a, 'b> Draw<'a, 'b> {
    fn pick(&self, light: &str, dark: &str) -> Color {
        h(sel(self.l, light, dark))
    }
    fn pick_a(&self, light: &str, dark: &str, a: f32) -> Color {
        self.pick(light, dark).with_alpha(a)
    }
    fn a(&self, light: f32, dark: f32) -> f32 {
        sel(self.l, light, dark)
    }
    fn w(&self, light: f32, dark: f32) -> Color {
        Color::WHITE.with_alpha(self.a(light, dark))
    }
    fn acc(&self, a: f32) -> Color {
        self.t.accent_primary.with_alpha(a)
    }
    fn ha(&self, hex: &str, a: f32) -> Color {
        h(hex).with_alpha(a)
    }
    fn fill(&self, r: RectF, rad: f32, c: Color) {
        self.p.fill_rounded_rect(r, rad, c);
    }
    fn rim(&self, r: RectF, rad: f32, c: Color, w: f32) {
        self.p.stroke_rounded_rect(r, rad, c, w, false);
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color) {
        self.p.fill_circle(x, y, r, c);
    }
    fn ring(&self, x: f32, y: f32, r: f32, c: Color, w: f32) {
        self.p.stroke_circle(x, y, r, c, w, false);
    }
    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, c: Color, w: f32) {
        self.p.draw_line(x1, y1, x2, y2, c, w, false);
    }
    fn hspan(&self, r: RectF, ins: f32, y: f32, c: Color, w: f32) {
        self.line(r.x + ins, y, r.right() - ins, y, c, w);
    }
    fn glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
        self.p.fill_radial_glow(cx, cy, rx, ry, c);
    }
    fn sheen(&self, r: RectF, rad: f32, a: f32) {
        let top = Color::WHITE.with_alpha(a);
        self.p
            .fill_linear_gradient_rounded(r, rad, top, Color::TRANSPARENT, true);
    }
    fn cry(&self, r: RectF, rad: f32, m: &MaterialSpec) {
        self.p.draw_crystal_surface(r, rad, self.t, m, true);
    }
    fn slab(&self, r: RectF, rad: f32, bg: Color, rim: Color) {
        self.p.draw_soft_shadow(r, rad, 0.60, 4.0, 8.0);
        self.fill(r, rad, bg);
        self.rim(r, rad, rim, 1.3);
    }
}

/// Returns `true` for architectures that render their own bespoke per-icon frame.
pub fn arch_has_bespoke_item_frame(arch_id: &str) -> bool {
    matches!(
        DockStyleSpec::canonical_id(arch_id),
        "keycap-deck" | "magnetic-beads" | "floating-cards" | "bento-bricks"
    )
}

/// Paints the Dock outer shell(s) using the bespoke visual signature of `lay.style.id`.
pub fn draw_architecture_shell(
    p: &Painter<'_>,
    lay: &DockComputedLayout,
    prefs: &ShellRuntimePreferences,
    t: &ThemeSnapshot,
    dpi: f32,
    inside: bool,
) {
    let style = lay.style;
    let arch = DockStyleSpec::canonical_id(style.id);
    let mat = resolve_surface_material(style.default_material, t, prefs);
    let min_dim = lay.shell_rect.h.min(lay.shell_rect.w);
    let base_rad = style.radii_for_height(min_dim).outer;
    let d = Draw {
        p,
        t,
        l: t.color_mode == ColorMode::Light,
    };

    if arch == "magnetic-beads" {
        return draw_magnetic(&d, lay);
    }
    if arch == "floating-cards" {
        for w in &lay.widget_slots {
            d.cry(w.bounds.outset(3.0, 2.0), 11.0, &mat);
        }
        if !lay.status_rect.is_empty() {
            d.cry(lay.status_rect.outset(3.0, 1.0), 11.0, &mat);
        }
        return;
    }
    if lay.zone_rects.len() >= 2 && !lay.edge.is_vertical() {
        for pr in lay.zone_rects.windows(2) {
            let (gx, cy) = ((pr[0].right() + pr[1].x) * 0.5, pr[0].center_y());
            match arch {
                "neon-monorail" => d.line(pr[0].right(), cy, pr[1].x, cy, d.acc(0.85), 2.0),
                "arc-split" => d.fill(rf(gx - 1.5, cy - 8.0, 3.0, 16.0), 1.5, d.acc(0.55)),
                "tri-island" => d.dot(gx, cy, 2.0, t.text_muted.with_alpha(0.45)),
                _ => {}
            }
        }
    }
    let full = lay.bar_layout == DockBarLayout::FullWidth;
    let c = ZoneCtx {
        arch,
        edge: lay.edge,
        full,
        base_rad,
        style,
        mat: &mat,
        inside,
    };
    for (i, &z) in lay.zone_rects.iter().enumerate() {
        draw_zone(&d, &c, z, i);
    }
    if arch != "zen-ghost" {
        let sr = lay.shell_rect;
        for &pos in &lay.divider_positions {
            if lay.edge.is_vertical() {
                p.draw_hairline_divider(sr.x + 10.0, pos, sr.right() - 10.0, pos, t, dpi);
            } else {
                let iy = (sr.h * 0.22).clamp(9.0, 14.0);
                p.draw_hairline_divider(pos, sr.y + iy, pos, sr.bottom() - iy, t, dpi);
            }
        }
    }
}

/// Paints bespoke per-item framing around Dock icons for tactile & modular architectures.
pub fn draw_architecture_item_chrome(
    p: &Painter<'_>,
    arch_id: &str,
    r: RectF,
    hov: bool,
    act: bool,
    t: &ThemeSnapshot,
) {
    let d = Draw {
        p,
        t,
        l: t.color_mode == ColorMode::Light,
    };
    match DockStyleSpec::canonical_id(arch_id) {
        "keycap-deck" => {
            let o = r.outset(3.0, 3.0);
            let face = if act {
                t.surface_elevated.lerp(t.accent_primary, 0.22)
            } else if hov {
                t.surface_elevated.lerp(Color::WHITE, 0.08)
            } else {
                d.pick("#F1F5F9", "#1D2433")
            };
            d.fill(o, 9.0, d.pick("#CBD5E1", "#0B0F17"));
            let cap = rf(
                o.x + 1.5,
                o.y + 1.0,
                (o.w - 3.0).max(4.0),
                (o.h - 4.0).max(4.0),
            );
            let rim = sel(act, d.acc(0.75), d.w(0.85, 0.16));
            d.fill(cap, 7.5, face);
            d.rim(cap, 7.5, rim, 1.0);
        }
        "magnetic-beads" => {
            let (rad, cx, cy) = (r.w.max(r.h) * 0.5 + 5.5, r.center_x(), r.center_y());
            d.dot(cx, cy + 3.0, rad + 1.5, Color::BLACK.with_alpha(0.26));
            let bg = sel(d.l, d.ha("#F8FAFC", 0.92), t.surface1.with_alpha(0.86));
            d.dot(cx, cy, rad, bg);
            if hov || act {
                d.glow(cx, cy - rad * 0.25, rad * 0.9, rad * 0.7, d.acc(0.24));
            }
            let ring = sel(act, d.acc(0.85), d.w(0.90, 0.30));
            d.ring(cx, cy, rad, ring, 1.25);
        }
        "floating-cards" => {
            let c = r.outset(4.0, 4.0);
            let bg = sel(
                d.l,
                Color::WHITE.with_alpha(0.90),
                t.surface1.with_alpha(0.88),
            );
            let rim = sel(act, d.acc(0.80), t.border_strong.with_alpha(0.70));
            d.slab(c, 11.0, bg, rim);
            d.hspan(c, 8.0, c.y + 1.0, d.w(0.85, 0.24), 1.0);
        }
        "bento-bricks" => {
            let b = r.outset(3.0, 3.0);
            let base = t.surface2.with_alpha(d.a(0.78, 0.55));
            let bg = sel(act, t.selection_fill, sel(hov, t.control_hover, base));
            d.fill(b, 8.0, bg);
            d.rim(b, 8.0, t.border_subtle.with_alpha(0.75), 1.0);
        }
        "braun-atelier" if hov || act => {
            let w = r.outset(3.0, 3.0);
            let rim = sel(act, d.ha("#FF5A1F", 0.75), t.border_subtle);
            d.fill(w, 6.0, Color::BLACK.with_alpha(0.18));
            d.rim(w, 6.0, rim, 1.0);
        }
        "leica-dial" if hov || act => {
            let rim = sel(act, d.ha("#E11D48", 0.75), d.w(0.35, 0.24));
            d.rim(r.outset(3.0, 3.0), 6.0, rim, 1.0);
        }
        "neon-monorail" if hov || act => {
            d.glow(r.center_x(), r.bottom() + 2.0, r.w * 0.65, 9.0, d.acc(0.40));
        }
        _ => {}
    }
}

struct ZoneCtx<'a> {
    arch: &'a str,
    edge: DockEdge,
    full: bool,
    base_rad: f32,
    style: &'static DockStyleSpec,
    mat: &'a MaterialSpec,
    inside: bool,
}

fn draw_zone(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, z: usize) {
    let (t, m, pill) = (d.t, c.mat, r.h.min(r.w) * 0.5);
    let ro = |v: f32| sel(c.full, 0.0, v);
    let rad = ro(c.base_rad);
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    match c.arch {
        "tahoe-glass" => {
            d.cry(r, rad, m);
            let hl = rf(x0 + 8.0, y0 + 1.5, (r.w - 16.0).max(8.0), r.h * 0.34);
            d.sheen(hl, (rad - 3.0).max(4.0), d.a(0.34, 0.14));
            d.glow(r.center_x(), y1, r.w * 0.38, 10.0, d.acc(0.14));
        }
        "fluent-mica" => {
            d.cry(r, ro(8.0), m);
            d.hspan(r, 1.0, y0 + 1.0, d.acc(0.32), 1.5);
        }
        "linear-studio" => {
            let bg = d.pick_a("#F1F5F9", "#0A0D14", 0.95);
            d.slab(r, ro(6.0), bg, t.border_strong.with_alpha(0.85));
            d.hspan(r, 4.0, y0 + 1.0, d.acc(0.70), 1.2);
            if z == 0 {
                d.dot(x0 + 6.0, r.center_y(), 2.2, t.accent_primary);
            }
        }
        "arc-split" => {
            let ar = (r.h * 0.42).min(20.0);
            d.cry(r, ar, m);
            d.rim(r.inset(1.5, 1.5), (ar - 1.5).max(4.0), d.acc(0.24), 1.0);
        }
        "braun-atelier" => draw_braun(d, c, r, z, ro(6.0)),
        "zen-ghost" => {
            if c.inside {
                d.fill(r, rad, t.surface1.with_alpha(0.32));
                d.rim(r, rad, t.border_subtle.with_alpha(0.55), 0.8);
            } else {
                let lc = t.text_secondary.with_alpha(0.28);
                d.fill(r, rad, t.surface1.with_alpha(0.05));
                d.hspan(r, r.w * 0.22, y1 - 1.5, lc, 1.0);
            }
        }
        "tri-island" => {
            d.cry(r, pill, m);
            let hl = rf(x0 + 12.0, y0 + 1.5, (r.w - 24.0).max(8.0), 4.0);
            d.sheen(hl, 2.0, d.a(0.45, 0.20));
        }
        "shelf-pedestal" => {
            let sh = (r.h * 0.56).max(22.0);
            let lg = rf(x0, y1 - sh, r.w, sh);
            d.p.draw_soft_shadow(lg, 10.0, 0.70, 5.0, 9.0);
            d.cry(lg, 10.0, m);
            let hl = rf(lg.x + 3.0, lg.y + 1.0, lg.w - 6.0, 5.0);
            d.sheen(hl, 2.5, d.a(0.55, 0.22));
            d.hspan(lg, 6.0, lg.bottom() - 1.5, d.acc(0.45), 1.5);
        }
        "peninsula-tab" => {
            let pr = 16.0;
            let (ox, oy, ow, oh) = match c.edge {
                DockEdge::Top => (0.0, -pr, 0.0, pr),
                DockEdge::Left => (-pr, 0.0, pr, 0.0),
                DockEdge::Right => (0.0, 0.0, pr, 0.0),
                DockEdge::Bottom => (0.0, 0.0, 0.0, pr),
            };
            d.p.push_clip(r);
            d.cry(rf(x0 + ox, y0 + oy, r.w + ow, r.h + oh), pr, m);
            d.p.pop_clip();
            if !c.edge.is_vertical() {
                d.hspan(r, 14.0, y0 + 1.0, d.w(0.65, 0.28), 1.2);
            }
        }
        "keycap-deck" => {
            let kr = ro(12.0);
            let bg = d.pick_a("#DCE2EC", "#121620", 0.95);
            d.slab(r, kr, bg, t.border_strong.with_alpha(0.90));
            let inner = Color::BLACK.with_alpha(d.a(0.14, 0.45));
            d.rim(r.inset(3.0, 3.0), (kr - 3.0).max(2.0), inner, 1.0);
        }
        "command-rail" => {
            d.cry(r, ro(4.0), m);
            d.hspan(r, 6.0, y0 + 1.5, d.acc(0.85), 1.8);
            d.hspan(r, 6.0, y1 - 1.5, t.border_strong.with_alpha(0.75), 1.2);
            let rv = t.text_muted.with_alpha(0.65);
            for rx in [x0 + 5.0, x1 - 5.0] {
                for ry in [y0 + 6.0, y1 - 6.0] {
                    d.dot(rx, ry, 1.4, rv);
                }
            }
        }
        "origami-prism" => draw_origami(d, c, r),
        "vinyl-deck" => draw_vinyl(d, c, r, pill, z),
        "horizon-ribbon" => {
            d.cry(r, ro(6.0), m);
            let (c1, c2) = (d.acc(0.85), t.accent_secondary.with_alpha(0.85));
            let bar = rf(x0, y0, r.w, 3.0);
            d.p.fill_linear_gradient_rounded(bar, 1.5, c1, c2, false);
            d.glow(r.center_x(), y0 + 1.0, r.w * 0.42, 12.0, d.acc(0.24));
        }
        "aurora-halo" => {
            for (fx, hex, al) in [(0.28, "#14B8A6", 0.28), (0.72, "#8B5CF6", 0.26)] {
                d.glow(x0 + r.w * fx, y0 + 2.0, r.w * 0.32, 22.0, d.ha(hex, al));
            }
            d.glow(r.center_x(), y0 + 1.0, r.w * 0.36, 16.0, d.acc(0.32));
            d.cry(r, pill, m);
            d.rim(r, pill, d.acc(0.55), 1.4);
        }
        "bento-bricks" => {
            let bg = d.pick_a("#F8FAFC", "#181C26", 0.94);
            d.slab(r, 11.0, bg, t.border_strong.with_alpha(0.85));
        }
        "leica-dial" => draw_leica(d, c, r, z, ro(7.0)),
        "kinetic-wave" => draw_wave(d, c, r, pill),
        "neon-monorail" => {
            let bot = h("#22D3EE");
            d.glow(r.center_x(), y0 + 1.0, r.w * 0.48, 14.0, d.acc(0.32));
            d.glow(
                r.center_x(),
                y1 - 1.0,
                r.w * 0.48,
                12.0,
                bot.with_alpha(0.24),
            );
            d.fill(r, ro(5.0), d.pick_a("#0F172A", "#070B14", 0.92));
            d.hspan(r, 4.0, y0 + 1.0, t.accent_primary, 2.2);
            d.hspan(r, 8.0, y1 - 1.0, bot.with_alpha(0.85), 1.8);
            d.dot(x0 + 4.0, r.center_y(), 2.2, t.accent_primary);
            d.dot(x1 - 4.0, r.center_y(), 2.2, bot);
        }
        _ => d.cry(r, rad, m),
    }
}

fn draw_origami(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF) {
    let ch = c.style.chamfer_dip.max(8.0).min(r.h * 0.28);
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let (xa, xb, ya, yb) = (x0 + ch, x1 - ch, y0 + ch, y1 - ch);
    let pts = [
        (xa, y0),
        (xb, y0),
        (x1, ya),
        (x1, yb),
        (xb, y1),
        (xa, y1),
        (x0, yb),
        (x0, ya),
    ];
    d.p.draw_soft_shadow(r, ch, 0.55, 4.0, 7.0);
    let top = c.mat.tint_color;
    let bot = top.lerp(d.t.surface2, 0.22).with_alpha(top.a);
    d.p.draw_chamfered_shell(&pts, top, bot, d.t.border_strong, d.acc(0.42), 1.35);
    d.hspan(r, ch + 2.0, y0 + 1.0, d.w(0.65, 0.22), 1.0);
    if r.w >= 88.0 {
        let fold = d.w(0.35, 0.12);
        d.line(xa, y0, xa + 16.0, y1, fold, 1.0);
        d.line(xb, y0, xb - 16.0, y1, fold, 1.0);
    }
}

fn draw_braun(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, z: usize, rad: f32) {
    let bg = d.pick_a("#E6E4DE", "#1B1D1F", 0.96);
    d.slab(r, rad, bg, d.pick("#94A3B8", "#3F444A"));
    let ir = (rad - 2.0).max(2.0);
    d.rim(r.inset(2.5, 2.5), ir, d.w(0.55, 0.08), 0.8);
    if r.w >= 96.0 && !c.edge.is_vertical() {
        let dots = sel(d.l, d.ha("#475569", 0.45), d.w(0.20, 0.20));
        let gh = (r.h - 16.0).max(8.0);
        d.p.draw_dot_matrix(rf(r.x + 4.0, r.y + 8.0, 10.0, gh), 4.5, dots);
        d.p.draw_dot_matrix(rf(r.right() - 14.0, r.y + 8.0, 10.0, gh), 4.5, dots);
    }
    if z == 0 {
        d.dot(r.x + 8.0, r.y + 7.0, 2.4, h("#FF5A1F"));
    }
}

fn draw_vinyl(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, pill: f32, z: usize) {
    let chrome = d.ha("#CBD5E1", d.a(0.85, 0.45));
    d.slab(r, pill, d.pick_a("#E2E8F0", "#111318", 0.96), chrome);
    let hl = rf(
        r.x + pill,
        r.y + 3.0,
        (r.w - pill * 2.0).max(8.0),
        r.h * 0.38,
    );
    d.sheen(hl, 4.0, d.a(0.40, 0.10));
    if !c.edge.is_vertical() && r.w > r.h * 2.0 {
        let (er, rc) = ((r.h * 0.34).max(8.0), chrome.with_alpha(0.35));
        d.ring(r.x + pill * 0.65, r.center_y(), er, rc, 1.0);
        d.ring(r.right() - pill * 0.65, r.center_y(), er, rc, 1.0);
        if z == 0 {
            d.dot(r.x + 11.0, r.center_y(), 2.5, h("#F59E0B"));
        }
    }
}

fn draw_leica(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, z: usize, rad: f32) {
    let rim = d.ha("#9CA3AF", d.a(0.85, 0.42));
    d.slab(r, rad, d.pick_a("#E5E7EB", "#141518", 0.96), rim);
    if !c.edge.is_vertical() {
        let tc = sel(d.l, d.ha("#334155", 0.55), d.w(0.36, 0.36));
        let (mut x, mut i) = (r.x + 22.0, 0u32);
        while x < r.right() - 12.0 {
            let y2 = r.y + sel(i.is_multiple_of(4), 7.0, 4.5);
            d.line(x, r.y + 1.5, x, y2, tc, 1.0);
            x += 8.0;
            i += 1;
        }
    }
    if z == 0 {
        d.dot(r.x + 10.5, r.y + 10.5, 4.2, h("#E11D48"));
        d.ring(r.x + 10.5, r.y + 10.5, 4.2, d.w(0.55, 0.55), 0.7);
    }
}

fn draw_wave(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, pill: f32) {
    d.cry(r, pill, c.mat);
    if !c.edge.is_vertical() && r.w > 40.0 {
        let (x0, sp) = (r.x + 12.0, (r.w - 24.0).max(8.0));
        let (by, wc) = (r.bottom() - 9.0, d.acc(0.75));
        for s in 0..28usize {
            let (t0, t1) = (s as f32 / 28.0, (s + 1) as f32 / 28.0);
            let y0 = by + (t0 * std::f32::consts::TAU * 2.5).sin() * 3.8;
            let y1 = by + (t1 * std::f32::consts::TAU * 2.5).sin() * 3.8;
            d.line(x0 + t0 * sp, y0, x0 + t1 * sp, y1, wc, 1.8);
        }
    }
}

fn draw_magnetic(d: &Draw<'_, '_>, lay: &DockComputedLayout) {
    let (r, lc) = (lay.shell_rect, d.acc(0.42));
    if lay.edge.is_vertical() {
        let cx = r.center_x();
        return d.line(cx, r.y + 16.0, cx, r.bottom() - 16.0, lc, 2.0);
    }
    d.hspan(r, 18.0, r.center_y(), lc, 2.0);
    let pill = |br: RectF| {
        d.fill(br, br.h * 0.5, d.t.surface1.with_alpha(0.84));
        d.rim(br, br.h * 0.5, d.t.border_strong.with_alpha(0.65), 1.0);
    };
    for w in &lay.widget_slots {
        pill(w.bounds.outset(2.0, 2.0));
    }
    if !lay.status_rect.is_empty() {
        pill(lay.status_rect.outset(2.0, 1.0));
    }
}
