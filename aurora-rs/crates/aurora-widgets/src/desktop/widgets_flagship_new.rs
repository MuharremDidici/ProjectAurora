//! Four Brand-New Flagship Desktop Widgets (expanding 19 -> 23 Desktop Widgets!):
//! - `world-clock-desk` (*Dünya Saatleri Stüdyo*): 4 live miniature analog + digital city dials
//!   (İstanbul, Londra, New York, Tokyo) with sun/moon day/night badges & UTC offset pills!
//! - `storage-desk` (*Depolama & Diskler*): Segmented NVMe/SSD capacity bars (`C:\`, `D:\`)
//!   with tabular used/free GB & color warning thresholds!
//! - `network-desk` (*Ağ Hız Ölçer*): Dual layered live Download/Upload area sparkline
//!   (`↓ Mbps` / `↑ Mbps`) + Wi-Fi/Ethernet badge + 1-click LAN IP copy pill (`CopyLanIp`)!
//! - `habits-desk` (*Alışkanlık & Su Takibi*): Tactile dot-grid & `+1` counter pills
//!   (*Su*, *Derin Odak*, *Hareket*) emitting `HabitIncrement(String)`!

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{draw_braun_analog_dial, draw_segmented_bar};
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_flagship_net_habits::net_and_habits_widgets;
use crate::desktop::widgets_flagship_styles::{
    paint_storage_variant, paint_world_clock_day_night_band, paint_world_clock_hero_dual,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    let mut out: Vec<Box<dyn DesktopWidget>> =
        vec![Box::new(WorldClockDeskWidget), Box::new(StorageDeskWidget)];
    out.extend(net_and_habits_widgets());
    out
}

fn parse_hhmm(hhmm: &str, fallback_h: u8, fallback_m: u8) -> (u8, u8) {
    let mut parts = hhmm.trim().split(':');
    let h = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .map(|v| v % 24)
        .unwrap_or(fallback_h);
    let m = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .map(|v| v % 60)
        .unwrap_or(fallback_m);
    (h, m)
}

// ---------------------------------------------------------------------------
// 1. World Clock Studio (`world-clock-desk`)
// ---------------------------------------------------------------------------
struct WorldClockDeskWidget;
impl DesktopWidget for WorldClockDeskWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "world-clock-desk",
            title_tr: "Dünya Saatleri Stüdyo",
            title_en: "World Clock Studio",
            variants: &["default", "digital", "day-night-band", "hero-dual"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::CLOCK_SECONDS,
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
        let is_light = ctx.theme.color_mode == ColorMode::Light;
        let wc_variant =
            normalize_desktop_widget_variant("world-clock-desk", &ctx.instance.variant);

        let fallback_cities: [(&str, String, &str); 4] = [
            (
                "İstanbul",
                format!("{:02}:{:02}", d.hour, d.minute),
                "UTC+3",
            ),
            (
                "Londra",
                format!("{:02}:{:02}", (d.hour + 21) % 24, d.minute),
                "UTC+0",
            ),
            (
                "New York",
                format!("{:02}:{:02}", (d.hour + 16) % 24, d.minute),
                "UTC-5",
            ),
            (
                "Tokyo",
                format!("{:02}:{:02}", (d.hour + 6) % 24, d.minute),
                "UTC+9",
            ),
        ];
        let mut entries: Vec<(&str, String, &str)> = d
            .world_clocks
            .iter()
            .take(4)
            .map(|c| {
                (
                    c.city.as_str(),
                    c.time_hhmm.clone(),
                    c.offset_label.as_str(),
                )
            })
            .collect();
        for fb in &fallback_cities {
            if entries.len() >= 4 {
                break;
            }
            if !entries
                .iter()
                .any(|(name, _, _)| name.eq_ignore_ascii_case(fb.0))
            {
                entries.push((fb.0, fb.1.clone(), fb.2));
            }
        }

        // Keep header city count strictly matched to the number of rendered city cards.
        let displayed_count = if wc_variant == "hero-dual" {
            entries.len().min(2)
        } else {
            entries.len().min(4)
        };
        let count_tag = if ctx.locale_tr {
            format!("{displayed_count} şehir")
        } else {
            format!("{displayed_count} cities")
        };
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            if ctx.locale_tr {
                "Dünya Saatleri"
            } else {
                "World Clock"
            },
            Some(&count_tag),
        );

        if wc_variant == "day-night-band" {
            paint_world_clock_day_night_band(p, tc, ctx, d, &entries, body);
            return;
        }
        if wc_variant == "hero-dual" {
            paint_world_clock_hero_dual(p, tc, ctx, d, &entries, body, widget_accent_color(ctx));
            return;
        }
        if wc_variant == "digital" {
            let row_h = (body.h / 4.0).clamp(26.0, 34.0);
            for (i, (city, time_str, utc)) in entries.iter().take(4).enumerate() {
                let (h, _) = parse_hhmm(time_str, d.hour, d.minute);
                let is_day = (6..19).contains(&h);
                let ry = body.y + i as f32 * row_h;
                if i > 0 {
                    p.draw_hairline_divider(body.x, ry, body.right(), ry, ctx.theme, ctx.dpi_scale);
                }
                let dot_col = if is_day {
                    Color::from_hex("#F59E0B")
                } else {
                    Color::from_hex("#818CF8")
                };
                p.fill_circle(
                    body.x + 8.0,
                    ry + row_h * 0.5,
                    4.5,
                    dot_col.with_alpha(0.18),
                );
                p.fill_circle(body.x + 8.0, ry + row_h * 0.5, 2.5, dot_col);
                p.draw_text_role(
                    city,
                    RectF::new(body.x + 20.0, ry, body.w * 0.44, row_h),
                    TypeRole::RowTitle,
                    ctx.theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    utc,
                    RectF::new(body.x + body.w * 0.56, ry, 52.0, row_h),
                    TypeRole::MicroBadge,
                    ctx.theme.text_muted,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
                p.draw_text_role(
                    time_str,
                    RectF::new(body.right() - 62.0, ry, 62.0, row_h),
                    TypeRole::ChipNumeric,
                    ctx.theme.text_primary,
                    TextAlign::Right,
                    true,
                    false,
                    ctx.dpi_scale,
                    tc,
                );
            }
            return;
        }

        // Default: 4-column studio miniature Braun analog dials + Sun/Moon badge + digital + UTC pill
        let cols = entries.len().clamp(1, 4);
        let gap = 6.0;
        let cw = (body.w - gap * (cols as f32 - 1.0)) / cols as f32;
        let dial_r = (cw * 0.36).clamp(19.0, 26.0);
        let dial_cy = body.y + dial_r + 6.0;
        let tile_bg = if ctx.theme.is_high_contrast {
            ctx.theme.control_rest
        } else if is_light {
            Color::rgba(15, 23, 42, 0.035)
        } else {
            Color::WHITE.with_alpha(0.05)
        };
        let tile_border = if ctx.theme.is_high_contrast {
            ctx.theme.border_strong
        } else if is_light {
            Color::rgba(15, 23, 42, 0.06)
        } else {
            Color::WHITE.with_alpha(0.07)
        };
        let utc_bg = if is_light {
            Color::rgba(15, 23, 42, 0.05)
        } else {
            Color::WHITE.with_alpha(0.08)
        };

        for (i, (city, time_str, utc)) in entries.iter().take(4).enumerate() {
            let x = body.x + i as f32 * (cw + gap);
            let cx = x + cw * 0.5;
            let (h, m) = parse_hhmm(time_str, d.hour, d.minute);
            let is_day = (6..19).contains(&h);

            // Subtle frosted tile per city (whisper inner border, zero opaque slab)
            let col_r = RectF::new(x, body.y, cw, body.h);
            p.fill_rounded_rect(col_r, 10.0, tile_bg);
            p.stroke_rounded_rect(col_r, 10.0, tile_border, 0.85, false);
            draw_braun_analog_dial(p, cx, dial_cy, dial_r, h, m, d.second, is_day, false, true);
            // Tiny sun/moon day/night badge perched top-right of the dial
            let bx = cx + dial_r - 3.0;
            let by = dial_cy - dial_r + 3.0;
            p.fill_circle(
                bx,
                by,
                6.5,
                if is_day {
                    Color::from_hex("#FEF3C7")
                } else {
                    Color::from_hex("#1E1B4B")
                },
            );
            p.draw_icon(
                if is_day {
                    IconKind::Sun
                } else {
                    IconKind::Moon
                },
                bx,
                by,
                8.5,
                if is_day {
                    Color::from_hex("#D97706")
                } else {
                    Color::from_hex("#A5B4FC")
                },
            );

            p.draw_text_role(
                city,
                RectF::new(x + 2.0, dial_cy + dial_r + 6.0, cw - 4.0, 15.0),
                TypeRole::ChipPrimary,
                ctx.theme.text_primary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                time_str,
                RectF::new(x + 2.0, dial_cy + dial_r + 22.0, cw - 4.0, 16.0),
                TypeRole::ChipNumeric,
                ctx.theme.text_primary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let utc_pill = RectF::new(cx - 24.0, body.bottom() - 18.0, 48.0, 15.0);
            p.fill_rounded_rect(utc_pill, 7.5, utc_bg);
            p.draw_text_role(
                utc,
                utc_pill,
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Storage & Disks (`storage-desk`)
// ---------------------------------------------------------------------------
struct StorageDeskWidget;
impl DesktopWidget for StorageDeskWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "storage-desk",
            title_tr: "Depolama ve Diskler",
            title_en: "Storage & Disks",
            variants: &["default", "compact", "donut-drives"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::HardwareDial,
            demand: WidgetDemand::DISK_STORAGE,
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
                "Depolama ve Diskler"
            } else {
                "Storage & Disks"
            },
            Some(&format!("{} disk", d.disks.len())),
        );
        let accent = widget_accent_color(ctx);
        if d.disks.is_empty() {
            p.draw_text_role(
                if ctx.locale_tr {
                    "Disk bilgileri okunuyor..."
                } else {
                    "Reading drives..."
                },
                body,
                TypeRole::Caption,
                ctx.theme.text_muted,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            return;
        }
        let st_variant = normalize_desktop_widget_variant("storage-desk", &ctx.instance.variant);
        if paint_storage_variant(p, tc, ctx, d, body, st_variant, accent) {
            return;
        }
        let drives = d.disks.iter().take(3);
        let row_h = ((body.h - 22.0) / d.disks.len().clamp(1, 3) as f32).clamp(38.0, 56.0);

        for (i, disk) in drives.enumerate() {
            let y = body.y + i as f32 * row_h;
            let pct = disk.used_percent.min(100);
            let used_gb = (disk.total_gb - disk.free_gb).max(0.0);
            let col = if pct >= 85 {
                ctx.theme.state_danger
            } else if pct >= 70 {
                ctx.theme.state_warning
            } else {
                accent
            };

            let badge = RectF::new(body.x, y + 2.0, 34.0, 20.0);
            p.fill_rounded_rect(badge, 6.0, col.with_alpha(0.22));
            p.stroke_rounded_rect(badge, 6.0, col.with_alpha(0.65), 1.0, false);
            p.draw_text_role(
                &disk.drive,
                badge,
                TypeRole::ControlNumeric,
                col,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            let summary = if ctx.locale_tr {
                format!(
                    "{used_gb:.0} / {:.0} GB · {:.0} GB boş",
                    disk.total_gb, disk.free_gb
                )
            } else {
                format!(
                    "{used_gb:.0} / {:.0} GB · {:.0} GB free",
                    disk.total_gb, disk.free_gb
                )
            };
            p.draw_text_role(
                &summary,
                RectF::new(
                    badge.right() + 8.0,
                    y + 2.0,
                    (body.w - 92.0).max(40.0),
                    20.0,
                ),
                TypeRole::ControlNumeric,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                &format!("{pct}%"),
                RectF::new(body.right() - 44.0, y + 2.0, 44.0, 20.0),
                TypeRole::ChipNumeric,
                col,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            draw_segmented_bar(
                p,
                RectF::new(body.x, y + 26.0, body.w, 8.5),
                f32::from(pct) / 100.0,
                18,
                col,
                ctx.theme.surface3.with_alpha(0.75),
            );
        }

        p.draw_text_role(
            &format!(
                "Okuma {:.0} MB/s · Yazma {:.0} MB/s · Aktif %{}",
                d.disk_io.read_mb_s, d.disk_io.write_mb_s, d.disk_io.active_percent
            ),
            RectF::new(body.x, body.bottom() - 16.0, body.w, 15.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}
