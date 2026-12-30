use aurora_core::Color;
use aurora_design::{
    crisp_hairline_dip, InteractionState, InteractionStyle, MaterialKind, MaterialSpec,
    ThemeSnapshot, TypeRole,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ROUNDED_RECT,
};

use crate::{IconAtlas, IconAtlasKey, Painter, RectF, TextAlign, TextLayoutCache};

impl Painter<'_> {
    /// Renders semantic typography using `TextLayoutCache` (automatic OpenType `tnum` on numeric
    /// roles, dynamic system locale, color emoji, zero per-frame layout shaping).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_role(
        &self,
        text: &str,
        r: RectF,
        role: TypeRole,
        color: Color,
        align: TextAlign,
        v_center: bool,
        wrap: bool,
        dpi_scale: f32,
        cache: &mut TextLayoutCache,
    ) {
        if text.is_empty() || color.a <= 0.001 || r.w <= 1.0 || r.h <= 1.0 {
            return;
        }
        let Ok(shaped) = cache.get_or_shape(
            &self.gpu.dwrite_factory,
            text,
            role,
            r.w,
            r.h,
            dpi_scale,
            align,
            v_center,
            wrap,
        ) else {
            return;
        };
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        let origin = D2D_POINT_2F { x: r.x, y: r.y };
        // SAFETY: `dc`, `shaped.layout`, and `brush` are valid Direct2D / DirectWrite COM objects.
        unsafe {
            self.dc.DrawTextLayout(
                origin,
                &shaped.layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
    }

    /// Draws an icon resident in the bounded GPU `IconAtlas` (uploads lazily once per device gen).
    pub fn draw_atlas_icon(
        &self,
        atlas: &mut IconAtlas,
        device_generation: u64,
        key: &IconAtlasKey,
        r: RectF,
        radius: f32,
    ) -> bool {
        let Some(bmp) = atlas.get_or_upload(self.dc, device_generation, key) else {
            return false;
        };
        self.draw_bitmap(&bmp, r, radius, 1.0);
        true
    }

    /// Renders an **Aurora Crystal v9** surface obeying all 5 Zero-Clutter Laws (`DESIGN_SYSTEM.md`):
    /// - **Law 1 (Zero Glass-on-Glass):** When `is_outer_shell == false`, renders calm tonal elevation
    ///   plus a crisp `1 DIP` hairline — never nested glass blur or redundant drop shadows.
    /// - **Outer Shell:** Dual physically grounded shadows (lift + contact), material scrim,
    ///   optional `<= 10%` top optical sheen (Law 3), and **Snell (`n = 1.5`) directional optical
    ///   prism rim** (bright top-left specular catchlight -> subtle bottom-right exit reflection).
    pub fn draw_crystal_surface(
        &self,
        r: RectF,
        radius: f32,
        theme: &ThemeSnapshot,
        material: &MaterialSpec,
        is_outer_shell: bool,
    ) {
        if r.is_empty() {
            return;
        }
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);

        if !is_outer_shell {
            let fill = if theme.is_high_contrast {
                theme.surface2
            } else {
                theme.surface_elevated.with_alpha(
                    if theme.color_mode == aurora_core::ColorMode::Light {
                        0.72
                    } else {
                        0.48
                    },
                )
            };
            self.fill_rounded_rect(r, rad, fill);
            self.stroke_rounded_rect(
                r,
                rad,
                theme.border_subtle,
                material.border_width_dip,
                false,
            );
            return;
        }

        if !theme.is_high_contrast && theme.shadow_intensity > 0.01 {
            self.draw_shadow_layer(r, rad, &material.lift_shadow, theme.shadow_intensity);
            self.draw_shadow_layer(r, rad, &material.contact_shadow, theme.shadow_intensity);
        }

        self.fill_rounded_rect(r, rad, material.tint_color);

        let is_light = theme.color_mode == aurora_core::ColorMode::Light;
        match material.kind {
            MaterialKind::LiquidGlass => {
                let clipped = self.push_rounded_clip(r, rad);
                let hue_alpha = material.atmospheric_hue_alpha.clamp(0.0, 0.12);
                if hue_alpha > 0.001 {
                    self.fill_rounded_rect(
                        r,
                        rad,
                        theme.accent_primary.with_alpha(hue_alpha * 0.72),
                    );
                    self.fill_radial_glow(
                        r.center_x(),
                        r.bottom(),
                        (r.w * 0.58).max(24.0),
                        (r.h * 0.75).max(16.0),
                        theme
                            .accent_primary
                            .with_alpha((hue_alpha * 1.25).min(0.14)),
                    );
                }
                if !theme.is_high_contrast {
                    let sheen_h = material.sheen.height_dip.max(18.0).min(r.h * 0.48);
                    let sheen_rect = RectF::new(r.x, r.y, r.w, sheen_h);
                    let sheen_a = if is_light { 0.20 } else { 0.16 };
                    let top_col = Color::WHITE.with_alpha(sheen_a);
                    self.fill_linear_gradient_rounded(
                        sheen_rect,
                        0.0,
                        top_col,
                        top_col.with_alpha(0.0),
                        true,
                    );
                }
                if clipped {
                    self.pop_rounded_clip();
                }
            }
            MaterialKind::FrostedMica => {
                if !theme.is_high_contrast {
                    let clipped = self.push_rounded_clip(r, rad);
                    let veil_top = if is_light {
                        Color::rgba(255, 255, 255, 0.12)
                    } else {
                        Color::rgba(255, 255, 255, 0.07)
                    };
                    let veil_bot = if is_light {
                        Color::rgba(15, 23, 42, 0.03)
                    } else {
                        Color::rgba(0, 0, 0, 0.08)
                    };
                    self.fill_linear_gradient_rounded(r, 0.0, veil_top, veil_bot, true);
                    let grain = if is_light {
                        Color::rgba(15, 23, 42, 0.045)
                    } else {
                        Color::rgba(255, 255, 255, 0.042)
                    };
                    let spacing = ((r.w * r.h) / 420.0).sqrt().clamp(7.0, 14.0);
                    self.draw_dot_matrix(r, spacing, grain);
                    if clipped {
                        self.pop_rounded_clip();
                    }
                }
            }
            _ => {
                if material.sheen.enabled && !theme.is_high_contrast {
                    let clipped = self.push_rounded_clip(r, rad);
                    let sheen_h = material.sheen.height_dip.min(r.h * 0.45);
                    let sheen_rect = RectF::new(r.x, r.y, r.w, sheen_h);
                    let top_col = material.sheen.top_color.with_alpha(
                        material
                            .sheen
                            .top_color
                            .a
                            .min(aurora_design::MAX_SHEEN_ALPHA),
                    );
                    self.fill_linear_gradient_rounded(
                        sheen_rect,
                        0.0,
                        top_col,
                        top_col.with_alpha(0.0),
                        true,
                    );
                    if clipped {
                        self.pop_rounded_clip();
                    }
                }
            }
        }

        if theme.is_high_contrast || material.kind == MaterialKind::ForcedHighContrast {
            self.stroke_rounded_rect(r, rad, theme.border_strong, 2.0, false);
        } else if material.kind == MaterialKind::OledInk {
            let sw = material
                .rim
                .stroke_dip
                .max(material.border_width_dip)
                .max(1.0);
            self.stroke_rounded_rect(r, rad, material.rim.key_light_color, sw, false);
        } else {
            self.draw_snell_prism_rim(r, rad, theme, material);
        }
    }

    fn draw_shadow_layer(
        &self,
        r: RectF,
        radius: f32,
        layer: &aurora_design::ShadowLayerSpec,
        intensity: f32,
    ) {
        if layer.color.a <= 0.002 || layer.blur_dip <= 0.5 {
            return;
        }
        let rings = 6;
        let spread = layer.blur_dip * 0.42;
        for i in (1..=rings).rev() {
            let frac = i as f32 / rings as f32;
            let expand = spread * frac;
            let sr = RectF::new(
                r.x - expand,
                r.y + layer.offset_y_dip * frac - expand * 0.30,
                r.w + expand * 2.0,
                r.h + expand * 2.0,
            );
            let falloff = (1.0 - frac).powf(1.4) * 0.42 + 0.05;
            let alpha =
                (layer.color.a * intensity * falloff / (rings as f32 * 0.35)).clamp(0.0, 0.40);
            self.fill_rounded_rect(sr, radius + expand * 0.5, layer.color.with_alpha(alpha));
        }
    }

    /// Strokes a directional Snell (`n = 1.5`) optical prism rim around `(r, radius)`:
    /// bright top-left key specular catchlight smoothly transitioning to subtle bottom-right
    /// exit reflection, with an optional ultra-subtle inner refraction line on `LiquidGlass`.
    pub fn draw_snell_prism_rim(
        &self,
        r: RectF,
        radius: f32,
        theme: &ThemeSnapshot,
        material: &MaterialSpec,
    ) {
        let sw = material
            .rim
            .stroke_dip
            .max(material.border_width_dip)
            .max(0.75);
        let half = sw * 0.5;
        let inset = r.inset(half, half);
        let rad = (radius - half)
            .min(inset.w * 0.5)
            .min(inset.h * 0.5)
            .max(0.0);

        let key = material.rim.key_light_color;
        let exit = material.rim.exit_light_color;
        let mid = theme
            .border_subtle
            .with_alpha((key.a.min(exit.a) * 0.65).clamp(0.10, 0.45));

        let (dir_x, dir_y) = if (material.rim.key_angle_deg - 270.0).abs() < 1.0 {
            (0.0_f32, -1.0_f32)
        } else if (material.rim.key_angle_deg - 315.0).abs() < 1.0 {
            (
                -std::f32::consts::FRAC_1_SQRT_2,
                -std::f32::consts::FRAC_1_SQRT_2,
            )
        } else {
            let angle_rad = material.rim.key_angle_deg.to_radians();
            (angle_rad.cos(), angle_rad.sin())
        };
        let cx = inset.center_x();
        let cy = inset.center_y();
        let span_x = inset.w * 0.52;
        let span_y = inset.h * 0.52;
        let start = (cx + dir_x * span_x, cy + dir_y * span_y);
        let end = (cx - dir_x * span_x, cy - dir_y * span_y);

        if let Some(brush) =
            self.linear_gradient(start, end, &[(0.0, key), (0.48, mid), (1.0, exit)])
        {
            let rr = D2D1_ROUNDED_RECT {
                rect: inset.to_d2d(),
                radiusX: rad,
                radiusY: rad,
            };
            // SAFETY: `dc` and cached `brush` are valid Direct2D COM interfaces.
            unsafe {
                self.dc.DrawRoundedRectangle(&rr, &brush, sw, None);
            }
        }

        if material.kind == MaterialKind::LiquidGlass && material.rim.bezel_dip >= 8.0 {
            let inner = r.inset(sw + 0.65, sw + 0.65);
            let inner_rad = (radius - sw - 0.65)
                .min(inner.w * 0.5)
                .min(inner.h * 0.5)
                .max(0.0);
            let graze = material.rim.fresnel_reflectance(0.25);
            let inner_key = key.with_alpha((key.a * graze * 0.68).clamp(0.0, 0.36));
            let inner_exit = theme
                .accent_primary
                .with_alpha((material.atmospheric_hue_alpha * 1.5).clamp(0.0, 0.16));
            if let Some(brush) = self.linear_gradient(
                (inner.x, inner.y),
                (inner.right(), inner.bottom()),
                &[
                    (0.0, inner_key),
                    (0.42, inner_key.with_alpha(0.0)),
                    (1.0, inner_exit),
                ],
            ) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: inner.to_d2d(),
                    radiusX: inner_rad,
                    radiusY: inner_rad,
                };
                // SAFETY: `dc` and cached `brush` are valid Direct2D COM interfaces.
                unsafe {
                    self.dc.DrawRoundedRectangle(&rr, &brush, 1.15, None);
                }
            }
        }
    }

    /// Draws a crisp physical-pixel-snapped structural hairline divider (`DESIGN_SYSTEM.md` Law 2).
    pub fn draw_hairline_divider(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        theme: &ThemeSnapshot,
        dpi_scale: f32,
    ) {
        let w = crisp_hairline_dip(dpi_scale);
        self.draw_line(x1, y1, x2, y2, theme.hairline_divider, w, false);
    }

    /// Draws the `2.0 DIP` concentric keyboard focus ring (`>= 3.0:1` contrast, `DESIGN_SYSTEM.md` §9.1)
    /// with a clean `2.0 DIP` breathing gap outside the control edge.
    pub fn draw_focus_ring(&self, r: RectF, radius: f32, theme: &ThemeSnapshot) {
        let total_outset = 4.0;
        let outset = r.outset(total_outset, total_outset);
        self.stroke_rounded_rect(
            outset,
            radius + total_outset,
            theme.focus_indicator,
            2.0,
            false,
        );
    }

    /// Renders an interactive control frame across all 7 explicit `InteractionState`s
    /// (zero decorative multi-stop gradients; single solid semantic token fill per Law 3).
    pub fn draw_interaction_frame(
        &self,
        r: RectF,
        radius: f32,
        state: InteractionState,
        is_primary_accent: bool,
        theme: &ThemeSnapshot,
    ) -> InteractionStyle {
        let style = InteractionStyle::resolve(state, is_primary_accent, theme);
        let draw_r = if (style.scale - 1.0).abs() > 0.001 {
            let dx = r.w * (1.0 - style.scale) * 0.5;
            let dy = r.h * (1.0 - style.scale) * 0.5;
            r.inset(dx, dy)
        } else {
            r
        };
        let fill = style.fill.with_alpha(style.fill.a * style.opacity);
        let border = style.border.with_alpha(style.border.a * style.opacity);
        self.fill_rounded_rect(draw_r, radius, fill);
        if is_primary_accent
            && !theme.is_high_contrast
            && matches!(state, InteractionState::Default | InteractionState::Hover)
            && draw_r.w > 4.0
            && draw_r.h > 4.0
        {
            let clipped = self.push_rounded_clip(draw_r, radius);
            let spec_a = if theme.color_mode == aurora_core::ColorMode::Light {
                0.32
            } else {
                0.18
            };
            let hi = Color::WHITE.with_alpha(spec_a);
            let edge = Color::WHITE.with_alpha(spec_a * 0.25);
            if let Some(brush) = self.linear_gradient(
                (draw_r.x, draw_r.y + 0.5),
                (draw_r.right(), draw_r.y + 0.5),
                &[(0.0, edge), (0.20, hi), (0.80, hi), (1.0, edge)],
            ) {
                let line_r = RectF::new(draw_r.x, draw_r.y + 0.5, draw_r.w, 1.0);
                // SAFETY: `dc` and cached linear gradient `brush` are valid Direct2D COM objects.
                unsafe {
                    self.dc.FillRectangle(&line_r.to_d2d(), &brush);
                }
            }
            if clipped {
                self.pop_rounded_clip();
            }
        }
        if border.a > 0.002 && style.border_width_dip > 0.0 {
            self.stroke_rounded_rect(draw_r, radius, border, style.border_width_dip, false);
        }
        if let Some(focus_col) = style.focus_ring_color {
            let total_outset = style.focus_ring_offset_dip + style.focus_ring_width_dip;
            let outset = draw_r.outset(total_outset, total_outset);
            self.stroke_rounded_rect(
                outset,
                radius + total_outset,
                focus_col,
                style.focus_ring_width_dip,
                false,
            );
        }
        if style.show_loading_hairline {
            let bar = RectF::new(
                draw_r.x + 6.0,
                draw_r.bottom() - 2.0,
                (draw_r.w - 12.0) * 0.45,
                2.0,
            );
            self.fill_rounded_rect(bar, 1.0, theme.accent_primary);
        }
        style
    }
}
