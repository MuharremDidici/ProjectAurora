//! Focus Activity Rings Desktop Widget (`focus-rings`) — thick luminous triple concentric
//! Apple-Watch-style Activity Rings with rounded endcaps, radial glow highlight, center average
//! score, and right-aligned tabular legend with color-coded micro-bars.

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub(crate) struct FocusRingsDesktopWidget;

impl DesktopWidget for FocusRingsDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "focus-rings",
            title_tr: "Odak Halkaları",
            title_en: "Focus Rings",
            variants: &["default", "compact", "bars-breakdown"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::SCREEN_TIME,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Odak Halkaları"
            } else {
                "Focus Rings"
            },
            Some(&format!("{} dk", d.screen_time.focus_minutes_today)),
        );
        let ring_cols = [
            if ctx.theme.is_high_contrast {
                ctx.theme.accent_primary
            } else {
                Color::from_hex("#F43F5E")
            },
            if ctx.theme.is_high_contrast {
                ctx.theme.state_success
            } else {
                Color::from_hex("#22C55E")
            },
            if ctx.theme.is_high_contrast {
                ctx.theme.state_info
            } else {
                Color::from_hex("#38BDF8")
            },
        ];
        let items = [
            (
                if ctx.locale_tr {
                    "Derin Odak"
                } else {
                    "Deep Focus"
                },
                d.focus_rings.deep_work_pct,
                ring_cols[0],
            ),
            (
                if ctx.locale_tr {
                    "Günlük Hedef"
                } else {
                    "Daily Goal"
                },
                d.focus_rings.focus_goal_pct,
                ring_cols[1],
            ),
            (
                if ctx.locale_tr {
                    "Su Dengesi"
                } else {
                    "Hydration"
                },
                d.focus_rings.hydration_pct,
                ring_cols[2],
            ),
        ];
        match normalize_desktop_widget_variant("focus-rings", &ctx.instance.variant) {
            "compact" => {
                let col_w = body.w / 3.0;
                let rad = 28.0_f32.min(col_w * 0.36);
                let cy = body.y + rad + 12.0;
                for (i, &(lbl, pct, col)) in items.iter().enumerate() {
                    let cx = body.x + col_w * (i as f32 + 0.5);
                    p.draw_progress_ring(
                        cx,
                        cy,
                        rad,
                        6.0,
                        f32::from(pct) / 100.0,
                        col.with_alpha(0.18),
                        col,
                    );
                    p.draw_text_role(
                        &format!("{pct}%"),
                        RectF::new(cx - rad, cy - 9.0, rad * 2.0, 18.0),
                        TypeRole::ChipNumeric,
                        ctx.theme.text_primary,
                        TextAlign::Center,
                        true,
                        false,
                        ctx.dpi_scale,
                        tc,
                    );
                    p.draw_text_role(
                        lbl,
                        RectF::new(cx - col_w * 0.48, cy + rad + 8.0, col_w * 0.96, 15.0),
                        TypeRole::MicroBadge,
                        ctx.theme.text_secondary,
                        TextAlign::Center,
                        true,
                        false,
                        ctx.dpi_scale,
                        tc,
                    );
                }
                return;
            }
            "bars-breakdown" => {
                let row_h = ((body.h - 4.0) / 3.0).clamp(30.0, 42.0);
                for (i, &(lbl, pct, col)) in items.iter().enumerate() {
                    let y = body.y + i as f32 * row_h;
                    p.fill_circle(body.x + 5.0, y + 9.0, 4.0, col);
                    p.draw_text_role(
                        lbl,
                        RectF::new(body.x + 15.0, y + 1.0, body.w - 64.0, 16.0),
                        TypeRole::ChipPrimary,
                        ctx.theme.text_primary,
                        TextAlign::Left,
                        true,
                        false,
                        ctx.dpi_scale,
                        tc,
                    );
                    p.draw_text_role(
                        &format!("{pct}%"),
                        RectF::new(body.right() - 46.0, y + 1.0, 46.0, 16.0),
                        TypeRole::ChipNumeric,
                        col,
                        TextAlign::Right,
                        true,
                        false,
                        ctx.dpi_scale,
                        tc,
                    );
                    let bar = RectF::new(body.x, y + 20.0, body.w, 8.5);
                    p.fill_rounded_rect(bar, 4.2, ctx.theme.surface3.with_alpha(0.75));
                    p.fill_rounded_rect(
                        RectF::new(
                            bar.x,
                            bar.y,
                            (bar.w * f32::from(pct) / 100.0).max(6.0),
                            bar.h,
                        ),
                        4.2,
                        col,
                    );
                }
                return;
            }
            _ => {}
        }

        let max_r = 49.0_f32.min(body.h * 0.45);
        let cx = body.x + max_r + 6.0;
        let cy = body.center_y();
        let rings = [
            (items[0].0, items[0].1, items[0].2, max_r),
            (items[1].0, items[1].1, items[1].2, max_r - 12.5),
            (items[2].0, items[2].1, items[2].2, max_r - 25.0),
        ];

        if !ctx.theme.is_high_contrast {
            p.fill_radial_glow(
                cx,
                cy,
                max_r + 14.0,
                max_r + 14.0,
                rings[0].2.with_alpha(0.16),
            );
        }

        let lx = cx + max_r + 16.0;
        let lw = (body.right() - lx).max(76.0);
        for (i, &(label, pct, col, rad)) in rings.iter().enumerate() {
            if rad > 7.0 {
                p.draw_progress_ring(
                    cx,
                    cy,
                    rad,
                    9.2,
                    f32::from(pct) / 100.0,
                    col.with_alpha(0.18),
                    col,
                );
            }
            let ry = body.y + 10.0 + i as f32 * 38.0;
            p.fill_circle(lx + 4.0, ry + 8.0, 4.0, col);
            p.draw_text_role(
                label,
                RectF::new(lx + 14.0, ry, lw - 52.0, 16.0),
                TypeRole::ChipPrimary,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{pct}%"),
                RectF::new(lx + lw - 42.0, ry, 42.0, 16.0),
                TypeRole::ChipNumeric,
                col,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let mbar = RectF::new(lx + 14.0, ry + 20.0, (lw - 14.0).max(20.0), 3.6);
            p.fill_rounded_rect(mbar, 1.8, ctx.theme.surface3.with_alpha(0.65));
            p.fill_rounded_rect(
                RectF::new(
                    mbar.x,
                    mbar.y,
                    (mbar.w * f32::from(pct) / 100.0).max(3.0),
                    mbar.h,
                ),
                1.8,
                col,
            );
        }

        let avg = ((u16::from(d.focus_rings.deep_work_pct)
            + u16::from(d.focus_rings.focus_goal_pct)
            + u16::from(d.focus_rings.hydration_pct))
            / 3) as u8;
        p.draw_text_role(
            &format!("{avg}"),
            RectF::new(cx - 18.0, cy - 9.0, 36.0, 18.0),
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}
