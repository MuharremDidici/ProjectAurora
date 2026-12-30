//! Editorial Direct2D primitives: Now Playing stages, semantic tiles, recessed tab strips.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1GeometrySink, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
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
    /// Renders a sculptural Now Playing stage (`0` Vinyl, `1` Halo 64-bar ring, `2` Horizon dial).
    /// Vinyl groove specular reflections remain physically stationary regardless of `phase`.
    // Parameter list mirrors Direct2D stage draw context (bounds, art, dual accents, theme, mode, phase).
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
        self.draw_sleeve_art(sl, 9.0, art, a, b, ph, true);
    }

    /// Elevated **Halo** stage: soft ambient corona, 64-bar radial spectrum ring (brighter along
    /// elapsed playback), calibrated circular progress arc, and glowing playhead dot.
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
        let out_r = (r.w.min(r.h) * 0.48).max(22.0);
        let ar = out_r * 0.58;
        let prog = (0.58 + (ph * 0.14).sin() * 0.14).clamp(0.20, 0.88);
        let prog_r = ar + (out_r - ar) * 0.15;

        // Soft diffused atmospheric halo disc behind the spectrum ring
        self.fill_radial_glow(cx, cy, out_r * 1.18, out_r * 1.18, a.with_alpha(0.18));
        self.fill_radial_glow(cx, cy, out_r * 0.92, out_r * 0.92, b.with_alpha(0.14));
        self.fill_circle(cx, cy, out_r, Color::BLACK.with_alpha(0.24));
        self.stroke_circle(cx, cy, out_r, t.text_primary.with_alpha(0.08), 0.9, false);

        // 64-bar radial spectrum ring (played bars glow luminous, remaining bars whisper subtly)
        let bar_r0 = prog_r + 3.8;
        let bar_span = (out_r - bar_r0 - 2.0).max(4.0);
        let bar_w = (out_r * 0.028).clamp(1.2, 2.4);
        for i in 0..64usize {
            let u = i as f32 / 64.0;
            let fi = i as f32;
            let ang = u * PI * 2.0 - PI * 0.5;
            let env = (fi * 0.48 + ph * 1.25).sin().abs() * 0.48
                + (fi * 1.17 - ph * 0.85).cos().abs() * 0.34
                + (fi * 2.13 + ph * 0.4).sin().abs() * 0.18;
            let len = bar_span * (0.14 + env * 0.86);
            let played = u <= prog;
            let base = a.lerp(b, u);
            let col = if played {
                base.lerp(Color::WHITE, 0.22).with_alpha(0.92)
            } else {
                t.text_primary.with_alpha(0.26)
            };
            let (ca, sa) = (ang.cos(), ang.sin());
            self.draw_line(
                cx + ca * bar_r0,
                cy + sa * bar_r0,
                cx + ca * (bar_r0 + len),
                cy + sa * (bar_r0 + len),
                col,
                bar_w,
                false,
            );
        }

        // Calibrated circular progress track, glowing elapsed arc, and playhead dot
        self.draw_progress_arc_and_playhead(cx, cy, prog_r, prog, a, b, t);

        let art_r = RectF::new(cx - ar, cy - ar, ar * 2.0, ar * 2.0);
        self.fill_circle(cx, cy + 2.0, ar + 1.5, Color::BLACK.with_alpha(0.36));
        self.draw_sleeve_art(art_r, ar, art, a, b, ph, false);
    }

    /// Elevated **Horizon** stage: atmospheric glow, mirrored twin multi-layer waveform ribbons
    /// with overlaid spectrum bars, calibrated 72-tick concentric dial, and glowing playhead dot.
    fn draw_horizon_stage(
        &self,
        r: RectF,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
        ph: f32,
    ) {
        let (cx, cy) = (r.center_x(), r.center_y());
        let dial_r = (r.h * 0.45).min(r.w * 0.27).max(20.0);
        let ar = dial_r * 0.72;
        let prog = (0.44 + (ph * 0.16).sin() * 0.14).clamp(0.18, 0.86);

        // Atmospheric wide backdrop bloom & subtle horizon datum line
        self.fill_radial_glow(cx, cy, r.w * 0.46, r.h * 0.44, a.with_alpha(0.22));
        self.fill_radial_glow(
            cx + r.w * 0.24,
            cy,
            r.w * 0.24,
            r.h * 0.34,
            b.with_alpha(0.16),
        );
        self.draw_line(
            r.x + 6.0,
            cy,
            r.right() - 6.0,
            cy,
            t.text_primary.with_alpha(0.12),
            0.85,
            false,
        );

        // Mirrored twin waveform contour ribbons + rounded capsule spectrum wings
        let wing_span = (r.w * 0.5 - dial_r - 12.0).max(10.0);
        for side in [-1.0_f32, 1.0_f32] {
            let base = if side < 0.0 {
                cx - dial_r - 6.0
            } else {
                cx + dial_r + 6.0
            };
            // Layered translucent mirrored wave ribbons
            for layer in 0..3usize {
                let lf = layer as f32;
                let col = a.lerp(b, lf * 0.42).with_alpha(0.28 - lf * 0.065);
                for mirror in [-1.0_f32, 1.0_f32] {
                    let pts: Vec<(f32, f32)> = (0..=18)
                        .map(|k| {
                            let u = k as f32 / 18.0;
                            let env = (1.0 - u * 0.62) * (0.35 + (u * PI).sin() * 0.65);
                            let amp = r.h * (0.20 + lf * 0.085);
                            let wave = (u * PI * (2.4 + lf * 0.7) + ph * 0.9 + lf * 0.9)
                                .sin()
                                .abs();
                            let px = base + side * u * wing_span;
                            let py = cy + mirror * env * amp * (0.32 + wave * 0.68);
                            (px, py)
                        })
                        .collect();
                    self.stroke_polyline(&pts, col, 1.15 - lf * 0.22);
                }
            }
            // Crisp vertical mirrored equalizer bars floating over the ribbons
            let bars = 12usize;
            for i in 0..bars {
                let u = (i + 1) as f32 / bars as f32;
                let bx = base + side * u * wing_span;
                let osc = ((i as f32 * 0.82 + ph * 1.1).sin().abs() * 0.62
                    + (i as f32 * 1.53 - ph * 0.6).cos().abs() * 0.38)
                    .max(0.18);
                let h = (1.0 - u * 0.56) * osc * r.h * 0.34;
                let col = a
                    .lerp(b, u)
                    .lerp(Color::WHITE, 0.22)
                    .with_alpha(0.84 * (1.0 - u * 0.24));
                self.fill_rounded_rect(RectF::new(bx - 1.35, cy - h, 2.7, h * 2.0), 1.35, col);
            }
        }

        // Calibrated 72-tick concentric instrument dial surrounding circular sleeve art
        self.fill_circle(cx, cy, dial_r + 3.0, Color::BLACK.with_alpha(0.32));
        self.stroke_circle(
            cx,
            cy,
            dial_r + 2.0,
            t.text_primary.with_alpha(0.12),
            0.85,
            false,
        );
        self.stroke_circle(
            cx,
            cy,
            ar + 2.5,
            t.text_primary.with_alpha(0.10),
            0.75,
            false,
        );
        for i in 0..72usize {
            let u = i as f32 / 72.0;
            let ang = u * PI * 2.0 - PI * 0.5;
            let major = i % 6 == 0;
            let r_in = if major { ar + 5.0 } else { ar + 7.2 };
            let r_out = dial_r - (if major { 0.0 } else { 2.0 });
            let played = u <= prog;
            let col = if played {
                a.lerp(b, u)
                    .lerp(Color::WHITE, 0.30)
                    .with_alpha(if major { 0.94 } else { 0.68 })
            } else {
                t.text_primary.with_alpha(if major { 0.48 } else { 0.20 })
            };
            let (ca, sa) = (ang.cos(), ang.sin());
            self.draw_line(
                cx + ca * r_in,
                cy + sa * r_in,
                cx + ca * r_out,
                cy + sa * r_out,
                col,
                if major { 1.45 } else { 0.9 },
                false,
            );
        }

        // Glowing calibrated progress arc + playhead dot aligned cleanly on the inner ring
        self.draw_progress_arc_and_playhead(cx, cy, ar + 3.2, prog, a, b, t);

        let art_r = RectF::new(cx - ar, cy - ar, ar * 2.0, ar * 2.0);
        self.draw_sleeve_art(art_r, ar, art, a, b, ph, false);
    }

    // Parameter list mirrors Direct2D progress arc geometry (center, radius, progress, accents, theme).
    #[allow(clippy::too_many_arguments)]
    fn draw_progress_arc_and_playhead(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        prog: f32,
        a: Color,
        b: Color,
        t: &ThemeSnapshot,
    ) {
        self.stroke_circle(cx, cy, r, t.text_primary.with_alpha(0.14), 1.6, false);
        let a0 = -PI * 0.5;
        let sweep = (prog.clamp(0.02, 0.99)) * PI * 2.0;
        let a1 = a0 + sweep;
        let p0 = (cx + a0.cos() * r, cy + a0.sin() * r);
        let p1 = (cx + a1.cos() * r, cy + a1.sin() * r);
        let arc_size = if sweep > PI {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        };
        let head_col = a.lerp(b, prog).lerp(Color::WHITE, 0.34);

        if let Some(br) = self.linear_gradient(
            p0,
            p1,
            &[(0.0, a.lerp(Color::WHITE, 0.18)), (1.0, head_col)],
        ) {
            // SAFETY: `d2d_factory` creates a valid open arc geometry closed cleanly before draw.
            unsafe {
                if let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(
                            D2D_POINT_2F { x: p0.0, y: p0.1 },
                            D2D1_FIGURE_BEGIN_HOLLOW,
                        );
                        let seg = D2D1_ARC_SEGMENT {
                            point: D2D_POINT_2F { x: p1.0, y: p1.1 },
                            size: D2D_SIZE_F {
                                width: r,
                                height: r,
                            },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: arc_size,
                        };
                        sink.AddArc(&seg);
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        if sink.Close().is_ok() {
                            self.dc
                                .DrawGeometry(&geo, &br, 2.2, Some(&self.gpu.round_stroke));
                        }
                    }
                }
            }
        }
        // Soft radial halo + crisp white glowing playhead bead
        self.fill_radial_glow(p1.0, p1.1, 9.0, 9.0, head_col.with_alpha(0.55));
        self.fill_circle(p1.0, p1.1, 3.6, Color::WHITE);
        self.stroke_circle(p1.0, p1.1, 3.6, head_col, 1.0, false);
    }

    // Parameter list passes album sleeve bounds, rounding, optional bitmap, dual accents, phase, and mini-EQ toggle.
    #[allow(clippy::too_many_arguments)]
    fn draw_sleeve_art(
        &self,
        sl: RectF,
        rad: f32,
        art: Option<&ID2D1Bitmap1>,
        a: Color,
        b: Color,
        ph: f32,
        show_eq: bool,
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
        if show_eq {
            let bc = Color::WHITE.with_alpha(0.92);
            for (i, bh) in [5.0_f32, 9.5, 13.0, 7.5].iter().enumerate() {
                let mh = (*bh + (ph + i as f32 * 0.9).sin() * 1.4).max(3.0);
                let bx = sl.x + 9.0 + i as f32 * 4.2;
                self.fill_rounded_rect(RectF::new(bx, sl.bottom() - 8.0 - mh, 2.2, mh), 1.1, bc);
            }
        }
        if cl {
            self.pop_rounded_clip();
        }
        self.stroke_rounded_rect(sl, rad, Color::WHITE.with_alpha(0.24), 0.9, false);
    }

    /// Draws a calm semantic quick-control tile with tonal gradient, contour waves, icon badge,
    /// crisp label, and sleek `2.5 DIP` bottom status bar (zero neon outline boxes).
    // Parameter list directly maps tile geometry, copy, semantic tone, state, theme, DPI, and cache.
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
    // Parameter list mirrors Direct2D tab strip draw inputs (bounds, items, active index, theme, DPI, cache).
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

    // Parameter list defines an annular sector directly (center, inner/outer radii, start/end angles, color).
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::render_offscreen_rgba;
    use crate::GpuContext;
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use std::path::PathBuf;

    #[test]
    fn editorial_stages_vinyl_halo_horizon_render_cleanly() -> anyhow::Result<()> {
        let gpu = GpuContext::new()?;
        let win = WindowsSystemPalette::default();
        let theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
        let img = render_offscreen_rgba(&gpu, 1080, 320, 144.0, |p, w, h| {
            p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#0A0F1E"));
            let card_w = (w - 48.0) / 3.0;
            for mode in 0u8..3u8 {
                let cr = RectF::new(12.0 + mode as f32 * (card_w + 12.0), 16.0, card_w, h - 32.0);
                p.fill_rounded_rect(cr, 14.0, Color::from_hex("#11182C"));
                p.draw_vinyl_media_stage(
                    cr.inset(8.0, 8.0),
                    None,
                    theme.accent_primary,
                    theme.accent_secondary,
                    &theme,
                    mode,
                    0.42,
                );
                p.stroke_rounded_rect(cr, 14.0, Color::WHITE.with_alpha(0.14), 0.9, false);
            }
        })?;
        assert_eq!(img.dimensions(), (1080, 320));
        let lit = img
            .pixels()
            .filter(|px| px[0] > 40 || px[1] > 40 || px[2] > 50)
            .count();
        assert!(
            lit > 10_000,
            "editorial media stages appear empty ({lit} lit px)"
        );
        if let Some(dir) = std::env::var_os("AURORA_GOLDEN_DIR") {
            let out = PathBuf::from(dir).join("media-stages-vinyl-halo-horizon-150dpi.png");
            if let Some(parent) = out.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            img.save(&out)?;
        }
        Ok(())
    }
}
