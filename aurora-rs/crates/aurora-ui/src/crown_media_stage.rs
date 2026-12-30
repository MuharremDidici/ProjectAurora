//! Editorial Now Playing stage (`Vinyl` · `Halo` · `Horizon`) and refined slider chrome
//! for the expanded Dynamic Island `Canlı Sahne` tab.

use std::f32::consts::{PI, TAU};

use aurora_core::{Color, ColorMode};
use aurora_design::{
    pick_readable_ink_color, IconBakeContext, IconLook, InteractionState, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconAtlasKey, IconKind, LayoutNode,
    NodeId, Painter, RectF, TextAlign,
};

use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::snapshot::ShellViewModel;

/// Base [`NodeId`] for `Vinyl` · `Halo` · `Horizon` mode switcher pills (`5_105..=5_107`).
pub const NODE_CROWN_MEDIA_MODE_BASE: u64 = 5_105;
const MODE_LABELS: [&str; 3] = ["Vinyl", "Halo", "Horizon"];
const GROOVES: [f32; 6] = [26.3, 23.9, 21.5, 19.1, 16.7, 14.3];

#[inline]
fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}
#[inline]
fn pa(light: bool, l: f32, d: f32) -> f32 {
    if light {
        l
    } else {
        d
    }
}
#[inline]
fn hx(s: &str) -> Color {
    Color::from_hex(s)
}

struct Pen<'a, 'b>(&'a Painter<'b>);
impl Pen<'_, '_> {
    fn rr(&self, r: RectF, rad: f32, c: Color) {
        self.0.fill_rounded_rect(r, rad, c);
    }
    fn rim(&self, r: RectF, rad: f32, c: Color, w: f32) {
        self.0.stroke_rounded_rect(r, rad, c, w, false);
    }
    fn dot(&self, pt: (f32, f32), r: f32, c: Color) {
        self.0.fill_circle(pt.0, pt.1, r, c);
    }
    fn ring(&self, pt: (f32, f32), r: f32, c: Color, w: f32) {
        self.0.stroke_circle(pt.0, pt.1, r, c, w, false);
    }
    fn ln(&self, a: (f32, f32), b: (f32, f32), c: Color, w: f32) {
        self.0.draw_line(a.0, a.1, b.0, b.1, c, w, false);
    }
    fn glow(&self, pt: (f32, f32), rad: (f32, f32), c: Color) {
        self.0.fill_radial_glow(pt.0, pt.1, rad.0, rad.1, c);
    }
}

fn txt(ctx: &mut ControlCtx<'_, '_>, r: RectF, s: &str, role: TypeRole, c: Color, al: TextAlign) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter
        .draw_text_role(s, r, role, c, al, true, false, dpi, tc);
}

// LayoutNode construction helper carrying node identity, bounds, z-order, focus, and a11y metadata.
#[allow(clippy::too_many_arguments)]
fn push(
    ctx: &mut ControlCtx<'_, '_>,
    id: NodeId,
    bounds: RectF,
    z: i32,
    ord: Option<u32>,
    act: HitAction,
    a11y: A11yNode,
    tip: Option<&str>,
) {
    ctx.frame.push_node(LayoutNode {
        id,
        bounds,
        clip: ctx.clip,
        z_index: z,
        interactive: act != HitAction::None,
        focusable: act != HitAction::None,
        focus_order: ord,
        action: act,
        a11y,
        tooltip: tip.map(Into::into),
    });
}

/// Renders the editorial Now Playing stage preserving `5_101..=5_104` and exposing `5_105..=5_107`.
pub(crate) fn draw_media_stage(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    vm: &ShellViewModel,
    stage_mode: u8,
    mut media_atlas: Option<(&mut IconAtlas, u64)>,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let (cr, mode, pen) = (16.0_f32, stage_mode % 3, Pen(ctx.painter));
    if !t.is_high_contrast && light {
        pen.rr(
            rf(r.x, r.y + 1.5, r.w, r.h),
            cr,
            Color::rgba(15, 23, 42, 0.05),
        );
    }
    let bg = if t.is_high_contrast {
        t.surface1
    } else if light {
        Color::WHITE.with_alpha(0.84)
    } else {
        hx("#0A101E").with_alpha(0.74)
    };
    pen.rr(r, cr, bg);
    let clipped = pen.0.push_rounded_clip(r, cr);
    if !t.is_high_contrast {
        if mode == 2 {
            // Horizon: subtle dimmed real album cover backdrop veiled for crisp text legibility.
            let _ = draw_live_media_art(
                &pen,
                r,
                0.0,
                pa(light, 0.14, 0.22),
                vm,
                t,
                media_atlas.as_mut(),
            );
            pen.rr(
                r,
                0.0,
                if light {
                    Color::WHITE.with_alpha(0.68)
                } else {
                    hx("#0A101E").with_alpha(0.62)
                },
            );
        }
        let g1 = t.accent_primary.with_alpha(pa(light, 0.08, 0.18));
        let g2 = t.accent_secondary.with_alpha(pa(light, 0.06, 0.14));
        pen.glow((r.x + 56.0, r.y + 56.0), (96.0, 68.0), g1);
        pen.glow((r.right() - 48.0, r.y + 38.0), (84.0, 58.0), g2);
        if mode == 2 {
            draw_horizon_waves(&pen, r, vm, t, light);
        }
    }
    if clipped {
        pen.0.pop_rounded_clip();
    }
    let rim = if t.is_high_contrast {
        t.border_strong
    } else if light {
        Color::rgba(15, 23, 42, 0.07)
    } else {
        Color::WHITE.with_alpha(0.09)
    };
    pen.rim(r, cr, rim, 0.85);
    if !t.is_high_contrast {
        let hi = Color::WHITE.with_alpha(pa(light, 0.88, 0.16));
        pen.ln(
            (r.x + cr, r.y + 0.75),
            (r.right() - cr, r.y + 0.75),
            hi,
            0.8,
        );
    }

    let dc = if vm.media.is_playing {
        t.accent_primary
    } else {
        t.text_muted
    };
    let st_lbl = match (vm.media.has_session, vm.media.is_playing) {
        (false, _) => "HAZIR",
        (true, true) => "ÇALIYOR",
        (true, false) => "DURAKLATILDI",
    };
    pen.dot((r.x + 13.0, r.y + 14.5), 2.5, dc);
    let sec = t.text_secondary;
    let sr = rf(r.x + 20.0, r.y + 7.0, 96.0, 15.0);
    txt(ctx, sr, st_lbl, TypeRole::MicroBadge, sec, TextAlign::Left);
    draw_mode_switcher(ctx, rf(r.right() - 132.0, r.y + 6.0, 124.0, 19.0), mode);

    let (vy, vh, pen) = (r.y + 27.0, 66.0, Pen(ctx.painter));
    let mx = if mode == 0 {
        draw_vinyl(&pen, r.x + 12.0, vy + 3.0, vm, t, light, media_atlas);
        r.x + 118.0
    } else {
        draw_radial_art(
            &pen,
            (r.x + 52.0, vy + vh * 0.5),
            vm,
            t,
            light,
            mode == 2,
            media_atlas,
        );
        r.x + 104.0
    };
    let mw = (r.right() - 12.0 - mx).max(60.0);
    let title = if vm.media.title.is_empty() {
        "Aktif Medya Yok"
    } else {
        &vm.media.title
    };
    let artist = if vm.media.artist.is_empty() {
        "Çalma başlatıldığında görünür"
    } else {
        &vm.media.artist
    };
    let pri = t.text_primary;
    txt(
        ctx,
        rf(mx, vy + 6.0, mw, 19.0),
        title,
        TypeRole::RowTitle,
        pri,
        TextAlign::Left,
    );
    txt(
        ctx,
        rf(mx, vy + 25.0, mw, 15.0),
        artist,
        TypeRole::Caption,
        sec,
        TextAlign::Left,
    );
    draw_eq_strip(
        &Pen(ctx.painter),
        rf(mx, vy + 44.0, mw.min(136.0), 15.0),
        vm,
        t,
        light,
    );

    let ratio = if vm.media.duration_secs > 0 {
        (vm.media.position_secs as f32 / vm.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let sc = rf(r.x + 12.0, r.y + 96.0, r.w - 24.0, 14.0);
    let dis = !vm.media.can_seek;
    draw_refined_slider(
        ctx,
        sc,
        NodeId(5_104),
        "Medya Zaman Çizelgesi",
        ratio,
        true,
        dis,
        Some(13),
        HitAction::Slider(5_104),
    );

    let (ty, cy) = (r.bottom() - 26.0, r.bottom() - 18.0);
    let (ps, ds) = (
        format_mmss(vm.media.position_secs),
        format_mmss(vm.media.duration_secs),
    );
    txt(
        ctx,
        rf(r.x + 14.0, ty, 48.0, 16.0),
        &ps,
        TypeRole::ControlNumeric,
        sec,
        TextAlign::Left,
    );
    txt(
        ctx,
        rf(r.right() - 62.0, ty, 48.0, 16.0),
        &ds,
        TypeRole::ControlNumeric,
        sec,
        TextAlign::Right,
    );
    let (pi, pl) = if vm.media.is_playing {
        (IconKind::Pause, "Duraklat")
    } else {
        (IconKind::Play, "Oynat")
    };
    let cx = r.center_x();
    draw_transport(
        ctx,
        (cx - 35.0, cy),
        11.5,
        NodeId(5_101),
        IconKind::Prev,
        "Önceki",
        false,
        Some(10),
    );
    draw_transport(ctx, (cx, cy), 14.5, NodeId(5_102), pi, pl, true, Some(11));
    draw_transport(
        ctx,
        (cx + 35.0, cy),
        11.5,
        NodeId(5_103),
        IconKind::Next,
        "Sonraki",
        false,
        Some(12),
    );
}

fn draw_mode_switcher(ctx: &mut ControlCtx<'_, '_>, tr: RectF, active: u8) {
    let (t, light, pen) = (
        ctx.theme,
        ctx.theme.color_mode == ColorMode::Light,
        Pen(ctx.painter),
    );
    let bg = if t.is_high_contrast {
        t.surface_recessed
    } else if light {
        Color::rgba(15, 23, 42, 0.055)
    } else {
        Color::BLACK.with_alpha(0.34)
    };
    pen.rr(tr, tr.h * 0.5, bg);
    pen.rim(
        tr,
        tr.h * 0.5,
        if light {
            Color::rgba(15, 23, 42, 0.07)
        } else {
            Color::WHITE.with_alpha(0.08)
        },
        0.7,
    );
    let sw = (tr.w - 4.0) / 3.0;
    for (i, lbl) in MODE_LABELS.iter().enumerate() {
        let sr = rf(tr.x + 2.0 + i as f32 * sw, tr.y + 2.0, sw, tr.h - 4.0);
        let (nid, sel) = (
            NodeId(NODE_CROWN_MEDIA_MODE_BASE + i as u64),
            i as u8 == active,
        );
        let st = ctx.state_for(nid, sel, false, false);
        if sel {
            if t.is_high_contrast {
                ctx.painter
                    .fill_rounded_rect(sr, sr.h * 0.5, t.accent_primary);
            } else if light {
                ctx.painter.fill_rounded_rect(
                    rf(sr.x, sr.y + 0.8, sr.w, sr.h),
                    sr.h * 0.5,
                    Color::rgba(15, 23, 42, 0.10),
                );
                ctx.painter.fill_rounded_rect(sr, sr.h * 0.5, Color::WHITE);
                ctx.painter.stroke_rounded_rect(
                    sr,
                    sr.h * 0.5,
                    Color::rgba(15, 23, 42, 0.05),
                    0.6,
                    false,
                );
            } else {
                let cap = t.accent_primary.lerp(Color::WHITE, 0.16).with_alpha(0.30);
                ctx.painter.fill_rounded_rect(sr, sr.h * 0.5, cap);
                ctx.painter.draw_line(
                    sr.x + 5.0,
                    sr.y + 0.7,
                    sr.right() - 5.0,
                    sr.y + 0.7,
                    Color::WHITE.with_alpha(0.34),
                    0.75,
                    false,
                );
            }
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, sr.h * 0.5, t.control_hover);
        }
        let ink = if sel && t.is_high_contrast {
            pick_readable_ink_color(t.accent_primary)
        } else if sel {
            t.text_primary
        } else {
            t.text_secondary
        };
        txt(ctx, sr, lbl, TypeRole::MicroBadge, ink, TextAlign::Center);
        let a11y = A11yNode::new(A11yRole::TabItem, *lbl, 0).with_state(A11yState {
            selected: sel,
            ..Default::default()
        });
        push(
            ctx,
            nid,
            sr.outset(0.0, 5.0),
            ctx.z_index + 1,
            None,
            HitAction::Toggle(nid.0),
            a11y,
            Some(lbl),
        );
    }
}

fn draw_live_media_art(
    pen: &Pen<'_, '_>,
    r: RectF,
    radius: f32,
    opacity: f32,
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    media_atlas: Option<&mut (&mut IconAtlas, u64)>,
) -> bool {
    let (Some(key_str), Some(pair)) = (
        crate::crown_paint::resolve_media_artwork_key(vm),
        media_atlas,
    ) else {
        return false;
    };
    let (atlas, dev_gen) = &mut *pair;
    let neutral_ctx = crate::crown_paint::neutral_media_art_ctx();
    let primary_ctx = IconBakeContext::from_theme(t);
    let opposite_ctx = IconBakeContext {
        color_mode: match t.color_mode {
            ColorMode::Dark => ColorMode::Light,
            ColorMode::Light => ColorMode::Dark,
        },
        high_contrast: t.is_high_contrast,
        ..primary_ctx
    };
    let k_neutral = IconAtlasKey::new(key_str, IconLook::Original, &neutral_ctx);
    let k_primary = IconAtlasKey::new(key_str, IconLook::Original, &primary_ctx);
    let k_alt = IconAtlasKey::new(key_str, IconLook::Original, &opposite_ctx);
    let bmp = atlas
        .get_or_upload(pen.0.dc, *dev_gen, &k_neutral)
        .or_else(|| atlas.get_or_upload(pen.0.dc, *dev_gen, &k_primary))
        .or_else(|| atlas.get_or_upload(pen.0.dc, *dev_gen, &k_alt));
    let Some(bmp) = bmp else {
        return false;
    };
    pen.0.draw_bitmap(&bmp, r, radius, opacity);
    true
}

fn draw_artwork(
    pen: &Pen<'_, '_>,
    r: RectF,
    rad: f32,
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    round: bool,
    mut media_atlas: Option<(&mut IconAtlas, u64)>,
) {
    let cr = if round { r.w * 0.5 } else { rad };
    let light = t.color_mode == ColorMode::Light;
    pen.rr(
        rf(r.x, r.y + 2.0, r.w, r.h),
        cr,
        Color::rgba(15, 23, 42, pa(light, 0.20, 0.34)),
    );
    let drew_real = draw_live_media_art(pen, r, cr, 1.0, vm, t, media_atlas.as_mut());
    if drew_real {
        let cl = pen.0.push_rounded_clip(r, cr);
        // Subtle glossy sleeve catchlight without obscuring live album artwork
        pen.ln(
            (r.x - 4.0, r.y + r.h * 0.22),
            (r.x + r.w * 0.44, r.y - 4.0),
            Color::WHITE.with_alpha(0.14),
            5.0,
        );
        if !round && vm.media.is_playing {
            let pill = rf(r.x + 5.0, r.bottom() - 18.0, 16.5, 13.0);
            pen.rr(pill, 4.5, Color::rgba(15, 23, 42, 0.52));
            for (i, h) in [4.0f32, 8.0, 5.5].iter().enumerate() {
                pen.rr(
                    rf(
                        pill.x + 3.2 + i as f32 * 4.0,
                        pill.bottom() - 2.4 - h,
                        2.0,
                        *h,
                    ),
                    1.0,
                    Color::WHITE.with_alpha(0.95),
                );
            }
        }
        if cl {
            pen.0.pop_rounded_clip();
        }
        pen.rim(
            r,
            cr,
            if light {
                Color::rgba(15, 23, 42, 0.14)
            } else {
                Color::WHITE.with_alpha(0.26)
            },
            0.85,
        );
        return;
    }

    let cl = pen.0.push_rounded_clip(r, cr);
    pen.0
        .fill_linear_gradient_rounded(r, 0.0, hx("#141E3A"), hx("#4C2A69"), true);
    pen.glow(
        (r.x + r.w * 0.72, r.y + r.h * 0.55),
        (r.w * 0.44, r.h * 0.36),
        hx("#FF6B6B").with_alpha(0.70),
    );
    pen.dot(
        (r.x + r.w * 0.74, r.y + r.h * 0.57),
        r.w * 0.14,
        hx("#FDBA74").with_alpha(0.90),
    );
    pen.rr(
        rf(r.x, r.y + r.h * 0.62, r.w, r.h * 0.40),
        0.0,
        hx("#1E2952").with_alpha(0.84),
    );
    pen.rr(
        rf(r.x, r.y + r.h * 0.74, r.w, r.h * 0.28),
        0.0,
        hx("#0D152B").with_alpha(0.92),
    );
    pen.glow(
        (r.x + r.w * 0.66, r.y + r.h * 0.78),
        (r.w * 0.28, r.h * 0.10),
        t.accent_secondary.with_alpha(0.34),
    );
    // Stationary angled specular light reflections
    pen.ln(
        (r.x - 4.0, r.y + r.h * 0.24),
        (r.x + r.w * 0.48, r.y - 4.0),
        Color::WHITE.with_alpha(0.28),
        5.5,
    );
    pen.ln(
        (r.x + r.w * 0.12, r.y + r.h * 0.58),
        (r.x + r.w * 0.88, r.y - 4.0),
        Color::WHITE.with_alpha(0.11),
        9.0,
    );
    for (i, h) in [4.5f32, 9.0, 6.0].iter().enumerate() {
        pen.rr(
            rf(r.x + 7.0 + i as f32 * 4.0, r.bottom() - 7.5 - h, 2.2, *h),
            1.1,
            Color::WHITE.with_alpha(0.90),
        );
    }
    if cl {
        pen.0.pop_rounded_clip();
    }
    pen.rim(r, cr, Color::WHITE.with_alpha(0.24), 0.9);
}

fn draw_vinyl(
    pen: &Pen<'_, '_>,
    x: f32,
    y: f32,
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    light: bool,
    media_atlas: Option<(&mut IconAtlas, u64)>,
) {
    let art = rf(x, y, 59.0, 59.0);
    let (cx, cy, dr, ink) = (art.right() + 7.0, art.center_y(), 28.0, hx("#0D1017"));
    let spin = (vm.media.position_secs as f32 * 0.9) % TAU;
    pen.dot((cx + 1.0, cy + 2.0), dr, Color::BLACK.with_alpha(0.32));
    pen.dot((cx, cy), dr, ink);
    // Stationary diagonal glossy reflections (fixed while grooves spin)
    let sh = Color::WHITE.with_alpha(pa(light, 0.14, 0.11));
    pen.ln((cx - 20.0, cy - 11.7), (cx + 20.0, cy + 11.7), sh, 7.5);
    pen.ln(
        (cx - 11.7, cy + 20.0),
        (cx + 11.7, cy - 20.0),
        Color::WHITE.with_alpha(0.06),
        5.5,
    );
    for (idx, gr) in GROOVES.iter().enumerate() {
        pen.ring(
            (cx, cy),
            *gr,
            Color::WHITE.with_alpha(if idx % 2 == 0 { 0.14 } else { 0.06 }),
            0.7,
        );
    }
    pen.ring((cx, cy), dr, Color::WHITE.with_alpha(0.18), 0.85);
    pen.dot(
        (cx, cy),
        10.4,
        t.accent_primary.lerp(hx("#C4B5FD"), 0.58).with_alpha(0.95),
    );
    pen.ring((cx, cy), 10.4, Color::WHITE.with_alpha(0.28), 0.7);
    for k in 0..2 {
        let a = spin + k as f32 * PI;
        pen.dot(
            (cx + a.cos() * 6.3, cy + a.sin() * 6.3),
            1.0,
            ink.with_alpha(0.55),
        );
    }
    pen.dot((cx, cy), 3.2, ink);
    pen.ring((cx, cy), 3.6, Color::WHITE.with_alpha(0.75), 0.7);
    draw_artwork(pen, art, 9.0, vm, t, false, media_atlas);
}

fn draw_radial_art(
    pen: &Pen<'_, '_>,
    c: (f32, f32),
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    light: bool,
    dial: bool,
    media_atlas: Option<(&mut IconAtlas, u64)>,
) {
    let ratio = if vm.media.duration_secs > 0 {
        (vm.media.position_secs as f32 / vm.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ph = (vm.media.position_secs as f32 * 0.7).sin();
    let ring_r = 21.8_f32;
    let head_a = -PI * 0.5 + ratio * TAU;
    let (hx_p, hy_p) = (c.0 + head_a.cos() * ring_r, c.1 + head_a.sin() * ring_r);

    if dial {
        // Horizon: 48 calibrated radial instrument ticks + progress arc + glowing playhead dot
        pen.glow(
            c,
            (37.0, 37.0),
            t.accent_secondary.with_alpha(pa(light, 0.10, 0.20)),
        );
        for i in 0..48usize {
            let f = i as f32 / 48.0;
            let a = -PI * 0.5 + f * TAU;
            let major = i % 6 == 0;
            let mid = i % 3 == 0;
            let r0 = 24.4;
            let r1 = r0
                + if major {
                    5.4
                } else if mid {
                    3.6
                } else {
                    2.0
                };
            let tc = if f <= ratio {
                t.accent_primary
                    .lerp(t.accent_secondary, f)
                    .with_alpha(if major { 0.96 } else { 0.76 })
            } else if light {
                Color::rgba(15, 23, 42, if major { 0.26 } else { 0.14 })
            } else {
                Color::WHITE.with_alpha(if major { 0.34 } else { 0.16 })
            };
            pen.ln(
                (c.0 + a.cos() * r0, c.1 + a.sin() * r0),
                (c.0 + a.cos() * r1, c.1 + a.sin() * r1),
                tc,
                if major { 1.15 } else { 0.8 },
            );
        }
        let trk = if light {
            Color::rgba(15, 23, 42, 0.10)
        } else {
            Color::WHITE.with_alpha(0.14)
        };
        pen.0
            .draw_progress_ring(c.0, c.1, ring_r, 1.8, ratio, trk, t.accent_secondary);
        pen.glow(
            (hx_p, hy_p),
            (5.2, 5.2),
            t.accent_secondary.with_alpha(0.55),
        );
        pen.dot((hx_p, hy_p), 2.1, Color::WHITE);
        pen.ring((hx_p, hy_p), 2.1, t.accent_secondary.with_alpha(0.75), 0.75);
        return draw_artwork(
            pen,
            rf(c.0 - 18.2, c.1 - 18.2, 36.4, 36.4),
            18.2,
            vm,
            t,
            true,
            media_atlas,
        );
    }

    // Halo: 64-bar radial spectrum ring + ambient bloom + circular progress arc + glowing playhead dot
    pen.glow(
        c,
        (39.0, 39.0),
        t.accent_primary.with_alpha(pa(light, 0.12, 0.24)),
    );
    for i in 0..64usize {
        let f = i as f32 / 64.0;
        let a = -PI * 0.5 + f * TAU;
        let gain = if vm.media.is_playing { 1.0 } else { 0.50 };
        let wave = ((i as f32 * 0.72 + ph * 2.8).sin().abs() * 0.58
            + (i as f32 * 0.34 - ph * 1.4).cos().abs() * 0.42)
            * gain;
        let r1 = 25.0 + wave * 9.2;
        let col = if f <= ratio {
            t.accent_primary
                .lerp(t.accent_secondary, f)
                .with_alpha(0.92)
        } else if light {
            Color::rgba(15, 23, 42, 0.18)
        } else {
            t.text_secondary.with_alpha(0.22)
        };
        pen.ln(
            (c.0 + a.cos() * 23.8, c.1 + a.sin() * 23.8),
            (c.0 + a.cos() * r1, c.1 + a.sin() * r1),
            col,
            0.95,
        );
    }
    let trk = if light {
        Color::rgba(15, 23, 42, 0.10)
    } else {
        Color::WHITE.with_alpha(0.14)
    };
    pen.0
        .draw_progress_ring(c.0, c.1, ring_r, 1.8, ratio, trk, t.accent_primary);
    pen.glow((hx_p, hy_p), (5.2, 5.2), t.accent_primary.with_alpha(0.55));
    pen.dot((hx_p, hy_p), 2.1, Color::WHITE);
    pen.ring((hx_p, hy_p), 2.1, t.accent_primary.with_alpha(0.8), 0.75);
    draw_artwork(
        pen,
        rf(c.0 - 18.6, c.1 - 18.6, 37.2, 37.2),
        18.6,
        vm,
        t,
        true,
        media_atlas,
    );
}

fn draw_horizon_waves(
    pen: &Pen<'_, '_>,
    r: RectF,
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    light: bool,
) {
    // Mirrored twin waveform ribbons spanning left & right flanks behind the Horizon stage
    let (cy, ph) = (r.y + 60.0, vm.media.position_secs as f32 * 0.55);
    let ribbon_a = t.accent_primary.with_alpha(pa(light, 0.14, 0.16));
    let ribbon_b = t.accent_secondary.with_alpha(pa(light, 0.10, 0.12));
    for side in [-1.0f32, 1.0] {
        let mut prev_top: Option<(f32, f32)> = None;
        let mut prev_bot: Option<(f32, f32)> = None;
        for i in 0..16usize {
            let frac = i as f32 / 15.0;
            let env = (1.0 - frac * 0.65).max(0.25);
            let amp = (3.5 + (i as f32 * 0.74 + ph * side).sin().abs() * 14.0) * env;
            let amp2 = (2.5 + (i as f32 * 0.52 - ph).cos().abs() * 10.0) * env;
            let x = if side < 0.0 {
                r.x + 8.0 + i as f32 * 5.2
            } else {
                r.right() - 8.0 - i as f32 * 5.2
            };
            pen.ln((x, cy - amp), (x, cy + amp), ribbon_a, 1.15);
            let pt_top = (x, cy - amp2 - 3.0);
            let pt_bot = (x, cy + amp2 + 3.0);
            if let (Some(a), Some(b)) = (prev_top, prev_bot) {
                pen.ln(a, pt_top, ribbon_b, 0.85);
                pen.ln(b, pt_bot, ribbon_b, 0.85);
            }
            prev_top = Some(pt_top);
            prev_bot = Some(pt_bot);
        }
    }
}

fn draw_eq_strip(pen: &Pen<'_, '_>, r: RectF, vm: &ShellViewModel, t: &ThemeSnapshot, light: bool) {
    // Open, boxless slim vertical bars with gentle edge fade (zero cramped dot box).
    let count = 14usize;
    let bar_w = 2.0_f32;
    let usable_w = (r.w - bar_w).max(bar_w);
    let step = usable_w / (count.saturating_sub(1)) as f32;
    let ph = vm.media.position_secs as f32 * 0.85;
    let max_h = (r.h - 2.0).max(6.0);
    for i in 0..count {
        let f = i as f32 / (count - 1) as f32;
        let fade = (f * PI).sin().clamp(0.18, 1.0);
        let wave = ((i as f32 * 1.13 + ph).sin().abs() * 0.65 + 0.35)
            * if vm.media.is_playing { 1.0 } else { 0.36 };
        let bh = (wave * fade * max_h).clamp(2.5, max_h);
        let base_a = if vm.media.is_playing {
            pa(light, 0.84, 0.88)
        } else {
            pa(light, 0.30, 0.36)
        };
        let col = t
            .accent_primary
            .lerp(t.accent_secondary, f)
            .with_alpha(base_a * (0.45 + 0.55 * fade));
        pen.rr(
            rf(r.x + i as f32 * step, r.center_y() - bh * 0.5, bar_w, bh),
            bar_w * 0.5,
            col,
        );
    }
}

// Circular transport button helper encapsulating geometry, focus ring, icon, and hit node.
#[allow(clippy::too_many_arguments)]
fn draw_transport(
    ctx: &mut ControlCtx<'_, '_>,
    c: (f32, f32),
    rad: f32,
    id: NodeId,
    ico: IconKind,
    lbl: &str,
    focal: bool,
    ord: Option<u32>,
) {
    let (t, light, pen) = (
        ctx.theme,
        ctx.theme.color_mode == ColorMode::Light,
        Pen(ctx.painter),
    );
    let (st, vis) = (
        ctx.state_for(id, false, false, false),
        rf(c.0 - rad, c.1 - rad, rad * 2.0, rad * 2.0),
    );
    let hov = st == InteractionState::Hover;
    if focal {
        if !t.is_high_contrast {
            pen.dot(
                (c.0, c.1 + 1.5),
                rad + 0.4,
                Color::rgba(15, 23, 42, pa(light, 0.18, 0.30)),
            );
            pen.glow(
                (c.0, c.1 + 1.0),
                (rad + 8.0, rad + 7.0),
                t.accent_primary.with_alpha(if hov { 0.34 } else { 0.22 }),
            );
        }
        let top = t
            .accent_primary
            .lerp(Color::WHITE, if hov { 0.14 } else { 0.08 });
        let bot = t.accent_primary.lerp(t.accent_secondary, 0.22);
        pen.0.fill_linear_gradient_rounded(vis, rad, top, bot, true);
        pen.ring(c, rad, Color::WHITE.with_alpha(pa(light, 0.46, 0.32)), 0.85);
        pen.0.draw_icon(
            ico,
            c.0,
            c.1,
            13.5,
            pick_readable_ink_color(t.accent_primary),
        );
    } else {
        if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            pen.dot(c, rad, t.control_hover.with_alpha(0.85));
        }
        pen.0.draw_icon(
            ico,
            c.0,
            c.1,
            12.5,
            if hov {
                t.text_primary
            } else {
                t.text_secondary
            },
        );
    }
    if st.shows_focus_ring() {
        pen.0.draw_focus_ring(vis, rad, t);
    }
    let a11y = A11yNode::new(A11yRole::Button, lbl, 0).with_state(A11yState {
        focused: ctx.focus.focused() == Some(id),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    push(
        ctx,
        id,
        accessible_hit_rect(vis),
        ctx.z_index,
        ord,
        HitAction::Invoke(id.0),
        a11y,
        Some(lbl),
    );
}

/// Sleek `5.5 DIP` rounded pill slider with pure white borderless elevated circular thumb (`6.2 DIP`).
// Explicit rendering parameters avoid constructing an intermediate descriptor struct per frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_refined_slider(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    id: NodeId,
    label: &str,
    value_0_1: f32,
    use_accent: bool,
    disabled: bool,
    focus_order: Option<u32>,
    action: HitAction,
) {
    let (t, light, v, pen) = (
        ctx.theme,
        ctx.theme.color_mode == ColorMode::Light,
        value_0_1.clamp(0.0, 1.0),
        Pen(ctx.painter),
    );
    let (st, am) = (
        ctx.state_for(id, false, disabled, false),
        if disabled { 0.42 } else { 1.0 },
    );
    let tr = match st {
        InteractionState::Pressed => 7.0,
        InteractionState::Hover => 6.6,
        _ => 6.2,
    };
    let (cy, x0, usable, th) = (
        rect.center_y(),
        rect.x + 6.5,
        (rect.w - 13.0).max(2.0),
        5.5_f32,
    );
    let track_bg = if t.is_high_contrast {
        t.border_strong
    } else if light {
        Color::rgba(15, 23, 42, 0.12 * am)
    } else {
        Color::rgba(255, 255, 255, 0.15 * am)
    };
    pen.rr(rf(x0, cy - th * 0.5, usable, th), th * 0.5, track_bg);
    let fw = usable * v;
    if fw > 0.5 {
        let fr = rf(x0, cy - th * 0.5, fw, th);
        if use_accent || t.is_high_contrast {
            let c1 = t.accent_primary.with_alpha(am);
            let c2 = t
                .accent_primary
                .lerp(t.accent_secondary, 0.28)
                .with_alpha(am);
            pen.0
                .fill_linear_gradient_rounded(fr, th * 0.5, c1, c2, false);
        } else {
            let fill = if light {
                Color::rgba(51, 65, 85, 0.62 * am)
            } else {
                Color::rgba(248, 250, 252, 0.80 * am)
            };
            pen.rr(fr, th * 0.5, fill);
        }
    }
    let tx = x0 + fw;
    if !t.is_high_contrast {
        pen.dot((tx, cy + 1.1), tr + 1.2, Color::rgba(15, 23, 42, 0.14 * am));
        pen.dot((tx, cy + 0.5), tr + 0.4, Color::rgba(15, 23, 42, 0.12 * am));
    }
    pen.dot((tx, cy), tr, Color::WHITE.with_alpha(am));
    if st.shows_focus_ring() {
        pen.ring((tx, cy), tr + 3.0, t.focus_indicator, 1.8);
    }
    let a11y = A11yNode::new(A11yRole::Slider, label, 0)
        .with_value(format!("{}%", (v * 100.0).round() as u8))
        .with_state(A11yState {
            disabled,
            focused: ctx.focus.focused() == Some(id),
            pressed: st == InteractionState::Pressed,
            ..Default::default()
        });
    let act = if disabled { HitAction::None } else { action };
    push(
        ctx,
        id,
        accessible_hit_rect(rect),
        ctx.z_index,
        focus_order,
        act,
        a11y,
        None,
    );
}

fn format_mmss(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
