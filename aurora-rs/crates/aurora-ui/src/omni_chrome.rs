//! OmniSearch frameless header, frosted filter tabs, keycap hints, and sculptural Smart Card.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, FontFamily, HitAction, IconKind, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::controls::accessible_hit_rect;
use crate::focus::FocusManager;
use crate::imm32::char_idx_to_utf16_offset;
use crate::omni::{OmniSearchState, OmniTab};
use crate::omni_confirm::{draw_omni_inline_confirm_row, NODE_OMNI_ESC};

/// Renders the borderless Raycast x Linear search header with left icon, DirectWrite IME input,
/// subtle full-width bottom hairline, soft accent focus underline, and right `ESC` keycap pill.
// Paint helper receives retained layout, theme, focus, and text-cache handles directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_search_header(
    painter: &Painter<'_>,
    modal_r: RectF,
    header_r: RectF,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    generation_token: u64,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let is_light = theme.color_mode == ColorMode::Light;
    let wash = if is_light {
        Color::BLACK.with_alpha(0.025)
    } else {
        Color::WHITE.with_alpha(0.022)
    };
    let clipped = painter.push_rounded_clip(modal_r, radii.outer);
    painter.fill_rect(header_r, wash);
    if !theme.is_high_contrast {
        painter.fill_radial_glow(
            header_r.x + 84.0,
            header_r.bottom(),
            170.0,
            34.0,
            theme.accent_primary.with_alpha(0.09),
        );
    }
    if clipped {
        painter.pop_rounded_clip();
    }

    // Subtle search glyph on the left.
    painter.draw_icon(
        IconKind::Search,
        header_r.x + 28.0,
        header_r.center_y(),
        17.0,
        theme.text_secondary.lerp(theme.accent_primary, 0.30),
    );

    let text_r = RectF::new(
        header_r.x + 50.0,
        header_r.y,
        (header_r.w - 116.0).max(60.0),
        header_r.h,
    );
    let shown = state.input.display_text();
    let mut caret_pos = (text_r.x, text_r.center_y() - 10.0);

    if shown.is_empty() {
        painter.draw_text_role(
            &state.input.placeholder,
            text_r,
            TypeRole::SectionTitle,
            theme.text_muted,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else {
        if let Ok(shaped) = text_cache.get_or_shape(
            &painter.gpu.dwrite_factory,
            &shown,
            TypeRole::SectionTitle,
            text_r.w,
            text_r.h,
            dpi_scale,
            TextAlign::Left,
            true,
            false,
        ) {
            let caret_u16 = char_idx_to_utf16_offset(&state.input.text, state.input.caret)
                + state.input.composition.encode_utf16().count();
            if state.input.has_selection() {
                let (sa, sb) = state.input.selection_range();
                let u16_a = char_idx_to_utf16_offset(&state.input.text, sa) as u32;
                let u16_b = char_idx_to_utf16_offset(&state.input.text, sb) as u32;
                if let (Ok(ma), Ok(mb)) = (
                    TextLayoutCache::hit_test_text_position(&shaped.layout, u16_a, false),
                    TextLayoutCache::hit_test_text_position(&shaped.layout, u16_b, false),
                ) {
                    let sel_r = RectF::new(
                        text_r.x + ma.x.min(mb.x),
                        text_r.y + ma.y,
                        (mb.x - ma.x).abs().max(2.0),
                        ma.height.max(18.0),
                    );
                    painter.fill_rounded_rect(sel_r, 4.0, theme.accent_primary.with_alpha(0.22));
                }
            }
            if let Ok(cm) =
                TextLayoutCache::hit_test_text_position(&shaped.layout, caret_u16 as u32, false)
            {
                caret_pos = (text_r.x + cm.x, text_r.y + cm.y);
                if !state.input.composition.is_empty() {
                    let comp_start_u16 =
                        char_idx_to_utf16_offset(&state.input.text, state.input.caret) as u32;
                    if let Ok(cs) = TextLayoutCache::hit_test_text_position(
                        &shaped.layout,
                        comp_start_u16,
                        false,
                    ) {
                        let uy = (text_r.y + cs.y + cs.height).min(header_r.bottom() - 8.0);
                        painter.draw_line(
                            text_r.x + cs.x,
                            uy,
                            text_r.x + cm.x,
                            uy,
                            theme.accent_primary,
                            1.5,
                            true,
                        );
                    }
                }
            }
        }
        painter.draw_text_role(
            &shown,
            text_r,
            TypeRole::SectionTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }

    // Crisp slim caret directly beside active input text.
    let cx = caret_pos.0.clamp(text_r.x, text_r.right());
    let ch = 20.0_f32;
    painter.fill_rounded_rect(
        RectF::new(cx, header_r.center_y() - ch * 0.5, 1.8, ch),
        0.9,
        theme.accent_primary,
    );

    // Full-width crisp hairline divider below the borderless search header.
    painter.draw_hairline_divider(
        header_r.x,
        header_r.bottom(),
        header_r.right(),
        header_r.bottom(),
        theme,
        dpi_scale,
    );
    // Soft luminous accent focus underline across the bottom seam.
    if !theme.is_high_contrast {
        let mid_x = header_r.x + 120.0;
        let line_w = (header_r.w - 32.0).max(80.0);
        let lr = RectF::new(header_r.x + 16.0, header_r.bottom() - 0.75, line_w, 1.5);
        let fade = theme.accent_primary.with_alpha(0.0);
        let peak = theme.accent_primary.with_alpha(0.58);
        painter.fill_linear_gradient_rounded(lr, 0.75, peak, fade, false);
        painter.fill_radial_glow(
            mid_x,
            header_r.bottom(),
            132.0,
            6.0,
            theme.accent_primary.with_alpha(0.24),
        );
    }

    builder.push_node(LayoutNode {
        id: NodeId(4_001),
        bounds: header_r,
        clip: Some(modal_r),
        z_index: 5,
        interactive: true,
        focusable: true,
        focus_order: Some(1),
        action: HitAction::TextInput(4_001),
        a11y: A11yNode::new(A11yRole::TextEdit, "OmniSearch arama kutusu", 0)
            .with_value(state.input.text.clone())
            .with_state(A11yState {
                focused: true,
                ..Default::default()
            }),
        tooltip: None,
    });

    draw_omni_esc_pill(
        painter,
        modal_r,
        header_r,
        radii,
        state,
        theme,
        focus,
        dpi_scale,
        generation_token,
        text_cache,
        builder,
    );
}

/// Draws the clickable translucent keycap `ESC` pill inside the OmniSearch header.
// Paint helper receives retained layout, theme, focus, and text-cache handles directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_esc_pill(
    painter: &Painter<'_>,
    modal_r: RectF,
    input_r: RectF,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    generation_token: u64,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let esc_r = RectF::new(
        input_r.right() - 56.0,
        input_r.center_y() - 11.5,
        40.0,
        23.0,
    );
    let st = focus.resolve_state(
        NODE_OMNI_ESC,
        state.hovered_node,
        state.pressed_node,
        false,
        false,
        false,
    );
    let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let is_light = theme.color_mode == ColorMode::Light;
    let fill = match st {
        InteractionState::Pressed => theme.control_pressed,
        InteractionState::Hover => theme.control_hover,
        _ if is_light => Color::BLACK.with_alpha(0.055),
        _ => Color::WHITE.with_alpha(0.065),
    };
    let border = if hot {
        theme.border_strong.with_alpha(0.75)
    } else {
        theme.border_subtle.with_alpha(0.55)
    };
    painter.fill_rounded_rect(esc_r, radii.micro, fill);
    painter.stroke_rounded_rect(esc_r, radii.micro, border, 0.9, false);
    if st.shows_focus_ring() {
        painter.draw_focus_ring(esc_r, radii.micro, theme);
    }
    let ink = if hot {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    painter.draw_text_role(
        "ESC",
        esc_r,
        TypeRole::ControlNumeric,
        ink,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    builder.push_node(LayoutNode {
        id: NODE_OMNI_ESC,
        bounds: esc_r,
        clip: Some(modal_r),
        z_index: 10,
        interactive: true,
        focusable: true,
        focus_order: Some(2),
        action: HitAction::Invoke(NODE_OMNI_ESC.0),
        a11y: A11yNode::new(A11yRole::Button, "OmniSearch kapat (ESC)", generation_token)
            .with_state(A11yState {
                focused: focus.focused() == Some(NODE_OMNI_ESC),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            }),
        tooltip: Some("Kapat (Esc)".into()),
    });
}

/// Draws the calm frosted category filter pill bar replacing screaming solid cyan tabs.
// Paint helper receives retained layout, theme, focus, and text-cache handles directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_filter_pills(
    painter: &Painter<'_>,
    modal_r: RectF,
    tabs_r: RectF,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let is_light = theme.color_mode == ColorMode::Light;
    let trough_fill = if theme.is_high_contrast {
        theme.surface2
    } else if is_light {
        Color::BLACK.with_alpha(0.05)
    } else {
        Color::BLACK.with_alpha(0.24)
    };
    let trough_rad = tabs_r.h * 0.5;
    painter.fill_rounded_rect(tabs_r, trough_rad, trough_fill);
    painter.stroke_rounded_rect(
        tabs_r,
        trough_rad,
        theme.border_subtle.with_alpha(0.32),
        0.85,
        false,
    );

    let inset = 3.0;
    let inner = tabs_r.inset(inset, inset);
    let seg_w = inner.w / OmniTab::ALL.len() as f32;
    let cap_rad = inner.h * 0.5;

    for (idx, tab) in OmniTab::ALL.iter().enumerate() {
        let nid = NodeId(4_010 + idx as u64);
        let sr = RectF::new(inner.x + idx as f32 * seg_w, inner.y, seg_w, inner.h);
        let active = idx == state.active_tab.index();
        let st = focus.resolve_state(
            nid,
            state.hovered_node,
            state.pressed_node,
            active,
            false,
            false,
        );

        if active {
            let cap_fill = if theme.is_high_contrast {
                theme.accent_primary
            } else if is_light {
                Color::WHITE.with_alpha(0.88)
            } else {
                theme.accent_primary.with_alpha(0.16)
            };
            painter.fill_rounded_rect(sr, cap_rad, cap_fill);
            if !theme.is_high_contrast {
                let hi = Color::WHITE.with_alpha(if is_light { 0.55 } else { 0.14 });
                painter.fill_rect(
                    RectF::new(sr.x + cap_rad * 0.6, sr.y + 0.6, sr.w - cap_rad * 1.2, 0.9),
                    hi,
                );
                painter.stroke_rounded_rect(
                    sr,
                    cap_rad,
                    theme.accent_primary.with_alpha(0.34),
                    0.95,
                    false,
                );
            }
        } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            let hf = if st == InteractionState::Pressed {
                theme.control_pressed
            } else {
                theme.control_hover
            };
            painter.fill_rounded_rect(sr, cap_rad, hf);
        }
        if st.shows_focus_ring() {
            painter.draw_focus_ring(sr, cap_rad, theme);
        }

        let ink = if active {
            if theme.is_high_contrast {
                theme.accent_ink
            } else {
                theme.text_primary
            }
        } else if matches!(st, InteractionState::Hover | InteractionState::FocusVisible) {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        painter.draw_text_role(
            tab.label_tr(),
            sr,
            TypeRole::Control,
            ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: accessible_hit_rect(sr),
            clip: Some(modal_r),
            z_index: 6,
            interactive: true,
            focusable: true,
            focus_order: Some(10 + idx as u32),
            action: HitAction::Toggle(idx as u64),
            a11y: A11yNode::new(A11yRole::TabItem, tab.label_tr(), 0).with_state(A11yState {
                selected: active,
                focused: focus.focused() == Some(nid),
                ..Default::default()
            }),
            tooltip: None,
        });
    }
}

/// Draws the sculptural editorial Instant Answer / Calculator Smart Card, returning updated `y`.
// Paint helper receives retained layout, theme, focus, and text-cache handles directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_smart_card(
    painter: &Painter<'_>,
    modal_r: RectF,
    y: f32,
    smart: &aurora_core::OmniParsedResult,
    selected: bool,
    is_armed: bool,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    generation_token: u64,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> f32 {
    let card_r = RectF::new(modal_r.x + 16.0, y, modal_r.w - 32.0, 74.0);
    builder.push_node(LayoutNode {
        id: NodeId(4_100),
        bounds: card_r,
        clip: Some(modal_r),
        z_index: 7,
        interactive: true,
        focusable: true,
        focus_order: Some(20),
        action: HitAction::Invoke(4_100),
        a11y: A11yNode::new(
            A11yRole::ListItem,
            smart.display_title.clone(),
            generation_token,
        )
        .with_state(A11yState {
            selected: selected || is_armed,
            ..Default::default()
        }),
        tooltip: None,
    });
    if is_armed {
        draw_omni_inline_confirm_row(
            painter,
            card_r,
            modal_r,
            IconKind::Power,
            &smart.display_title,
            radii,
            state,
            theme,
            focus,
            dpi_scale,
            generation_token,
            text_cache,
            builder,
        );
        return card_r.bottom() + 10.0;
    }

    let is_light = theme.color_mode == ColorMode::Light;
    let c_top = theme
        .accent_primary
        .with_alpha(if is_light { 0.11 } else { 0.13 });
    let c_bot = theme
        .surface_elevated
        .with_alpha(if is_light { 0.72 } else { 0.56 });
    let card_rad = radii.card + 2.0;
    let clipped = painter.push_rounded_clip(card_r, card_rad);
    painter.fill_linear_gradient_rounded(card_r, 0.0, c_top, c_bot, false);
    if !theme.is_high_contrast {
        painter.fill_radial_glow(
            card_r.x + 56.0,
            card_r.y + 18.0,
            160.0,
            74.0,
            theme
                .accent_primary
                .with_alpha(if is_light { 0.14 } else { 0.20 }),
        );
        painter.fill_rect(
            RectF::new(card_r.x + 12.0, card_r.y + 0.5, card_r.w - 24.0, 1.0),
            Color::WHITE.with_alpha(if is_light { 0.50 } else { 0.12 }),
        );
    }
    if clipped {
        painter.pop_rounded_clip();
    }

    let border = if selected {
        theme.accent_primary.with_alpha(0.38)
    } else {
        theme.border_subtle.with_alpha(0.45)
    };
    painter.stroke_rounded_rect(card_r, card_rad, border, 1.0, false);

    // Bold sculptural hero answer on the left with subtle inline frosted badge pill.
    let use_hero = smart.display_title.chars().count() <= 14;
    let (hero_role, hero_w_sz, hero_h) = if use_hero {
        (TypeRole::WidgetHero, 36.0, 40.0)
    } else {
        (TypeRole::WidgetMetric, 22.0, 28.0)
    };
    let title_w = painter
        .measure_text_width(&smart.display_title, hero_w_sz, 600, FontFamily::Ui)
        .clamp(36.0, card_r.w - 240.0);
    let tx = card_r.x + 20.0;
    let ty = if use_hero {
        card_r.y + 6.0
    } else {
        card_r.y + 13.0
    };
    painter.draw_text_role(
        &smart.display_title,
        RectF::new(tx, ty, title_w + 10.0, hero_h),
        hero_role,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    // Soft frosted semantic badge pill next to the bold result.
    let badge_w = painter
        .measure_text_width(smart.badge, 9.5, 700, FontFamily::Ui)
        .max(36.0)
        + 18.0;
    let badge_r = RectF::new(
        (tx + title_w + 14.0).min(card_r.right() - 150.0 - badge_w),
        card_r.y + if use_hero { 16.0 } else { 18.0 },
        badge_w,
        20.0,
    );
    painter.fill_rounded_rect(badge_r, 10.0, theme.accent_primary.with_alpha(0.15));
    painter.stroke_rounded_rect(
        badge_r,
        10.0,
        theme.accent_primary.with_alpha(0.32),
        0.85,
        false,
    );
    let badge_ink = theme.accent_primary.lerp(theme.text_primary, 0.30);
    painter.draw_text_role(
        smart.badge,
        badge_r,
        TypeRole::MicroBadge,
        badge_ink,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    painter.draw_text_role(
        &smart.subtitle,
        RectF::new(tx, card_r.y + 47.0, card_r.w - 170.0, 17.0),
        TypeRole::Caption,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    // Crisp translucent keycap pill on the right (`↵ Kopyala` / `↵ Çalıştır`).
    let hint_lbl = if smart.is_copy_value {
        "Kopyala"
    } else {
        "Çalıştır"
    };
    let pill_w = 96.0;
    let pill_r = RectF::new(
        card_r.right() - 16.0 - pill_w,
        card_r.center_y() - 13.0,
        pill_w,
        26.0,
    );
    let key_fill = if is_light {
        Color::BLACK.with_alpha(0.06)
    } else {
        Color::WHITE.with_alpha(0.075)
    };
    painter.fill_rounded_rect(pill_r, 8.0, key_fill);
    painter.stroke_rounded_rect(
        pill_r,
        8.0,
        theme.border_subtle.with_alpha(0.55),
        0.85,
        false,
    );
    let lw = painter.measure_text_width(hint_lbl, 11.5, 400, FontFamily::Ui);
    let content_w = 18.0 + 7.0 + lw;
    let x0 = pill_r.center_x() - content_w * 0.5;
    let glyph_r = RectF::new(x0, pill_r.center_y() - 9.0, 18.0, 18.0);
    painter.fill_rounded_rect(glyph_r, 5.0, theme.surface_recessed.with_alpha(0.72));
    painter.stroke_rounded_rect(
        glyph_r,
        5.0,
        theme.border_subtle.with_alpha(0.50),
        0.75,
        false,
    );
    painter.draw_text_role(
        "↵",
        glyph_r,
        TypeRole::ControlNumeric,
        theme.text_primary,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_text_role(
        hint_lbl,
        RectF::new(glyph_r.right() + 7.0, pill_r.y, lw + 6.0, pill_r.h),
        TypeRole::Caption,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    card_r.bottom() + 10.0
}

/// Draws sleek miniature keycap hints in the OmniSearch footer.
pub(crate) fn draw_omni_keycap_footer(
    painter: &Painter<'_>,
    modal_r: RectF,
    fy: f32,
    total_rows: usize,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    painter.draw_hairline_divider(modal_r.x, fy, modal_r.right(), fy, theme, dpi_scale);
    let count_lbl = format!("{total_rows} sonuç");
    painter.draw_text_role(
        &count_lbl,
        RectF::new(modal_r.x + 18.0, fy + 6.0, 96.0, 20.0),
        TypeRole::ControlNumeric,
        theme.text_muted,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let is_light = theme.color_mode == ColorMode::Light;
    let cap_bg = if is_light {
        Color::BLACK.with_alpha(0.055)
    } else {
        Color::WHITE.with_alpha(0.065)
    };
    let cap_bd = theme.border_subtle.with_alpha(0.50);

    let hints = [
        ("ESC", "Kapat"),
        ("Ctrl+P", "Sabitle"),
        ("↵", "Aç"),
        ("Tab", "Sekme"),
        ("↑↓", "Gezin"),
    ];
    let mut rx = modal_r.right() - 18.0;
    for (key, lbl) in hints {
        let lw = painter.measure_text_width(lbl, 11.5, 400, FontFamily::Ui) + 2.0;
        let kw = (painter.measure_text_width(key, 10.5, 600, FontFamily::Mono) + 12.0).max(22.0);
        let lr = RectF::new(rx - lw, fy + 6.0, lw, 20.0);
        painter.draw_text_role(
            lbl,
            lr,
            TypeRole::Caption,
            theme.text_muted,
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        let kr = RectF::new(lr.x - kw - 5.0, fy + 7.5, kw, 17.0);
        painter.fill_rounded_rect(kr, 4.5, cap_bg);
        painter.stroke_rounded_rect(kr, 4.5, cap_bd, 0.75, false);
        painter.draw_text_role(
            key,
            kr,
            TypeRole::MicroBadge,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        rx = kr.x - 12.0;
    }
}
