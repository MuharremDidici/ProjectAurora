//! Collapsed Dynamic Island silhouette rendering across all 8 canonical geometries
//! plus ambient media/weather/pulse, BT pop-in, privacy guard LED, and toast morph painters.

use aurora_core::{Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{
    IconBakeContext, IconLook, IslandSilhouetteShape, IslandStyleSpec, MaterialSpec, ThemeSnapshot,
    TypeRole,
};
use aurora_render::{
    IconAtlas, IconAtlasKey, IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign,
    TextLayoutCache,
};

use crate::crown::{IslandIdleMode, IslandViewMode};
use crate::snapshot::{BluetoothPopInView, IslandToastView, ShellViewModel};
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::rf;

const PILL_PAD_X: f32 = 14.0;
const CARD_CORNER_RADIUS_DIP: f32 = 20.0;

/// Computes the crisp outer corner radius for a collapsed Dynamic Island silhouette or alert card.
pub(crate) fn collapsed_shell_radius_with_prefs(
    r: RectF,
    spec: &IslandStyleSpec,
    mode: IslandViewMode,
    prefs: &ShellRuntimePreferences,
) -> f32 {
    if mode == IslandViewMode::ToastMorph {
        return crate::crown_toast_styles::NotificationToastStyle::from_pref(
            prefs.effective_notification_toast_style(),
        )
        .corner_radius(r);
    }
    if mode.is_alert() && mode != IslandViewMode::CompactAlert {
        return CARD_CORNER_RADIUS_DIP.min(r.h * 0.5).max(0.0);
    }
    let max_rad = (r.h * 0.5).min(r.w * 0.5).max(0.0);
    match spec.shape {
        IslandSilhouetteShape::Pill
        | IslandSilhouetteShape::OrbitalCapsule
        | IslandSilhouetteShape::SplitPills => max_rad,
        _ => spec.radii(false).outer.min(max_rad),
    }
}

/// Paints a top-bezel-flush `mac-notch` crystal surface anchored seamlessly into `y = 0`.
pub(crate) fn draw_top_notch_crystal_surface(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    t: &ThemeSnapshot,
    mat: &MaterialSpec,
) {
    let rad = radius.min(r.w * 0.5).min(r.h).max(0.0);
    if r.y <= 0.5 && rad > 0.5 {
        p.push_clip(rf(r.x - 24.0, r.y, r.w + 48.0, r.h + 32.0));
        p.draw_crystal_surface(rf(r.x, r.y - rad, r.w, r.h + rad), rad, t, mat, true);
        p.pop_clip();
    } else {
        p.draw_crystal_surface(r, rad, t, mat, true);
    }
}

pub(crate) fn draw_stealth_hairline(
    p: &Painter<'_>,
    r: RectF,
    hovered: bool,
    theme: &ThemeSnapshot,
) {
    let (ba, ga, ea, ca, sa) = if hovered {
        (0.42, 0.92, 0.48, 0.96, 0.44)
    } else {
        (0.28, 0.68, 0.22, 0.78, 0.24)
    };
    let (rad, acc, cw) = (
        (r.h * 0.5).max(1.5),
        theme.accent_primary,
        (r.w * 0.56).max(24.0),
    );
    p.fill_rounded_rect(r, rad, theme.surface1.with_alpha(ba));
    let (c0, c1) = (acc.with_alpha(ea), acc.with_alpha(ga));
    p.fill_linear_gradient_rounded(r, rad, c0, c1, false);
    let core = rf(
        r.center_x() - cw * 0.5,
        r.y + 0.75,
        cw,
        (r.h - 1.5).max(1.5),
    );
    p.fill_rounded_rect(core, core.h * 0.5, acc.with_alpha(ca));
    p.stroke_rounded_rect(r, rad, Color::WHITE.with_alpha(sa), 0.75, false);
}

/// Renders any of the 8 Dynamic Island silhouettes cleanly for both live shell & golden showcases.
pub fn draw_collapsed_silhouette(
    p: &Painter<'_>,
    r: RectF,
    spec: &IslandStyleSpec,
    t: &ThemeSnapshot,
    b: &mut LayoutFrameBuilder,
) {
    let pr = ShellRuntimePreferences::default();
    draw_collapsed_silhouette_with_mode(p, r, spec, IslandViewMode::IdleAmbient, &pr, t, b);
}

pub(crate) fn draw_collapsed_silhouette_with_mode(
    p: &Painter<'_>,
    r: RectF,
    spec: &IslandStyleSpec,
    mode: IslandViewMode,
    prefs: &ShellRuntimePreferences,
    t: &ThemeSnapshot,
    b: &mut LayoutFrameBuilder,
) {
    if mode == IslandViewMode::ToastMorph {
        crate::crown_toast_styles::draw_toast_shell_styled(p, r, spec, prefs, t, b);
        return;
    }
    let mat = resolve_surface_material(spec.default_material, t, prefs);
    let rad = collapsed_shell_radius_with_prefs(r, spec, mode, prefs);
    if mode.is_alert() && mode != IslandViewMode::CompactAlert {
        b.push_opaque_shell(r);
        if spec.shape == IslandSilhouetteShape::TopNotch {
            draw_top_notch_crystal_surface(p, r, rad, t, &mat);
        } else {
            p.draw_crystal_surface(r, rad, t, &mat, true);
        }
        if mode == IslandViewMode::DropAirDrop {
            let glow = t.accent_primary.with_alpha(0.22);
            p.fill_radial_glow(r.center_x(), r.center_y(), r.w * 0.48, r.h * 0.9, glow);
            let ir = r.inset(1.5, 1.5);
            p.stroke_rounded_rect(ir, (rad - 1.5).max(0.0), t.accent_primary, 1.5, true);
        }
        return;
    }
    match spec.shape {
        IslandSilhouetteShape::SplitPills => {
            let gap = spec.split_gap_dip.max(8.0);
            let lw = (r.w - gap) * 0.58;
            let (left, right) = (
                rf(r.x, r.y, lw, r.h),
                rf(r.x + lw + gap, r.y, (r.w - gap - lw).max(80.0), r.h),
            );
            b.push_opaque_shell(left).push_opaque_shell(right);
            p.draw_crystal_surface(left, rad, t, &mat, true);
            p.draw_crystal_surface(right, rad, t, &mat, true);
        }
        IslandSilhouetteShape::EdgeHairline => {
            use crate::crown as c;
            let hw = c::STEALTH_HAIRLINE_WIDTH_DIP.min(r.w);
            let hy = r.y + c::STEALTH_HAIRLINE_Y_DIP.min((r.h - 5.0).max(0.0));
            let hr = rf(
                r.center_x() - hw * 0.5,
                hy,
                hw,
                c::STEALTH_HAIRLINE_HEIGHT_DIP,
            );
            b.push_opaque_shell(rf(hr.x, hr.y, hr.w, c::STEALTH_HAIRLINE_SHELL_HEIGHT_DIP));
            draw_stealth_hairline(p, hr, false, t);
        }
        IslandSilhouetteShape::GlyphPod => {
            b.push_opaque_shell(r);
            p.draw_crystal_surface(r, rad, t, &mat, true);
            if spec.dot_matrix_overlay && p.push_rounded_clip(r, rad) {
                p.draw_dot_matrix(r, 6.0, t.text_secondary.with_alpha(0.16));
                p.pop_rounded_clip();
            }
        }
        IslandSilhouetteShape::OrbitalCapsule => {
            b.push_opaque_shell(r);
            p.draw_crystal_surface(r, rad, t, &mat, true);
            let rim = t.accent_primary.with_alpha(0.55);
            let ir = r.inset(1.0, 1.0);
            p.stroke_rounded_rect(ir, (rad - 1.0).max(0.0), rim, spec.rim_weight_dip, false);
        }
        IslandSilhouetteShape::TopNotch => {
            b.push_opaque_shell(r);
            draw_top_notch_crystal_surface(p, r, rad, t, &mat);
        }
        _ => {
            b.push_opaque_shell(r);
            p.draw_crystal_surface(r, rad, t, &mat, true);
        }
    }
}

struct PaintTxt<'p, 'dc, 'c, 't> {
    p: &'p Painter<'dc>,
    cache: &'c mut TextLayoutCache,
    theme: &'t ThemeSnapshot,
    dpi: f32,
}

impl PaintTxt<'_, '_, '_, '_> {
    fn primary(&mut self, text: &str, r: RectF, role: TypeRole) {
        self.aligned(text, r, role, self.theme.text_primary, TextAlign::Left);
    }

    fn secondary(&mut self, text: &str, r: RectF, role: TypeRole) {
        self.aligned(text, r, role, self.theme.text_secondary, TextAlign::Left);
    }

    fn aligned(&mut self, text: &str, r: RectF, role: TypeRole, color: Color, align: TextAlign) {
        self.p.draw_text_role(
            text, r, role, color, align, true, false, self.dpi, self.cache,
        );
    }

    #[allow(dead_code)]
    fn card_lines(&mut self, area: RectF, primary: &str, secondary: &str) {
        if secondary.is_empty() {
            self.primary(primary, area, TypeRole::RowTitle);
            return;
        }
        let y1 = area.y + ((area.h - 38.0) * 0.5).max(8.0);
        self.primary(primary, rf(area.x, y1, area.w, 19.0), TypeRole::RowTitle);
        self.secondary(
            secondary,
            rf(area.x, y1 + 21.0, area.w, 17.0),
            TypeRole::Caption,
        );
    }
}

fn draw_badge(p: &Painter<'_>, r: RectF, rad: f32, accent: Color, icon: IconKind, sz: f32) {
    p.fill_rounded_rect(r, rad, accent.with_alpha(0.18));
    p.stroke_rounded_rect(r, rad, accent.with_alpha(0.36), 1.0, false);
    p.draw_icon(icon, r.center_x(), r.center_y(), sz, accent);
}

fn draw_halo_dot(p: &Painter<'_>, cx: f32, cy: f32, halo_r: f32, core_r: f32, col: Color) {
    p.fill_circle(cx, cy, halo_r, col.with_alpha(0.22));
    p.fill_circle(cx, cy, core_r, col);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_collapsed_ambient_content(
    p: &Painter<'_>,
    r: RectF,
    spec: &IslandStyleSpec,
    mode: IslandViewMode,
    vm: &ShellViewModel,
    theme: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
    media_atlas: Option<(&mut IconAtlas, u64)>,
) {
    if spec.shape == IslandSilhouetteShape::EdgeHairline && !mode.is_alert() {
        return;
    }
    let idle = IslandIdleMode::from_pref(vm.preferences.effective_island_idle_mode());
    let priv_on =
        vm.preferences.island_privacy_guard && (vm.privacy.camera_active || vm.privacy.mic_active);
    let cr = if spec.shape == IslandSilhouetteShape::EdgeHairline {
        rf(r.x, r.y, r.w, r.h.min(28.0))
    } else {
        r
    };
    let mut txt = PaintTxt {
        p,
        cache,
        theme,
        dpi,
    };
    let (lx, clk_w) = (cr.x + PILL_PAD_X, 48.0);
    let clk_x = cr.right() - PILL_PAD_X - clk_w;
    let split = spec.shape == IslandSilhouetteShape::SplitPills;
    let div_x = clk_x - if priv_on { 22.0 } else { 10.0 };
    let lw = if split {
        ((cr.w - spec.split_gap_dip.max(8.0)) * 0.58 - PILL_PAD_X * 2.0).max(52.0)
    } else {
        (div_x - lx - 10.0).max(52.0)
    };
    let bsz = (cr.h - 12.0).clamp(18.0, 26.0);
    let br = rf(lx, cr.center_y() - bsz * 0.5, bsz, bsz);
    let (brad, tx, tw, acc) = (
        (bsz * 0.5).min(8.0),
        br.right() + 9.0,
        (lw - bsz - 9.0).max(36.0),
        theme.accent_primary,
    );

    if mode == IslandViewMode::CompactAlert && priv_on {
        let (col, ico, lbl) = if vm.privacy.camera_active {
            (theme.state_danger, IconKind::Camera, "Kamera Aktif")
        } else {
            (theme.state_warning, IconKind::Mic, "Mikrofon Aktif")
        };
        draw_badge(p, br, brad, col, ico, 12.0);
        txt.primary(lbl, rf(tx, cr.y, tw, cr.h), TypeRole::ChipPrimary);
    } else if vm.media.has_session && matches!(idle, IslandIdleMode::MediaAmbient) {
        let drew_art = draw_collapsed_media_art(p, br, brad, vm, theme, media_atlas);
        if !drew_art {
            draw_badge(p, br, brad, acc, IconKind::Headphones, 12.5);
        }
        let eq = if vm.media.is_playing && lw > 130.0 {
            28.0
        } else {
            0.0
        };
        let lbl = if vm.media.title.is_empty() {
            "Medya Çalıyor"
        } else {
            vm.media.title.as_str()
        };
        let (mw, art) = ((tw - eq).max(40.0), vm.media.artist.trim());
        if cr.h >= 36.0 && !art.is_empty() {
            txt.primary(lbl, rf(tx, cr.y + 4.0, mw, 16.0), TypeRole::ChipPrimary);
            txt.secondary(art, rf(tx, cr.y + 19.0, mw, 14.0), TypeRole::ChipSecondary);
        } else {
            txt.primary(lbl, rf(tx, cr.y, mw, cr.h), TypeRole::ChipPrimary);
        }
        if eq > 0.0 {
            for (i, bh) in [6.0_f32, 13.0, 9.0, 11.0].iter().enumerate() {
                let h = (*bh).min(cr.h - 12.0).max(4.0);
                let er = rf(
                    div_x - 32.0 + i as f32 * 5.0,
                    cr.center_y() - h * 0.5,
                    2.5,
                    h,
                );
                p.fill_rounded_rect(er, 1.25, acc);
            }
        }
    } else if idle == IslandIdleMode::GlanceWeather && vm.weather.valid {
        draw_badge(p, br, brad, acc, IconKind::Cloud, 12.5);
        let wl = format!("{} · {:.0}°C", vm.weather.city, vm.weather.temp_c);
        txt.primary(&wl, rf(tx, cr.y, tw, cr.h), TypeRole::ChipNumeric);
    } else if idle == IslandIdleMode::SystemPulse {
        draw_halo_dot(p, lx + 5.0, cr.center_y(), 6.5, 3.2, acc);
        let sl = format!(
            "CPU {:.0}% · RAM {:.0}%",
            vm.metrics.cpu_percent, vm.metrics.ram_percent
        );
        let sr = rf(lx + 16.0, cr.y, (lw - 16.0).max(40.0), cr.h);
        txt.primary(&sl, sr, TypeRole::ChipNumeric);
    } else {
        draw_halo_dot(p, lx + 5.5, cr.center_y(), 7.0, 3.3, acc);
        let sr = rf(lx + 17.0, cr.y, (lw - 17.0).max(40.0), cr.h);
        txt.primary(spec.display_name, sr, TypeRole::ChipPrimary);
    }

    if !split && cr.h >= 28.0 && div_x > lx + 56.0 {
        p.draw_hairline_divider(div_x, cr.y + 9.0, div_x, cr.bottom() - 9.0, theme, dpi);
    }
    if priv_on {
        let col = if vm.privacy.camera_active {
            theme.state_danger
        } else {
            theme.state_warning
        };
        draw_halo_dot(p, clk_x - 10.0, cr.center_y(), 6.5, 3.8, col);
    }
    let clk = if vm.clock_hhmm.is_empty() {
        "14:28"
    } else {
        vm.clock_hhmm.as_str()
    };
    let cr_clk = rf(clk_x, cr.y, clk_w, cr.h);
    txt.aligned(
        clk,
        cr_clk,
        TypeRole::ChipNumeric,
        theme.text_primary,
        TextAlign::Right,
    );
}

pub(crate) const FALLBACK_MEDIA_ARTWORK_KEY: &str = "__media_art__";

/// Theme-independent bake context matching `ShellSurfaces::insert_media_artwork_bgra` so live
/// `IconLook::Original` album art stays cached across theme polarity and accent switches.
pub(crate) fn neutral_media_art_ctx() -> IconBakeContext {
    IconBakeContext {
        color_mode: ColorMode::Dark,
        foreground_ink: Color::WHITE,
        surface_tint: Color::BLACK,
        accent_color: Color::WHITE,
        high_contrast: false,
    }
}

/// Resolves the live GSMTC artwork atlas key, falling back to `"__media_art__"` when a track
/// title is active even if `media_artwork_key` was momentarily cleared across updates.
pub(crate) fn resolve_media_artwork_key(vm: &ShellViewModel) -> Option<&str> {
    if let Some(raw) = vm.media_artwork_key.as_deref() {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    (!vm.media.title.trim().is_empty()).then_some(FALLBACK_MEDIA_ARTWORK_KEY)
}

fn draw_collapsed_media_art(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    vm: &ShellViewModel,
    theme: &ThemeSnapshot,
    media_atlas: Option<(&mut IconAtlas, u64)>,
) -> bool {
    let (Some(key_str), Some((atlas, dev_gen))) = (resolve_media_artwork_key(vm), media_atlas)
    else {
        return false;
    };
    let neutral_ctx = neutral_media_art_ctx();
    let primary_ctx = IconBakeContext::from_theme(theme);
    let opposite_ctx = IconBakeContext {
        color_mode: match theme.color_mode {
            ColorMode::Dark => ColorMode::Light,
            ColorMode::Light => ColorMode::Dark,
        },
        high_contrast: theme.is_high_contrast,
        ..primary_ctx
    };
    let k_neutral = IconAtlasKey::new(key_str, IconLook::Original, &neutral_ctx);
    let k_primary = IconAtlasKey::new(key_str, IconLook::Original, &primary_ctx);
    let k_alt = IconAtlasKey::new(key_str, IconLook::Original, &opposite_ctx);
    let drawn = p.draw_atlas_icon(atlas, dev_gen, &k_neutral, r, radius)
        || p.draw_atlas_icon(atlas, dev_gen, &k_primary, r, radius)
        || p.draw_atlas_icon(atlas, dev_gen, &k_alt, r, radius);
    if drawn {
        let rim = if theme.color_mode == ColorMode::Light {
            Color::rgba(15, 23, 42, 0.14)
        } else {
            Color::WHITE.with_alpha(0.24)
        };
        p.stroke_rounded_rect(r, radius, rim, 0.75, false);
    }
    drawn
}

pub(crate) fn draw_bt_popin_content(
    p: &Painter<'_>,
    r: RectF,
    bt: &BluetoothPopInView,
    theme: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let ico = match bt.category.as_str() {
        "headset" => IconKind::Headphones,
        "mouse" => IconKind::Mouse,
        "keyboard" => IconKind::Keyboard,
        _ => IconKind::Bluetooth,
    };
    let bsz = (r.h - 22.0).clamp(24.0, 34.0);
    let badge_r = rf(r.x + PILL_PAD_X, r.center_y() - bsz * 0.5, bsz, bsz);
    draw_badge(p, badge_r, 11.0, theme.accent_primary, ico, 16.0);
    let mut txt = PaintTxt {
        p,
        cache,
        theme,
        dpi,
    };
    let sub = if bt.connected {
        "Bluetooth Bağlandı"
    } else {
        "Bluetooth Bağlantısı Kesildi"
    };
    let (tx, rpad) = (
        badge_r.right() + 12.0,
        if bt.battery_percent.is_some() {
            56.0
        } else {
            PILL_PAD_X
        },
    );
    txt.card_lines(
        rf(tx, r.y, (r.right() - rpad - tx).max(48.0), r.h),
        bt.device_name.trim(),
        sub,
    );
    if let Some(pct) = bt.battery_percent {
        let col = if bt.is_low_battery || pct <= 20 {
            theme.state_danger
        } else {
            theme.state_success
        };
        let cx = r.right() - PILL_PAD_X - 15.0;
        p.draw_progress_ring(
            cx,
            r.center_y(),
            14.0,
            2.8,
            f32::from(pct) / 100.0,
            theme.surface3,
            col,
        );
        let br = rf(cx - 14.0, r.center_y() - 7.0, 28.0, 14.0);
        txt.aligned(
            &format!("{pct}"),
            br,
            TypeRole::MicroBadge,
            theme.text_primary,
            TextAlign::Center,
        );
    }
}

#[allow(dead_code)]
pub(crate) fn draw_toast_morph_content(
    p: &Painter<'_>,
    r: RectF,
    toast: &IslandToastView,
    theme: &ThemeSnapshot,
    dpi: f32,
    cache: &mut TextLayoutCache,
) {
    let bsz = (r.h - 26.0).clamp(26.0, 36.0);
    let badge_r = rf(r.x + PILL_PAD_X, r.center_y() - bsz * 0.5, bsz, bsz);
    draw_badge(p, badge_r, 12.0, theme.accent_primary, IconKind::Bell, 16.0);
    let (app, title, body) = (toast.app_name.trim(), toast.title.trim(), toast.body.trim());
    let (primary, secondary): (String, &str) = if title.is_empty() {
        (if app.is_empty() { "Bildirim" } else { app }.into(), body)
    } else if app.is_empty() || title.eq_ignore_ascii_case(app) {
        (title.into(), body)
    } else if body.is_empty() {
        (title.into(), app)
    } else {
        (format!("{app} · {title}"), body)
    };
    let mut txt = PaintTxt {
        p,
        cache,
        theme,
        dpi,
    };
    let tx = badge_r.right() + 12.0;
    txt.card_lines(
        rf(tx, r.y, (r.right() - PILL_PAD_X - tx).max(60.0), r.h),
        &primary,
        secondary,
    );
}
