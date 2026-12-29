//! Desktop Widget Theme Sync toggle (`Temayı Widget'lara Yedir`) + 6-Surface Skin Bar
//! (`SetDesktopWidgetSkin`) and Dock interaction tip strips rendered at the top of `Widget Galerisi`.

use aurora_core::ColorMode;
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::pages::rows::PageCtx;
use crate::widgets_catalog::DESKTOP_WIDGET_SKINS;

/// Renders the **Temayı Widget'lara Yedir** toggle + **Masaüstü Widget Teması (6 Yüzey)**
/// segmented pill bar right below the Desktop Edit Mode bar.
pub(crate) fn render_desktop_skin_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let sync_active = ctx.state.pref_value(PrefToggleId::SyncThemeToWidgets);
    let cols: usize = if w >= 640.0 { 6 } else { 3 };
    let rows = DESKTOP_WIDGET_SKINS.len().div_ceil(cols);
    let pill_h = 26.0_f32;
    let pgap = 5.0_f32;
    let sync_header_h = 48.0_f32;
    let bar_h =
        sync_header_h + 32.0 + rows as f32 * pill_h + (rows.saturating_sub(1)) as f32 * pgap + 12.0;
    let bar = RectF::new(x, y, w, bar_h);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("widgets-desktop-skin" | "widgets-sync-theme")
    );
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(bar, 12.0, bg);
    ctx.painter.stroke_rounded_rect(
        bar,
        12.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.5 } else { 1.0 },
        false,
    );

    // 1. Top "Temayı Widget'lara Yedir" independent sync toggle row
    let sync_row = RectF::new(bar.x + 10.0, bar.y + 8.0, bar.w - 20.0, 38.0);
    let sync_target = StudioHitTarget::TogglePref(PrefToggleId::SyncThemeToWidgets);
    let sync_st = ctx.interaction(sync_target, sync_active);
    let sync_bg = if sync_active {
        ctx.theme
            .accent_primary
            .with_alpha(if is_light { 0.11 } else { 0.16 })
    } else if is_light {
        ctx.theme.surface2
    } else {
        ctx.theme.surface_recessed
    };
    ctx.painter.fill_rounded_rect(sync_row, 8.5, sync_bg);
    ctx.painter.stroke_rounded_rect(
        sync_row,
        8.5,
        if sync_active {
            ctx.theme.accent_primary.with_alpha(0.60)
        } else {
            ctx.theme.border_subtle
        },
        1.0,
        false,
    );
    ctx.painter.draw_icon(
        IconKind::Sparkles,
        sync_row.x + 15.0,
        sync_row.center_y(),
        13.5,
        if sync_active {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_secondary
        },
    );
    let sync_text_w = (sync_row.w - 86.0).max(160.0);
    ctx.painter.draw_text_role(
        "Temayı Widget'lara Yedir",
        RectF::new(sync_row.x + 28.0, sync_row.y + 3.0, sync_text_w, 17.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let sync_desc = if sync_active {
        "Aktif tema otomatik uygulanıyor (kapatıp bağımsız yüzey seçebilirsin)"
    } else {
        "Kapalı · Aşağıdan bağımsız masaüstü widget yüzeyi seçebilirsiniz."
    };
    ctx.painter.draw_text_role(
        sync_desc,
        RectF::new(sync_row.x + 28.0, sync_row.y + 19.0, sync_text_w, 15.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let sw_r = RectF::new(
        sync_row.right() - 46.0,
        sync_row.center_y() - 9.5,
        36.0,
        19.0,
    );
    ctx.painter
        .draw_toggle_switch(sw_r, sync_active, sync_st, ctx.theme);
    if sync_st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(sync_row, 8.5, ctx.theme);
    }
    ctx.push_node(
        sync_target,
        sync_row,
        A11yRole::ToggleButton,
        "Temayı Widget'lara Yedir",
        Some(if sync_active {
            "Açık".into()
        } else {
            "Kapalı".into()
        }),
        sync_active,
    );

    // 2. Explicit 6-Surface Desktop Widget Skin selector below
    let skins_top = bar.y + sync_header_h + 4.0;
    let active_skin = ctx.state.desktop_widget_skin.as_str();
    let active_spec = DESKTOP_WIDGET_SKINS
        .iter()
        .find(|s| s.id == active_skin)
        .unwrap_or(&DESKTOP_WIDGET_SKINS[0]);

    ctx.painter.draw_icon(
        IconKind::Palette,
        bar.x + 16.0,
        skins_top + 11.0,
        13.0,
        if sync_active {
            ctx.theme.text_secondary
        } else {
            ctx.theme.accent_primary
        },
    );
    ctx.painter.draw_text_role(
        "Masaüstü Widget Teması (6 Yüzey)",
        RectF::new(
            bar.x + 28.0,
            skins_top + 2.0,
            (bar.w * 0.54).max(200.0),
            18.0,
        ),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if bar.w >= 540.0 {
        let active_summary = if sync_active {
            format!("Tema Eşli: {}", ctx.theme.display_name)
        } else {
            format!(
                "Aktif: {} · {}",
                active_spec.label_tr, active_spec.subtitle_tr
            )
        };
        ctx.painter.draw_text_role(
            &active_summary,
            RectF::new(
                bar.x + bar.w * 0.52,
                skins_top + 3.0,
                bar.w * 0.48 - 12.0,
                16.0,
            ),
            TypeRole::ChipSecondary,
            ctx.theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    let inner_x = bar.x + 10.0;
    let inner_w = (bar.w - 20.0).max(180.0);
    let pw = (inner_w - pgap * (cols as f32 - 1.0)) / cols as f32;
    let pills_y = skins_top + 26.0;

    for (idx, spec) in DESKTOP_WIDGET_SKINS.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let pr = RectF::new(
            inner_x + col as f32 * (pw + pgap),
            pills_y + row as f32 * (pill_h + pgap),
            pw,
            pill_h,
        );
        let selected = !sync_active && active_skin == spec.id;
        let target = StudioHitTarget::SetDesktopWidgetSkin(idx as u8);
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(pr, 7.0, ctx.theme.accent_primary);
            if st == InteractionState::FocusVisible {
                ctx.painter.draw_focus_ring(pr, 7.0, ctx.theme);
            }
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(pr, 7.0, st, false, ctx.theme);
        }
        let ink = if selected {
            pick_readable_ink_color(ctx.theme.accent_primary)
        } else if sync_active && st != InteractionState::Hover {
            ctx.theme.text_secondary
        } else {
            ctx.theme.text_primary
        };
        ctx.painter.draw_text_role(
            spec.label_tr,
            pr,
            TypeRole::MicroBadge,
            ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(
            target,
            pr,
            A11yRole::TabItem,
            &format!("Masaüstü Widget Teması — {}", spec.label_tr),
            Some(spec.id.to_string()),
            selected,
        );
    }

    bar.bottom() + 10.0
}

/// Renders the helpful Turkish live-interaction tip strip for Dock widgets.
pub(crate) fn render_dock_interaction_tip(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    render_tip_strip(
        ctx,
        y,
        IconKind::Mouse,
        "İpucu: Dock üzerindeki widget'ları fareyle sürükleyerek taşıyabilir, sağ tıklayarak stilini değiştirebilir, ses/parlaklık üstünde tekerlekle ayar yapabilirsiniz.",
    )
}

/// Renders the helpful Turkish style-selection tip strip for the 23 Desktop widgets.
pub(crate) fn render_desktop_variant_tip(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    render_tip_strip(
        ctx,
        y,
        IconKind::Sparkles,
        "İpucu: Anahtarla masaüstü widget'ı ekleyin/kaldırın; Stil düğmesiyle her kartın pro stillerini tek tıkla değiştirin.",
    )
}

fn render_tip_strip(ctx: &mut PageCtx<'_, '_>, y: f32, icon: IconKind, tip_tr: &str) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let single_line = w >= 720.0;
    let tip_h = if single_line { 28.0 } else { 42.0 };
    let r = RectF::new(x, y, w, tip_h);

    ctx.painter.fill_rounded_rect(r, 8.0, ctx.theme.accent_soft);
    ctx.painter.stroke_rounded_rect(
        r,
        8.0,
        ctx.theme.accent_primary.with_alpha(0.28),
        1.0,
        false,
    );
    ctx.painter.draw_icon(
        icon,
        r.x + 15.0,
        r.center_y(),
        13.0,
        ctx.theme.accent_primary,
    );
    let text_rect = if single_line {
        RectF::new(r.x + 28.0, r.y, (r.w - 36.0).max(140.0), r.h)
    } else {
        RectF::new(r.x + 28.0, r.y + 5.0, (r.w - 36.0).max(140.0), r.h - 10.0)
    };
    ctx.painter.draw_text_role(
        tip_tr,
        text_rect,
        TypeRole::ChipSecondary,
        ctx.theme.text_primary,
        TextAlign::Left,
        single_line,
        !single_line,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    r.bottom() + 10.0
}
