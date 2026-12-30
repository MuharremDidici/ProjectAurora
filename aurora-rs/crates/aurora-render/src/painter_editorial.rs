//! Editorial Direct2D primitives: Now Playing stages, semantic tiles, recessed tab strips.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_POINT_2F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1GeometrySink, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};

use crate::{FontFamily, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

/// Calm semantic tonal palette for [`Painter::draw_semantic_quick_tile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticTileTone {
    Emerald,
    Sapphire,
    Amethyst,
    Amber,
}

impl SemanticTileTone {
    /// Returns `(top_left_bg, bot_right_bg, badge_bg, accent_indicator)` for mode polarity.
    pub fn colors(self, light: bool) -> (Color, Color, Color, Color) {
        const LIGHT: [(&str, &str, &str); 4] = [
            ("#DDF4EE", "#F2FBF8", "#059669"),
            ("#DFECFE", "#F3F8FF", "#2563EB"),
            ("#ECE3FC", "#F8F4FF", "#7C3AED"),
            ("#FBEED6", "#FFF9EE", "#D97706"),
        ];
        const DARK: [(&str, &str, &str); 4] = [
            ("#0E3C3B", "#0B1A22", "#34D399"),
            ("#182E58", "#0E172C", "#60A5FA"),
            ("#322054", "#151128", "#C084FC"),
            ("#452A14", "#1A130F", "#FBBF24"),
        ];
        let (a, b, c) = if light { LIGHT } else { DARK }[self as usize];
        let ind = Color::from_hex(c);
        let ba = if light { 0.14 } else { 0.17 };
        (
            Color::from_hex(a),
            Color::from_hex(b),
            ind.with_alpha(ba),
            ind,
        )
    }
}

impl Painter<'_> {
    /// Renders a sculptural Now Playing stage (`0` Vinyl, `1` Halo 48-bar ring, `2` Horizon).
    /// Vinyl groove specular reflections remain physically stationary regardless of `phase`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_vinyl_media_stage(
        &self,
        r: RectF,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
        mode: u8,
        ph: f32,
    ) {
        if r.w < 24.0 || r.h < 24.0 {
            return;
        }
        self.push_clip(r);
        match mode {
            1 => self.draw_halo_stage(r, art, a, b, t, ph),
            2 => self.draw_horizon_stage(r, art, a, b, t, ph),
            _ => self.draw_vinyl_stage(r, art, a, b, t, ph),
        }
        self.pop_clip();
    }

    fn draw_vinyl_stage(
        &self,
        r: RectF,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
        ph: f32,
    ) {
        let wc = t.text_primary.with_alpha(0.14);
        for side in [-1.0_f32, 1.0_f32] {
            for k in 0..3 {
                let by = r.center_y() + (k as f32 - 1.0) * 7.5;
                let xf = |u: f32| if side < 0.0 { r.x } else { r.right() } - side * u * r.w * 0.22;
                let (wp, wa) = (ph * 0.8 + k as f32 * 0.7, 3.0 + k as f32 * 0.8);
                self.stroke_wave(xf, by, wp, wa, 0.0, wc);
            }
        }
        let sz = (r.h - 10.0).min(r.w * 0.56).max(28.0);
        let dr = sz * 0.47;
        let sx0 = r.center_x() - (sz + dr * 1.18) * 0.5;
        let sl = RectF::new(sx0, r.center_y() - sz * 0.5, sz, sz);
        let (dx, dy, lr) = (sl.right() + dr * 0.16, sl.center_y(), dr * 0.36);
        self.fill_circle(dx, dy + 2.5, dr + 1.8, Color::BLACK.with_alpha(0.32));
        self.fill_circle(dx, dy, dr, Color::from_hex("#090B10"));
        for g in 0..8 {
            let gr = lr + 4.0 + (dr - lr - 5.5) * (g as f32 / 7.0);
            let ga = if g % 2 == 0 { 0.085 } else { 0.035 };
            self.stroke_circle(dx, dy, gr, Color::WHITE.with_alpha(ga), 0.75, false);
        }
        // Stationary angled specular bow-tie reflections across vinyl grooves.
        let (w1, w2) = (
            Color::WHITE.with_alpha(0.06),
            Color::WHITE.with_alpha(0.095),
        );
        for &(a0, a1) in &[(-1.05_f32, -0.35), (2.08, 2.78)] {
            self.fill_wedge(dx, dy, lr + 2.0, dr - 1.5, a0, a1, w1);
            self.fill_wedge(dx, dy, lr + 2.5, dr - 2.0, a0 + 0.16, a1 - 0.16, w2);
        }
        self.stroke_circle(dx, dy, dr - 0.5, Color::WHITE.with_alpha(0.18), 0.9, false);
        self.fill_circle(dx, dy, lr, a.lerp(Color::from_hex("#CBD5E1"), 0.58));
        self.stroke_circle(
            dx,
            dy,
            lr * 0.86,
            Color::BLACK.with_alpha(0.18),
            0.75,
            false,
        );
        let eq = Color::from_hex("#0F172A").with_alpha(0.62);
        for sx in [-1.0_f32, 1.0_f32] {
            for (bi, bh) in [0.16_f32, 0.28, 0.20].iter().enumerate() {
                let (bx, h) = (dx + sx * (lr * 0.36 + bi as f32 * 2.5), lr * bh);
                self.fill_rounded_rect(RectF::new(bx - 0.7, dy - h * 0.5, 1.4, h), 0.7, eq);
            }
        }
        self.fill_circle(dx, dy, lr * 0.20, Color::from_hex("#0F172A"));
        self.fill_circle(dx, dy, lr * 0.08, Color::WHITE.with_alpha(0.85));
        let sh = RectF::new(sl.x + 4.0, sl.y + 3.0, sl.w, sl.h);
        self.fill_rounded_rect(sh, 9.0, Color::BLACK.with_alpha(0.36));
        self.draw_sleeve_art(sl, 9.0, art, a, b, ph);
    }

    fn draw_halo_stage(
        &self,
        r: RectF,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
        ph: f32,
    ) {
        let (cx, cy) = (r.center_x(), r.center_y());
        let out_r = (r.w.min(r.h) * 0.48).max(20.0);
        let ar = out_r * 0.62;
        self.stroke_circle(cx, cy, out_r, t.text_primary.with_alpha(0.08), 1.0, false);
        for i in 0..48 {
            let fi = i as f32;
            let ang = fi / 48.0 * PI * 2.0 - PI * 0.5;
            let s = (fi * 0.55 + ph * 1.4).sin().abs() * 0.62;
            let c = (fi * 1.3 - ph * 0.7).cos().abs() * 0.38;
            let (r0, r1) = (ar + 3.0, ar + 3.0 + (out_r - ar - 3.0) * (s + c).max(0.14));
            let col = a.lerp(b, fi / 48.0).with_alpha(0.82);
            let (ca, sa) = (ang.cos(), ang.sin());
            let (x0, y0, x1, y1) = (cx + ca * r0, cy + sa * r0, cx + ca * r1, cy + sa * r1);
            self.draw_line(x0, y0, x1, y1, col, 1.8, false);
        }
        let art_r = RectF::new(cx - ar, cy - ar, ar * 2.0, ar * 2.0);
        self.draw_sleeve_art(art_r, ar, art, a, b, ph);
    }

    fn draw_horizon_stage(
        &self,
        r: RectF,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
        ph: f32,
    ) {
        let cy = r.center_y();
        self.fill_radial_glow(r.center_x(), cy, r.w * 0.44, r.h * 0.42, a.with_alpha(0.20));
        let hc = t.text_primary.with_alpha(0.12);
        self.draw_line(r.x + 6.0, cy, r.right() - 6.0, cy, hc, 0.85, false);
        let sz = (r.h * 0.74).min(r.w * 0.42).max(24.0);
        let sl = RectF::new(r.center_x() - sz * 0.5, cy - sz * 0.5, sz, sz);
        let span = (r.w * 0.5 - sz * 0.5 - 12.0).max(8.0);
        for side in [-1.0_f32, 1.0_f32] {
            for i in 0..9 {
                let u = (i + 1) as f32 / 9.0;
                let base = if side < 0.0 {
                    sl.x - 8.0
                } else {
                    sl.right() + 8.0
                };
                let bx = base + side * u * span;
                let h =
                    (1.0 - u * 0.65) * ((i as f32 * 0.8 + ph).sin().abs() * 0.7 + 0.3) * r.h * 0.34;
                let col = a.lerp(b, u).with_alpha(0.75 * (1.0 - u * 0.3));
                self.fill_rounded_rect(RectF::new(bx - 1.4, cy - h, 2.8, h * 2.0), 1.4, col);
            }
        }
        self.draw_sleeve_art(sl, 9.0, art, a, b, ph);
    }

    fn draw_sleeve_art(
        &self,
        sl: RectF,
        rad: f32,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        ph: f32,
    ) {
        if let Some(bmp) = art {
            self.draw_bitmap(bmp, sl, rad, 1.0);
        } else {
            let cl = self.push_rounded_clip(sl, rad);
            let (s1, s2) = (Color::from_hex("#1B2452"), Color::from_hex("#5D3C76"));
            self.fill_linear_gradient_rounded(sl, 0.0, s1, s2, true);
            let (sx, sy) = (sl.right() - sl.w * 0.14, sl.y + sl.h * 0.56);
            let glow = Color::from_hex("#FB7185").with_alpha(0.58);
            self.fill_radial_glow(sx, sy, sl.w * 0.52, sl.h * 0.34, glow);
            self.fill_circle(
                sx,
                sy,
                sl.w * 0.16,
                Color::from_hex("#FDBA74").with_alpha(0.85),
            );
            let (x0, y0, w, h) = (sl.x, sl.y, sl.w, sl.h);
            for &(u, v) in &[(0.18_f32, 0.16), (0.38, 0.10), (0.64, 0.18), (0.78, 0.12)] {
                self.fill_circle(x0 + w * u, y0 + h * v, 0.9, Color::WHITE.with_alpha(0.58));
            }
            let rpts = [
                (x0, y0 + h * 0.68),
                (x0 + w * 0.24, y0 + h * 0.44),
                (x0 + w * 0.48, y0 + h * 0.59),
                (x0 + w * 0.72, y0 + h * 0.49),
                (sl.right(), y0 + h * 0.65),
                (sl.right(), sl.bottom()),
                (x0, sl.bottom()),
            ];
            self.fill_poly(&rpts, Color::from_hex("#1E254F").with_alpha(0.92));
            let lake = RectF::new(x0, y0 + h * 0.67, w, h * 0.33);
            let l1 = a.lerp(Color::from_hex("#7C3AED"), 0.5).with_alpha(0.65);
            self.fill_linear_gradient_rounded(lake, 0.0, l1, Color::from_hex("#0D152C"), true);
            let rc = b.lerp(Color::from_hex("#FDBA74"), 0.65).with_alpha(0.32);
            for li in 0..4 {
                let ly = lake.y + 4.0 + li as f32 * lake.h * 0.21;
                let (lx, rx) = (x0 + w * (0.26 - li as f32 * 0.03), sl.right() - w * 0.12);
                self.draw_line(lx, ly, rx, ly, rc, 1.0, false);
            }
            if cl {
                self.pop_rounded_clip();
            }
        }
        let cl = self.push_rounded_clip(sl, rad);
        let sp = Color::WHITE.with_alpha(0.18);
        self.draw_line(sl.x + 2.0, sl.y, sl.x + 2.0, sl.bottom(), sp, 1.0, false);
        let bc = Color::WHITE.with_alpha(0.92);
        for (i, bh) in [5.0_f32, 9.5, 13.0, 7.5].iter().enumerate() {
            let mh = (*bh + (ph + i as f32 * 0.9).sin() * 1.4).max(3.0);
            let bx = sl.x + 9.0 + i as f32 * 4.2;
            self.fill_rounded_rect(RectF::new(bx, sl.bottom() - 8.0 - mh, 2.2, mh), 1.1, bc);
        }
        if cl {
            self.pop_rounded_clip();
        }
        self.stroke_rounded_rect(sl, rad, Color::WHITE.with_alpha(0.24), 0.9, false);
    }

    /// Draws a calm semantic quick-control tile with tonal gradient, contour waves, icon badge,
    /// crisp label, and sleek `2.5 DIP` bottom status bar (zero neon outline boxes).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_semantic_quick_tile(
        &self,
        r: RectF,
        radius: f32,
        icon: IconKind,
        label: &str,
        kicker: Option<&str>,
        tone: SemanticTileTone,
        active: bool,
        state: InteractionState,
        t: &ThemeSnapshot,
        s: f32,
        tc: &mut TextLayoutCache,
    ) {
        let (light, hc) = (t.color_mode == ColorMode::Light, t.is_high_contrast);
        let (c1, c2, badge_bg, ind) = tone.colors(light);
        let dr = if state == InteractionState::Pressed {
            r.inset(r.w * 0.015, r.h * 0.015)
        } else {
            r
        };
        let rad = radius.min(dr.w * 0.5).min(dr.h * 0.5).max(4.0);
        let cl = self.push_rounded_clip(dr, rad);
        if active && !hc {
            let end = (dr.right(), dr.bottom());
            if let Some(br) = self.linear_gradient((dr.x, dr.y), end, &[(0.0, c1), (1.0, c2)]) {
                // SAFETY: `dc` and cached gradient `br` are valid Direct2D COM objects.
                unsafe {
                    self.dc.FillRectangle(&dr.to_d2d(), &br);
                }
            }
            let wc = if light {
                ind.with_alpha(0.11)
            } else {
                Color::WHITE.with_alpha(0.055)
            };
            for wi in 0..4 {
                let by = dr.y + dr.h * (0.48 + wi as f32 * 0.11);
                self.stroke_wave(|u| dr.x + u * dr.w, by, wi as f32 * 0.35, 5.5, 6.0, wc);
            }
        } else {
            self.fill_rounded_rect(dr, rad, t.control_rest);
        }
        if state == InteractionState::Hover && !hc {
            let ha = if light { 0.25 } else { 0.06 };
            self.fill_rect(dr, Color::WHITE.with_alpha(ha));
        }
        if cl {
            self.pop_rounded_clip();
        }
        let bc = if hc {
            t.border_strong
        } else if active {
            ind.with_alpha(if light { 0.26 } else { 0.22 })
        } else {
            t.border_subtle.with_alpha(t.border_subtle.a * 0.50)
        };
        self.stroke_rounded_rect(dr, rad, bc, if hc { 2.0 } else { 1.0 }, false);
        if state.shows_focus_ring() {
            self.draw_focus_ring(dr, rad, t);
        }
        let bg = RectF::new(dr.x + 10.0, dr.y + 8.0, 24.0, 24.0);
        self.fill_rounded_rect(
            bg,
            7.0,
            if active {
                badge_bg
            } else {
                t.surface3.with_alpha(0.65)
            },
        );
        let ic = match (active, light) {
            (false, _) => t.text_secondary,
            (true, true) => ind,
            (true, false) => ind.lerp(Color::WHITE, 0.28),
        };
        self.draw_icon(icon, bg.center_x(), bg.center_y(), 12.5, ic);
        if let Some(k) = kicker {
            let kr = RectF::new(
                bg.right() + 6.0,
                dr.y + 11.0,
                dr.right() - bg.right() - 16.0,
                16.0,
            );
            let kc = if active { ic } else { t.text_secondary };
            self.draw_text_role(
                k,
                kr,
                TypeRole::ChipSecondary,
                kc,
                TextAlign::Right,
                true,
                false,
                s,
                tc,
            );
        }
        let lr = RectF::new(dr.x + 11.0, dr.bottom() - 25.0, dr.w - 22.0, 16.0);
        let lc = if active {
            t.text_primary
        } else {
            t.text_secondary
        };
        self.draw_text_role(
            label,
            lr,
            TypeRole::Control,
            lc,
            TextAlign::Left,
            true,
            false,
            s,
            tc,
        );
        let bw = if active {
            (dr.w * 0.34).clamp(24.0, 54.0)
        } else {
            14.0
        };
        let bar = if active {
            ind.with_alpha(0.92)
        } else {
            t.text_secondary.with_alpha(0.28)
        };
        self.fill_rounded_rect(
            RectF::new(dr.x + 11.0, dr.bottom() - 7.5, bw, 2.5),
            1.25,
            bar,
        );
    }

    /// Draws a sleek recessed pill tab trough with borderless inactive tabs and one soft capsule.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_recessed_tab_strip(
        &self,
        r: RectF,
        items: &[(IconKind, &str)],
        active_idx: usize,
        t: &ThemeSnapshot,
        s: f32,
        tc: &mut TextLayoutCache,
    ) {
        if items.is_empty() || r.w <= 16.0 || r.h <= 12.0 {
            return;
        }
        let (light, hc, rad) = (
            t.color_mode == ColorMode::Light,
            t.is_high_contrast,
            r.h * 0.5,
        );
        let trough = match (hc, light) {
            (true, _) => t.surface2,
            (false, true) => t.surface3.with_alpha(0.76),
            (false, false) => Color::BLACK.with_alpha(0.32),
        };
        let rim = if hc {
            t.border_strong
        } else {
            t.border_subtle.with_alpha(0.34)
        };
        self.fill_rounded_rect(r, rad, trough);
        self.stroke_rounded_rect(r, rad, rim, if hc { 2.0 } else { 0.85 }, false);

        let (sw, ch) = ((r.w - 6.0) / items.len() as f32, (r.h - 6.0).max(8.0));
        let cr = ch * 0.5;
        for (i, &(ico, label)) in items.iter().enumerate() {
            let sr = RectF::new(r.x + 3.0 + i as f32 * sw, r.y + 3.0, sw, ch);
            let act = i == active_idx;
            if act {
                if !hc && light {
                    let sh = RectF::new(sr.x, sr.y + 1.0, sr.w, sr.h);
                    self.fill_rounded_rect(sh, cr, Color::BLACK.with_alpha(0.10));
                }
                let fill = match (hc, light) {
                    (true, _) => t.accent_primary,
                    (false, true) => Color::WHITE,
                    (false, false) => t.surface_elevated.lerp(Color::WHITE, 0.10),
                };
                self.fill_rounded_rect(sr, cr, fill);
                if !hc {
                    let cl = self.push_rounded_clip(sr, cr);
                    let sp = Color::WHITE.with_alpha(if light { 0.50 } else { 0.18 });
                    self.fill_rect(RectF::new(sr.x, sr.y + 0.5, sr.w, 1.0), sp);
                    if cl {
                        self.pop_rounded_clip();
                    }
                    let rm = t.border_strong.with_alpha(if light { 0.22 } else { 0.34 });
                    self.stroke_rounded_rect(sr, cr, rm, 0.85, false);
                }
            }
            let ic = if !act {
                t.text_secondary
            } else if hc {
                t.accent_ink
            } else {
                t.accent_primary
            };
            let tx = if !act {
                t.text_secondary
            } else if hc {
                t.accent_ink
            } else {
                t.text_primary
            };
            let tw = self
                .measure_text_width(label, 12.0, 500, FontFamily::Ui)
                .min(sw - 28.0);
            let x0 = sr.center_x() - (19.0 + tw) * 0.5;
            self.draw_icon(ico, x0 + 6.5, sr.center_y(), 12.5, ic);
            let lr = RectF::new(x0 + 19.0, sr.y, tw + 4.0, sr.h);
            self.draw_text_role(
                label,
                lr,
                TypeRole::Control,
                tx,
                TextAlign::Left,
                true,
                false,
                s,
                tc,
            );
        }
    }

    fn stroke_wave(&self, xf: impl Fn(f32) -> f32, by: f32, ph: f32, amp: f32, sl: f32, c: Color) {
        let pts: Vec<_> = (0..14)
            .map(|k| {
                let u = k as f32 / 13.0;
                let a = if sl > 0.0 { amp } else { u * amp };
                (xf(u), by + (u * PI * 1.55 + ph).sin() * a - u * sl)
            })
            .collect();
        self.stroke_polyline(&pts, c, 0.8);
    }

    fn fill_path(&self, col: Color, build: impl FnOnce(&ID2D1GeometrySink)) {
        let Some(brush) = self.solid_brush(col) else {
            return;
        };
        // SAFETY: `d2d_factory` constructs a path geometry closed cleanly before `FillGeometry`.
        unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            build(&sink);
            if sink.Close().is_ok() {
                self.dc.FillGeometry(&geo, &brush, None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_wedge(&self, cx: f32, cy: f32, ri: f32, ro: f32, a0: f32, a1: f32, col: Color) {
        let pt = |r: f32, a: f32| D2D_POINT_2F {
            x: cx + a.cos() * r,
            y: cy + a.sin() * r,
        };
        let arc = |p, r, sw| D2D1_ARC_SEGMENT {
            point: p,
            size: D2D_SIZE_F {
                width: r,
                height: r,
            },
            rotationAngle: 0.0,
            sweepDirection: sw,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        self.fill_path(col, |sink| {
            // SAFETY: `sink` is an open valid `ID2D1GeometrySink` inside `fill_path`.
            unsafe {
                sink.BeginFigure(pt(ro, a0), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddArc(&arc(pt(ro, a1), ro, D2D1_SWEEP_DIRECTION_CLOCKWISE));
                sink.AddLine(pt(ri, a1));
                sink.AddArc(&arc(pt(ri, a0), ri, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
        });
    }

    fn fill_poly(&self, pts: &[(f32, f32)], col: Color) {
        let Some(&first) = pts.first() else {
            return;
        };
        self.fill_path(col, |sink| {
            // SAFETY: `sink` is an open valid `ID2D1GeometrySink` inside `fill_path`.
            unsafe {
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: first.0,
                        y: first.1,
                    },
                    D2D1_FIGURE_BEGIN_FILLED,
                );
                for &(x, y) in &pts[1..] {
                    sink.AddLine(D2D_POINT_2F { x, y });
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
        });
    }
}
