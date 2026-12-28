//! Horological & Industrial-Design Desktop Clock styles (Part B: Luminous Digital):
//! - Style 8: `nixie-tube` (*Nixie Vakum Tüpü*) — 4 glowing tungsten-amber vacuum glass tubes
//!   with glass specular curves, fine cathode mesh texture, dark anodized brass base & date.
//! - Style 9: `dot-matrix` (*LED Matris*) — Nothing / Teenage Engineering circular 5×7 LED
//!   dot-matrix digits with glowing lit dots, unlit grid, pulsing colon & 30-dot seconds bar.

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{FontFamily, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::traits::DesktopRenderContext;

/// Classic 5×7 LED dot-matrix bitmaps for digits `0..=9` (5 bits wide, MSB = left column).
const DOT_MATRIX_5X7: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ], // 0
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // 1
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ], // 2
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
    ], // 3
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ], // 4
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ], // 5
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ], // 6
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ], // 7
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ], // 8
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ], // 9
];

/// Style 8: `nixie-tube` (*Nixie Vakum Tüpü*).
pub(crate) fn paint_nixie_tube_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    _accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let amber_hdr = if is_light {
        Color::from_hex("#B45309")
    } else {
        Color::from_hex("#F59E0B")
    };
    let amber_glow = Color::from_hex("#EA580C");
    let amber_hot = Color::from_hex("#FB923C");
    let filament_core = Color::from_hex("#FFF3D6");

    p.draw_text_role(
        "IN-18 NIXIE · 170V",
        RectF::new(inner.x, inner.y, inner.w * 0.52, 14.0),
        TypeRole::MicroBadge,
        amber_hdr,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(inner.x + inner.w * 0.42, inner.y, inner.w * 0.58, 14.0),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Bottom dark anodized brass plinth base
    let base_r = RectF::new(inner.x, inner.bottom() - 22.0, inner.w, 22.0);
    p.fill_linear_gradient_rounded(
        base_r,
        7.0,
        Color::from_hex("#493826"),
        Color::from_hex("#231A12"),
        true,
    );
    p.stroke_rounded_rect(base_r, 7.0, Color::rgba(245, 196, 114, 0.34), 1.0, false);
    p.draw_line(
        base_r.x + 8.0,
        base_r.y + 1.2,
        base_r.right() - 8.0,
        base_r.y + 1.2,
        Color::rgba(255, 226, 168, 0.36),
        0.9,
        false,
    );
    p.fill_circle(
        base_r.x + 8.0,
        base_r.center_y(),
        1.8,
        Color::from_hex("#B48B56"),
    );
    p.fill_circle(
        base_r.right() - 8.0,
        base_r.center_y(),
        1.8,
        Color::from_hex("#B48B56"),
    );
    p.draw_text_role(
        &format!(
            "NIXIE CATHODE · {:02}:{:02}:{:02}",
            d.hour, d.minute, d.second
        ),
        base_r.inset(16.0, 0.0),
        TypeRole::MicroBadge,
        Color::from_hex("#FDE68A"),
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let tubes_top = inner.y + 18.0;
    let tube_h = (base_r.y + 3.0 - tubes_top).clamp(64.0, 112.0);
    let (colon_w, gap) = (18.0_f32, 7.0_f32);
    let tube_w = ((inner.w - colon_w - gap * 4.0) / 4.0).clamp(44.0, 74.0);
    let start_x = inner.x + (inner.w - (tube_w * 4.0 + colon_w + gap * 4.0)) * 0.5;

    let digits = [
        (d.hour / 10) % 10,
        d.hour % 10,
        (d.minute / 10) % 10,
        d.minute % 10,
    ];
    let xs = [
        start_x,
        start_x + tube_w + gap,
        start_x + (tube_w + gap) * 2.0 + colon_w + gap,
        start_x + (tube_w + gap) * 3.0 + colon_w + gap,
    ];

    for (&tx, &dig) in xs.iter().zip(digits.iter()) {
        let tr = RectF::new(tx, tubes_top, tube_w, tube_h);
        let dome_rad = (tube_w * 0.44).min(24.0);
        p.fill_linear_gradient_rounded(
            tr,
            dome_rad,
            Color::from_hex("#1B130E"),
            Color::from_hex("#0D0907"),
            true,
        );
        let clipped = p.push_rounded_clip(tr, dome_rad);

        // Fine cathode wire mesh texture inside the vacuum envelope
        let mesh_col = Color::rgba(255, 198, 130, 0.09);
        let mut gx = tr.x + 5.0;
        while gx < tr.right() - 3.0 {
            p.draw_line(gx, tr.y + 8.0, gx, tr.bottom() - 6.0, mesh_col, 0.65, false);
            gx += 5.5;
        }
        let mut gy = tr.y + 12.0;
        while gy < tr.bottom() - 6.0 {
            p.draw_line(tr.x + 3.0, gy, tr.right() - 3.0, gy, mesh_col, 0.55, false);
            gy += 7.0;
        }

        if !ctx.theme.is_high_contrast {
            p.fill_radial_glow(
                tr.center_x(),
                tr.center_y() + 2.0,
                tr.w * 0.66,
                tr.h * 0.52,
                amber_glow.with_alpha(0.36),
            );
            p.fill_radial_glow(
                tr.center_x(),
                tr.center_y() + 2.0,
                tr.w * 0.36,
                tr.h * 0.34,
                amber_hot.with_alpha(0.46),
            );
        }

        let font_sz = (tube_h * 0.60).clamp(32.0, 48.0);
        let num_r = RectF::new(tr.x, tr.y + 3.0, tr.w, tr.h - 9.0);
        p.draw_text(
            "8",
            num_r,
            font_sz,
            300,
            Color::rgba(255, 190, 120, 0.08),
            FontFamily::Mono,
            TextAlign::Center,
            true,
            false,
        );
        let dig_str = format!("{dig}");
        p.draw_text(
            &dig_str,
            RectF::new(num_r.x + 0.6, num_r.y + 0.6, num_r.w, num_r.h),
            font_sz,
            500,
            amber_hot.with_alpha(0.75),
            FontFamily::Mono,
            TextAlign::Center,
            true,
            false,
        );
        p.draw_text(
            &dig_str,
            num_r,
            font_sz,
            400,
            filament_core,
            FontFamily::Mono,
            TextAlign::Center,
            true,
            false,
        );

        // Glass specular highlights
        p.draw_line(
            tr.x + 4.5,
            tr.y + dome_rad * 0.72,
            tr.x + 4.5,
            tr.bottom() - 10.0,
            Color::rgba(255, 255, 255, 0.24),
            1.6,
            false,
        );
        p.draw_line(
            tr.right() - 4.0,
            tr.y + dome_rad * 0.85,
            tr.right() - 4.0,
            tr.bottom() - 12.0,
            Color::rgba(255, 224, 178, 0.14),
            1.0,
            false,
        );
        p.draw_line(
            tr.x + dome_rad * 0.55,
            tr.y + 2.8,
            tr.right() - dome_rad * 0.55,
            tr.y + 2.8,
            Color::rgba(255, 255, 255, 0.28),
            1.2,
            false,
        );
        if clipped {
            p.pop_rounded_clip();
        }
        p.stroke_rounded_rect(tr, dome_rad, Color::rgba(255, 214, 158, 0.28), 1.0, false);

        let collar = RectF::new(tr.x + 4.0, base_r.y - 4.0, tr.w - 8.0, 6.5);
        p.fill_rounded_rect(collar, 2.5, Color::from_hex("#6B5136"));
        p.stroke_rounded_rect(collar, 2.5, Color::rgba(255, 219, 158, 0.42), 0.8, false);
    }

    // Twin pulsing neon colon bulbs
    let colon_cx = start_x + (tube_w + gap) * 2.0 + colon_w * 0.5;
    let pulse = if d.second.is_multiple_of(2) {
        1.0_f32
    } else {
        0.55
    };
    for dy in [-10.0_f32, 10.0] {
        let cy = tubes_top + tube_h * 0.48 + dy;
        p.fill_circle(colon_cx, cy, 5.5, amber_glow.with_alpha(0.32 * pulse));
        p.fill_circle(colon_cx, cy, 2.8, amber_hot.with_alpha(0.95 * pulse));
        p.fill_circle(colon_cx, cy, 1.3, filament_core.with_alpha(pulse));
    }
}

/// Style 9: `dot-matrix` (*LED Matris*).
pub(crate) fn paint_dot_matrix_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let te_red = Color::from_hex("#EF4444");

    p.draw_text_role(
        "LED MATRİS · 5×7",
        RectF::new(inner.x, inner.y, inner.w * 0.52, 14.0),
        TypeRole::MicroBadge,
        if is_light {
            Color::from_hex("#DC2626")
        } else {
            te_red
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(inner.x + inner.w * 0.44, inner.y, inner.w * 0.56, 14.0),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let screen = RectF::new(inner.x, inner.y + 18.0, inner.w, (inner.h - 20.0).max(74.0));
    p.fill_linear_gradient_rounded(
        screen,
        10.0,
        Color::from_hex("#111319"),
        Color::from_hex("#090B0F"),
        true,
    );
    p.stroke_rounded_rect(
        screen,
        10.0,
        if is_light {
            Color::rgba(15, 23, 42, 0.28)
        } else {
            Color::rgba(255, 255, 255, 0.16)
        },
        1.0,
        false,
    );

    let (pad_x, pad_top, bar_zone_h) = (12.0_f32, 11.0_f32, 22.0_f32);
    let matrix_w = (screen.w - pad_x * 2.0).max(120.0);
    let matrix_h = (screen.h - pad_top - bar_zone_h - 6.0).max(42.0);
    let pitch = (matrix_w / 25.0).min(matrix_h / 7.0).clamp(5.0, 12.5);
    let dot_r = (pitch * 0.34).clamp(1.7, 4.1);

    let ox = screen.x + (screen.w - 24.0 * pitch) * 0.5 + pitch * 0.5;
    let oy = screen.y + pad_top + (matrix_h - 7.0 * pitch) * 0.5 + pitch * 0.5;
    let (unlit_col, lit_core, lit_glow) = (
        Color::rgba(255, 255, 255, 0.09),
        Color::from_hex("#F8FAFC"),
        accent.with_alpha(0.32),
    );

    let digits = [
        (d.hour / 10) as usize % 10,
        (d.hour % 10) as usize,
        (d.minute / 10) as usize % 10,
        (d.minute % 10) as usize,
    ];
    for (&col_off, &dig) in [0.0_f32, 6.0, 13.5, 19.5].iter().zip(digits.iter()) {
        for (row_idx, &bits) in DOT_MATRIX_5X7[dig].iter().enumerate() {
            for c in 0..5usize {
                let dx = ox + (col_off + c as f32) * pitch;
                let dy = oy + row_idx as f32 * pitch;
                if (bits & (1 << (4 - c))) != 0 {
                    p.fill_circle(dx, dy, dot_r * 1.85, lit_glow);
                    p.fill_circle(dx, dy, dot_r, lit_core);
                } else {
                    p.fill_circle(dx, dy, dot_r * 0.78, unlit_col);
                }
            }
        }
    }

    // Center pulsing colon column
    let colon_x = ox + 11.75 * pitch;
    let colon_a = if d.second.is_multiple_of(2) {
        1.0_f32
    } else {
        0.45
    };
    for row_idx in 0..7usize {
        let dy = oy + row_idx as f32 * pitch;
        if row_idx == 2 || row_idx == 4 {
            p.fill_circle(colon_x, dy, dot_r * 2.0, te_red.with_alpha(0.34 * colon_a));
            p.fill_circle(colon_x, dy, dot_r * 1.05, te_red.with_alpha(colon_a));
        } else {
            p.fill_circle(colon_x, dy, dot_r * 0.70, unlit_col.with_alpha(0.05));
        }
    }

    // Bottom 30-dot seconds progress bar + crisp tabular `:SS`
    let bar_y = screen.bottom() - 12.0;
    let sec_lbl_w = 30.0_f32;
    let dots = 30usize;
    let lit_dots = usize::from(d.second).div_ceil(2).min(dots);
    let dot_step = (screen.w - pad_x * 2.0 - sec_lbl_w - 6.0).max(90.0) / (dots - 1) as f32;
    let micro_r = (dot_step * 0.28).clamp(1.3, 2.3);
    for i in 0..dots {
        let dx = screen.x + pad_x + i as f32 * dot_step;
        if i < lit_dots {
            let col = if i + 1 == lit_dots { te_red } else { accent };
            p.fill_circle(dx, bar_y, micro_r * 1.9, col.with_alpha(0.30));
            p.fill_circle(dx, bar_y, micro_r, col);
        } else {
            p.fill_circle(dx, bar_y, micro_r * 0.85, unlit_col);
        }
    }
    p.draw_text_role(
        &format!(":{:02}", d.second),
        RectF::new(
            screen.right() - pad_x - sec_lbl_w,
            bar_y - 8.0,
            sec_lbl_w,
            16.0,
        ),
        TypeRole::ControlNumeric,
        Color::from_hex("#F8FAFC"),
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
