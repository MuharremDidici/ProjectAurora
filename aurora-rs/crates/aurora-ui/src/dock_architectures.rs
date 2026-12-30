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
    fn a(&self, light: f32, dark: f32) -> f32 {
        sel(self.l, light, dark)
    }
    fn w(&self, light: f32, dark: f32) -> Color {
        Color::WHITE.with_alpha(self.a(light, dark))
    }
    fn acc(&self, a: f32) -> Color {
        self.t.accent_primary.with_alpha(a)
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

    if arch == "magnetic-beads" || arch == "floating-cards" {
        return draw_detached_shell(&d, lay, &mat, arch == "magnetic-beads");
    }
    if lay.zone_rects.len() >= 2 && !lay.edge.is_vertical() {
        for pr in lay.zone_rects.windows(2) {
            let (gx, cy) = ((pr[0].right() + pr[1].x) * 0.5, pr[0].center_y());
            match arch {
                "neon-monorail" => {
                    d.glow(gx, cy, (pr[1].x - pr[0].right()) * 0.65, 5.0, d.acc(0.22));
                    d.line(pr[0].right(), cy, pr[1].x, cy, d.acc(0.46), 1.1);
                }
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
            let well_op = t.material.tint_opacity.clamp(0.45, 0.92);
            let well = t.surface_recessed.lerp(Color::BLACK, d.a(0.10, 0.30));
            let face = if act {
                t.surface_elevated.lerp(t.accent_primary, 0.22)
            } else if hov {
                t.surface_elevated.lerp(Color::WHITE, d.a(0.16, 0.08))
            } else {
                t.surface2.lerp(t.surface_elevated, 0.50)
            };
            d.fill(o, 9.0, well.with_alpha(well_op));
            let (cw, ch) = ((o.w - 3.0).max(4.0), (o.h - 4.0).max(4.0));
            let cap = rf(o.x + 1.5, o.y + 1.0, cw, ch);
            let rim = sel(act, d.acc(0.80), t.border_strong.with_alpha(0.68));
            d.fill(cap, 7.5, face.with_alpha(t.material.tint_opacity.max(0.55)));
            d.rim(cap, 7.5, rim, t.material.border_width_dip.max(1.0));
        }
        "magnetic-beads" => {
            let (rad, cx, cy) = (r.w.max(r.h) * 0.5 + 5.5, r.center_x(), r.center_y());
            // Soft ambient drop shadow + floating crystal orb fill (preserves warm tint at center)
            d.glow(
                cx,
                cy + 3.5,
                rad + 3.5,
                rad + 1.5,
                Color::BLACK.with_alpha(d.a(0.11, 0.24)),
            );
            d.dot(cx, cy, rad, t.material.tint_color);
            d.glow(
                cx - rad * 0.30,
                cy - rad * 0.34,
                rad * 0.56,
                rad * 0.44,
                d.w(0.30, 0.13),
            );
            if hov || act {
                d.glow(cx, cy - rad * 0.20, rad * 0.90, rad * 0.72, d.acc(0.18));
            }
            // Delicate 0.85px orb contour + whisper top-left specular arc
            let ring = sel(
                act,
                d.acc(0.56),
                sel(
                    hov,
                    d.acc(0.34),
                    t.border_subtle.with_alpha(d.a(0.52, 0.38)),
                ),
            );
            d.ring(cx, cy, rad, ring, 0.85);
            d.p.push_clip(rf(cx - rad - 1.0, cy - rad - 1.0, rad + 4.0, rad * 0.82));
            d.ring(cx, cy, rad - 0.5, d.w(0.68, 0.34), 0.85);
            d.p.pop_clip();
        }
        "floating-cards" => {
            let c = r.outset(4.0, 4.0);
            let rim = sel(act, d.acc(0.80), t.border_strong.with_alpha(0.75));
            d.p.draw_soft_shadow(c, 11.0, 0.52, 4.0, 8.0);
            d.fill(c, 11.0, t.material.tint_color);
            d.rim(c, 11.0, rim, t.material.border_width_dip.max(1.2));
            d.hspan(c, 8.0, c.y + 1.0, d.w(0.65, 0.24), 1.0);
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
            let rim = sel(act, h("#FF5A1F").with_alpha(0.75), t.border_subtle);
            d.fill(w, 6.0, Color::BLACK.with_alpha(0.18));
            d.rim(w, 6.0, rim, 1.0);
        }
        "leica-dial" if hov || act => {
            let rim = sel(act, h("#E11D48").with_alpha(0.75), d.w(0.35, 0.24));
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
            d.cry(r, ro(6.0), m);
            d.hspan(r, 4.0, y0 + 1.0, d.acc(0.75), 1.3);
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
                let op = (m.tint_opacity * 0.55).clamp(0.24, 0.65);
                d.fill(r, rad, t.surface1.with_alpha(op));
                d.rim(
                    r,
                    rad,
                    t.border_subtle.with_alpha(0.60),
                    m.border_width_dip.max(0.8),
                );
            } else {
                d.fill(r, rad, t.surface1.with_alpha(0.05));
                d.hspan(
                    r,
                    r.w * 0.22,
                    y1 - 1.5,
                    t.text_secondary.with_alpha(0.28),
                    1.0,
                );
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
            d.cry(r, kr, m);
            let inner = Color::BLACK.with_alpha(d.a(0.14, 0.42));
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
                let c = h(hex).with_alpha(al);
                d.glow(x0 + r.w * fx, y0 + 2.0, r.w * 0.32, 22.0, c);
            }
            d.glow(r.center_x(), y0 + 1.0, r.w * 0.36, 16.0, d.acc(0.32));
            d.cry(r, pill, m);
            d.rim(r, pill, d.acc(0.55), 1.4);
        }
        "bento-bricks" => {
            d.cry(r, 11.0, m);
            let (bc, bw) = (
                t.border_strong.with_alpha(0.85),
                m.border_width_dip.max(1.2),
            );
            d.rim(r, 11.0, bc, bw);
        }
        "leica-dial" => draw_leica(d, c, r, z, ro(7.0)),
        "kinetic-wave" => draw_wave(d, c, r, pill),
        "neon-monorail" => {
            let bot = t.accent_secondary;
            let rad_m = ro(7.0);
            // Diffused optical light-guide halos strictly along the top & bottom rails
            d.glow(r.center_x(), y0 + 1.0, r.w * 0.44, 11.0, d.acc(0.18));
            d.glow(
                r.center_x(),
                y1 - 1.0,
                r.w * 0.40,
                10.0,
                bot.with_alpha(0.14),
            );
            d.cry(r, rad_m, m);
            // Layered translucent tapered core hairlines (wide soft -> mid -> fine center filament)
            let w1 = (r.w - 20.0).max(12.0);
            let w2 = (r.w * 0.72).max(12.0);
            let w3 = (r.w * 0.38).max(10.0);
            let cx = r.center_x();
            d.fill(rf(cx - w1 * 0.5, y0 + 0.6, w1, 1.4), 0.7, d.acc(0.20));
            d.fill(rf(cx - w2 * 0.5, y0 + 0.6, w2, 1.2), 0.6, d.acc(0.42));
            d.fill(rf(cx - w3 * 0.5, y0 + 0.5, w3, 1.1), 0.55, d.acc(0.76));
            d.fill(
                rf(cx - w1 * 0.5, y1 - 2.0, w1, 1.2),
                0.6,
                bot.with_alpha(0.16),
            );
            d.fill(
                rf(cx - w2 * 0.5, y1 - 1.8, w2, 1.0),
                0.5,
                bot.with_alpha(0.36),
            );
            d.fill(
                rf(cx - w3 * 0.5, y1 - 1.6, w3, 0.9),
                0.45,
                bot.with_alpha(0.60),
            );
            // Feathered optical end nodes
            d.glow(x0 + 6.0, r.center_y(), 5.5, 5.5, d.acc(0.28));
            d.dot(x0 + 6.0, r.center_y(), 1.5, d.acc(0.78));
            d.glow(x1 - 6.0, r.center_y(), 5.5, 5.5, bot.with_alpha(0.26));
            d.dot(x1 - 6.0, r.center_y(), 1.5, bot.with_alpha(0.74));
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
    let bw = c.mat.border_width_dip.max(1.35);
    d.p.draw_chamfered_shell(&pts, top, bot, d.t.border_strong, d.acc(0.42), bw);
    d.hspan(r, ch + 2.0, y0 + 1.0, d.w(0.65, 0.22), 1.0);
    if r.w >= 88.0 {
        let fold = d.w(0.35, 0.12);
        d.line(xa, y0, xa + 16.0, y1, fold, 1.0);
        d.line(xb, y0, xb - 16.0, y1, fold, 1.0);
    }
}

fn draw_braun(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, z: usize, rad: f32) {
    d.cry(r, rad, c.mat);
    let ir = (rad - 2.0).max(2.0);
    let rc = d.t.border_subtle.with_alpha(d.a(0.65, 0.35));
    d.rim(r.inset(2.5, 2.5), ir, rc, 0.9);
    if r.w >= 96.0 && !c.edge.is_vertical() {
        let dots = d.t.text_muted.with_alpha(d.a(0.55, 0.42));
        let gh = (r.h - 16.0).max(8.0);
        d.p.draw_dot_matrix(rf(r.x + 4.0, r.y + 8.0, 10.0, gh), 4.5, dots);
        d.p.draw_dot_matrix(rf(r.right() - 14.0, r.y + 8.0, 10.0, gh), 4.5, dots);
    }
    if z == 0 {
        d.dot(r.x + 8.0, r.y + 7.0, 2.4, h("#FF5A1F"));
    }
}

fn draw_vinyl(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, pill: f32, z: usize) {
    d.cry(r, pill, c.mat);
    let sw = (r.w - pill * 2.0).max(8.0);
    d.sheen(
        rf(r.x + pill, r.y + 3.0, sw, r.h * 0.38),
        4.0,
        d.a(0.32, 0.12),
    );
    if !c.edge.is_vertical() && r.w > r.h * 2.0 {
        let er = (r.h * 0.34).max(8.0);
        let (rc, ic) = (
            d.t.border_strong.with_alpha(d.a(0.50, 0.40)),
            d.t.text_muted.with_alpha(0.30),
        );
        for cx in [r.x + pill * 0.65, r.right() - pill * 0.65] {
            d.ring(cx, r.center_y(), er, rc, 1.0);
            d.ring(cx, r.center_y(), er * 0.52, ic, 0.8);
        }
        if z == 0 {
            d.dot(r.x + 11.0, r.center_y(), 2.5, h("#F59E0B"));
        }
    }
}

fn draw_leica(d: &Draw<'_, '_>, c: &ZoneCtx<'_>, r: RectF, z: usize, rad: f32) {
    d.cry(r, rad, c.mat);
    if !c.edge.is_vertical() {
        let tc = d.t.text_secondary.with_alpha(d.a(0.62, 0.46));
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

fn draw_detached_shell(d: &Draw<'_, '_>, lay: &DockComputedLayout, m: &MaterialSpec, beads: bool) {
    if beads {
        let (r, lc, soft) = (lay.shell_rect, d.acc(0.24), d.acc(0.09));
        if lay.edge.is_vertical() {
            let cx = r.center_x();
            d.line(cx, r.y + 18.0, cx, r.bottom() - 18.0, soft, 4.0);
            return d.line(cx, r.y + 16.0, cx, r.bottom() - 16.0, lc, 1.0);
        }
        d.hspan(r, 18.0, r.center_y(), soft, 4.0);
        d.hspan(r, 18.0, r.center_y(), lc, 1.0);
    }
    let ox = sel(beads, 2.0, 3.0);
    for w in &lay.widget_slots {
        let br = w.bounds.outset(ox, 2.0);
        d.cry(br, sel(beads, br.h * 0.5, 11.0), m);
    }
    if !lay.status_rect.is_empty() {
        let br = lay.status_rect.outset(ox, 1.0);
        d.cry(br, sel(beads, br.h * 0.5, 11.0), m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::{compute_dock_layout, DockState};
    use crate::snapshot::ShellViewModel;
    use aurora_core::tokens::ThemeColorCustomization;
    use aurora_design::{resolve_theme_by_id, MaterialKind, UserOverrides, WindowsSystemPalette};
    use aurora_render::{render_offscreen_rgba, GpuContext};

    #[test]
    fn dock_architectures_honor_custom_surface1_and_opacity_without_hardcoded_fills() {
        let Ok(gpu) = GpuContext::new() else {
            return;
        };
        let win = WindowsSystemPalette::default();
        let theme = resolve_theme_by_id(
            "aurora-glass-light",
            &win,
            Some(&UserOverrides {
                colors: ThemeColorCustomization {
                    surface1: Some("#D3BA92".into()),
                    surface_opacity: Some(0.59),
                    ..Default::default()
                },
                material: Some(MaterialKind::ClearCrystal),
                ..Default::default()
            }),
        );
        let state = DockState::new();
        let vp = RectF::new(0.0, 0.0, 640.0, 96.0);

        for arch in [
            "leica-dial",
            "braun-atelier",
            "linear-studio",
            "keycap-deck",
            "vinyl-deck",
            "bento-bricks",
            "neon-monorail",
            "tahoe-glass",
        ] {
            let mut vm = ShellViewModel::default();
            vm.preferences.shell_architecture = arch.into();
            vm.preferences.material_override = Some("clear-crystal".into());
            vm.preferences.surface_opacity_override = Some(0.59);
            vm.preferences.normalize();

            let lay = compute_dock_layout(vp, &vm, &state);
            let zone = lay.zone_rects[0];
            let img = render_offscreen_rgba(&gpu, 640, 96, 96.0, |p, _, _| {
                draw_architecture_shell(p, &lay, &vm.preferences, &theme, 1.0, false);
            })
            .expect("offscreen render succeeded");

            let sx = zone.center_x().clamp(2.0, 637.0) as u32;
            let sy = zone.center_y().clamp(2.0, 93.0) as u32;
            let px = img.get_pixel(sx, sy).0;
            assert!(
                px[3] >= 120 && px[3] <= 228,
                "{arch}: expected translucent alpha honoring 0.59 opacity, got rgba={px:?}"
            );
            assert!(
                px[0] > px[2].saturating_add(16),
                "{arch}: expected warm #D3BA92 surface1 hue (R > B + 16), got rgba={px:?}"
            );
        }

        // Verify magnetic-beads and floating-cards item frames honor custom surface1 + opacity.
        let item_r = RectF::new(80.0, 24.0, 36.0, 36.0);
        for arch in ["magnetic-beads", "floating-cards"] {
            let img = render_offscreen_rgba(&gpu, 200, 84, 96.0, |p, _, _| {
                draw_architecture_item_chrome(p, arch, item_r, false, false, &theme);
            })
            .expect("offscreen item chrome render succeeded");
            let px = img.get_pixel(98, 42).0;
            assert!(
                px[3] >= 120 && px[3] <= 228,
                "{arch}: expected translucent item frame alpha, got rgba={px:?}"
            );
            assert!(
                px[0] > px[2].saturating_add(16),
                "{arch}: expected warm #D3BA92 item fill, got rgba={px:?}"
            );
        }
    }
}
