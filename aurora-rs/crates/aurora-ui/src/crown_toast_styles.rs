//! Five distinct visual styles for incoming Dynamic Island / Crown top notifications.
//!
//! All dimensions fit cleanly inside the collapsed Crown window bounds (`456 × 80 DIP`
//! with `top_margin >= 8.0 DIP`) so switching notification styles never causes HWND thrash
//! or clipping at 100%–250% DPI.

use aurora_core::{Color, ShellRuntimePreferences};
use aurora_design::{IslandSilhouetteShape, IslandStyleSpec, ThemeSnapshot, TypeRole};
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::crown_paint::draw_top_notch_crystal_surface;
use crate::snapshot::IslandToastView;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::rf;

/// Canonical selectable visual styles for incoming top notifications (`IslandViewMode::ToastMorph`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationToastStyle {
    #[default]
    AuroraIsland,
    PorcelainCard,
    MinimalTicker,
    BraunSignal,
    NeonPrism,
}

impl NotificationToastStyle {
    pub const ALL: [Self; 5] = [
        Self::AuroraIsland,
        Self::PorcelainCard,
        Self::MinimalTicker,
        Self::BraunSignal,
        Self::NeonPrism,
    ];

    pub fn from_pref(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "porcelain-card" | "porcelain" | "editorial" | "card" => Self::PorcelainCard,
            "minimal-ticker" | "minimal" | "ticker" | "strip" => Self::MinimalTicker,
            "braun-signal" | "braun" | "signal" | "industrial" => Self::BraunSignal,
            "neon-prism" | "neon" | "prism" | "glow" => Self::NeonPrism,
            _ => Self::AuroraIsland,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AuroraIsland => "aurora-island",
            Self::PorcelainCard => "porcelain-card",
            Self::MinimalTicker => "minimal-ticker",
            Self::BraunSignal => "braun-signal",
            Self::NeonPrism => "neon-prism",
        }
    }

    pub const fn display_name_tr(self) -> &'static str {
        match self {
            Self::AuroraIsland => "Dinamik Ada",
            Self::PorcelainCard => "Editoryal Kart",
            Self::MinimalTicker => "Minimal Şerit",
            Self::BraunSignal => "Braun Sinyal",
            Self::NeonPrism => "Prizma Vurgu",
        }
    }

    pub const fn desc_tr(self) -> &'static str {
        match self {
            Self::AuroraIsland => "Akışkan cam kapsül, rozet ve alt ilerleme çizgisi.",
            Self::PorcelainCard => "Sol vurgu şeritli zarif kart ve üst uygulama etiketi.",
            Self::MinimalTicker => "Tek satır, kompakt ve dikkat dağıtmayan ince şerit.",
            Self::BraunSignal => "Hassas çerçeveli, LED sinyalli endüstriyel tasarım.",
            Self::NeonPrism => "Çift ton üst ışık çizgisi ve parıltılı ikon halkası.",
        }
    }

    pub const fn size_dip(self) -> (f32, f32) {
        match self {
            Self::AuroraIsland => (436.0, 64.0),
            Self::PorcelainCard => (438.0, 68.0),
            Self::MinimalTicker => (436.0, 44.0),
            Self::BraunSignal => (436.0, 66.0),
            Self::NeonPrism => (442.0, 68.0),
        }
    }

    pub fn corner_radius(self, r: RectF) -> f32 {
        let base = match self {
            Self::AuroraIsland => 22.0,
            Self::PorcelainCard => 14.0,
            Self::MinimalTicker => r.h * 0.5,
            Self::BraunSignal => 9.0,
            Self::NeonPrism => 18.0,
        };
        base.min(r.h * 0.5).min(r.w * 0.5).max(0.0)
    }
}

/// Draws the outer shell chrome for an incoming top notification using the active toast style.
pub fn draw_toast_shell_styled(
    p: &Painter<'_>,
    r: RectF,
    spec: &IslandStyleSpec,
    prefs: &ShellRuntimePreferences,
    theme: &ThemeSnapshot,
    builder: &mut LayoutFrameBuilder,
) {
    let style = NotificationToastStyle::from_pref(prefs.effective_notification_toast_style());
    let mat = resolve_surface_material(spec.default_material, theme, prefs);
    let rad = style.corner_radius(r);
    builder.push_opaque_shell(r);
    if spec.shape == IslandSilhouetteShape::TopNotch
        && style == NotificationToastStyle::AuroraIsland
    {
        draw_top_notch_crystal_surface(p, r, rad, theme, &mat);
    } else {
        p.draw_crystal_surface(r, rad, theme, &mat, true);
    }

    match style {
        NotificationToastStyle::AuroraIsland => {
            let rim = rf(r.x + 24.0, r.y + 0.8, (r.w - 48.0).max(16.0), 1.0);
            p.fill_rounded_rect(rim, 0.5, Color::WHITE.with_alpha(0.26));
        }
        NotificationToastStyle::PorcelainCard => {
            p.stroke_rounded_rect(r, rad, theme.border_subtle, 1.0, false);
        }
        NotificationToastStyle::MinimalTicker => {
            p.stroke_rounded_rect(
                r.inset(0.5, 0.5),
                (rad - 0.5).max(0.0),
                theme.accent_primary.with_alpha(0.32),
                1.0,
                false,
            );
        }
        NotificationToastStyle::BraunSignal => {
            p.stroke_rounded_rect(
                r.inset(0.5, 0.5),
                (rad - 0.5).max(0.0),
                theme.border_strong.with_alpha(0.85),
                1.2,
                false,
            );
        }
        NotificationToastStyle::NeonPrism => {
            let rail = rf(r.x + 18.0, r.y + 1.0, (r.w - 36.0).max(20.0), 2.5);
            p.fill_linear_gradient_rounded(
                rail,
                1.25,
                theme.accent_primary,
                theme.accent_secondary,
                false,
            );
            p.stroke_rounded_rect(
                r.inset(0.5, 0.5),
                (rad - 0.5).max(0.0),
                theme.accent_primary.with_alpha(0.38),
                1.0,
                false,
            );
        }
    }
}

/// Renders notification content inside `r` according to `prefs.effective_notification_toast_style()`.
pub fn draw_toast_content_styled(
    p: &Painter<'_>,
    r: RectF,
    toast: &IslandToastView,
    prefs: &ShellRuntimePreferences,
    theme: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let style = NotificationToastStyle::from_pref(prefs.effective_notification_toast_style());
    let (app, title, body) = (toast.app_name.trim(), toast.title.trim(), toast.body.trim());
    let app_label = if app.is_empty() { "Bildirim" } else { app };
    let (primary, secondary): (String, &str) = if title.is_empty() {
        (app_label.into(), body)
    } else if app.is_empty() || title.eq_ignore_ascii_case(app) {
        (title.into(), body)
    } else if body.is_empty() {
        (title.into(), app)
    } else {
        (format!("{app} · {title}"), body)
    };
    let title_only = if title.is_empty() { app_label } else { title };
    let body_or_app = if body.is_empty() { app_label } else { body };

    match style {
        NotificationToastStyle::AuroraIsland => {
            draw_aurora_island(p, r, &primary, secondary, theme, dpi, cache);
        }
        NotificationToastStyle::PorcelainCard => {
            draw_porcelain_card(p, r, app_label, title_only, body_or_app, theme, dpi, cache);
        }
        NotificationToastStyle::MinimalTicker => {
            let line = if body.is_empty() || title_only.chars().count() >= 18 {
                title_only.to_string()
            } else {
                format!("{title_only} · {body}")
            };
            draw_minimal_ticker(p, r, app_label, &line, theme, dpi, cache);
        }
        NotificationToastStyle::BraunSignal => {
            draw_braun_signal(p, r, app_label, title_only, body_or_app, theme, dpi, cache);
        }
        NotificationToastStyle::NeonPrism => {
            draw_neon_prism(p, r, &primary, secondary, theme, dpi, cache);
        }
    }
}

fn draw_now_pill(
    p: &Painter<'_>,
    right_x: f32,
    cy: f32,
    label: &str,
    colors: (Color, Color),
    dpi: f32,
    cache: &mut TextLayoutCache,
) -> f32 {
    let (bg, fg) = colors;
    let w = (label.chars().count() as f32 * 6.0 + 14.0).clamp(40.0, 56.0);
    let pr = rf(right_x - w, cy - 9.0, w, 18.0);
    p.fill_rounded_rect(pr, 9.0, bg);
    p.draw_text_role(
        label,
        pr,
        TypeRole::MicroBadge,
        fg,
        TextAlign::Center,
        true,
        false,
        dpi,
        cache,
    );
    pr.x
}

fn draw_aurora_island(
    p: &Painter<'_>,
    r: RectF,
    primary: &str,
    secondary: &str,
    t: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let bsz = (r.h - 28.0).clamp(28.0, 36.0);
    let br = rf(r.x + 14.0, r.center_y() - bsz * 0.5 - 1.0, bsz, bsz);
    p.fill_rounded_rect(br, 11.0, t.accent_primary.with_alpha(0.20));
    p.stroke_rounded_rect(br, 11.0, t.accent_primary.with_alpha(0.42), 1.0, false);
    p.draw_icon(
        IconKind::Bell,
        br.center_x(),
        br.center_y(),
        16.0,
        t.accent_primary,
    );

    let pill_left = draw_now_pill(
        p,
        r.right() - 14.0,
        r.y + 20.0,
        "Şimdi",
        (t.surface2.with_alpha(0.85), t.text_secondary),
        dpi,
        cache,
    );
    let tx = br.right() + 12.0;
    let tw = (pill_left - tx - 8.0).max(60.0);
    let bw = (r.right() - 14.0 - tx).max(60.0);
    p.draw_text_role(
        primary,
        rf(tx, r.y + 11.0, tw, 18.0),
        TypeRole::RowTitle,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    if !secondary.is_empty() {
        p.draw_text_role(
            secondary,
            rf(tx, r.y + 31.0, bw, 16.0),
            TypeRole::Caption,
            t.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            cache,
        );
    }

    let track = rf(r.x + 22.0, r.bottom() - 5.0, (r.w - 44.0).max(24.0), 2.5);
    p.fill_rounded_rect(track, 1.25, t.border_subtle.with_alpha(0.45));
    let fill = rf(track.x, track.y, track.w * 0.64, track.h);
    p.fill_linear_gradient_rounded(
        fill,
        1.25,
        t.accent_primary,
        t.accent_secondary.with_alpha(0.75),
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_porcelain_card(
    p: &Painter<'_>,
    r: RectF,
    app: &str,
    title: &str,
    body: &str,
    t: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let stripe = rf(r.x + 8.0, r.y + 10.0, 4.0, (r.h - 20.0).max(16.0));
    p.fill_rounded_rect(stripe, 2.0, t.accent_primary);

    let tile = rf(stripe.right() + 10.0, r.center_y() - 16.0, 32.0, 32.0);
    p.fill_rounded_rect(tile, 9.0, t.surface2);
    p.stroke_rounded_rect(tile, 9.0, t.border_subtle, 1.0, false);
    p.draw_icon(
        IconKind::Bell,
        tile.center_x(),
        tile.center_y(),
        15.0,
        t.accent_primary,
    );

    let tx = tile.right() + 10.0;
    let right_x = r.right() - 14.0;
    let tw = (right_x - tx).max(60.0);
    let now_x = draw_now_pill(
        p,
        right_x,
        r.y + 16.0,
        "Şimdi",
        (t.accent_primary.with_alpha(0.14), t.accent_primary),
        dpi,
        cache,
    );
    p.draw_text_role(
        app,
        rf(tx, r.y + 8.0, (now_x - tx - 8.0).max(40.0), 15.0),
        TypeRole::MicroBadge,
        t.accent_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    p.draw_text_role(
        title,
        rf(tx, r.y + 24.0, tw, 18.0),
        TypeRole::RowTitle,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    p.draw_text_role(
        body,
        rf(tx, r.y + 43.0, tw, 15.0),
        TypeRole::Caption,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
}

fn draw_minimal_ticker(
    p: &Painter<'_>,
    r: RectF,
    app: &str,
    line: &str,
    t: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let cy = r.center_y();
    p.fill_circle(r.x + 15.0, cy, 4.5, t.accent_primary.with_alpha(0.25));
    p.fill_circle(r.x + 15.0, cy, 2.5, t.accent_primary);

    let br = rf(r.x + 25.0, cy - 11.0, 22.0, 22.0);
    p.fill_rounded_rect(br, 11.0, t.surface2);
    p.draw_icon(
        IconKind::Bell,
        br.center_x(),
        br.center_y(),
        11.5,
        t.accent_primary,
    );

    let pill_left = draw_now_pill(
        p,
        r.right() - 10.0,
        cy,
        "Şimdi",
        (t.accent_primary.with_alpha(0.16), t.accent_primary),
        dpi,
        cache,
    );
    let tx = br.right() + 9.0;
    let combined = format!("{app}  ·  {line}");
    p.draw_text_role(
        &combined,
        rf(tx, r.y, (pill_left - tx - 8.0).max(60.0), r.h),
        TypeRole::ChipPrimary,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_braun_signal(
    p: &Painter<'_>,
    r: RectF,
    app: &str,
    title: &str,
    body: &str,
    t: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let pad = 12.0;
    let hdr_cy = r.y + 13.0;
    p.fill_circle(r.x + pad + 3.0, hdr_cy, 3.0, t.accent_primary);
    let kicker = format!("BİLDİRİM  ·  {}", app.to_uppercase());
    p.draw_text_role(
        &kicker,
        rf(r.x + pad + 12.0, r.y + 5.0, (r.w - 92.0).max(60.0), 16.0),
        TypeRole::MicroBadge,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    p.draw_text_role(
        "ŞİMDİ",
        rf(r.right() - 62.0, r.y + 5.0, 50.0, 16.0),
        TypeRole::MicroBadge,
        t.accent_primary,
        TextAlign::Right,
        true,
        false,
        dpi,
        cache,
    );
    p.draw_hairline_divider(r.x + pad, r.y + 24.0, r.right() - pad, r.y + 24.0, t, dpi);

    let msg_x = r.x + pad;
    let msg_w = (r.w - pad * 2.0 - 26.0).max(60.0);
    p.draw_text_role(
        title,
        rf(msg_x, r.y + 28.0, msg_w, 17.0),
        TypeRole::RowTitle,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    p.draw_text_role(
        body,
        rf(msg_x, r.y + 45.0, msg_w, 15.0),
        TypeRole::Caption,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    let led_r = rf(r.right() - pad - 18.0, r.y + 34.0, 18.0, 18.0);
    p.fill_rounded_rect(led_r, 4.0, t.surface2);
    p.stroke_rounded_rect(led_r, 4.0, t.border_strong.with_alpha(0.6), 1.0, false);
    p.draw_icon(
        IconKind::Bell,
        led_r.center_x(),
        led_r.center_y(),
        10.5,
        t.text_primary,
    );
}

fn draw_neon_prism(
    p: &Painter<'_>,
    r: RectF,
    primary: &str,
    secondary: &str,
    t: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let br = rf(r.x + 15.0, r.center_y() - 17.0, 34.0, 34.0);
    p.fill_radial_glow(
        br.center_x(),
        br.center_y(),
        32.0,
        28.0,
        t.accent_primary.with_alpha(0.32),
    );
    p.fill_linear_gradient_rounded(br, 11.0, t.accent_primary, t.accent_secondary, false);
    p.draw_icon(
        IconKind::Sparkles,
        br.center_x(),
        br.center_y(),
        16.0,
        t.accent_ink,
    );

    let bar_r = rf(r.right() - 11.0, r.center_y() - 16.0, 3.5, 32.0);
    p.fill_linear_gradient_rounded(bar_r, 1.75, t.accent_primary, t.accent_secondary, true);

    let tx = br.right() + 13.0;
    let tw = (bar_r.x - tx - 12.0).max(60.0);
    p.draw_text_role(
        primary,
        rf(tx, r.y + 13.0, tw, 19.0),
        TypeRole::RowTitle,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        cache,
    );
    if !secondary.is_empty() {
        p.draw_text_role(
            secondary,
            rf(tx, r.y + 34.0, tw, 17.0),
            TypeRole::Caption,
            t.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            cache,
        );
    }
}
