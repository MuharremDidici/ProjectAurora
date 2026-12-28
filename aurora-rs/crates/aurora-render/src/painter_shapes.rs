use aurora_core::Color;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

use crate::{Painter, RectF};

impl Painter<'_> {
    /// Multi-ring smooth GPU elevation shadow without offscreen pass stalls.
    pub fn draw_soft_shadow(
        &self,
        r: RectF,
        radius: f32,
        intensity: f32,
        y_offset: f32,
        spread: f32,
    ) {
        if intensity <= 0.01 {
            return;
        }
        let rings = 5;
        for i in (1..=rings).rev() {
            let frac = i as f32 / rings as f32;
            let expand = spread * frac;
            let sr = RectF::new(
                r.x - expand,
                r.y + y_offset * frac - expand * 0.35,
                r.w + expand * 2.0,
                r.h + expand * 2.0,
            );
            let alpha = intensity * 0.24 * (1.0 - frac * 0.72);
            self.fill_rounded_rect(sr, radius + expand * 0.55, Color::BLACK.with_alpha(alpha));
        }
    }

    /// Cyber HUD chamfered octagon / trapezoid with genuine unclipped outer glow.
    pub fn draw_chamfered_shell(
        &self,
        pts: &[(f32, f32)],
        fill_top: Color,
        fill_bot: Color,
        border_color: Color,
        glow_color: Color,
        border_width: f32,
    ) {
        let Some(&first) = pts.first() else {
            return;
        };
        if pts.len() < 3 {
            return;
        }
        // SAFETY: `d2d_factory` creates a valid path geometry populated and closed before draw.
        let geo = unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: first.0,
                    y: first.1,
                },
                D2D1_FIGURE_BEGIN_FILLED,
            );
            for &(px, py) in &pts[1..] {
                sink.AddLine(D2D_POINT_2F { x: px, y: py });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                return;
            }
            geo
        };

        if glow_color.a > 0.01 {
            for &(w, a_mul) in &[(10.0f32, 0.14f32), (5.0, 0.26)] {
                if let Some(gb) = self.solid_brush(glow_color.with_alpha(glow_color.a * a_mul)) {
                    // SAFETY: `dc`, `geo`, `gb`, and `round_stroke` are valid COM interfaces.
                    unsafe {
                        self.dc
                            .DrawGeometry(&geo, &gb, w, Some(&self.gpu.round_stroke));
                    }
                }
            }
        }

        let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        if let Some(brush) = self.linear_gradient(
            (first.0, min_y),
            (first.0, max_y),
            &[(0.0, fill_top), (1.0, fill_bot)],
        ) {
            // SAFETY: `dc`, `geo`, and cached `brush` are valid Direct2D COM interfaces.
            unsafe {
                self.dc.FillGeometry(&geo, &brush, None);
            }
        }

        if let Some(bb) = self.solid_brush(border_color) {
            // SAFETY: `dc`, `geo`, and `bb` are valid Direct2D COM interfaces.
            unsafe {
                self.dc.DrawGeometry(&geo, &bb, border_width, None);
            }
        }
    }

    /// Procedural Mono Matrix dot-matrix texture inside a clipped region.
    pub fn draw_dot_matrix(&self, r: RectF, spacing: f32, dot_color: Color) {
        if dot_color.a <= 0.001 || spacing < 4.0 {
            return;
        }
        let Some(b) = self.solid_brush(dot_color) else {
            return;
        };
        let mut y = r.y + spacing * 0.5;
        // SAFETY: `dc` and `b` are valid Direct2D COM interfaces for the duration of the loop.
        unsafe {
            while y < r.bottom() - 2.0 {
                let mut x = r.x + spacing * 0.5;
                while x < r.right() - 2.0 {
                    let ell = D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x, y },
                        radiusX: 0.85,
                        radiusY: 0.85,
                    };
                    self.dc.FillEllipse(&ell, &b);
                    x += spacing;
                }
                y += spacing;
            }
        }
    }

    /// Procedural Cyber HUD blueprint grid + corner targeting reticles.
    pub fn draw_cyber_blueprint(
        &self,
        r: RectF,
        grid_color: Color,
        accent1: Color,
        accent2: Color,
    ) {
        if let Some(gb) = self.solid_brush(grid_color) {
            // SAFETY: `dc` and `gb` are valid Direct2D COM interfaces.
            unsafe {
                let mut x = r.x + 16.0;
                while x < r.right() {
                    self.dc.DrawLine(
                        D2D_POINT_2F { x, y: r.y },
                        D2D_POINT_2F { x, y: r.bottom() },
                        &gb,
                        0.75,
                        None,
                    );
                    x += 16.0;
                }
                let mut y = r.y + 16.0;
                while y < r.bottom() {
                    self.dc.DrawLine(
                        D2D_POINT_2F { x: r.x, y },
                        D2D_POINT_2F { x: r.right(), y },
                        &gb,
                        0.75,
                        None,
                    );
                    y += 16.0;
                }
            }
        }
        let len = 10.0f32.min(r.w * 0.25).min(r.h * 0.25);
        self.draw_line(r.x, r.y + 1.0, r.x + len, r.y + 1.0, accent1, 2.0, false);
        self.draw_line(r.x + 1.0, r.y, r.x + 1.0, r.y + len, accent1, 2.0, false);
        self.draw_line(
            r.right() - len,
            r.bottom() - 1.0,
            r.right(),
            r.bottom() - 1.0,
            accent2,
            2.0,
            false,
        );
        self.draw_line(
            r.right() - 1.0,
            r.bottom() - len,
            r.right() - 1.0,
            r.bottom(),
            accent2,
            2.0,
            false,
        );
    }

    /// Crisp filled Direct2D telemetry sparkline curve.
    pub fn draw_sparkline(&self, samples: &[f32], r: RectF, stroke_color: Color, fill_alpha: f32) {
        if samples.len() < 2 || r.w <= 4.0 || r.h <= 4.0 {
            return;
        }
        let max_v = samples.iter().copied().fold(10.0f32, f32::max).max(1.0);
        let step_x = r.w / (samples.len() - 1) as f32;
        let pts: Vec<D2D_POINT_2F> = samples
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let norm = (v / max_v).clamp(0.0, 1.0);
                D2D_POINT_2F {
                    x: r.x + i as f32 * step_x,
                    y: r.bottom() - norm * (r.h - 4.0) - 2.0,
                }
            })
            .collect();

        if let Some(brush) = self.linear_gradient(
            (r.x, r.y),
            (r.x, r.bottom()),
            &[
                (0.0, stroke_color.with_alpha(fill_alpha)),
                (1.0, stroke_color.with_alpha(0.02)),
            ],
        ) {
            // SAFETY: `d2d_factory` constructs a valid closed area geometry for `pts`.
            unsafe {
                if let Ok(area_geo) = self.gpu.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = area_geo.Open() {
                        sink.BeginFigure(
                            D2D_POINT_2F {
                                x: r.x,
                                y: r.bottom(),
                            },
                            D2D1_FIGURE_BEGIN_FILLED,
                        );
                        for &pt in &pts {
                            sink.AddLine(pt);
                        }
                        sink.AddLine(D2D_POINT_2F {
                            x: r.right(),
                            y: r.bottom(),
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        if sink.Close().is_ok() {
                            self.dc.FillGeometry(&area_geo, &brush, None);
                        }
                    }
                }
            }
        }

        if let (Some(&first), Some(sb)) = (pts.first(), self.solid_brush(stroke_color)) {
            // SAFETY: `d2d_factory` builds a valid open polyline geometry drawn with `sb`.
            unsafe {
                if let Ok(line_geo) = self.gpu.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = line_geo.Open() {
                        sink.BeginFigure(first, D2D1_FIGURE_BEGIN_HOLLOW);
                        for &pt in &pts[1..] {
                            sink.AddLine(pt);
                        }
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        if sink.Close().is_ok() {
                            self.dc
                                .DrawGeometry(&line_geo, &sb, 1.8, Some(&self.gpu.round_stroke));
                        }
                    }
                }
            }
        }
    }

    /// Pixel-exact scannable QR code renderer directly on GPU.
    pub fn draw_qr_matrix(&self, modules: &[bool], size: usize, r: RectF, fg: Color, bg: Color) {
        if size == 0 || modules.len() < size.saturating_mul(size) {
            return;
        }
        self.fill_rounded_rect(r, 10.0, bg);
        let inner = r.inset(8.0, 8.0);
        let cell = (inner.w.min(inner.h) / size as f32).floor().max(1.0);
        let ox = inner.x + (inner.w - cell * size as f32) * 0.5;
        let oy = inner.y + (inner.h - cell * size as f32) * 0.5;
        let Some(brush) = self.solid_brush(fg) else {
            return;
        };
        // SAFETY: `dc` and `brush` are valid COM interfaces; indices stay within `size * size`.
        unsafe {
            for row in 0..size {
                for col in 0..size {
                    if modules[row * size + col] {
                        let cr = D2D_RECT_F {
                            left: ox + col as f32 * cell,
                            top: oy + row as f32 * cell,
                            right: ox + (col + 1) as f32 * cell,
                            bottom: oy + (row + 1) as f32 * cell,
                        };
                        self.dc.FillRectangle(&cr, &brush);
                    }
                }
            }
        }
    }

    pub(crate) fn stroke_polyline(&self, pts: &[(f32, f32)], color: Color, width: f32) {
        let Some(&first) = pts.first() else {
            return;
        };
        if pts.len() < 2 {
            return;
        }
        let Some(b) = self.solid_brush(color) else {
            return;
        };
        // SAFETY: `d2d_factory`, `dc`, `b`, and `round_stroke` are valid Direct2D COM interfaces.
        unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: first.0,
                    y: first.1,
                },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for &(x, y) in &pts[1..] {
                sink.AddLine(D2D_POINT_2F { x, y });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.dc
                    .DrawGeometry(&geo, &b, width, Some(&self.gpu.round_stroke));
            }
        }
    }

    pub(crate) fn fill_triangle(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
        let Some(br) = self.solid_brush(color) else {
            return;
        };
        // SAFETY: `d2d_factory`, `dc`, and `br` are valid Direct2D COM interfaces.
        unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(D2D_POINT_2F { x: a.0, y: a.1 }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(D2D_POINT_2F { x: b.0, y: b.1 });
            sink.AddLine(D2D_POINT_2F { x: c.0, y: c.1 });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.dc.FillGeometry(&geo, &br, None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stroke_arc(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        start_rad: f32,
        end_rad: f32,
        color: Color,
        width: f32,
    ) {
        let steps = 24;
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let ang = start_rad + (end_rad - start_rad) * t;
            pts.push((cx + ang.cos() * r, cy + ang.sin() * r));
        }
        self.stroke_polyline(&pts, color, width);
    }
}
