//! Flagship Desktop Clock Widget (`clock`) with 4 selectable museum-grade pro styles:
//! - `default` (*Editoryal*): Editorial hero display + seconds pill + 3 world-clock mini-pills.
//! - `analog` (*Braun Analog*): Precision Swiss/Braun analog dial with 60 radial ticks, crisp
//!   hour/minute hands, Braun orange second hand + center cap, paired with digital/date column.
//! - `word-clock` (*Kelime Saati*): Turkish *"Saat On Dört Yirmi Sekiz"* glowing word matrix.
//! - `flip` (*Flip-Clock*): Mechanical split flip-clock matte tiles with center hinge crease.

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_braun_analog_dial;
use crate::desktop::skin_frame::{paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_clock_chrono::paint_mechanical_chronograph_clock;
use crate::desktop::widgets_clock_digital::{paint_dot_matrix_clock, paint_nixie_tube_clock};
use crate::desktop::widgets_clock_horology::paint_swiss_railway_clock;
use crate::desktop::widgets_clock_solar::paint_solar_horizon_clock;
use crate::desktop::widgets_clock_styles::{
    paint_orbital_chronograph, paint_split_flip_clock, paint_turkish_word_clock,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![Box::new(ClockDesktopWidget)]
}

/// Converts `(hour, minute)` into a clean Turkish editorial word-clock string (Title Case, zero digits).
pub fn format_turkish_word_clock(hour: u8, minute: u8) -> String {
    const HOURS: [&str; 24] = [
        "Gece Yarısı",
        "Bir",
        "İki",
        "Üç",
        "Dört",
        "Beş",
        "Altı",
        "Yedi",
        "Sekiz",
        "Dokuz",
        "On",
        "On Bir",
        "On İki",
        "On Üç",
        "On Dört",
        "On Beş",
        "On Altı",
        "On Yedi",
        "On Sekiz",
        "On Dokuz",
        "Yirmi",
        "Yirmi Bir",
        "Yirmi İki",
        "Yirmi Üç",
    ];
    const TENS: [&str; 6] = ["", "On", "Yirmi", "Otuz", "Kırk", "Elli"];
    const ONES: [&str; 10] = [
        "", "Bir", "İki", "Üç", "Dört", "Beş", "Altı", "Yedi", "Sekiz", "Dokuz",
    ];
    let h_word = HOURS[(hour as usize) % 24];
    match minute % 60 {
        0 => format!("Saat {h_word}"),
        15 => format!("{h_word} Çeyrek"),
        30 => format!("{h_word} Buçuk"),
        m => {
            let t = TENS[(m / 10) as usize];
            let o = ONES[(m % 10) as usize];
            match (t.is_empty(), o.is_empty()) {
                (false, false) => format!("{h_word} {t} {o}"),
                (false, true) => format!("{h_word} {t}"),
                (true, false) => format!("{h_word} {o}"),
                (true, true) => format!("Saat {h_word}"),
            }
        }
    }
}

struct ClockDesktopWidget;
impl DesktopWidget for ClockDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "clock",
            title_tr: "Masaüstü Saati",
            title_en: "Desktop Clock",
            variants: &[
                "default",
                "analog",
                "word-clock",
                "flip",
                "orbital",
                "swiss-railway",
                "chronograph",
                "nixie-tube",
                "dot-matrix",
                "solar-horizon",
            ],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::FramelessTypography,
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
        let accent = widget_accent_color(ctx);
        match normalize_desktop_widget_variant("clock", &ctx.instance.variant) {
            "analog" => paint_braun_analog_clock(p, tc, ctx, d, inner, accent),
            "word-clock" => paint_turkish_word_clock(p, tc, ctx, d, inner, accent),
            "flip" => paint_split_flip_clock(p, tc, ctx, d, inner, accent),
            "orbital" => paint_orbital_chronograph(p, tc, ctx, d, inner, accent),
            "swiss-railway" => paint_swiss_railway_clock(p, tc, ctx, d, inner, accent),
            "chronograph" => paint_mechanical_chronograph_clock(p, tc, ctx, d, inner, accent),
            "nixie-tube" => paint_nixie_tube_clock(p, tc, ctx, d, inner, accent),
            "dot-matrix" => paint_dot_matrix_clock(p, tc, ctx, d, inner, accent),
            "solar-horizon" => paint_solar_horizon_clock(p, tc, ctx, d, inner, accent),
            _ => paint_editorial_clock(p, tc, ctx, d, inner, accent),
        }
    }
}

fn paint_editorial_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let day_hdr = if ctx.locale_tr {
        format!("{} · {}", d.weekday_tr, d.date_short_tr)
    } else {
        format!("{} · {}", d.weekday_en, d.date_short_en)
    };
    p.draw_text_role(
        &day_hdr,
        RectF::new(inner.x, inner.y + 2.0, inner.w - 58.0, 16.0),
        TypeRole::SectionKicker,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    // Crisp seconds pill in top-right
    let sec_pill = RectF::new(inner.right() - 44.0, inner.y, 44.0, 20.0);
    p.fill_rounded_rect(sec_pill, 10.0, ctx.theme.accent_soft);
    p.draw_text_role(
        &format!(":{:02}", d.second),
        sec_pill,
        TypeRole::ControlNumeric,
        accent,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    p.draw_text_role(
        &format!("{:02}:{:02}", d.hour, d.minute),
        RectF::new(inner.x, inner.y + 22.0, inner.w, 54.0),
        TypeRole::WidgetHero,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let spoken = format_turkish_word_clock(d.hour, d.minute);
    p.draw_text_role(
        &spoken,
        RectF::new(inner.x, inner.y + 78.0, inner.w, 17.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // 3 crisp world-clock mini-pills at bottom
    if !d.world_clocks.is_empty() {
        let items: Vec<_> = d.world_clocks.iter().skip(1).take(3).collect();
        let slice = if items.is_empty() {
            d.world_clocks.iter().take(3).collect::<Vec<_>>()
        } else {
            items
        };
        let gap = 6.0;
        let pw =
            (inner.w - gap * (slice.len().saturating_sub(1) as f32)) / slice.len().max(1) as f32;
        let py = inner.bottom() - 24.0;
        for (i, z) in slice.iter().enumerate() {
            let pr = RectF::new(inner.x + i as f32 * (pw + gap), py, pw, 22.0);
            p.fill_rounded_rect(pr, 8.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(pr, 8.0, ctx.theme.border_subtle, 0.9, false);
            let short_city: String = match z.city.to_lowercase().as_str() {
                "istanbul" | "i̇stanbul" | "i̇st" | "ist" => "IST".into(),
                "londra" | "london" => "LDN".into(),
                "new york" => "NYC".into(),
                "tokyo" => "TYO".into(),
                "paris" => "PAR".into(),
                "berlin" => "BER".into(),
                _ => z.city.chars().take(3).collect::<String>().to_uppercase(),
            };
            p.draw_text_role(
                &format!("{short_city} {}", z.time_hhmm),
                pr,
                TypeRole::ControlNumeric,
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

fn paint_braun_analog_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let dial_r = (inner.h * 0.46).clamp(38.0, 64.0);
    let cx = inner.x + dial_r + 6.0;
    let cy = inner.center_y();
    draw_braun_analog_dial(
        p, cx, cy, dial_r, d.hour, d.minute, d.second, is_light, true, false,
    );

    let tx = cx + dial_r + 18.0;
    let tw = (inner.right() - tx).max(76.0);
    p.draw_text_role(
        "BRAUN · AW10",
        RectF::new(tx, inner.y + 8.0, tw, 14.0),
        TypeRole::MicroBadge,
        if is_light {
            Color::from_hex("#B45309")
        } else {
            Color::from_hex("#FACC15")
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{:02}:{:02}", d.hour, d.minute),
        RectF::new(tx, inner.y + 26.0, tw, 38.0),
        TypeRole::WidgetMetric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(tx, inner.y + 66.0, tw, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let sun_pill = RectF::new(tx, inner.bottom() - 28.0, tw.min(138.0), 22.0);
    p.fill_rounded_rect(sun_pill, 11.0, ctx.theme.control_rest);
    p.draw_text_role(
        &format!(
            "Gün {:02}:{:02}–{:02}:{:02}",
            d.sunrise_min / 60,
            d.sunrise_min % 60,
            d.sunset_min / 60,
            d.sunset_min % 60
        ),
        sun_pill,
        TypeRole::MicroBadge,
        accent,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
