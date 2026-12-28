//! Additional museum-grade Flagship Desktop Widget styles (Part A: `world-clock-desk` &
//! `storage-desk`). Part B (`network-desk` & `habits-desk`) lives in
//! [`crate::desktop::widgets_flagship_styles_b`].

use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_radial_gauge_istat;
pub(crate) use crate::desktop::widgets_flagship_styles_b::{
    paint_habits_variant, paint_network_variant,
};
use crate::traits::DesktopRenderContext;

fn parse_hhmm_pair(hhmm: &str, fh: u8, fm: u8) -> (u8, u8) {
    let mut parts = hhmm.trim().split(':');
    let h = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .map(|v| v % 24)
        .unwrap_or(fh);
    let m = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .map(|v| v % 60)
        .unwrap_or(fm);
    (h, m)
}

pub(crate) fn paint_world_clock_day_night_band(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    entries: &[(&str, String, &str)],
    body: RectF,
) {
    let band = RectF::new(body.x, body.y + 4.0, body.w, 26.0);
    let clipped = p.push_rounded_clip(band, 8.0);
    p.fill_rect(
        RectF::new(band.x, band.y, band.w * 0.25, band.h),
        Color::from_hex("#1E1B4B"),
    );
    p.fill_linear_gradient_rounded(
        RectF::new(band.x + band.w * 0.25, band.y, band.w * 0.50, band.h),
        0.0,
        Color::from_hex("#0EA5E9"),
        Color::from_hex("#F59E0B"),
        false,
    );
    p.fill_rect(
        RectF::new(band.x + band.w * 0.75, band.y, band.w * 0.25, band.h),
        Color::from_hex("#1E1B4B"),
    );
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(band, 8.0, ctx.theme.border_subtle, 0.9, false);

    let pin_cols = [
        Color::from_hex("#FFFFFF"),
        Color::from_hex("#FDE047"),
        Color::from_hex("#38BDF8"),
        Color::from_hex("#F472B6"),
    ];
    for (i, (_, time_str, _)) in entries.iter().take(4).enumerate() {
        let (h, m) = parse_hhmm_pair(time_str, d.hour, d.minute);
        let frac = ((f32::from(h) * 60.0 + f32::from(m)) / 1440.0).clamp(0.03, 0.97);
        let px = band.x + band.w * frac;
        let col = pin_cols[i % pin_cols.len()];
        p.draw_line(px, band.y + 2.0, px, band.bottom() - 2.0, col, 1.5, false);
        p.fill_circle(px, band.center_y(), 3.6, col);
    }

    let grid_y = band.bottom() + 8.0;
    let gap = 6.0;
    let cw = (body.w - gap) / 2.0;
    let rh = ((body.bottom() - grid_y - gap) / 2.0).clamp(28.0, 44.0);
    for (i, (city, time_str, utc)) in entries.iter().take(4).enumerate() {
        let c = (i % 2) as f32;
        let r = (i / 2) as f32;
        let tile = RectF::new(body.x + c * (cw + gap), grid_y + r * (rh + gap), cw, rh);
        let (h, _) = parse_hhmm_pair(time_str, d.hour, d.minute);
        let is_day = (6..19).contains(&h);
        p.fill_rounded_rect(tile, 8.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(tile, 8.0, ctx.theme.border_subtle, 0.85, false);
        p.draw_icon(
            if is_day {
                IconKind::Sun
            } else {
                IconKind::Moon
            },
            tile.x + 12.0,
            tile.center_y(),
            11.0,
            if is_day {
                Color::from_hex("#F59E0B")
            } else {
                Color::from_hex("#818CF8")
            },
        );
        p.draw_text_role(
            city,
            RectF::new(tile.x + 22.0, tile.y + 3.0, tile.w - 72.0, 15.0),
            TypeRole::ChipPrimary,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            utc,
            RectF::new(tile.x + 22.0, tile.bottom() - 16.0, tile.w - 72.0, 13.0),
            TypeRole::MicroBadge,
            ctx.theme.text_muted,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            time_str,
            RectF::new(tile.right() - 50.0, tile.y, 44.0, tile.h),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}

pub(crate) fn paint_world_clock_hero_dual(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    entries: &[(&str, String, &str)],
    body: RectF,
    accent: Color,
) {
    let gap = 10.0;
    let cw = (body.w - gap) / 2.0;
    for (i, (city, time_str, utc)) in entries.iter().take(2).enumerate() {
        let card = RectF::new(
            body.x + i as f32 * (cw + gap),
            body.y + 4.0,
            cw,
            (body.h - 8.0).max(84.0),
        );
        let (h, _) = parse_hhmm_pair(time_str, d.hour, d.minute);
        let is_day = (6..19).contains(&h);
        let col = if i == 0 {
            accent
        } else if is_day {
            Color::from_hex("#F59E0B")
        } else {
            Color::from_hex("#818CF8")
        };
        p.fill_rounded_rect(card, 11.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(card, 11.0, col.with_alpha(0.45), 1.0, false);
        p.draw_text_role(
            &city.to_uppercase(),
            RectF::new(card.x + 10.0, card.y + 8.0, card.w - 32.0, 15.0),
            TypeRole::SectionKicker,
            col,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_icon(
            if is_day {
                IconKind::Sun
            } else {
                IconKind::Moon
            },
            card.right() - 16.0,
            card.y + 15.0,
            12.0,
            col,
        );
        p.draw_text_role(
            time_str,
            RectF::new(card.x + 8.0, card.center_y() - 18.0, card.w - 16.0, 38.0),
            TypeRole::WidgetHero,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            utc,
            RectF::new(card.x + 8.0, card.bottom() - 20.0, card.w - 16.0, 15.0),
            TypeRole::MicroBadge,
            ctx.theme.text_muted,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}

pub(crate) fn paint_storage_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    body: RectF,
    variant: &str,
    accent: Color,
) -> bool {
    match variant {
        "compact" => {
            let count = d.disks.len().clamp(1, 3);
            let row_h = ((body.h - 18.0) / count as f32).clamp(26.0, 38.0);
            for (i, disk) in d.disks.iter().take(count).enumerate() {
                let y = body.y + i as f32 * row_h;
                let pct = disk.used_percent.min(100);
                let col = if pct >= 85 {
                    ctx.theme.state_danger
                } else if pct >= 70 {
                    ctx.theme.state_warning
                } else {
                    accent
                };
                p.draw_text_role(
                    &disk.drive,
                    RectF::new(body.x, y, 28.0, row_h),
                    TypeRole::ControlNumeric,
                    col,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                let bar = RectF::new(
                    body.x + 32.0,
                    y + row_h * 0.5 - 3.5,
                    (body.w - 118.0).max(36.0),
                    7.0,
                );
                p.fill_rounded_rect(bar, 3.5, ctx.theme.surface3);
                p.fill_rounded_rect(
                    RectF::new(
                        bar.x,
                        bar.y,
                        (bar.w * f32::from(pct) / 100.0).max(4.0),
                        bar.h,
                    ),
                    3.5,
                    col,
                );
                p.draw_text_role(
                    &format!("{:.0}G boş", disk.free_gb),
                    RectF::new(body.right() - 80.0, y, 80.0, row_h),
                    TypeRole::MicroBadge,
                    ctx.theme.text_secondary,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        "donut-drives" => {
            let count = d.disks.len().clamp(1, 3);
            let cw = body.w / count as f32;
            let rad = 32.0_f32.min(cw * 0.34).max(22.0);
            let cy = body.y + rad + 10.0;
            for (i, disk) in d.disks.iter().take(count).enumerate() {
                let cx = body.x + cw * (i as f32 + 0.5);
                let pct = disk.used_percent.min(100);
                let col = if pct >= 85 {
                    ctx.theme.state_danger
                } else if pct >= 70 {
                    ctx.theme.state_warning
                } else {
                    accent
                };
                draw_radial_gauge_istat(
                    p,
                    tc,
                    cx,
                    cy,
                    rad,
                    f32::from(pct) / 100.0,
                    col,
                    &format!("{pct}%"),
                    &disk.drive,
                    ctx.theme,
                    ctx.dpi_scale,
                );
                p.draw_text_role(
                    &format!(
                        "{:.0}/{:.0}G",
                        (disk.total_gb - disk.free_gb).max(0.0),
                        disk.total_gb
                    ),
                    RectF::new(cx - cw * 0.48, cy + rad + 16.0, cw * 0.96, 15.0),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            true
        }
        _ => false,
    }
}
