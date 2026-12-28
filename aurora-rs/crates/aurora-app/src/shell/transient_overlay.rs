//! On-demand Pure Native transient Direct2D overlay for OCR Snip, Eyedropper, GIF Region,
//! and Shift+Drag Snap Zones — reusing the shell's SINGLE shared [`GpuContext`] (zero duplicate
//! D3D11 device allocations and `0 MB` idle overhead when inactive).

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use anyhow::Result;
use aurora_core::{Color, PhysicalRect, SnipMode};
use aurora_render::{FontFamily, GlassPolicy, GpuContext, LayoutFrame, RectF, TextAlign};
use aurora_ui::{OverlayWindowConfig, OverlayZOrder, ShellOverlayWindow, WindowEvent};
use aurora_win32::{compute_snap_zones, sample_screen_pixel_hex, set_clipboard_text};
use crossbeam_channel::{unbounded, Receiver};

use crate::workers::BgCommand;

use super::event_loop::LoopContext;
use super::hook_handlers::SnapState;

type OverlayPaintSig = (
    Option<SnipMode>,
    String,
    bool,
    Option<usize>,
    PhysicalRect,
    String,
);

pub const TRANSIENT_OVERLAY_WIN_ID: usize = 999;

/// On-demand full-screen DirectComposition overlay sharing the host's single `GpuContext`.
pub struct TransientToolOverlay {
    pub win: ShellOverlayWindow,
    pub rx: Receiver<WindowEvent>,
    pub snip_drag_start: Option<(f32, f32)>,
    pub snip_drag_cur: (f32, f32),
    pub eyedropper_hex: String,
    revision: u64,
    needs_repaint: bool,
    last_paint_sig: Option<OverlayPaintSig>,
}

impl TransientToolOverlay {
    pub fn open(
        gpu: &GpuContext,
        glass_policy: &mut dyn GlassPolicy,
        bounds_px: PhysicalRect,
        dpi_scale: f32,
    ) -> Result<Self> {
        let (tx, rx) = unbounded::<WindowEvent>();
        let (a11y_tx, _a11y_rx) = unbounded();
        let cfg = OverlayWindowConfig {
            win_id: TRANSIENT_OVERLAY_WIN_ID,
            title: "Aurora Tool Overlay".into(),
            bounds_px,
            dpi_scale,
            z_order: OverlayZOrder::Topmost,
            attach_winrt_glass: false,
        };
        let win = ShellOverlayWindow::create(&cfg, gpu, glass_policy, tx, a11y_tx)?;
        Ok(Self {
            win,
            rx,
            snip_drag_start: None,
            snip_drag_cur: (
                bounds_px.width as f32 / (2.0 * dpi_scale.max(1.0)),
                bounds_px.height as f32 / (2.0 * dpi_scale.max(1.0)),
            ),
            eyedropper_hex: "#000000".into(),
            revision: 1,
            needs_repaint: true,
            last_paint_sig: None,
        })
    }

    pub fn mark_dirty(&mut self) {
        self.needs_repaint = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_if_dirty(
        &mut self,
        gpu: &mut GpuContext,
        glass_policy: &mut dyn GlassPolicy,
        snip_mode: Option<SnipMode>,
        snap_preset: &str,
        snap_active: bool,
        snap_hover: Option<usize>,
        work_area_px: PhysicalRect,
        accent_hex: &str,
    ) {
        let sig: OverlayPaintSig = (
            snip_mode,
            snap_preset.to_string(),
            snap_active,
            snap_hover,
            work_area_px,
            accent_hex.to_string(),
        );
        if !self.needs_repaint && self.last_paint_sig.as_ref() == Some(&sig) {
            return;
        }
        self.needs_repaint = false;
        self.last_paint_sig = Some(sig);
        self.revision = self.revision.wrapping_add(1).max(1);

        let scale = self.win.dpi_scale.max(1.0);
        let bounds = self.win.bounds_px;
        let drag_start = self.snip_drag_start;
        let drag_cur = self.snip_drag_cur;
        let eye_hex = self.eyedropper_hex.clone();
        let accent = Color::from_hex(accent_hex);
        let dark_card = Color::from_hex("#0C101A").with_alpha(0.92);
        let rev = self.revision;
        let preset_owned = snap_preset.to_string();

        self.win
            .set_click_through(snap_active && snip_mode.is_none());

        let _ = self.win.render_frame(gpu, glass_policy, rev, |p, w, h| {
            let vp = RectF::new(0.0, 0.0, w, h);
            let mut builder = LayoutFrame::builder(rev, rev, vp, scale);

            if snap_active {
                let zones = compute_snap_zones(work_area_px, &preset_owned, 10);
                for (idx, (label, z)) in zones.iter().enumerate() {
                    let zr = RectF::new(
                        (z.x - bounds.x) as f32 / scale,
                        (z.y - bounds.y) as f32 / scale,
                        z.width as f32 / scale,
                        z.height as f32 / scale,
                    )
                    .inset(6.0, 6.0);
                    let hov = snap_hover == Some(idx);
                    p.fill_rounded_rect(zr, 18.0, accent.with_alpha(if hov { 0.30 } else { 0.12 }));
                    p.stroke_rounded_rect(
                        zr,
                        18.0,
                        accent.with_alpha(if hov { 0.95 } else { 0.55 }),
                        if hov { 2.5 } else { 1.4 },
                        false,
                    );
                    p.draw_text(
                        label,
                        zr,
                        16.0,
                        700,
                        Color::WHITE.with_alpha(if hov { 0.96 } else { 0.72 }),
                        FontFamily::Ui,
                        TextAlign::Center,
                        true,
                        false,
                    );
                }
            } else if let Some(mode) = snip_mode {
                builder.push_opaque_shell(vp);
                let dim_alpha = if mode == SnipMode::Eyedropper {
                    0.08
                } else {
                    0.34
                };
                p.fill_rounded_rect(vp, 0.0, Color::BLACK.with_alpha(dim_alpha));
                let hint = match mode {
                    SnipMode::Ocr => "OCR Ekran Metni — Metin alanını sürükleyip seçin (ESC iptal)",
                    SnipMode::Eyedropper => {
                        "Renk Damlalığı — Kopyalamak için bir piksele tıklayın (ESC iptal)"
                    }
                    SnipMode::GifRegion => {
                        "GIF Kaydedici — Kaydedilecek bölgeyi sürükleyip seçin (ESC iptal)"
                    }
                };
                let pill = RectF::new((w - 500.0) * 0.5, 28.0, 500.0, 36.0);
                p.fill_rounded_rect(pill, 18.0, dark_card);
                p.stroke_rounded_rect(pill, 18.0, accent.with_alpha(0.75), 1.2, false);
                p.draw_text(
                    hint,
                    pill,
                    12.5,
                    600,
                    Color::WHITE,
                    FontFamily::Ui,
                    TextAlign::Center,
                    true,
                    false,
                );

                if mode == SnipMode::Eyedropper {
                    let (cx, cy) = drag_cur;
                    let badge = RectF::new(
                        (cx + 18.0).min(w - 150.0),
                        (cy + 18.0).min(h - 48.0),
                        132.0,
                        36.0,
                    );
                    p.fill_rounded_rect(badge, 10.0, dark_card);
                    p.stroke_rounded_rect(badge, 10.0, Color::WHITE.with_alpha(0.32), 1.3, false);
                    let sw = RectF::new(badge.x + 8.0, badge.y + 8.0, 20.0, 20.0);
                    p.fill_rounded_rect(sw, 6.0, Color::from_hex(&eye_hex));
                    p.stroke_rounded_rect(sw, 6.0, Color::WHITE.with_alpha(0.6), 1.0, false);
                    p.draw_text(
                        &eye_hex,
                        RectF::new(badge.x + 34.0, badge.y, badge.w - 38.0, badge.h),
                        13.0,
                        700,
                        Color::WHITE,
                        FontFamily::Mono,
                        TextAlign::Left,
                        true,
                        false,
                    );
                } else if let Some((sx, sy)) = drag_start {
                    let (cx, cy) = drag_cur;
                    let sel = RectF::new(
                        sx.min(cx),
                        sy.min(cy),
                        (cx - sx).abs().max(2.0),
                        (cy - sy).abs().max(2.0),
                    );
                    let border = if mode == SnipMode::GifRegion {
                        Color::from_hex("#FB7185")
                    } else {
                        accent
                    };
                    p.fill_rounded_rect(sel, 6.0, border.with_alpha(0.16));
                    p.stroke_rounded_rect(sel, 6.0, border, 2.0, false);
                }
            }
            builder.build()
        });
    }
}

/// Drives the on-demand OCR / Eyedropper / GIF / Snap overlay sharing the single `GpuContext`.
pub fn drive_transient_overlay(
    ctx: &mut LoopContext<'_>,
    overlay: &mut Option<TransientToolOverlay>,
    gif_stop_flag: &mut Option<Arc<AtomicBool>>,
    snap: &SnapState,
) {
    let want_open =
        ctx.state.shell.active_snip_mode.is_some() || ctx.state.shell.snap_overlay_active;
    if !want_open {
        *overlay = None;
        return;
    }

    if overlay.is_none() {
        let bounds = if ctx.state.shell.snap_overlay_active {
            snap.mon_bounds
        } else {
            ctx.monitors
                .first()
                .map(|m| m.descriptor.bounds)
                .unwrap_or(snap.mon_bounds)
        };
        let scale = if ctx.state.shell.snap_overlay_active {
            snap.mon_scale
        } else {
            ctx.monitors
                .first()
                .map(|m| m.descriptor.scale_factor() as f32)
                .unwrap_or(1.0)
        };
        *overlay = TransientToolOverlay::open(
            &ctx.surfaces.gpu,
            &mut ctx.surfaces.glass_policy,
            bounds,
            scale,
        )
        .ok();
    }

    let Some(ov) = overlay.as_mut() else {
        return;
    };

    while let Ok(ev) = ov.rx.try_recv() {
        match ev {
            WindowEvent::KeyDown { vk: 0x1B, .. } => {
                ctx.state.shell.active_snip_mode = None;
                ctx.state.shell.snap_overlay_active = false;
            }
            WindowEvent::MouseMove { x_dip, y_dip, .. } => {
                ov.snip_drag_cur = (x_dip, y_dip);
                if ctx.state.shell.active_snip_mode == Some(SnipMode::Eyedropper) {
                    let s = ov.win.dpi_scale.max(1.0);
                    let px = ov.win.bounds_px.x + (x_dip * s).round() as i32;
                    let py = ov.win.bounds_px.y + (y_dip * s).round() as i32;
                    ov.eyedropper_hex = sample_screen_pixel_hex(px, py).3;
                }
                ov.mark_dirty();
            }
            WindowEvent::LeftDown { x_dip, y_dip, .. } => {
                if ctx.state.shell.active_snip_mode == Some(SnipMode::Eyedropper) {
                    let _ = set_clipboard_text(&ov.eyedropper_hex);
                    ctx.state.shell.active_snip_mode = None;
                } else {
                    ov.snip_drag_start = Some((x_dip, y_dip));
                    ov.snip_drag_cur = (x_dip, y_dip);
                    ov.mark_dirty();
                }
            }
            WindowEvent::LeftUp { x_dip, y_dip, .. } => {
                if let (Some(mode), Some((sx, sy))) =
                    (ctx.state.shell.active_snip_mode, ov.snip_drag_start.take())
                {
                    let s = ov.win.dpi_scale.max(1.0);
                    let x0 = ov.win.bounds_px.x + (sx.min(x_dip) * s).round() as i32;
                    let y0 = ov.win.bounds_px.y + (sy.min(y_dip) * s).round() as i32;
                    let w = ((x_dip - sx).abs() * s).round() as i32;
                    let h = ((y_dip - sy).abs() * s).round() as i32;
                    if w >= 12 && h >= 12 {
                        let rect = PhysicalRect::new(x0, y0, w, h);
                        match mode {
                            SnipMode::Ocr => {
                                let _ = ctx.workers.bg_tx.try_send(BgCommand::RunOcr(rect));
                            }
                            SnipMode::GifRegion => {
                                let flag = Arc::new(AtomicBool::new(false));
                                *gif_stop_flag = Some(Arc::clone(&flag));
                                ctx.state.shell.gif_recording = true;
                                let _ = ctx.workers.bg_tx.try_send(BgCommand::StartGifRecord {
                                    rect,
                                    stop_flag: flag,
                                });
                            }
                            SnipMode::Eyedropper => {}
                        }
                    }
                    ctx.state.shell.active_snip_mode = None;
                }
            }
            _ => {}
        }
    }

    if ctx.state.shell.active_snip_mode.is_none() && !ctx.state.shell.snap_overlay_active {
        *overlay = None;
        return;
    }

    let accent_hex = ctx.surfaces.theme.accent_primary.to_hex_rgb();
    ov.paint_if_dirty(
        &mut ctx.surfaces.gpu,
        &mut ctx.surfaces.glass_policy,
        ctx.state.shell.active_snip_mode,
        ctx.state.shell.prefs.effective_snap_preset(),
        ctx.state.shell.snap_overlay_active,
        ctx.state.shell.snap_hover_idx,
        snap.work_area,
        &accent_hex,
    );
}
