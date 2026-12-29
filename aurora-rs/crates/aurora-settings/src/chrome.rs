//! Settings Studio window chrome: `Frosted Mica` / `Porcelain Matte` shell, `38 DIP` frameless
//! titlebar with live fuzzy `Search settings...`, dark/light quick-toggle, caption controls,
//! and live search dropdown overlay.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, IconKind, LayoutFrameBuilder, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome_nav::{draw_simulated_desktop_backdrop, render_nav_surface};
pub use crate::chrome_search::render_search_overlay;
use crate::layout::StudioLayout;
use crate::model::StudioState;

/// Paints the Settings Studio outer Frosted Mica / Porcelain shell, titlebar, and responsive nav.
#[allow(clippy::too_many_arguments)]
pub fn render_studio_chrome(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    simulate_backdrop: bool,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let is_light = theme.color_mode == ColorMode::Light;
    let studio_mat = state.resolved_studio_material(theme);
    let radii = SurfaceRadii::for_settings_window();
    let outer_radius = if state.is_maximized { 0.0 } else { radii.outer };
    let vp = layout.viewport;
    frame.push_opaque_shell(vp);

    if simulate_backdrop {
        draw_simulated_desktop_backdrop(p, vp, is_light);
    }

    let outer_clipped = if outer_radius > 0.5 {
        p.push_rounded_clip(vp, outer_radius)
    } else {
        false
    };
    let main_fill = if theme.is_high_contrast {
        theme.surface1
    } else if is_light {
        let a = if studio_mat.kind == MaterialKind::PorcelainMatte {
            0.96
        } else {
            0.88
        };
        theme.surface1.with_alpha(a)
    } else {
        theme
            .surface1
            .lerp(Color::from_hex("#0E121A"), 0.35)
            .with_alpha(0.88)
    };
    p.fill_rounded_rect(vp, outer_radius, main_fill);

    if !theme.is_high_contrast {
        let sheen_a = if is_light { 0.08 } else { 0.045 };
        p.fill_linear_gradient_rounded(
            RectF::new(vp.x, vp.y, vp.w, 40.0),
            0.0,
            Color::WHITE.with_alpha(sheen_a),
            Color::TRANSPARENT,
            true,
        );
    }

    render_nav_surface(
        p, layout, state, theme, dpi_scale, text_cache, frame, focus_seq,
    );
    render_titlebar(
        p, layout, state, theme, dpi_scale, text_cache, frame, focus_seq,
    );

    if outer_clipped {
        p.pop_rounded_clip();
    }

    let border_col = if theme.is_high_contrast {
        theme.border_strong
    } else if is_light {
        theme.border_subtle
    } else {
        Color::rgba(255, 255, 255, 0.14)
    };
    if outer_radius > 0.5 {
        p.stroke_rounded_rect(
            vp,
            outer_radius,
            border_col,
            studio_mat.border_width_dip,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_titlebar(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let tb = layout.titlebar;
    frame.push_node(LayoutNode {
        id: StudioHitTarget::TitlebarDrag.node_id(),
        bounds: tb,
        clip: None,
        z_index: 1,
        interactive: true,
        focusable: false,
        focus_order: None,
        action: StudioHitTarget::TitlebarDrag.to_hit_action(),
        a11y: A11yNode::new(A11yRole::Toolbar, "Aurora Studio Başlık Çubuğu", 0),
        tooltip: None,
    });

    // Left Brand Mark
    let mark = RectF::new(layout.brand_rect.x, tb.center_y() - 9.0, 18.0, 18.0);
    p.fill_rounded_rect(mark, 5.0, theme.accent_primary);
    p.draw_icon(
        IconKind::Sparkles,
        mark.center_x(),
        mark.center_y(),
        11.0,
        theme.accent_ink,
    );
    p.draw_text_role(
        "Aurora Studio",
        RectF::new(mark.right() + 8.0, tb.y, 108.0, tb.h),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    if layout.brand_rect.w >= 174.0 {
        let ver = RectF::new(mark.right() + 106.0, tb.center_y() - 8.5, 46.0, 17.0);
        p.fill_rounded_rect(ver, 5.0, theme.accent_soft);
        p.draw_text_role(
            &state.preview.aurora_version,
            ver,
            TypeRole::MicroBadge,
            theme.text_primary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }

    // Center Search Box
    render_search_pill(
        p, layout, state, theme, dpi_scale, text_cache, frame, focus_seq,
    );

    // Quick Dark/Porcelain Toggle + Caption Buttons
    let tg = layout.theme_toggle_btn;
    let tg_st = node_interaction(state, StudioHitTarget::ToggleDarkLight.node_id(), false);
    let tg_style = p.draw_interaction_frame(tg, 7.0, tg_st, false, theme);
    let is_light = theme.color_mode == ColorMode::Light;
    let ico = if is_light {
        IconKind::Moon
    } else {
        IconKind::Sun
    };
    if tg.w >= 72.0 {
        p.draw_icon(ico, tg.x + 15.0, tg.center_y(), 13.0, tg_style.ink);
        p.draw_text_role(
            if is_light { "Koyu" } else { "Porselen" },
            RectF::new(tg.x + 26.0, tg.y, tg.w - 32.0, tg.h),
            TypeRole::ChipSecondary,
            tg_style.ink,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else {
        p.draw_icon(ico, tg.center_x(), tg.center_y(), 14.0, tg_style.ink);
    }
    push_chrome_node(
        frame,
        focus_seq,
        StudioHitTarget::ToggleDarkLight,
        tg,
        10,
        A11yRole::ToggleButton,
        "Koyu ve Porselen Açık tema geçişi",
        None,
        is_light,
    );

    let captions = [
        (
            StudioHitTarget::WindowMinimize,
            layout.minimize_btn,
            IconKind::Minimize,
            "Küçült",
            false,
        ),
        (
            StudioHitTarget::WindowMaximize,
            layout.maximize_btn,
            IconKind::Maximize,
            if state.is_maximized {
                "Geri Yükle"
            } else {
                "Büyüt"
            },
            false,
        ),
        (
            StudioHitTarget::WindowClose,
            layout.close_btn,
            IconKind::Close,
            "Kapat",
            true,
        ),
    ];
    for (target, rect, icon, label, is_close) in captions {
        let st = node_interaction(state, target.node_id(), false);
        let fill = if is_close && st == InteractionState::Hover {
            theme.state_danger
        } else if st == InteractionState::Hover {
            theme.control_hover
        } else if st == InteractionState::Pressed {
            theme.control_pressed
        } else {
            Color::TRANSPARENT
        };
        let ink = if is_close && st == InteractionState::Hover {
            aurora_design::pick_readable_ink_color(theme.state_danger)
        } else {
            theme.text_secondary
        };
        p.fill_rounded_rect(rect, 6.0, fill);
        if st == InteractionState::FocusVisible {
            p.draw_focus_ring(rect, 6.0, theme);
        }
        p.draw_icon(icon, rect.center_x(), rect.center_y(), 12.0, ink);
        push_chrome_node(
            frame,
            focus_seq,
            target,
            rect,
            10,
            A11yRole::Button,
            label,
            None,
            false,
        );
    }
    p.draw_hairline_divider(tb.x, tb.bottom(), tb.right(), tb.bottom(), theme, dpi_scale);
}

#[allow(clippy::too_many_arguments)]
fn render_search_pill(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let sb = layout.search_box;
    let sb_st = if state.search_focused {
        InteractionState::FocusVisible
    } else {
        node_interaction(state, StudioHitTarget::SearchBox.node_id(), false)
    };
    let sb_fill = if theme.color_mode == ColorMode::Light {
        theme.surface_elevated
    } else {
        theme.surface2.with_alpha(0.82)
    };
    p.fill_rounded_rect(sb, 8.0, sb_fill);
    let sb_border = if state.search_focused {
        theme.focus_indicator
    } else if sb_st == InteractionState::Hover {
        theme.border_strong
    } else {
        theme.border_subtle
    };
    p.stroke_rounded_rect(
        sb,
        8.0,
        sb_border,
        if state.search_focused { 1.6 } else { 1.0 },
        false,
    );
    p.draw_icon(
        IconKind::Search,
        sb.x + 14.0,
        sb.center_y(),
        13.0,
        theme.text_secondary,
    );

    let has_q = !state.search_query.is_empty();
    let txt = if has_q {
        state.search_query.as_str()
    } else {
        "Search settings... · Ayarlarda ara"
    };
    p.draw_text_role(
        txt,
        RectF::new(sb.x + 28.0, sb.y, sb.w - 86.0, sb.h),
        TypeRole::Caption,
        if has_q {
            theme.text_primary
        } else {
            theme.text_secondary
        },
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    if has_q {
        let clr = RectF::new(sb.right() - 24.0, sb.center_y() - 9.0, 18.0, 18.0);
        p.draw_icon(
            IconKind::Close,
            clr.center_x(),
            clr.center_y(),
            10.0,
            theme.text_secondary,
        );
        push_chrome_node(
            frame,
            focus_seq,
            StudioHitTarget::SearchClear,
            clr,
            15,
            A11yRole::Button,
            "Aramayı temizle",
            None,
            false,
        );
    } else {
        let kbd = RectF::new(sb.right() - 50.0, sb.center_y() - 9.0, 44.0, 18.0);
        p.fill_rounded_rect(kbd, 5.0, theme.control_rest);
        p.stroke_rounded_rect(kbd, 5.0, theme.border_subtle, 1.0, false);
        p.draw_text_role(
            "Ctrl+F",
            kbd,
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
    push_chrome_node(
        frame,
        focus_seq,
        StudioHitTarget::SearchBox,
        sb,
        10,
        A11yRole::TextEdit,
        "Ayarlarda ara",
        Some(state.search_query.as_str()),
        state.search_focused,
    );
}

pub(crate) fn node_interaction(
    state: &StudioState,
    id: NodeId,
    selected: bool,
) -> InteractionState {
    if state.pressed_node == Some(id) {
        InteractionState::Pressed
    } else if state.keyboard_focus_visible && state.focused_node == Some(id) {
        InteractionState::FocusVisible
    } else if selected {
        InteractionState::Selected
    } else if state.hovered_node == Some(id) {
        InteractionState::Hover
    } else {
        InteractionState::Default
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_chrome_node(
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
    target: StudioHitTarget,
    bounds: RectF,
    z_index: i32,
    role: A11yRole,
    name: &str,
    value: Option<&str>,
    selected: bool,
) {
    *focus_seq = focus_seq.saturating_add(1);
    let mut a11y = A11yNode::new(role, name, 0).with_state(A11yState {
        selected,
        checked: selected,
        ..Default::default()
    });
    if let Some(v) = value {
        a11y = a11y.with_value(v);
    }
    frame.push_node(LayoutNode {
        id: target.node_id(),
        bounds,
        clip: None,
        z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(*focus_seq),
        action: target.to_hit_action(),
        a11y,
        tooltip: Some(name.to_string()),
    });
}
