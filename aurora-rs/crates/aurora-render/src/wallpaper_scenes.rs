use aurora_core::Color;
use aurora_design::AuroraSceneId;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F,
};
use windows::Win32::Graphics::Direct2D::{ID2D1PathGeometry, D2D1_ELLIPSE};

use crate::wallpaper_scenes_a::{draw_bosphorus_dusk, draw_obsidian_silk};
use crate::wallpaper_scenes_b::{draw_amber_atelier, draw_cobalt_prism, draw_sage_pavilion};
use crate::wallpaper_scenes_c::{draw_alpine_fjord, draw_solar_ceramic, draw_velvet_nebula};
use crate::wallpaper_scenes_classic::{
    draw_cyber_grid, draw_emerald_canopy, draw_hardware_atelier, draw_kyoto_silk, draw_oled_carbon,
    draw_porcelain_horizon, draw_tahoe_crystal, draw_velvet_twilight,
};
use crate::{Painter, RectF};

#[inline]
pub(crate) fn hex(s: &str) -> Color {
    Color::from_hex(s)
}

#[inline]
pub(crate) fn hexa(s: &str, a: f32) -> Color {
    Color::from_hex(s).with_alpha(a)
}

#[inline]
pub(crate) fn stops<const N: usize>(c: [&str; N], t: [f32; N]) -> [(f32, Color); N] {
    std::array::from_fn(|i| (t[i], hex(c[i])))
}

#[inline]
fn dp(p: (f32, f32)) -> D2D_POINT_2F {
    D2D_POINT_2F { x: p.0, y: p.1 }
}

pub(crate) fn eval_cubic(p: &[(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0,
        a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1,
    )
}

/// Renders a Pure Native Direct2D procedural vector Aurora scene clipped cleanly to `r`.
/// All coordinates scale proportionally to `(r.w, r.h)` for razor-sharp output from `220×124` DIP
/// Studio cards all the way up to `3840×2160` 4K desktop wallpapers.
pub fn draw_aurora_scene(
    painter: &Painter<'_>,
    r: RectF,
    scene: AuroraSceneId,
    accent: Color,
    is_light: bool,
) {
    if r.w <= 1.0 || r.h <= 1.0 {
        return;
    }
    painter.push_clip(r);
    // Guarantee an opaque base so subpixel anti-aliased horizon seams never leak alpha < 255.
    let base = if is_light {
        hex("#F6F4F0")
    } else {
        hex("#05080F")
    };
    painter.fill_rect(r, base);
    if crate::scene_artwork::draw_scene_artwork_cropped(painter, r, 0.0, scene, 1.0) {
        painter.pop_clip();
        return;
    }
    let c = SceneCtx { p: painter, r };
    match scene {
        AuroraSceneId::BosphorusDusk => draw_bosphorus_dusk(&c),
        AuroraSceneId::ObsidianSilk => draw_obsidian_silk(&c),
        AuroraSceneId::AlpineFjord => draw_alpine_fjord(&c),
        AuroraSceneId::AmberAtelier => draw_amber_atelier(&c),
        AuroraSceneId::CobaltPrism => draw_cobalt_prism(&c),
        AuroraSceneId::SagePavilion => draw_sage_pavilion(&c),
        AuroraSceneId::SolarCeramic => draw_solar_ceramic(&c),
        AuroraSceneId::VelvetNebula => draw_velvet_nebula(&c),
        AuroraSceneId::TahoeCrystal => draw_tahoe_crystal(&c, accent),
        AuroraSceneId::OledCarbon => draw_oled_carbon(&c, accent),
        AuroraSceneId::EmeraldCanopy => draw_emerald_canopy(&c, accent),
        AuroraSceneId::VelvetTwilight => draw_velvet_twilight(&c, accent),
        AuroraSceneId::CyberGrid => draw_cyber_grid(&c, accent),
        AuroraSceneId::PorcelainHorizon => draw_porcelain_horizon(&c, accent, is_light),
        AuroraSceneId::KyotoSilk => draw_kyoto_silk(&c, accent),
        AuroraSceneId::HardwareAtelier => draw_hardware_atelier(&c, accent),
    }
    painter.pop_clip();
}

pub(crate) struct SceneCtx<'p, 'a> {
    pub p: &'p Painter<'a>,
    pub r: RectF,
}

impl SceneCtx<'_, '_> {
    #[inline]
    pub fn pt(&self, fx: f32, fy: f32) -> (f32, f32) {
        (self.r.x + self.r.w * fx, self.r.y + self.r.h * fy)
    }

    fn pts(&self, xy: &[f32]) -> Vec<(f32, f32)> {
        xy.as_chunks::<2>()
            .0
            .iter()
            .map(|k| self.pt(k[0], k[1]))
            .collect()
    }

    pub fn grad_rect(&self, rect: RectF, vertical: bool, st: &[(f32, Color)]) {
        let end = if vertical {
            (rect.x, rect.bottom())
        } else {
            (rect.right(), rect.y)
        };
        if let Some(br) = self.p.linear_gradient((rect.x, rect.y), end, st) {
            // SAFETY: `p.dc` is inside an active draw pass and `br` belongs to the same context.
            unsafe { self.p.dc.FillRectangle(&rect.to_d2d(), &br) };
        }
    }

    pub fn sky3(&self, cols: [&str; 3], mid: f32) {
        self.grad_rect(self.r, true, &stops(cols, [0.0, mid, 1.0]));
    }

    pub fn sky4(&self, cols: [&str; 4], pos: [f32; 3]) {
        self.grad_rect(self.r, true, &stops(cols, [0.0, pos[0], pos[1], pos[2]]));
    }

    pub fn glow(&self, fx: f32, fy: f32, rxf: f32, ryf: f32, col: Color) {
        let (cx, cy) = self.pt(fx, fy);
        self.glow_abs(cx, cy, self.r.w * rxf, self.r.h * ryf, col);
    }

    pub fn glow_abs(&self, cx: f32, cy: f32, rx: f32, ry: f32, col: Color) {
        self.p.fill_radial_glow(cx, cy, rx, ry, col);
    }

    pub fn ell_grad(&self, fx: f32, fy: f32, rxf: f32, ryf: f32, st: &[(f32, Color)]) {
        let c = self.pt(fx, fy);
        let (rx, ry) = ((self.r.w * rxf).max(0.5), (self.r.h * ryf).max(0.5));
        if let Some(b) = self.p.radial_gradient(c, rx, ry, st) {
            let ell = D2D1_ELLIPSE {
                point: dp(c),
                radiusX: rx,
                radiusY: ry,
            };
            // SAFETY: `p.dc` and cached radial brush `b` belong to the same device context.
            unsafe { self.p.dc.FillEllipse(&ell, &b) };
        }
    }

    pub fn ln(&self, a: (f32, f32), b: (f32, f32), col: Color, w: f32) {
        self.p.draw_line(a.0, a.1, b.0, b.1, col, w, false);
    }

    pub fn line(&self, a: (f32, f32), b: (f32, f32), col: Color, wf: f32) {
        let w = (self.r.h * wf).max(0.7);
        self.ln(self.pt(a.0, a.1), self.pt(b.0, b.1), col, w);
    }

    pub fn line_grad(&self, a: (f32, f32), b: (f32, f32), st: &[(f32, Color)], wf: f32) {
        let (pa, pb) = (self.pt(a.0, a.1), self.pt(b.0, b.1));
        let w = (self.r.h * wf).max(0.6);
        if let Some(br) = self.p.linear_gradient(pa, pb, st) {
            let rs = Some(&self.p.gpu.round_stroke);
            // SAFETY: `p.dc`, cached `br`, and `round_stroke` are valid Direct2D COM interfaces.
            unsafe { self.p.dc.DrawLine(dp(pa), dp(pb), &br, w, rs) };
        }
    }

    pub fn ell_stroke(&self, fx: f32, fy: f32, rxf: f32, ryf: f32, col: Color, wf: f32) {
        if col.a <= 0.001 {
            return;
        }
        let c = self.pt(fx, fy);
        let (rx, ry) = ((self.r.w * rxf).max(0.5), (self.r.h * ryf).max(0.5));
        let w = (self.r.h * wf).max(0.55);
        if let Some(b) = self.p.solid_brush(col) {
            let ell = D2D1_ELLIPSE {
                point: dp(c),
                radiusX: rx,
                radiusY: ry,
            };
            // SAFETY: `p.dc` and cached solid brush `b` belong to the same device context.
            unsafe { self.p.dc.DrawEllipse(&ell, &b, w, None) };
        }
    }

    pub fn arc_grad(
        &self,
        center: (f32, f32),
        rad_f: f32,
        angles: (f32, f32),
        st: &[(f32, Color)],
        wf: f32,
        steps: usize,
    ) {
        if steps < 2 {
            return;
        }
        let unit = self.r.w.max(self.r.h);
        let (cx, cy) = self.pt(center.0, center.1);
        let rad = unit * rad_f;
        let pts: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let a = angles.0 + (angles.1 - angles.0) * t;
                (cx + a.cos() * rad, cy + a.sin() * rad)
            })
            .collect();
        let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else {
            return;
        };
        let w = (self.r.h * wf).max(0.55);
        let Some(br) = self.p.linear_gradient(first, last, st) else {
            return;
        };
        // SAFETY: `d2d_factory` creates a valid open path geometry finalized via `Close()`.
        unsafe {
            let Ok(geo) = self.p.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(dp(first), D2D1_FIGURE_BEGIN_HOLLOW);
            for &pt in &pts[1..] {
                sink.AddLine(dp(pt));
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.p
                    .dc
                    .DrawGeometry(&geo, &br, w, Some(&self.p.gpu.round_stroke));
            }
        }
    }

    pub fn poly_stroke_grad(
        &self,
        xy: &[f32],
        a: (f32, f32),
        b: (f32, f32),
        st: &[(f32, Color)],
        wf: f32,
    ) {
        let pts = self.pts(xy);
        let Some(&first) = pts.first() else {
            return;
        };
        if pts.len() < 2 {
            return;
        }
        let w = (self.r.h * wf).max(0.55);
        let Some(br) = self
            .p
            .linear_gradient(self.pt(a.0, a.1), self.pt(b.0, b.1), st)
        else {
            return;
        };
        // SAFETY: `d2d_factory` constructs an open polyline geometry drawn on `p.dc`.
        unsafe {
            let Ok(geo) = self.p.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(dp(first), D2D1_FIGURE_BEGIN_HOLLOW);
            for &pt in &pts[1..] {
                sink.AddLine(dp(pt));
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.p
                    .dc
                    .DrawGeometry(&geo, &br, w, Some(&self.p.gpu.round_stroke));
            }
        }
    }

    pub fn twinkle_star(&self, fx: f32, fy: f32, size_f: f32, tint: Color, alpha: f32) {
        let (x, y) = self.pt(fx, fy);
        let s = (self.r.h.min(self.r.w) * size_f).max(0.8);
        self.glow_abs(x, y, s * 4.8, s * 4.8, tint.with_alpha(alpha * 0.28));
        self.glow_abs(x, y, s * 1.9, s * 1.9, tint.with_alpha(alpha * 0.56));
        let ray = s * 3.4;
        let rw = (s * 0.36).max(0.45);
        let rc = tint.with_alpha(alpha * 0.72);
        self.ln((x - ray, y), (x + ray, y), rc, rw);
        self.ln((x, y - ray), (x, y + ray), rc, rw);
        self.p
            .fill_circle(x, y, s * 0.72, Color::WHITE.with_alpha(alpha));
    }

    pub fn rrect(&self, x: f32, y: f32, w: f32, h: f32, rad: f32, col: Color) {
        self.p.fill_rounded_rect(RectF::new(x, y, w, h), rad, col);
    }

    fn build_poly(&self, pts: &[(f32, f32)]) -> Option<ID2D1PathGeometry> {
        let &first = pts.first()?;
        if pts.len() < 3 {
            return None;
        }
        // SAFETY: `d2d_factory` creates a valid closed path geometry finalized via `Close()`.
        unsafe {
            let geo = self.p.gpu.d2d_factory.CreatePathGeometry().ok()?;
            let sink = geo.Open().ok()?;
            sink.BeginFigure(dp(first), D2D1_FIGURE_BEGIN_FILLED);
            for &p in &pts[1..] {
                sink.AddLine(dp(p));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close().ok()?;
            Some(geo.into())
        }
    }

    pub fn poly_abs(&self, pts: &[(f32, f32)], col: Color) {
        if let (Some(geo), Some(b)) = (self.build_poly(pts), self.p.solid_brush(col)) {
            // SAFETY: `geo` and `b` are valid Direct2D COM interfaces on `p.dc`.
            unsafe { self.p.dc.FillGeometry(&geo, &b, None) };
        }
    }

    pub fn poly(&self, xy: &[f32], col: Color) {
        self.poly_abs(&self.pts(xy), col);
    }

    pub fn poly_grad(&self, xy: &[f32], a: (f32, f32), b: (f32, f32), st: &[(f32, Color)]) {
        let pts = self.pts(xy);
        let br = self
            .p
            .linear_gradient(self.pt(a.0, a.1), self.pt(b.0, b.1), st);
        if let (Some(geo), Some(brush)) = (self.build_poly(&pts), br) {
            // SAFETY: `geo` and cached linear brush `brush` are valid Direct2D COM interfaces.
            unsafe { self.p.dc.FillGeometry(&geo, &brush, None) };
        }
    }

    pub fn ridge(&self, xy: &[f32], top_y: f32, c1: Color, c2: Color) {
        let mut pts = Vec::with_capacity(xy.len() / 2 + 2);
        pts.push(self.pt(-0.02, 1.02));
        pts.extend(self.pts(xy));
        pts.push(self.pt(1.02, 1.02));
        let (a, b) = (self.pt(0.5, top_y), self.pt(0.5, 1.0));
        let br = self.p.linear_gradient(a, b, &[(0.0, c1), (1.0, c2)]);
        if let (Some(geo), Some(brush)) = (self.build_poly(&pts), br) {
            // SAFETY: `geo` and cached linear brush `brush` are valid COM interfaces on `p.dc`.
            unsafe { self.p.dc.FillGeometry(&geo, &brush, None) };
        }
    }

    fn build_cubic(&self, coords: &[f32], closed: bool) -> Option<ID2D1PathGeometry> {
        if coords.len() < 8 || !(coords.len() - 2).is_multiple_of(6) {
            return None;
        }
        let sp = self.pt(coords[0], coords[1]);
        let mut last = sp;
        let begin = if closed {
            D2D1_FIGURE_BEGIN_FILLED
        } else {
            D2D1_FIGURE_BEGIN_HOLLOW
        };
        // SAFETY: `d2d_factory` creates a valid cubic Bezier path finalized via `Close()`.
        unsafe {
            let geo = self.p.gpu.d2d_factory.CreatePathGeometry().ok()?;
            let sink = geo.Open().ok()?;
            sink.BeginFigure(dp(sp), begin);
            for s in coords[2..].as_chunks::<6>().0 {
                let (a, b, e) = (
                    self.pt(s[0], s[1]),
                    self.pt(s[2], s[3]),
                    self.pt(s[4], s[5]),
                );
                let bs = D2D1_BEZIER_SEGMENT {
                    point1: dp(a),
                    point2: dp(b),
                    point3: dp(e),
                };
                sink.AddBezier(&bs);
                last = e;
            }
            if closed {
                let bot = self.r.bottom() + 2.0;
                sink.AddLine(dp((last.0, bot)));
                sink.AddLine(dp((sp.0, bot)));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            } else {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close().ok()?;
            Some(geo.into())
        }
    }

    /// Fills a closed sculptural ribbon bounded by `top` (left->right) and `bot_rev` (right->left).
    pub fn ribbon_grad(
        &self,
        top: &[f32],
        bot_rev: &[f32],
        a: (f32, f32),
        b: (f32, f32),
        st: &[(f32, Color)],
    ) {
        if top.len() < 8
            || bot_rev.len() < 8
            || !(top.len() - 2).is_multiple_of(6)
            || !(bot_rev.len() - 2).is_multiple_of(6)
        {
            return;
        }
        let sp = self.pt(top[0], top[1]);
        let bp = self.pt(bot_rev[0], bot_rev[1]);
        // SAFETY: `d2d_factory` creates a valid closed ribbon path geometry finalized via `Close()`.
        let geo: Option<ID2D1PathGeometry> = unsafe {
            let Ok(g) = self.p.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = g.Open() else {
                return;
            };
            sink.BeginFigure(dp(sp), D2D1_FIGURE_BEGIN_FILLED);
            for s in top[2..].as_chunks::<6>().0 {
                let bs = D2D1_BEZIER_SEGMENT {
                    point1: dp(self.pt(s[0], s[1])),
                    point2: dp(self.pt(s[2], s[3])),
                    point3: dp(self.pt(s[4], s[5])),
                };
                sink.AddBezier(&bs);
            }
            sink.AddLine(dp(bp));
            for s in bot_rev[2..].as_chunks::<6>().0 {
                let bs = D2D1_BEZIER_SEGMENT {
                    point1: dp(self.pt(s[0], s[1])),
                    point2: dp(self.pt(s[2], s[3])),
                    point3: dp(self.pt(s[4], s[5])),
                };
                sink.AddBezier(&bs);
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                None
            } else {
                Some(g.into())
            }
        };
        let br = self
            .p
            .linear_gradient(self.pt(a.0, a.1), self.pt(b.0, b.1), st);
        if let (Some(g), Some(brush)) = (geo, br) {
            // SAFETY: `g` and cached linear brush `brush` belong to the same Direct2D context.
            unsafe { self.p.dc.FillGeometry(&g, &brush, None) };
        }
    }

    pub fn cubic_area(&self, coords: &[f32], c1: Color, c2: Color) {
        let min_y = coords
            .iter()
            .skip(1)
            .step_by(2)
            .copied()
            .fold(1.0, f32::min);
        let a = (self.r.x, self.r.y + self.r.h * min_y);
        let br = self
            .p
            .linear_gradient(a, (self.r.x, self.r.bottom()), &[(0.0, c1), (1.0, c2)]);
        if let (Some(geo), Some(brush)) = (self.build_cubic(coords, true), br) {
            // SAFETY: `geo` and `brush` are valid Direct2D COM resources on `p.dc`.
            unsafe { self.p.dc.FillGeometry(&geo, &brush, None) };
        }
    }

    pub fn cubic_stroke(&self, coords: &[f32], col: Color, wf: f32) {
        let w = (self.r.h * wf).max(0.75);
        if let (Some(geo), Some(b)) = (self.build_cubic(coords, false), self.p.solid_brush(col)) {
            let rs = Some(&self.p.gpu.round_stroke);
            // SAFETY: `geo`, `b`, and `round_stroke` are valid Direct2D COM resources on `p.dc`.
            unsafe { self.p.dc.DrawGeometry(&geo, &b, w, rs) };
        }
    }

    pub fn cubic_stroke_grad(
        &self,
        coords: &[f32],
        a: (f32, f32),
        b: (f32, f32),
        st: &[(f32, Color)],
        wf: f32,
    ) {
        let w = (self.r.h * wf).max(0.75);
        let br = self
            .p
            .linear_gradient(self.pt(a.0, a.1), self.pt(b.0, b.1), st);
        if let (Some(geo), Some(brush)) = (self.build_cubic(coords, false), br) {
            let rs = Some(&self.p.gpu.round_stroke);
            // SAFETY: `geo`, cached `brush`, and `round_stroke` are valid COM resources on `p.dc`.
            unsafe { self.p.dc.DrawGeometry(&geo, &brush, w, rs) };
        }
    }

    pub fn rdisc(&self, c: (f32, f32), rad: f32, g: (f32, f32), gr: f32, st: &[(f32, Color)]) {
        if let Some(b) = self.p.radial_gradient(g, gr.max(0.5), gr.max(0.5), st) {
            let ell = D2D1_ELLIPSE {
                point: dp(c),
                radiusX: rad,
                radiusY: rad,
            };
            // SAFETY: `p.dc` and cached radial brush `b` belong to the same device context.
            unsafe { self.p.dc.FillEllipse(&ell, &b) };
        }
    }

    pub fn stars(&self, seed: u64, count: usize, max_y: f32, tint: Color, glow_every: usize) {
        const M: u64 = 6364136223846793005;
        const A: u64 = 1442695040888963407;
        let mut s = seed.wrapping_mul(M).wrapping_add(A);
        let mut next = || {
            s = s.wrapping_mul(M).wrapping_add(A);
            ((s >> 40) as f32) / ((1u32 << 24) as f32)
        };
        let unit = self.r.h.min(self.r.w);
        for i in 0..count {
            let (fx, fy) = (
                0.03 + next() * 0.94,
                0.04 + next() * (max_y - 0.05).max(0.1),
            );
            let (x, y) = self.pt(fx, fy);
            let br = 0.22 + next() * 0.68;
            let sz = (unit * (0.0024 + next() * 0.0036)).max(0.55);
            if glow_every > 0 && i % glow_every == 0 {
                self.glow_abs(x, y, sz * 4.2, sz * 4.2, tint.with_alpha(br * 0.32));
                if i % (glow_every * 2) == 0 {
                    let ray = sz * 2.8;
                    let rw = (sz * 0.32).max(0.4);
                    let rc = tint.with_alpha(br * 0.52);
                    self.ln((x - ray, y), (x + ray, y), rc, rw);
                    self.ln((x, y - ray), (x, y + ray), rc, rw);
                }
            }
            self.p.fill_circle(x, y, sz, tint.with_alpha(br * tint.a));
        }
    }
}
