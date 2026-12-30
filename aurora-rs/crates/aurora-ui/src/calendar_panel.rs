//! World-class interactive Calendar Flyout (`FlyoutKind::CalendarAgenda` — Item #6):
//! Focus Pomodoro pill, clickable Month/Year 12-tile picker grids (`Days <-> Months <-> Years`),
//! `Bugün` jump, per-day Turkish UTF-8 Agenda Notes (`Kaydet` + `×`), and Quick Tasks (`+` +
//! checkable/deletable todos + Countdown badge).

use aurora_core::{Color, ColorMode};
use aurora_design::{MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind as I, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::flyout_panels::{
    days_for_month, default_new_year_days_left, first_weekday_monday_zero, prev_year_month,
    turkish_month_name, turkish_month_short,
};
pub use crate::flyout_panels::{
    CalendarFlyoutState, CalendarFocusField, CalendarViewMode, NODE_CAL_AGENDA_DEL_BASE,
    NODE_CAL_AGENDA_INPUT, NODE_CAL_AGENDA_SAVE, NODE_CAL_DAY_BASE, NODE_CAL_HEADER_MODE,
    NODE_CAL_MONTH_BASE, NODE_CAL_NEXT, NODE_CAL_POMO_DURATION, NODE_CAL_POMO_RESET,
    NODE_CAL_POMO_TOGGLE, NODE_CAL_PREV, NODE_CAL_TODAY, NODE_CAL_TODO_ADD, NODE_CAL_TODO_DEL_BASE,
    NODE_CAL_TODO_INPUT, NODE_CAL_TODO_TOGGLE_BASE, NODE_CAL_YEAR_BASE,
};
use crate::focus::FocusManager;
use crate::ime_input::ImeTextInput;
use crate::imm32::char_idx_to_utf16_offset;
use crate::snapshot::ShellViewModel;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::{pick, rf, PanelUi};

/// Canonical logical DIP dimensions for the interactive Calendar & Agenda flyout.
pub const CALENDAR_AGENDA_SIZE_DIP: (f32, f32) = (368.0, 548.0);

/// Renders the full interactive Calendar Flyout (Focus Pill + Nav + Days/Months/Years +
/// Selected-Day Agenda Notes + Quick Tasks + Countdown Badge).
// Entrypoint wires painter, model state, focus manager, and retained layout builder directly.
#[allow(clippy::too_many_arguments)]
pub fn render_calendar_agenda_interactive(
    painter: &Painter<'_>,
    rect: RectF,
    state: &CalendarFlyoutState,
    vm: &ShellViewModel,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let mut ctx = ControlCtx {
        painter,
        theme,
        dpi_scale,
        text_cache,
        frame: builder,
        focus,
        hovered,
        pressed,
        clip: Some(rect),
        z_index: 7,
    };
    render_calendar_agenda_ctx(&mut ctx, rect, state, vm);
}

pub(crate) fn render_calendar_agenda_ctx(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    state: &CalendarFlyoutState,
    vm: &ShellViewModel,
) {
    let radii = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, ctx.theme, &vm.preferences);
    ctx.frame.push_opaque_shell(r);
    ctx.painter
        .draw_crystal_surface(r, radii.outer, ctx.theme, &mat, true);
    let mut u = PanelUi(ctx);

    let (x, w) = (r.x + 14.0, r.w - 28.0);
    let pomo = rf(x, r.y + 10.0, w, 58.0);
    draw_focus_pill(&mut u, pomo, state, vm);
    let nav = rf(x, pomo.bottom() + 6.0, w, 26.0);
    draw_nav_header(&mut u, nav, state);
    let grid = rf(x, nav.bottom() + 5.0, w, 162.0);
    match state.mode {
        CalendarViewMode::Days => draw_days_grid(&mut u, grid, state, vm),
        CalendarViewMode::Months => draw_picker_grid(&mut u, grid, state, vm, false),
        CalendarViewMode::Years => draw_picker_grid(&mut u, grid, state, vm, true),
    }
    let ag = rf(x, grid.bottom() + 5.0, w, 106.0);
    draw_agenda_section(&mut u, ag, state, vm);
    let ty = ag.bottom() + 4.0;
    let tr = rf(x, ty, w, (r.bottom() - ty - 8.0).max(96.0));
    draw_tasks_section(&mut u, tr, state, vm);
}

fn draw_tonal_pill(
    u: &mut PanelUi<'_, '_, '_>,
    id: NodeId,
    r: RectF,
    lbl: &str,
    ico: Option<I>,
    focal: bool,
    role: R,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let hov = u.0.hovered == Some(id);
    let prs = u.0.pressed == Some(id);
    let rad = r.h * 0.5;
    let (bg, bd, ink) = if focal {
        let a = pick(prs, 0.30, pick(hov, 0.25, 0.18));
        (
            t.accent_primary.with_alpha(a),
            t.accent_primary.with_alpha(pick(hov, 0.58, 0.42)),
            t.text_primary,
        )
    } else if hov || prs {
        (
            pick(prs, t.control_pressed, t.control_hover),
            t.border_subtle.with_alpha(0.55),
            t.text_primary,
        )
    } else {
        (
            pick(
                is_light,
                Color::BLACK.with_alpha(0.04),
                Color::WHITE.with_alpha(0.05),
            ),
            t.border_subtle.with_alpha(0.36),
            t.text_secondary,
        )
    };
    u.0.painter.fill_rounded_rect(r, rad, bg);
    if focal && !t.is_high_contrast {
        let hi = Color::WHITE.with_alpha(pick(is_light, 0.45, 0.12));
        u.0.painter
            .fill_rect(rf(r.x + rad * 0.7, r.y + 0.6, r.w - rad * 1.4, 0.8), hi);
    }
    u.0.painter.stroke_rounded_rect(r, rad, bd, 0.9, false);
    match (ico, lbl.is_empty()) {
        (Some(ic), true) => u.ico(ic, r.center_x(), r.center_y(), 12.5, ink),
        (Some(ic), false) => {
            let ic_col = pick(focal, t.accent_primary.lerp(t.text_primary, 0.35), ink);
            u.ico(ic, r.x + 15.0, r.center_y(), 11.0, ic_col);
            u.tc(
                rf(r.x + 24.0, r.y, (r.w - 32.0).max(8.0), r.h),
                lbl,
                role,
                ink,
            );
        }
        (None, false) => u.tc(r.inset(4.0, 0.0), lbl, role, ink),
        (None, true) => {}
    }
    u.btn_node(id, accessible_hit_rect(r), lbl.into(), false, None);
}

fn draw_ghost_circle_btn(u: &mut PanelUi<'_, '_, '_>, id: NodeId, r: RectF, ico: I, tip: &str) {
    let t = u.0.theme;
    let hov = u.0.hovered == Some(id);
    let prs = u.0.pressed == Some(id);
    if hov || prs {
        let fill = pick(prs, t.control_pressed, t.control_hover);
        u.0.painter
            .fill_circle(r.center_x(), r.center_y(), r.w.min(r.h) * 0.5, fill);
    }
    let ink = pick(hov || prs, t.text_primary, t.text_secondary);
    u.ico(ico, r.center_x(), r.center_y(), 12.5, ink);
    u.btn_node(id, accessible_hit_rect(r), tip.into(), false, Some(tip));
}

fn draw_quiet_pill_input(
    u: &mut PanelUi<'_, '_, '_>,
    id: NodeId,
    r: RectF,
    inp: &ImeTextInput,
    focused: bool,
    a11y: &str,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let rad = r.h * 0.5;
    let bg = if focused {
        t.surface_elevated.with_alpha(pick(is_light, 0.85, 0.65))
    } else {
        pick(
            is_light,
            Color::BLACK.with_alpha(0.045),
            Color::BLACK.with_alpha(0.24),
        )
    };
    let bd = if focused {
        t.accent_primary.with_alpha(0.55)
    } else {
        t.border_subtle.with_alpha(0.38)
    };
    u.0.painter.fill_rounded_rect(r, rad, bg);
    u.0.painter
        .stroke_rounded_rect(r, rad, bd, pick(focused, 1.0, 0.85), false);

    let text_r = rf(r.x + 13.0, r.y, (r.w - 26.0).max(8.0), r.h);
    let shown = inp.display_text();
    let mut caret_x = text_r.x;
    if shown.is_empty() {
        u.tl(text_r, &inp.placeholder, R::Control, t.text_muted);
    } else {
        if let Ok(shaped) = u.0.text_cache.get_or_shape(
            &u.0.painter.gpu.dwrite_factory,
            &shown,
            R::Control,
            text_r.w,
            text_r.h,
            u.0.dpi_scale,
            TextAlign::Left,
            true,
            false,
        ) {
            let caret_u16 = char_idx_to_utf16_offset(&inp.text, inp.caret)
                + inp.composition.encode_utf16().count();
            if let Ok(cm) =
                TextLayoutCache::hit_test_text_position(&shaped.layout, caret_u16 as u32, false)
            {
                caret_x = text_r.x + cm.x;
            }
        }
        u.tl(text_r, &shown, R::Control, t.text_primary);
    }
    if focused {
        let cx = caret_x.clamp(text_r.x, text_r.right());
        u.0.painter.fill_rounded_rect(
            rf(cx, r.center_y() - 7.5, 1.5, 15.0),
            0.75,
            t.accent_primary,
        );
    }
    let clip = u.0.clip;
    u.0.frame.push_node(LayoutNode {
        id,
        bounds: r,
        clip,
        z_index: u.0.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::TextInput(id.0),
        a11y: A11yNode::new(A11yRole::TextEdit, a11y, 0)
            .with_value(inp.text.clone())
            .with_state(A11yState {
                focused,
                ..Default::default()
            }),
        tooltip: None,
    });
}

fn draw_focus_pill(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &CalendarFlyoutState,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let bg = pick(
        is_light,
        t.surface_recessed.with_alpha(0.65),
        t.surface_recessed.with_alpha(0.50),
    );
    u.0.painter.fill_rounded_rect(r, 12.0, bg);
    u.0.painter
        .stroke_rounded_rect(r, 12.0, t.border_subtle.with_alpha(0.36), 0.85, false);

    let mins = vm.pomodoro_minutes.max(1);
    let raw = vm.pomodoro_label.trim();
    let pomo = if raw.is_empty() {
        format!("Odak {mins:02}:00")
    } else {
        let has_pfx = raw.to_ascii_lowercase().starts_with("odak");
        pick(has_pfx, raw.to_string(), format!("Odak {raw}"))
    };
    let hdr = st.today_header_label();
    let pcol = pick(vm.pomodoro_running, t.accent_primary, t.text_secondary);
    let (r0, r1) = (
        rf(r.x + 12.0, r.y + 5.0, r.w - 118.0, 19.0),
        rf(r.right() - 108.0, r.y + 5.0, 96.0, 19.0),
    );
    u.tl(r0, &hdr, R::RowTitle, t.text_primary);
    u.tr(r1, &pomo, R::ChipNumeric, pcol);

    let by = r.y + 29.0;
    let dur = format!("{mins}d");
    let b0 = rf(r.x + 12.0, by, 52.0, 23.0);
    let b2 = rf(r.right() - 36.0, by, 24.0, 23.0);
    let b1 = rf(b0.right() + 8.0, by, 98.0, 23.0);
    draw_tonal_pill(
        u,
        NODE_CAL_POMO_DURATION,
        b0,
        &dur,
        None,
        false,
        R::ControlNumeric,
    );
    let (tl, ti) = pick(
        vm.pomodoro_running,
        ("Duraklat", I::Pause),
        ("Başlat", I::Play),
    );
    draw_tonal_pill(
        u,
        NODE_CAL_POMO_TOGGLE,
        b1,
        tl,
        Some(ti),
        true,
        R::ChipPrimary,
    );
    draw_ghost_circle_btn(u, NODE_CAL_POMO_RESET, b2, I::Refresh, "Sıfırla");
}

fn draw_nav_header(u: &mut PanelUi<'_, '_, '_>, r: RectF, st: &CalendarFlyoutState) {
    let t = u.0.theme;
    let lr = rf(r.x, r.y + 2.0, 24.0, 24.0);
    let nr = rf(r.right() - 24.0, r.y + 2.0, 24.0, 24.0);
    draw_ghost_circle_btn(u, NODE_CAL_PREV, lr, I::ChevronLeft, "Önceki");

    let title = match st.mode {
        CalendarViewMode::Days => {
            format!("{} {} ▾", turkish_month_name(st.view_month), st.view_year)
        }
        CalendarViewMode::Months => format!("{} ▾", st.view_year),
        CalendarViewMode::Years => {
            format!("{} – {} ▴", st.year_grid_start, st.year_grid_start + 11)
        }
    };
    let mr = rf(r.x + 28.0, r.y, (r.w - 122.0).max(110.0), r.h);
    let mh = u.0.hovered == Some(NODE_CAL_HEADER_MODE);
    if mh {
        u.0.painter
            .fill_rounded_rect(mr, mr.h * 0.5, t.control_hover);
    }
    u.tc(
        mr,
        &title,
        R::RowTitle,
        pick(mh, t.text_primary, t.text_primary.with_alpha(0.92)),
    );
    u.btn_node(
        NODE_CAL_HEADER_MODE,
        accessible_hit_rect(mr),
        title,
        false,
        None,
    );

    let tr = rf(r.right() - 88.0, r.y + 3.0, 58.0, 22.0);
    draw_tonal_pill(
        u,
        NODE_CAL_TODAY,
        tr,
        "Bugün",
        None,
        false,
        R::ChipSecondary,
    );
    draw_ghost_circle_btn(u, NODE_CAL_NEXT, nr, I::ChevronRight, "Sonraki");
}

fn draw_days_grid(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &CalendarFlyoutState,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let cw = r.w / 7.0;
    for (i, &lbl) in ["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pz"]
        .iter()
        .enumerate()
    {
        let col = pick(i >= 5, t.text_muted, t.text_secondary);
        u.tc(
            rf(r.x + i as f32 * cw, r.y, cw, 16.0),
            lbl,
            R::SectionKicker,
            col,
        );
    }
    let first = first_weekday_monday_zero(st.view_year, st.view_month) as usize;
    let total = days_for_month(st.view_year, st.view_month);
    let (py, pm) = prev_year_month(st.view_year, st.view_month);
    let prev_d = days_for_month(py, pm);
    let muted = t.text_muted.with_alpha(0.42);

    for slot in 0..42usize {
        let (x, y) = (
            r.x + (slot % 7) as f32 * cw,
            r.y + 17.0 + (slot / 7) as f32 * 24.0,
        );
        let cr = rf(x, y, cw, 23.0);
        if slot < first {
            let d = prev_d.saturating_sub((first - slot - 1) as u32);
            u.tc(cr, &d.to_string(), R::ControlNumeric, muted);
            continue;
        }
        let day = (slot - first + 1) as u32;
        if day > total {
            let s = (day - total).to_string();
            u.tc(cr, &s, R::ControlNumeric, muted);
            continue;
        }
        let nid = NodeId(NODE_CAL_DAY_BASE + u64::from(day));
        let cur = (st.view_year, st.view_month, day);
        let sel = cur == (st.selected_year, st.selected_month, st.selected_day);
        let tod = cur == (st.today_year, st.today_month, st.today_day);
        let key = format!("{:04}-{:02}-{:02}", st.view_year, st.view_month, day);
        let dot = vm.agenda_notes.get(&key).is_some_and(|v| !v.is_empty())
            || vm.agenda_entries.iter().any(|e| e.date_iso == key);

        let (cx, cy, rad) = (cr.center_x(), cr.center_y(), 11.5);
        if sel {
            u.0.painter
                .fill_radial_glow(cx, cy, 16.0, 16.0, t.accent_primary.with_alpha(0.24));
            u.0.painter
                .fill_circle(cx, cy, rad, t.accent_primary.with_alpha(0.22));
            u.0.painter
                .stroke_circle(cx, cy, rad, t.accent_primary.with_alpha(0.62), 1.1, false);
        } else if tod {
            u.0.painter
                .fill_circle(cx, cy, rad, t.accent_primary.with_alpha(0.08));
            u.0.painter
                .stroke_circle(cx, cy, rad, t.accent_primary.with_alpha(0.42), 1.0, false);
        } else if u.0.hovered == Some(nid) {
            u.0.painter.fill_circle(cx, cy, rad, t.control_hover);
        }

        let ink = if sel {
            t.text_primary
        } else if tod {
            t.accent_primary
        } else {
            t.text_primary.with_alpha(0.92)
        };
        let tr = rf(cr.x, cr.y - pick(dot, 1.0, 0.0), cr.w, cr.h);
        u.tc(tr, &day.to_string(), R::ControlNumeric, ink);
        if dot {
            let dy = cr.bottom() - 2.2;
            u.0.painter
                .fill_radial_glow(cx, dy, 3.8, 3.8, t.accent_primary.with_alpha(0.42));
            u.0.painter
                .fill_circle(cx, dy, 1.6, t.accent_primary.lerp(Color::WHITE, 0.25));
        }
        let name = format!("{day} {}", turkish_month_name(st.view_month));
        u.btn_node(nid, cr, name, sel, None);
    }
}

fn draw_picker_grid(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &CalendarFlyoutState,
    vm: &ShellViewModel,
    years: bool,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let (tw, th) = ((r.w - 21.0) / 4.0, (r.h - 22.0) / 3.0);
    for i in 0..12usize {
        let (cx, cy) = ((i % 4) as f32 * (tw + 7.0), (i / 4) as f32 * (th + 7.0));
        let tr = rf(r.x + cx, r.y + 4.0 + cy, tw, th);
        let (nid, lbl, active, cur, pfx) = if years {
            let y = st.year_grid_start + i as i32;
            let (id, s, p) = (
                NodeId(NODE_CAL_YEAR_BASE + i as u64),
                y.to_string(),
                format!("{y:04}-"),
            );
            (id, s, y == st.view_year, y == st.today_year, p)
        } else {
            let m = i as u32 + 1;
            let c = st.view_year == st.today_year && m == st.today_month;
            let p = format!("{:04}-{:02}-", st.view_year, m);
            let id = NodeId(NODE_CAL_MONTH_BASE + u64::from(m));
            (id, turkish_month_short(m).into(), m == st.view_month, c, p)
        };
        let dot = vm
            .agenda_notes
            .iter()
            .any(|(k, v)| k.starts_with(&pfx) && !v.is_empty());
        let hov = u.0.hovered == Some(nid);
        if active {
            u.0.painter
                .fill_rounded_rect(tr, 11.0, t.accent_primary.with_alpha(0.18));
            if !t.is_high_contrast {
                let hi = Color::WHITE.with_alpha(pick(is_light, 0.45, 0.12));
                u.0.painter
                    .fill_rect(rf(tr.x + 10.0, tr.y + 0.6, tr.w - 20.0, 0.8), hi);
            }
            u.0.painter.stroke_rounded_rect(
                tr,
                11.0,
                t.accent_primary.with_alpha(0.48),
                1.0,
                false,
            );
        } else {
            let bg = if hov {
                t.control_hover
            } else {
                t.surface_recessed.with_alpha(0.40)
            };
            u.0.painter.fill_rounded_rect(tr, 11.0, bg);
            let bd = if cur {
                t.accent_primary.with_alpha(0.36)
            } else {
                t.border_subtle.with_alpha(0.30)
            };
            u.0.painter.stroke_rounded_rect(tr, 11.0, bd, 0.85, false);
        }
        let ink = if active {
            t.text_primary
        } else if cur {
            t.accent_primary
        } else {
            t.text_primary.with_alpha(0.88)
        };
        u.tc(tr, &lbl, R::RowTitle, ink);
        if dot {
            let dy = tr.bottom() - 7.0;
            u.0.painter.fill_radial_glow(
                tr.center_x(),
                dy,
                4.0,
                4.0,
                t.accent_primary.with_alpha(0.40),
            );
            u.0.painter.fill_circle(
                tr.center_x(),
                dy,
                1.8,
                t.accent_primary.lerp(Color::WHITE, 0.22),
            );
        }
        u.btn_node(nid, tr, lbl, active, None);
    }
}

fn draw_agenda_section(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &CalendarFlyoutState,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    u.hline(r.x, r.y, r.right());
    let key = st.selected_date_key();
    let notes = vm.agenda_notes.get(&key).map(Vec::as_slice).unwrap_or(&[]);
    let (hdr, cnt) = (
        format!("{key} · AJANDA NOTLARI"),
        format!("{} not", notes.len()),
    );
    u.tl(
        rf(r.x, r.y + 5.0, r.w - 60.0, 15.0),
        &hdr,
        R::SectionKicker,
        t.text_secondary,
    );
    u.tr(
        rf(r.right() - 56.0, r.y + 5.0, 56.0, 15.0),
        &cnt,
        R::ControlNumeric,
        t.text_muted,
    );

    let foc = st.focused_field == CalendarFocusField::Agenda;
    let ir = rf(r.x, r.y + 23.0, r.w - 72.0, 28.0);
    draw_quiet_pill_input(
        u,
        NODE_CAL_AGENDA_INPUT,
        ir,
        &st.agenda_input,
        foc,
        "Ajanda notu",
    );
    let sr = rf(r.right() - 64.0, r.y + 23.0, 64.0, 28.0);
    draw_tonal_pill(
        u,
        NODE_CAL_AGENDA_SAVE,
        sr,
        "Kaydet",
        None,
        true,
        R::ChipPrimary,
    );

    if notes.is_empty() {
        let er = rf(r.x + 2.0, r.y + 60.0, r.w - 4.0, 20.0);
        u.tl(
            er,
            "Bu gün için henüz ajanda notu yok.",
            R::Caption,
            t.text_muted,
        );
        return;
    }
    for (i, note) in notes.iter().take(2).enumerate() {
        let row = rf(r.x, r.y + 56.0 + i as f32 * 25.0, r.w, 24.0);
        u.0.painter.fill_radial_glow(
            row.x + 6.0,
            row.center_y(),
            4.5,
            4.5,
            t.accent_primary.with_alpha(0.32),
        );
        u.0.painter
            .fill_circle(row.x + 6.0, row.center_y(), 2.1, t.accent_primary);
        let nr = rf(row.x + 15.0, row.y, row.w - 42.0, row.h);
        u.tl(nr, note, R::Caption, t.text_primary);
        let xr = rf(row.right() - 22.0, row.y + 2.0, 20.0, 20.0);
        u.del_x(NodeId(NODE_CAL_AGENDA_DEL_BASE + i as u64), xr, "Notu sil");
    }
}

fn draw_tasks_section(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &CalendarFlyoutState,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    u.hline(r.x, r.y, r.right());
    let open_n = vm.todos.iter().filter(|x| !x.done).count();
    let hdr = format!("GÖREVLER ({open_n} AÇIK)");
    u.tl(
        rf(r.x, r.y + 6.0, r.w - 134.0, 18.0),
        &hdr,
        R::SectionKicker,
        t.text_secondary,
    );

    let (ct, cd) = if vm.countdown_title.trim().is_empty() {
        (
            "Yeni Yıl",
            default_new_year_days_left(st.today_year, st.today_month, st.today_day),
        )
    } else {
        (vm.countdown_title.trim(), vm.countdown_days_left.max(0))
    };
    let br = rf(r.right() - 122.0, r.y + 5.0, 122.0, 20.0);
    u.0.painter
        .fill_rounded_rect(br, 10.0, t.surface_elevated.with_alpha(0.38));
    u.0.painter
        .stroke_rounded_rect(br, 10.0, t.border_subtle.with_alpha(0.38), 0.85, false);
    u.0.painter.fill_circle(
        br.x + 10.0,
        br.center_y(),
        2.2,
        t.accent_primary.with_alpha(0.85),
    );
    let cd_lbl = format!("{ct}: {cd} gün");
    u.tc(
        rf(br.x + 14.0, br.y, br.w - 18.0, br.h),
        &cd_lbl,
        R::ChipSecondary,
        t.text_secondary,
    );

    let foc = st.focused_field == CalendarFocusField::Todo;
    let ir = rf(r.x, r.y + 29.0, r.w - 36.0, 28.0);
    draw_quiet_pill_input(
        u,
        NODE_CAL_TODO_INPUT,
        ir,
        &st.todo_input,
        foc,
        "Hızlı görev ekle",
    );
    let ar = rf(r.right() - 28.0, r.y + 29.0, 28.0, 28.0);
    draw_tonal_pill(
        u,
        NODE_CAL_TODO_ADD,
        ar,
        "",
        Some(I::Plus),
        true,
        R::RowTitle,
    );

    if vm.todos.is_empty() {
        let er = rf(r.x + 2.0, r.y + 66.0, r.w - 4.0, 20.0);
        let msg = "Hızlı görev eklemek için yazın ve + tuşuna basın.";
        u.tl(er, msg, R::Caption, t.text_muted);
        return;
    }
    let z = u.0.z_index;
    for (i, todo) in vm.todos.iter().take(3).enumerate() {
        let ty = r.y + 62.0 + i as f32 * 23.0;
        if ty + 21.0 > r.bottom() {
            break;
        }
        let row = rf(r.x, ty, r.w - 26.0, 21.0);
        let tid = NodeId(NODE_CAL_TODO_TOGGLE_BASE + i as u64);
        if u.0.hovered == Some(tid) {
            u.0.painter.fill_rounded_rect(row, 6.0, t.control_hover);
        }
        // Sleek circular Apple Reminders style checkbox.
        let chk = rf(row.x + 2.0, row.center_y() - 7.0, 14.0, 14.0);
        if todo.done {
            u.0.painter.fill_circle(
                chk.center_x(),
                chk.center_y(),
                7.0,
                t.accent_primary.with_alpha(0.22),
            );
            u.0.painter.stroke_circle(
                chk.center_x(),
                chk.center_y(),
                7.0,
                t.accent_primary.with_alpha(0.72),
                1.0,
                false,
            );
            u.ico(
                I::Check,
                chk.center_x(),
                chk.center_y(),
                8.5,
                t.accent_primary.lerp(t.text_primary, 0.32),
            );
        } else {
            u.0.painter.stroke_circle(
                chk.center_x(),
                chk.center_y(),
                6.5,
                t.border_strong.with_alpha(0.52),
                1.1,
                false,
            );
        }
        let tr = rf(chk.right() + 9.0, row.y, row.w - 25.0, row.h);
        u.tl(
            tr,
            &todo.text,
            R::Caption,
            pick(todo.done, t.text_muted, t.text_primary),
        );
        let st_a = A11yState {
            checked: todo.done,
            ..Default::default()
        };
        let a11y = A11yNode::new(A11yRole::ToggleButton, todo.text.clone(), 0).with_state(st_a);
        u.push(tid, row, z, HitAction::Toggle(tid.0), a11y, None);
        let xr = rf(r.right() - 22.0, ty + 1.0, 20.0, 20.0);
        u.del_x(NodeId(NODE_CAL_TODO_DEL_BASE + i as u64), xr, "Görevi sil");
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use aurora_core::{Color, TodoItem};
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{render_offscreen_to_png, GpuContext, LayoutFrame, TextAlign};

    use super::*;
    use crate::actions::UiAction;

    #[test]
    fn calendar_state_cycles_days_months_years_today_and_turkish_notes_todos() {
        let vm = ShellViewModel {
            todos: vec![TodoItem {
                id: "t-1".into(),
                text: "Özet raporu gönder".into(),
                done: false,
            }],
            ..Default::default()
        };
        let mut st = CalendarFlyoutState::new(2026, 12, 28, 28);
        assert_eq!(st.today_header_label(), "28 Aralık · Pazartesi");
        assert_eq!(st.selected_date_key(), "2026-12-28");
        assert_eq!(st.mode, CalendarViewMode::Days);

        assert_eq!(st.handle_node_click(NODE_CAL_HEADER_MODE, &vm), None);
        assert_eq!(st.mode, CalendarViewMode::Months);
        assert_eq!(st.handle_node_click(NODE_CAL_HEADER_MODE, &vm), None);
        assert_eq!(st.mode, CalendarViewMode::Years);
        assert_eq!(st.year_grid_start, 2020);

        assert_eq!(st.handle_node_click(NODE_CAL_NEXT, &vm), None);
        assert_eq!(st.year_grid_start, 2032);
        assert_eq!(st.handle_node_click(NODE_CAL_PREV, &vm), None);
        assert_eq!(st.year_grid_start, 2020);

        assert_eq!(
            st.handle_node_click(NodeId(NODE_CAL_YEAR_BASE + 8), &vm),
            None
        );
        assert_eq!(st.view_year, 2028);
        assert_eq!(st.mode, CalendarViewMode::Months);
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CAL_MONTH_BASE + 3), &vm),
            None
        );
        assert_eq!(st.view_month, 3);
        assert_eq!(st.mode, CalendarViewMode::Days);

        assert_eq!(
            st.handle_node_click(NodeId(NODE_CAL_DAY_BASE + 15), &vm),
            Some(UiAction::SelectCalendarDay {
                year: 2028,
                month: 3,
                day: 15
            })
        );
        assert_eq!(st.selected_date_key(), "2028-03-15");

        assert_eq!(
            st.handle_node_click(NODE_CAL_TODAY, &vm),
            Some(UiAction::SelectCalendarDay {
                year: 2026,
                month: 12,
                day: 28
            })
        );
        assert_eq!(st.selected_date_key(), "2026-12-28");

        assert_eq!(st.handle_node_click(NODE_CAL_AGENDA_INPUT, &vm), None);
        assert!(st.has_text_focus());
        for ch in "Öğle yemeği · Şişli".chars() {
            assert!(st.handle_char(ch));
        }
        assert_eq!(
            st.handle_key_down(0x0D, false),
            Some(UiAction::AddAgendaNote {
                date_key: "2026-12-28".into(),
                text: "Öğle yemeği · Şişli".into()
            })
        );
        assert!(!st.has_text_focus());

        assert_eq!(st.handle_node_click(NODE_CAL_TODO_INPUT, &vm), None);
        for ch in "Çiçek sulanacak".chars() {
            assert!(st.handle_char(ch));
        }
        assert_eq!(
            st.handle_node_click(NODE_CAL_TODO_ADD, &vm),
            Some(UiAction::AddQuickTodo {
                text: "Çiçek sulanacak".into()
            })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CAL_TODO_TOGGLE_BASE), &vm),
            Some(UiAction::ToggleQuickTodo { id: "t-1".into() })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CAL_TODO_DEL_BASE), &vm),
            Some(UiAction::DeleteQuickTodo { id: "t-1".into() })
        );
        assert_eq!(
            st.handle_node_click(NODE_CAL_POMO_TOGGLE, &vm),
            Some(UiAction::PomodoroToggle)
        );
        assert_eq!(
            st.handle_node_click(NODE_CAL_POMO_DURATION, &vm),
            Some(UiAction::PomodoroCycleDuration)
        );
        assert_eq!(
            st.handle_node_click(NODE_CAL_POMO_RESET, &vm),
            Some(UiAction::PomodoroReset)
        );
    }

    #[test]
    fn golden_ui_calendar_agenda_150dpi() {
        let gpu = GpuContext::new()
            .or_else(|_| GpuContext::new_warp())
            .expect("GPU context");
        let (dpi, scale) = (144.0_f32, 1.5_f32);
        let (cw, ch) = CALENDAR_AGENDA_SIZE_DIP;
        let (canvas_w, canvas_h) = (cw * 3.0 + 96.0, ch + 84.0);
        let (w_px, h_px) = (
            (canvas_w * scale).round() as u32,
            (canvas_h * scale).round() as u32,
        );

        let mut agenda_notes = BTreeMap::new();
        agenda_notes.insert(
            "2026-12-28".into(),
            vec![
                "14:00 · Aurora v9 sürüm toplantısı".into(),
                "18:30 · Akşam koşusu & İstanbul sahil".into(),
            ],
        );
        agenda_notes.insert("2026-12-12".into(), vec!["Tasarım incelemesi".into()]);
        agenda_notes.insert("2026-12-31".into(), vec!["Yılbaşı planı".into()]);
        let vm = ShellViewModel {
            pomodoro_label: "25:00".into(),
            pomodoro_minutes: 25,
            countdown_title: "Yeni Yıl".into(),
            countdown_days_left: 4,
            agenda_notes,
            todos: vec![
                TodoItem {
                    id: "todo-1".into(),
                    text: "Sunum slaytlarını güncelle".into(),
                    done: false,
                },
                TodoItem {
                    id: "todo-2".into(),
                    text: "Aurora Crystal v9 altın ekran görüntüleri".into(),
                    done: true,
                },
                TodoItem {
                    id: "todo-3".into(),
                    text: "Türkçe IME karakter testlerini tamamla".into(),
                    done: false,
                },
            ],
            ..Default::default()
        };

        let mut st_days = CalendarFlyoutState::new(2026, 12, 28, 28);
        st_days.focused_field = CalendarFocusField::Agenda;
        let mut st_months = CalendarFlyoutState::new(2026, 12, 28, 28);
        st_months.mode = CalendarViewMode::Months;
        let mut st_years = CalendarFlyoutState::new(2026, 12, 28, 28);
        st_years.mode = CalendarViewMode::Years;

        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut tc = TextLayoutCache::new();
        let out_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .map(|r| {
                r.join(".reports")
                    .join("golden")
                    .join("ui-calendar-agenda-150dpi.png")
            })
            .unwrap_or_else(|| PathBuf::from(".reports/golden/ui-calendar-agenda-150dpi.png"));

        render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
            p.fill_linear_gradient_rounded(rf(0.0, 0.0, w, h), 0.0, Color::from_hex("#081021"), Color::from_hex("#13233E"), true);
            p.fill_radial_glow(w * 0.22, h * 0.28, w * 0.35, h * 0.48, Color::from_hex("#0EA5E9").with_alpha(0.24));
            p.fill_radial_glow(w * 0.78, h * 0.32, w * 0.34, h * 0.48, Color::from_hex("#6366F1").with_alpha(0.22));
            p.draw_text_role(
                "Aurora v9 Pure Native · Interactive Calendar Flyout (Focus Timer · Gün / Ay / Yıl Seçici · Ajanda Notları · Hızlı Görevler · 150% DPI)",
                rf(24.0, 16.0, w - 48.0, 20.0), R::SectionKicker, theme.text_secondary, TextAlign::Left, true, false, scale, &mut tc,
            );
            let mut b = LayoutFrame::builder(1, 901, rf(0.0, 0.0, w, h), scale);
            render_calendar_agenda_interactive(p, rf(24.0, 52.0, cw, ch), &st_days, &vm, None, None, &theme, &focus, scale, &mut tc, &mut b);
            render_calendar_agenda_interactive(p, rf(48.0 + cw, 52.0, cw, ch), &st_months, &vm, None, None, &theme, &focus, scale, &mut tc, &mut b);
            render_calendar_agenda_interactive(p, rf(72.0 + cw * 2.0, 52.0, cw, ch), &st_years, &vm, None, None, &theme, &focus, scale, &mut tc, &mut b);
        })
        .expect("render calendar golden PNG");
        assert!(out_path.exists());
    }
}
