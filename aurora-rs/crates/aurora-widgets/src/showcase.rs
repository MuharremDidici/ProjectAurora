//! Headless high-DPI GPU golden PNG showcases for `aurora-widgets`:
//! 1. `widgets-65-catalog-150dpi.png`: All 66 native Dock/Island widgets rendered
//!    simultaneously on Tahoe Liquid Glass in 2-line tabular chips.
//! 2. `desktop-widgets-atelier-150dpi.png` (via `showcase_atelier`): Full `atelier-showcase`
//!    Desktop Widget Canvas side-by-side in Dark and Porcelain Light.

use std::path::{Path, PathBuf};

use anyhow::Result;
use aurora_core::ColorMode;
use aurora_design::{
    resolve_theme_by_id, InteractionState, MaterialKind, MaterialSpec, RadiusProfile, SurfaceRadii,
    ThemeSnapshot, TypeRole, WindowsSystemPalette,
};
use aurora_render::{
    render_offscreen_to_png, GpuContext, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::data::WidgetDataSnapshot;
use crate::registry::WidgetRegistry;
use crate::showcase_atelier::draw_studio_wallpaper;
pub use crate::showcase_atelier::render_desktop_widgets_atelier_showcase;
pub use crate::showcase_clocks::render_desktop_clocks_horology_showcase;
pub use crate::showcase_desktop_styles::render_desktop_styles_gallery_showcase;
pub use crate::showcase_dock_media::render_dock_media_styles_showcase;
pub use crate::showcase_media::render_media_styles_and_flagship_showcase;
use crate::traits::{ChipRenderContext, WidgetCategory};

/// Generates all 6 high-DPI native widget golden PNG showcases into `out_dir`.
pub fn generate_widget_golden_showcases(out_dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out_dir)?;
    let gpu = GpuContext::new()?;
    let registry = WidgetRegistry::new();
    let data = WidgetDataSnapshot::sample_showcase();

    let catalog_path = out_dir.join("widgets-65-catalog-150dpi.png");
    render_widgets_65_catalog_showcase(&gpu, &registry, &data, &catalog_path, 144.0)?;

    let atelier_path = out_dir.join("desktop-widgets-atelier-150dpi.png");
    render_desktop_widgets_atelier_showcase(&gpu, &registry, &data, &atelier_path, 144.0)?;

    let media_path = out_dir.join("media-styles-showcase-150dpi.png");
    render_media_styles_and_flagship_showcase(&gpu, &registry, &data, &media_path, 144.0)?;

    let dock_media_path = out_dir.join("dock-media-styles-150dpi.png");
    render_dock_media_styles_showcase(&gpu, &data, &dock_media_path, 144.0)?;

    let styles_gallery_path = out_dir.join("desktop-styles-gallery-150dpi.png");
    render_desktop_styles_gallery_showcase(&gpu, &registry, &data, &styles_gallery_path, 144.0)?;

    let clocks_horology_path = out_dir.join("desktop-clocks-horology-150dpi.png");
    render_desktop_clocks_horology_showcase(&gpu, &registry, &data, &clocks_horology_path, 144.0)?;

    Ok(vec![
        catalog_path,
        atelier_path,
        media_path,
        dock_media_path,
        styles_gallery_path,
        clocks_horology_path,
    ])
}

/// Renders ALL 66 registered native Dock/Island widgets simultaneously on Tahoe Liquid Glass
/// at `dpi` (`144.0` = 150% DPI -> `2520 x 1152 px`).
pub fn render_widgets_65_catalog_showcase(
    gpu: &GpuContext,
    registry: &WidgetRegistry,
    data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 768.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let glass = MaterialSpec::resolve(
        MaterialKind::LiquidGlass,
        ColorMode::Dark,
        theme.surface1,
        theme.border_strong,
        false,
        true,
    );
    let mut tc = TextLayoutCache::new();

    let core = registry.dock_widgets_in_category(WidgetCategory::Core);
    let syshw = registry.dock_widgets_in_category(WidgetCategory::SystemHardware);
    let net = registry.dock_widgets_in_category(WidgetCategory::NetworkConnectivity);
    let dev_all = registry.dock_widgets_in_category(WidgetCategory::DeveloperAi);
    let ai_chips: Vec<_> = dev_all
        .iter()
        .copied()
        .filter(|w| w.meta().id.starts_with("ai-"))
        .collect();
    let dev_chips: Vec<_> = dev_all
        .iter()
        .copied()
        .filter(|w| !w.meta().id.starts_with("ai-"))
        .collect();
    let prod = registry.dock_widgets_in_category(WidgetCategory::ProductivityTime);
    let media = registry.dock_widgets_in_category(WidgetCategory::MediaAmbience);
    let total_count = registry.dock_widget_count();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        draw_studio_wallpaper(p, RectF::new(0.0, 0.0, w, h), false);

        p.draw_text_role(
            &format!("Project Aurora v9.0 · {total_count} Pure Native GPU Dock & Island Widgets"),
            RectF::new(32.0, 16.0, 920.0, 28.0),
            TypeRole::PageTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );
        let badge_r = RectF::new(w - 590.0, 18.0, 558.0, 26.0);
        p.fill_rounded_rect(badge_r, 13.0, theme.accent_soft);
        p.stroke_rounded_rect(badge_r, 13.0, theme.accent_primary, 1.0, false);
        p.draw_text_role(
            &format!(
                "{total_count} Active Chips · 0 WebView2 · Demand-Gated · OpenType tnum · 150% DPI"
            ),
            badge_r,
            TypeRole::ControlNumeric,
            theme.text_primary,
            TextAlign::Center,
            true,
            false,
            scale,
            &mut tc,
        );

        let full_w = w - 64.0;
        let mut y = 58.0_f32;

        y = paint_dock_band_2row(
            p,
            &mut tc,
            32.0,
            y,
            full_w,
            "1 · Core Aurora Migrated (16 Widgets · 43 Variants)",
            &core,
            8,
            &theme,
            &glass,
            scale,
            data,
        );
        y = paint_dock_band_1row(
            p,
            &mut tc,
            32.0,
            y,
            full_w,
            "2 · System & Hardware (12 Widgets)",
            &syshw,
            &theme,
            &glass,
            scale,
            data,
            None,
        );
        y = paint_dock_band_1row(
            p,
            &mut tc,
            32.0,
            y,
            full_w,
            "3 · Network & Connectivity (8 Widgets)",
            &net,
            &theme,
            &glass,
            scale,
            data,
            None,
        );
        y = paint_dev_and_ai_band(
            p, &mut tc, 32.0, y, full_w, &ai_chips, &dev_chips, &theme, &glass, scale, data,
        );
        y = paint_dock_band_1row(
            p,
            &mut tc,
            32.0,
            y,
            full_w,
            "5 · Productivity & Time (10 Widgets)",
            &prod,
            &theme,
            &glass,
            scale,
            data,
            None,
        );

        let left_w = 888.0;
        let _ = paint_dock_band_1row(
            p,
            &mut tc,
            32.0,
            y,
            left_w,
            "6 · Media & Ambience (5 Widgets)",
            &media,
            &theme,
            &glass,
            scale,
            data,
            None,
        );

        let right_x = 32.0 + left_w + 18.0;
        let right_w = full_w - left_w - 18.0;
        p.draw_text_role(
            "Pure Native Widget Engine · Zero Per-Widget Threads/Timers",
            RectF::new(right_x + 4.0, y, right_w, 16.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );
        let info_r = RectF::new(right_x, y + 18.0, right_w, 60.0);
        let radii = SurfaceRadii::for_dock(info_r.h, RadiusProfile::Squircle);
        p.draw_crystal_surface(info_r, radii.outer, &theme, &glass, true);
        p.draw_text_role(
            "WidgetDemand Bitflags · VisibilityCondition · ShrinkPriority · WidgetCycleGroup · Sandboxed Custom SDK",
            RectF::new(info_r.x + 16.0, info_r.y + 10.0, info_r.w - 32.0, 18.0),
            TypeRole::ChipPrimary,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );
        p.draw_text_role(
            "Zero Glass-on-Glass (Law 1) · 2-Line Optical Budget (Law 5) · WCAG AAA/AA Ink · 100% #![forbid(unsafe_code)]",
            RectF::new(info_r.x + 16.0, info_r.y + 31.0, info_r.w - 32.0, 16.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );
    })
}

#[allow(clippy::too_many_arguments)]
fn paint_dock_band_1row(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    x: f32,
    y: f32,
    w: f32,
    kicker: &str,
    widgets: &[&dyn crate::traits::DockWidget],
    theme: &ThemeSnapshot,
    glass: &MaterialSpec,
    scale: f32,
    data: &WidgetDataSnapshot,
    hover_idx: Option<usize>,
) -> f32 {
    p.draw_text_role(
        kicker,
        RectF::new(x + 4.0, y, w, 16.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        scale,
        tc,
    );
    let strip = RectF::new(x, y + 18.0, w, 60.0);
    let radii = SurfaceRadii::for_dock(strip.h, RadiusProfile::Squircle);
    p.draw_crystal_surface(strip, radii.outer, theme, glass, true);

    let count = widgets.len().max(1);
    let pad = 10.0;
    let gap = 6.0;
    let cw = (strip.w - pad * 2.0 - gap * (count as f32 - 1.0)) / count as f32;
    for (i, widget) in widgets.iter().enumerate() {
        let cx = strip.x + pad + i as f32 * (cw + gap);
        let cr = RectF::new(cx, strip.y + 7.0, cw, 46.0);
        if i > 0 {
            let dx = cx - gap * 0.5;
            p.draw_hairline_divider(dx, strip.y + 15.0, dx, strip.bottom() - 15.0, theme, scale);
        }
        let ctx = ChipRenderContext {
            bounds: cr,
            variant: widget.meta().default_variant,
            compact: false,
            expanded: hover_idx == Some(i),
            state: if hover_idx == Some(i) {
                InteractionState::Hover
            } else {
                InteractionState::Default
            },
            glass_override: None,
            theme,
            dpi_scale: scale,
            locale_tr: true,
        };
        widget.paint_chip(p, tc, &ctx, data);
    }
    strip.bottom() + 12.0
}

#[allow(clippy::too_many_arguments)]
fn paint_dock_band_2row(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    x: f32,
    y: f32,
    w: f32,
    kicker: &str,
    widgets: &[&dyn crate::traits::DockWidget],
    per_row: usize,
    theme: &ThemeSnapshot,
    glass: &MaterialSpec,
    scale: f32,
    data: &WidgetDataSnapshot,
) -> f32 {
    p.draw_text_role(
        kicker,
        RectF::new(x + 4.0, y, w, 16.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        scale,
        tc,
    );
    let strip = RectF::new(x, y + 18.0, w, 112.0);
    p.draw_crystal_surface(strip, 18.0, theme, glass, true);

    let pad = 10.0;
    let gap = 8.0;
    let cols = per_row.max(1);
    let cw = (strip.w - pad * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;

    for (idx, widget) in widgets.iter().enumerate() {
        let row = idx / cols;
        let col = idx % cols;
        let cx = strip.x + pad + col as f32 * (cw + gap);
        let cy = strip.y + 7.0 + row as f32 * 52.0;
        let cr = RectF::new(cx, cy, cw, 46.0);
        if col > 0 {
            let dx = cx - gap * 0.5;
            p.draw_hairline_divider(dx, cy + 8.0, dx, cy + 38.0, theme, scale);
        }
        let ctx = ChipRenderContext {
            bounds: cr,
            variant: widget.meta().default_variant,
            compact: false,
            expanded: false,
            state: if idx == 1 {
                InteractionState::Hover
            } else {
                InteractionState::Default
            },
            glass_override: None,
            theme,
            dpi_scale: scale,
            locale_tr: true,
        };
        widget.paint_chip(p, tc, &ctx, data);
    }
    p.draw_hairline_divider(
        strip.x + 14.0,
        strip.center_y(),
        strip.right() - 14.0,
        strip.center_y(),
        theme,
        scale,
    );
    strip.bottom() + 12.0
}

#[allow(clippy::too_many_arguments)]
fn paint_dev_and_ai_band(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    x: f32,
    y: f32,
    w: f32,
    ai_chips: &[&dyn crate::traits::DockWidget],
    dev_chips: &[&dyn crate::traits::DockWidget],
    theme: &ThemeSnapshot,
    glass: &MaterialSpec,
    scale: f32,
    data: &WidgetDataSnapshot,
) -> f32 {
    p.draw_text_role(
        "4 · Developer (6) & 9 Dedicated AI Quota Providers (Claude · Codex · Gemini · Copilot · OpenCode · Cursor · DeepSeek · OpenAI · Anthropic)",
        RectF::new(x + 4.0, y, w, 16.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        scale,
        tc,
    );
    let strip = RectF::new(x, y + 18.0, w, 112.0);
    p.draw_crystal_surface(strip, 18.0, theme, glass, true);

    let pad = 10.0;
    let gap = 7.0;
    let ai_cnt = ai_chips.len().max(1);
    let ai_w = (strip.w - pad * 2.0 - gap * (ai_cnt as f32 - 1.0)) / ai_cnt as f32;
    for (i, widget) in ai_chips.iter().enumerate() {
        let cx = strip.x + pad + i as f32 * (ai_w + gap);
        let cr = RectF::new(cx, strip.y + 7.0, ai_w, 46.0);
        if i > 0 {
            let dx = cx - gap * 0.5;
            p.draw_hairline_divider(dx, cr.y + 8.0, dx, cr.bottom() - 8.0, theme, scale);
        }
        let ctx = ChipRenderContext {
            bounds: cr,
            variant: widget.meta().default_variant,
            compact: false,
            expanded: i == 0 || i == 2,
            state: if i == 0 {
                InteractionState::Hover
            } else {
                InteractionState::Default
            },
            glass_override: None,
            theme,
            dpi_scale: scale,
            locale_tr: true,
        };
        widget.paint_chip(p, tc, &ctx, data);
    }

    p.draw_hairline_divider(
        strip.x + 14.0,
        strip.center_y(),
        strip.right() - 14.0,
        strip.center_y(),
        theme,
        scale,
    );

    let dev_cnt = dev_chips.len().max(1);
    let dev_w = (strip.w - pad * 2.0 - gap * (dev_cnt as f32 - 1.0)) / dev_cnt as f32;
    for (i, widget) in dev_chips.iter().enumerate() {
        let cx = strip.x + pad + i as f32 * (dev_w + gap);
        let cr = RectF::new(cx, strip.y + 59.0, dev_w, 46.0);
        if i > 0 {
            let dx = cx - gap * 0.5;
            p.draw_hairline_divider(dx, cr.y + 8.0, dx, cr.bottom() - 8.0, theme, scale);
        }
        let ctx = ChipRenderContext {
            bounds: cr,
            variant: widget.meta().default_variant,
            compact: false,
            expanded: false,
            state: InteractionState::Default,
            glass_override: None,
            theme,
            dpi_scale: scale,
            locale_tr: true,
        };
        widget.paint_chip(p, tc, &ctx, data);
    }
    strip.bottom() + 12.0
}
