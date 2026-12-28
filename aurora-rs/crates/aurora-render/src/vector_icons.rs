use std::f32::consts::PI;

use aurora_core::Color;

use crate::{IconKind, Painter, RectF};

impl Painter<'_> {
    /// Crisp 24x24 normalized vector icon engine rendered natively on Direct2D.
    pub fn draw_icon(&self, kind: IconKind, cx: f32, cy: f32, size: f32, color: Color) {
        if color.a <= 0.001 || size <= 2.0 {
            return;
        }
        let s = size / 24.0;
        let ox = cx - size * 0.5;
        let oy = cy - size * 0.5;
        let sw = (1.85 * s).max(1.2);
        let p = |x: f32, y: f32| (ox + x * s, oy + y * s);
        let ln = |x1: f32, y1: f32, x2: f32, y2: f32| {
            let (a, b) = p(x1, y1);
            let (c, d) = p(x2, y2);
            self.draw_line(a, b, c, d, color, sw, false);
        };

        match kind {
            IconKind::Search => {
                let (x, y) = p(11.0, 11.0);
                self.stroke_circle(x, y, 6.8 * s, color, sw, false);
                ln(16.2, 16.2, 20.5, 20.5);
            }
            IconKind::Bolt => {
                let pts = [
                    p(13.0, 2.5),
                    p(4.5, 13.5),
                    p(11.5, 13.5),
                    p(10.5, 21.5),
                    p(19.5, 10.5),
                    p(12.5, 10.5),
                    p(13.0, 2.5),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Wifi => {
                let (x, y) = p(12.0, 19.2);
                self.fill_circle(x, y, 1.5 * s, color);
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 19.0 * s,
                    6.0 * s,
                    -PI * 0.78,
                    -PI * 0.22,
                    color,
                    sw,
                );
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 19.0 * s,
                    10.5 * s,
                    -PI * 0.78,
                    -PI * 0.22,
                    color,
                    sw,
                );
            }
            IconKind::Bluetooth => {
                let pts = [
                    p(7.5, 7.5),
                    p(16.5, 16.5),
                    p(12.0, 21.0),
                    p(12.0, 3.0),
                    p(16.5, 7.5),
                    p(7.5, 16.5),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Sun => {
                let (x, y) = p(12.0, 12.0);
                self.stroke_circle(x, y, 4.2 * s, color, sw, false);
                for deg in (0..360).step_by(45) {
                    let rad = (deg as f32).to_radians();
                    self.draw_line(
                        x + rad.cos() * 7.2 * s,
                        y + rad.sin() * 7.2 * s,
                        x + rad.cos() * 9.6 * s,
                        y + rad.sin() * 9.6 * s,
                        color,
                        sw,
                        false,
                    );
                }
            }
            IconKind::Moon | IconKind::Sleep => {
                self.stroke_arc(
                    ox + 12.5 * s,
                    oy + 12.0 * s,
                    7.5 * s,
                    0.35,
                    PI * 1.65,
                    color,
                    sw,
                );
                self.stroke_arc(
                    ox + 15.8 * s,
                    oy + 9.2 * s,
                    5.8 * s,
                    PI * 0.6,
                    PI * 1.42,
                    color,
                    sw,
                );
            }
            IconKind::Volume => {
                let body = [
                    p(11.0, 5.5),
                    p(6.5, 9.0),
                    p(3.0, 9.0),
                    p(3.0, 15.0),
                    p(6.5, 15.0),
                    p(11.0, 18.5),
                    p(11.0, 5.5),
                ];
                self.stroke_polyline(&body, color, sw);
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 12.0 * s,
                    4.2 * s,
                    -0.75,
                    0.75,
                    color,
                    sw,
                );
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 12.0 * s,
                    7.8 * s,
                    -0.82,
                    0.82,
                    color,
                    sw,
                );
            }
            IconKind::Mute => {
                let body = [
                    p(11.0, 5.5),
                    p(6.5, 9.0),
                    p(3.0, 9.0),
                    p(3.0, 15.0),
                    p(6.5, 15.0),
                    p(11.0, 18.5),
                    p(11.0, 5.5),
                ];
                self.stroke_polyline(&body, color, sw);
                ln(15.5, 9.0, 21.0, 14.5);
                ln(21.0, 9.0, 15.5, 14.5);
            }
            IconKind::Mic => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 9.0 * s, oy + 3.0 * s, 6.0 * s, 11.0 * s),
                    3.0 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 11.5 * s,
                    6.5 * s,
                    0.05,
                    PI - 0.05,
                    color,
                    sw,
                );
                ln(12.0, 18.0, 12.0, 21.5);
                ln(8.5, 21.5, 15.5, 21.5);
            }
            IconKind::MicOff => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 9.0 * s, oy + 3.0 * s, 6.0 * s, 11.0 * s),
                    3.0 * s,
                    color,
                    sw,
                    false,
                );
                ln(4.0, 4.0, 20.0, 20.0);
                ln(12.0, 18.0, 12.0, 21.5);
            }
            IconKind::Headphones => {
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 13.0 * s,
                    8.5 * s,
                    PI,
                    PI * 2.0,
                    color,
                    sw,
                );
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.0 * s, oy + 13.0 * s, 4.2 * s, 7.0 * s),
                    1.8 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_rounded_rect(
                    RectF::new(ox + 16.8 * s, oy + 13.0 * s, 4.2 * s, 7.0 * s),
                    1.8 * s,
                    color,
                    sw,
                    false,
                );
            }
            IconKind::Bell => {
                self.stroke_arc(
                    ox + 12.0 * s,
                    oy + 9.5 * s,
                    5.8 * s,
                    PI,
                    PI * 2.0,
                    color,
                    sw,
                );
                ln(6.2, 9.5, 4.5, 17.0);
                ln(17.8, 9.5, 19.5, 17.0);
                ln(4.0, 17.0, 20.0, 17.0);
                let (x, y) = p(12.0, 20.2);
                self.fill_circle(x, y, 1.5 * s, color);
            }
            IconKind::Pin => {
                let pts = [
                    p(8.5, 4.0),
                    p(15.5, 4.0),
                    p(14.5, 11.0),
                    p(18.0, 14.5),
                    p(6.0, 14.5),
                    p(9.5, 11.0),
                    p(8.5, 4.0),
                ];
                self.stroke_polyline(&pts, color, sw);
                ln(12.0, 14.5, 12.0, 21.5);
            }
            IconKind::Close => {
                ln(6.0, 6.0, 18.0, 18.0);
                ln(18.0, 6.0, 6.0, 18.0);
            }
            IconKind::Minimize => ln(5.0, 12.0, 19.0, 12.0),
            IconKind::Maximize => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 4.5 * s, oy + 4.5 * s, 15.0 * s, 15.0 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
            }
            IconKind::SnapLeft => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.0 * s, oy + 4.5 * s, 18.0 * s, 15.0 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                self.fill_rounded_rect(
                    RectF::new(ox + 4.5 * s, oy + 6.0 * s, 7.2 * s, 12.0 * s),
                    1.2 * s,
                    color.with_alpha(color.a * 0.45),
                );
                ln(12.0, 4.5, 12.0, 19.5);
            }
            IconKind::SnapRight => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.0 * s, oy + 4.5 * s, 18.0 * s, 15.0 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                self.fill_rounded_rect(
                    RectF::new(ox + 12.3 * s, oy + 6.0 * s, 7.2 * s, 12.0 * s),
                    1.2 * s,
                    color.with_alpha(color.a * 0.45),
                );
                ln(12.0, 4.5, 12.0, 19.5);
            }
            IconKind::SnapCenter => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 3.0 * s, oy + 4.5 * s, 18.0 * s, 15.0 * s),
                    2.5 * s,
                    color,
                    sw,
                    false,
                );
                self.fill_rounded_rect(
                    RectF::new(ox + 7.2 * s, oy + 7.5 * s, 9.6 * s, 9.0 * s),
                    1.5 * s,
                    color.with_alpha(color.a * 0.45),
                );
            }
            IconKind::Play => self.fill_triangle(p(7.0, 4.5), p(19.5, 12.0), p(7.0, 19.5), color),
            IconKind::Pause => {
                self.fill_rounded_rect(
                    RectF::new(ox + 6.0 * s, oy + 4.5 * s, 4.0 * s, 15.0 * s),
                    1.2 * s,
                    color,
                );
                self.fill_rounded_rect(
                    RectF::new(ox + 14.0 * s, oy + 4.5 * s, 4.0 * s, 15.0 * s),
                    1.2 * s,
                    color,
                );
            }
            IconKind::Prev => {
                self.fill_triangle(p(19.0, 5.0), p(9.5, 12.0), p(19.0, 19.0), color);
                ln(5.5, 5.5, 5.5, 18.5);
            }
            IconKind::Next => {
                self.fill_triangle(p(5.0, 5.0), p(14.5, 12.0), p(5.0, 19.0), color);
                ln(18.5, 5.5, 18.5, 18.5);
            }
            IconKind::Folder => {
                let pts = [
                    p(3.0, 6.0),
                    p(9.5, 6.0),
                    p(11.5, 8.5),
                    p(21.0, 8.5),
                    p(21.0, 19.0),
                    p(3.0, 19.0),
                    p(3.0, 6.0),
                ];
                self.stroke_polyline(&pts, color, sw);
            }
            IconKind::Copy => {
                self.stroke_rounded_rect(
                    RectF::new(ox + 9.0 * s, oy + 9.0 * s, 11.5 * s, 11.5 * s),
                    2.0 * s,
                    color,
                    sw,
                    false,
                );
                self.stroke_polyline(
                    &[
                        p(6.0, 15.0),
                        p(4.0, 15.0),
                        p(4.0, 4.0),
                        p(15.0, 4.0),
                        p(15.0, 6.0),
                    ],
                    color,
                    sw,
                );
            }
            IconKind::Trash => {
                ln(4.0, 6.5, 20.0, 6.5);
                ln(9.0, 3.5, 15.0, 3.5);
                self.stroke_polyline(
                    &[p(6.5, 6.5), p(7.5, 20.0), p(16.5, 20.0), p(17.5, 6.5)],
                    color,
                    sw,
                );
            }
            other => self.draw_icon_ext(other, ox, oy, s, sw, color),
        }
    }
}
