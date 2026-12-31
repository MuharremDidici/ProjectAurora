use std::f32::consts::PI;

use aurora_core::Color;

use crate::{IconKind, Painter, RectF};

impl Painter<'_> {
    pub(crate) fn draw_icon_ext(
        &self,
        kind: IconKind,
        ox: f32,
        oy: f32,
        s: f32,
        sw: f32,
        color: Color,
    ) {
        let p = |x: f32, y: f32| (ox + x * s, oy + y * s);
        let ln = |x1: f32, y1: f32, x2: f32, y2: f32| {
            let (a, b) = p(x1, y1);
            let (c, d) = p(x2, y2);
            self.draw_line(a, b, c, d, color, sw, false);
        };

        match kind {
            IconKind::Settings | IconKind::Palette => {
                let (x, y) = p(12.0, 12.0);
                self.stroke_circle(x, y, 7.5 * s, color, sw, false);
                self.stroke_circle(x, y, 2.8 * s, color, sw, false);
            }
            IconKind::Sliders => {
                ln(4.0, 7.0, 20.0, 7.0);
                ln(4.0, 12.0, 20.0, 12.0);
                ln(4.0, 17.0, 20.0, 17.0);
                for &(gx, gy) in &[(9.0, 7.0), (15.0, 12.0), (11.0, 17.0)] {
                    let (a, b) = p(gx, gy);
                    self.fill_circle(a, b, 2.0 * s, color);
                }
            }
            IconKind::Layers => {
                self.stroke_polyline(
                    &[
                        p(12.0, 3.5),
                        p(21.0, 8.0),
                        p(12.0, 12.5),
                        p(3.0, 8.0),
                        p(12.0, 3.5),
                    ],
                    color,
                    sw,
                );
                self.stroke_polyline(&[p(3.0, 12.5), p(12.0, 17.0), p(21.0, 12.5)], color, sw);
                self.stroke_polyline(&[p(3.0, 16.5), p(12.0, 21.0), p(21.0, 16.5)], color, sw);
            }
            IconKind::Activity => {
                let pts = [
                    p(2.5, 12.0),
                    p(6.5, 12.0),
                    p(9.5, 4.5),
                    p(14.5, 19.5),
                    p(17.5, 12.0),
                    p(21.5, 12.0),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Power => {
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 13.0 * s,
                    7.2 * s,
                    -0.85,
                    PI + 0.85,
                    color,
                    sw,
                );
                ln(12.0, 3.0, 12.0, 11.5);
            }
            IconKind::Lock => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 5.0 * s, oy + 11.0 * s, 14.0 * s, 9.5 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 11.0 * s,
                    4.2 * s,
                    PI,
                    PI * 2.0,
                    color,
                    sw,
                );
            }
            IconKind::Restart | IconKind::Refresh => {
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 12.0 * s,
                    7.5 * s,
                    0.3,
                    PI * 1.75,
                    color,
                    sw,
                );
                self.stroke_polyline(&[p(16.0, 4.0), p(19.5, 7.5), p(15.0, 8.5)], color, sw);
            }
            IconKind::Calendar => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.5 * s, oy + 5.0 * s, 17.0 * s, 15.5 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                ln(3.5, 10.0, 20.5, 10.0);
                ln(8.0, 3.0, 8.0, 6.5);
                ln(16.0, 3.0, 16.0, 6.5);
            }
            IconKind::Globe => {
                let (x, y) = p(12.0, 12.0);
                self.stroke_circle(x, y, 8.5 * s, color, sw, false);
                ln(3.5, 12.0, 20.5, 12.0);
                ln(12.0, 3.5, 12.0, 20.5);
            }
            IconKind::Inbox | IconKind::Zip => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.5 * s, oy + 5.0 * s, 17.0 * s, 14.5 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                let pts = [
                    p(3.5, 12.0),
                    p(9.0, 12.0),
                    p(10.5, 14.5),
                    p(13.5, 14.5),
                    p(15.0, 12.0),
                    p(20.5, 12.0),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Sparkles => {
                let pts = [
                    p(12.0, 3.0),
                    p(14.0, 10.0),
                    p(21.0, 12.0),
                    p(14.0, 14.0),
                    p(12.0, 21.0),
                    p(10.0, 14.0),
                    p(3.0, 12.0),
                    p(10.0, 10.0),
                    p(12.0, 3.0),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Coffee => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 4.0 * s, oy + 8.0 * s, 12.0 * s, 10.5 * s),
                    3.0 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_arc(
                    ox + 16.0 * s,
                    oy + 12.5 * s,
                    3.2 * s,
                    -PI * 0.5,
                    PI * 0.5,
                    color,
                    sw,
                );
                ln(7.5, 3.5, 7.5, 5.5);
                ln(12.0, 3.5, 12.0, 5.5);
            }
            IconKind::Scissors => {
                for &(gx, gy) in &[(6.5, 7.0), (6.5, 17.0)] {
                    let (a, b) = p(gx, gy);
                    self.stroke_circle(a, b, 2.6 * s, color, sw, false);
                }
                ln(8.8, 8.5, 19.5, 18.0);
                ln(8.8, 15.5, 19.5, 6.0);
            }
            IconKind::Pipette => {
                ln(4.0, 20.0, 16.0, 8.0);
                let (x, y) = p(17.5, 6.5);
                self.stroke_circle(x, y, 2.8 * s, color, sw, false);
            }
            IconKind::Record => {
                let (x, y) = p(12.0, 12.0);
                self.stroke_circle(x, y, 8.0 * s, color, sw, false);
                self.fill_circle(x, y, 3.8 * s, color);
            }
            IconKind::Qr => {
                for &(gx, gy) in &[(3.5, 3.5), (14.0, 3.5), (3.5, 14.0)] {
                    self.stroke_rounded_rect(
                        RectF::new(ox + gx * s, oy + gy * s, 6.5 * s, 6.5 * s),
                        1.0 * s,
                        color,
                        sw,
                        false,
                    );
                }
                self.fill_rect(
                    RectF::new(ox + 14.0 * s, oy + 14.0 * s, 3.0 * s, 3.0 * s),
                    color,
                );
                self.fill_rect(
                    RectF::new(ox + 18.0 * s, oy + 18.0 * s, 3.0 * s, 3.0 * s),
                    color,
                );
            }
            IconKind::Camera => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.0 * s, oy + 7.5 * s, 18.0 * s, 12.5 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                let (x, y) = p(12.0, 13.8);
                self.stroke_circle(x, y, 3.5 * s, color, sw, false);
                self.stroke_polyline(
                    &[p(8.5, 7.5), p(10.0, 4.8), p(14.0, 4.8), p(15.5, 7.5)],
                    color,
                    sw,
                );
            }
            IconKind::Battery => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 2.5 * s, oy + 7.0 * s, 17.0 * s, 10.0 * s),
                    2.0 * s,
                    color,
                    sw,
                    false,
                );
                ln(21.5, 10.0, 21.5, 14.0);
                self.fill_rounded_rect(
                    RectF::new(ox + 5.0 * s, oy + 9.5 * s, 9.0 * s, 5.0 * s),
                    1.0 * s,
                    color,
                );
            }
            IconKind::Mouse => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 6.5 * s, oy + 3.5 * s, 11.0 * s, 17.0 * s),
                    5.5 * s,
                    color,
                    sw,
                    false,
                );
                ln(12.0, 7.0, 12.0, 10.5);
            }
            IconKind::Keyboard => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 2.5 * s, oy + 6.0 * s, 19.0 * s, 12.0 * s),
                    2.2 * s,
                    color,
                    sw,
                    false,
                );
                ln(7.5, 14.5, 16.5, 14.5);
            }
            IconKind::ExtLink => {
                self.stroke_polyline(&[p(14.0, 4.0), p(20.0, 4.0), p(20.0, 10.0)], color, sw);
                ln(10.5, 13.5, 20.0, 4.0);
                self.stroke_polyline(
                    &[
                        p(11.0, 6.0),
                        p(5.0, 6.0),
                        p(5.0, 19.0),
                        p(18.0, 19.0),
                        p(18.0, 13.0),
                    ],
                    color,
                    sw,
                );
            }
            IconKind::Monitor | IconKind::Desktop => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 2.5 * s, oy + 3.5 * s, 19.0 * s, 13.5 * s),
                    2.2 * s,
                    color,
                    sw,
                    false,
                );
                ln(12.0, 17.0, 12.0, 20.5);
                ln(8.0, 20.5, 16.0, 20.5);
            }
            IconKind::ChevronUp => {
                self.stroke_polyline(&[p(6.5, 15.0), p(12.0, 9.0), p(17.5, 15.0)], color, sw)
            }
            IconKind::ChevronDown => {
                self.stroke_polyline(&[p(6.5, 9.0), p(12.0, 15.0), p(17.5, 9.0)], color, sw)
            }
            IconKind::ChevronLeft => {
                self.stroke_polyline(&[p(15.0, 6.5), p(9.0, 12.0), p(15.0, 17.5)], color, sw)
            }
            IconKind::ChevronRight => {
                self.stroke_polyline(&[p(9.0, 6.5), p(15.0, 12.0), p(9.0, 17.5)], color, sw)
            }
            IconKind::Plus => {
                ln(12.0, 5.0, 12.0, 19.0);
                ln(5.0, 12.0, 19.0, 12.0);
            }
            IconKind::Grid => {
                for &(gx, gy) in &[(3.5, 3.5), (13.5, 3.5), (3.5, 13.5), (13.5, 13.5)] {
                    self.stroke_rounded_rect(
                        RectF::new(ox + gx * s, oy + gy * s, 7.0 * s, 7.0 * s),
                        1.5 * s,
                        color,
                        sw,
                        false,
                    );
                }
            }
            IconKind::Clock => {
                let (x, y) = p(12.0, 12.0);
                self.stroke_circle(x, y, 8.2 * s, color, sw, false);
                ln(12.0, 7.5, 12.0, 12.0);
                ln(12.0, 12.0, 15.5, 14.0);
            }
            IconKind::Cloud => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 4.0 * s, oy + 10.0 * s, 16.0 * s, 8.0 * s),
                    4.0 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_arc(
                    ox + 11.5 * s,
                    oy + 10.0 * s,
                    4.5 * s,
                    PI,
                    PI * 2.0,
                    color,
                    sw,
                );
            }
            IconKind::Clip => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 5.0 * s, oy + 5.0 * s, 14.0 * s, 16.0 * s),
                    2.2 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_rounded_rect(
                    RectF::new(ox + 8.5 * s, oy + 2.5 * s, 7.0 * s, 4.0 * s),
                    1.0 * s,
                    color,
                    sw,
                    false,
                );
            }
            IconKind::Note => {
                ln(12.0, 20.0, 20.5, 20.0);
                self.stroke_polyline(
                    &[
                        p(16.0, 4.0),
                        p(20.0, 8.0),
                        p(8.0, 20.0),
                        p(4.0, 20.0),
                        p(4.0, 16.0),
                        p(16.0, 4.0),
                    ],
                    color,
                    sw,
                );
            }
            IconKind::Check => {
                self.stroke_polyline(&[p(5.0, 12.5), p(10.0, 17.5), p(19.5, 6.5)], color, sw)
            }
            IconKind::Shield => {
                self.stroke_polyline(
                    &[
                        p(12.0, 2.8),
                        p(19.5, 5.8),
                        p(19.5, 11.8),
                        p(16.5, 17.5),
                        p(12.0, 21.2),
                        p(7.5, 17.5),
                        p(4.5, 11.8),
                        p(4.5, 5.8),
                        p(12.0, 2.8),
                    ],
                    color,
                    sw,
                );
                self.stroke_polyline(&[p(8.5, 12.2), p(11.0, 14.8), p(15.8, 9.4)], color, sw);
            }
            IconKind::Info => {
                let (cx, cy) = p(12.0, 12.0);
                self.stroke_circle(cx, cy, 8.4 * s, color, sw, false);
                let (dx, dy) = p(12.0, 8.0);
                self.fill_circle(dx, dy, 1.25 * s, color);
                ln(12.0, 11.2, 12.0, 16.6);
            }
            _ => {}
        }
    }
}
