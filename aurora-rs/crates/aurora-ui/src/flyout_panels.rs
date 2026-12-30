//! Pure Native Notification History flyout panel, Calendar flyout state machine,
//! Turkish calendar date helpers, and backward-compatible Calendar panel entrypoints.

use aurora_core::{ShellRuntimePreferences, SystemToastNotification};
use aurora_design::{SurfaceRadii, ThemeSnapshot, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, NodeId, Painter, RectF,
    TextLayoutCache,
};
use chrono::{Datelike, NaiveDate};

use crate::actions::UiAction;
use crate::calendar_panel::render_calendar_agenda_interactive;
use crate::controls::ControlCtx;
use crate::focus::FocusManager;
use crate::ime_input::ImeTextInput;
pub use crate::menus::{
    render_system_tray_popover as render_system_tray, TrayRowHit, TRAY_ROW_HIT_TAG,
};
use crate::snapshot::{AgendaEntryView, ShellViewModel};
use crate::surface_material::{
    draw_icon_medallion, draw_popover_divider, paint_popover_shell, popover_card_fill,
    popover_danger_fill, popover_danger_ink, popover_hairline, popover_hover_fill,
};
use crate::tray_popover::{pick, rf, PanelUi};

pub const NODE_NOTIF_CLEAR_ALL: NodeId = NodeId(7_100);
pub const NODE_NOTIF_SEARCH: NodeId = NodeId(7_101);

pub const NODE_CAL_POMO_DURATION: NodeId = NodeId(8_001);
pub const NODE_CAL_POMO_TOGGLE: NodeId = NodeId(8_002);
pub const NODE_CAL_POMO_RESET: NodeId = NodeId(8_003);
pub const NODE_CAL_PREV: NodeId = NodeId(8_010);
pub const NODE_CAL_HEADER_MODE: NodeId = NodeId(8_011);
pub const NODE_CAL_TODAY: NodeId = NodeId(8_012);
pub const NODE_CAL_NEXT: NodeId = NodeId(8_013);
pub const NODE_CAL_DAY_BASE: u64 = 8_020;
pub const NODE_CAL_MONTH_BASE: u64 = 8_060;
pub const NODE_CAL_YEAR_BASE: u64 = 8_080;
pub const NODE_CAL_AGENDA_INPUT: NodeId = NodeId(8_100);
pub const NODE_CAL_AGENDA_SAVE: NodeId = NodeId(8_101);
pub const NODE_CAL_AGENDA_DEL_BASE: u64 = 8_110;
pub const NODE_CAL_TODO_INPUT: NodeId = NodeId(8_150);
pub const NODE_CAL_TODO_ADD: NodeId = NodeId(8_151);
pub const NODE_CAL_TODO_TOGGLE_BASE: u64 = 8_160;
pub const NODE_CAL_TODO_DEL_BASE: u64 = 8_180;

/// Active calendar grid granularity cycled by clicking the Month/Year header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarViewMode {
    #[default]
    Days,
    Months,
    Years,
}

/// Active inline Turkish UTF-8 text field inside the Calendar flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarFocusField {
    #[default]
    None,
    Agenda,
    Todo,
}

/// Interactive state for `FlyoutKind::CalendarAgenda` (`Days <-> Months <-> Years`, `Bugün`,
/// per-day Turkish agenda notes, and quick todos).
#[derive(Debug, Clone)]
pub struct CalendarFlyoutState {
    pub today_year: i32,
    pub today_month: u32,
    pub today_day: u32,
    pub view_year: i32,
    pub view_month: u32,
    pub selected_year: i32,
    pub selected_month: u32,
    pub selected_day: u32,
    pub mode: CalendarViewMode,
    pub year_grid_start: i32,
    pub agenda_input: ImeTextInput,
    pub todo_input: ImeTextInput,
    pub focused_field: CalendarFocusField,
}

impl Default for CalendarFlyoutState {
    fn default() -> Self {
        Self::new(2026, 12, 28, 28)
    }
}

impl CalendarFlyoutState {
    pub fn new(y: i32, m: u32, today: u32, sel: u32) -> Self {
        let mut st = Self {
            today_year: y,
            today_month: 1,
            today_day: 1,
            view_year: y,
            view_month: 1,
            selected_year: y,
            selected_month: 1,
            selected_day: 1,
            mode: CalendarViewMode::Days,
            year_grid_start: year_grid_base(y),
            agenda_input: ImeTextInput::new(""),
            todo_input: ImeTextInput::new("Hızlı görev ekle..."),
            focused_field: CalendarFocusField::None,
        };
        st.sync_from_open(y, m, today, sel);
        st
    }
    pub fn sync_from_open(&mut self, y: i32, m: u32, today: u32, sel: u32) {
        let m = m.clamp(1, 12);
        let lim = days_for_month(y, m);
        (self.today_year, self.today_month, self.today_day) = (y, m, today.clamp(1, lim));
        (self.view_year, self.view_month) = (y, m);
        (self.selected_year, self.selected_month, self.selected_day) = (y, m, sel.clamp(1, lim));
        self.mode = CalendarViewMode::Days;
        self.year_grid_start = year_grid_base(y);
        self.focused_field = CalendarFocusField::None;
        self.refresh_agenda_placeholder();
    }
    pub fn selected_date_key(&self) -> String {
        let (y, m, d) = (self.selected_year, self.selected_month, self.selected_day);
        format!("{y:04}-{m:02}-{d:02}")
    }
    pub fn today_header_label(&self) -> String {
        let m = turkish_month_name(self.today_month);
        let wd = turkish_weekday_name(self.today_year, self.today_month, self.today_day);
        format!("{} {m} · {wd}", self.today_day)
    }
    fn refresh_agenda_placeholder(&mut self) {
        self.agenda_input.placeholder = format!("{} ajanda notu...", self.selected_date_key());
    }
    pub fn cycle_view_mode(&mut self) {
        self.mode = match self.mode {
            CalendarViewMode::Days => CalendarViewMode::Months,
            CalendarViewMode::Months => {
                self.year_grid_start = year_grid_base(self.view_year);
                CalendarViewMode::Years
            }
            CalendarViewMode::Years => CalendarViewMode::Days,
        };
    }
    pub fn navigate_prev(&mut self) {
        self.step_nav(-1);
    }
    pub fn navigate_next(&mut self) {
        self.step_nav(1);
    }
    fn step_nav(&mut self, dir: i32) {
        match self.mode {
            CalendarViewMode::Days if dir < 0 => {
                (self.view_year, self.view_month) =
                    prev_year_month(self.view_year, self.view_month);
            }
            CalendarViewMode::Days => {
                (self.view_year, self.view_month) =
                    next_year_month(self.view_year, self.view_month);
            }
            CalendarViewMode::Months => self.view_year += dir,
            CalendarViewMode::Years => self.year_grid_start += dir * 12,
        }
    }
    pub fn jump_today(&mut self) -> UiAction {
        let (y, m, d) = (self.today_year, self.today_month, self.today_day);
        self.sync_from_open(y, m, d, d);
        UiAction::SelectCalendarDay {
            year: y,
            month: m,
            day: d,
        }
    }
    pub fn select_day(&mut self, day: u32) -> UiAction {
        let d = day.clamp(1, days_for_month(self.view_year, self.view_month));
        (self.selected_year, self.selected_month, self.selected_day) =
            (self.view_year, self.view_month, d);
        self.refresh_agenda_placeholder();
        let (year, month) = (self.view_year, self.view_month);
        UiAction::SelectCalendarDay {
            year,
            month,
            day: d,
        }
    }
    pub fn select_month(&mut self, m: u32) {
        (self.view_month, self.mode) = (m.clamp(1, 12), CalendarViewMode::Days);
    }
    pub fn select_year(&mut self, y: i32) {
        (self.view_year, self.mode) = (y, CalendarViewMode::Months);
    }
    pub fn has_text_focus(&self) -> bool {
        self.focused_field != CalendarFocusField::None
    }
    pub fn clear_text_focus(&mut self) {
        self.focused_field = CalendarFocusField::None;
    }
    pub fn active_input_mut(&mut self) -> Option<&mut ImeTextInput> {
        match self.focused_field {
            CalendarFocusField::Agenda => Some(&mut self.agenda_input),
            CalendarFocusField::Todo => Some(&mut self.todo_input),
            CalendarFocusField::None => None,
        }
    }
    pub fn handle_char(&mut self, ch: char) -> bool {
        self.active_input_mut().is_some_and(|i| i.on_char(ch))
    }
    pub fn handle_key_down(&mut self, vk: u32, ctrl: bool) -> Option<UiAction> {
        if !self.has_text_focus() {
            return None;
        }
        if vk == 0x0D {
            return match self.focused_field {
                CalendarFocusField::Agenda => self.submit_agenda_note(),
                CalendarFocusField::Todo => self.submit_quick_todo(),
                CalendarFocusField::None => None,
            };
        }
        if vk == 0x1B {
            self.clear_text_focus();
        } else if let Some(i) = self.active_input_mut() {
            let _ = i.on_key_down(vk as u16, ctrl, false);
        }
        None
    }
    pub fn submit_agenda_note(&mut self) -> Option<UiAction> {
        let text = self.agenda_input.text.trim().to_string();
        self.agenda_input.clear();
        self.clear_text_focus();
        let date_key = self.selected_date_key();
        (!text.is_empty()).then_some(UiAction::AddAgendaNote { date_key, text })
    }
    pub fn submit_quick_todo(&mut self) -> Option<UiAction> {
        let text = self.todo_input.text.trim().to_string();
        self.todo_input.clear();
        self.clear_text_focus();
        (!text.is_empty()).then_some(UiAction::AddQuickTodo { text })
    }
    pub fn handle_node_click(&mut self, nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
        if nid == NODE_CAL_AGENDA_INPUT || nid == NODE_CAL_TODO_INPUT {
            let is_ag = nid == NODE_CAL_AGENDA_INPUT;
            self.focused_field = pick(is_ag, CalendarFocusField::Agenda, CalendarFocusField::Todo);
            return None;
        }
        self.clear_text_focus();
        let id = nid.0;
        let todo = |b: u64| vm.todos.get((id - b) as usize).map(|t| t.id.clone());
        if nid == NODE_CAL_PREV {
            self.navigate_prev();
            return None;
        } else if nid == NODE_CAL_NEXT {
            self.navigate_next();
            return None;
        } else if nid == NODE_CAL_HEADER_MODE {
            self.cycle_view_mode();
            return None;
        } else if (NODE_CAL_MONTH_BASE + 1..=NODE_CAL_MONTH_BASE + 12).contains(&id) {
            self.select_month((id - NODE_CAL_MONTH_BASE) as u32);
            return None;
        } else if (NODE_CAL_YEAR_BASE..NODE_CAL_YEAR_BASE + 12).contains(&id) {
            self.select_year(self.year_grid_start + (id - NODE_CAL_YEAR_BASE) as i32);
            return None;
        }
        match nid {
            NODE_CAL_POMO_DURATION => Some(UiAction::PomodoroCycleDuration),
            NODE_CAL_POMO_TOGGLE => Some(UiAction::PomodoroToggle),
            NODE_CAL_POMO_RESET => Some(UiAction::PomodoroReset),
            NODE_CAL_TODAY => Some(self.jump_today()),
            NODE_CAL_AGENDA_SAVE => self.submit_agenda_note(),
            NODE_CAL_TODO_ADD => self.submit_quick_todo(),
            _ if (NODE_CAL_DAY_BASE + 1..=NODE_CAL_DAY_BASE + 31).contains(&id) => {
                Some(self.select_day((id - NODE_CAL_DAY_BASE) as u32))
            }
            _ if (NODE_CAL_AGENDA_DEL_BASE..NODE_CAL_AGENDA_DEL_BASE + 16).contains(&id) => {
                let date_key = self.selected_date_key();
                let index = (id - NODE_CAL_AGENDA_DEL_BASE) as usize;
                Some(UiAction::DeleteAgendaNote { date_key, index })
            }
            _ if (NODE_CAL_TODO_TOGGLE_BASE..NODE_CAL_TODO_TOGGLE_BASE + 16).contains(&id) => {
                todo(NODE_CAL_TODO_TOGGLE_BASE).map(|id| UiAction::ToggleQuickTodo { id })
            }
            _ if (NODE_CAL_TODO_DEL_BASE..NODE_CAL_TODO_DEL_BASE + 16).contains(&id) => {
                todo(NODE_CAL_TODO_DEL_BASE).map(|id| UiAction::DeleteQuickTodo { id })
            }
            _ => None,
        }
    }
}

/// Backward-compatible wrapper rendering the interactive Calendar & Agenda panel.
// Backward-compatible wrapper accepts calendar date fields, theme, DPI, cache, and layout builder.
#[allow(clippy::too_many_arguments)]
pub fn render_calendar_agenda_panel(
    p: &Painter<'_>,
    r: RectF,
    y: i32,
    m: u32,
    tod: u32,
    sel: u32,
    agenda: &[AgendaEntryView],
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let mut vm = ShellViewModel {
        agenda_entries: agenda.to_vec(),
        ..Default::default()
    };
    for ev in agenda {
        let line = format!("{} {}", ev.time_hhmm, ev.title).trim().to_string();
        vm.agenda_notes
            .entry(ev.date_iso.clone())
            .or_default()
            .push(line);
    }
    let (st, f) = (
        CalendarFlyoutState::new(y, m, tod, sel),
        FocusManager::new(),
    );
    render_calendar_agenda_interactive(p, r, &st, &vm, None, None, t, &f, dpi, tc, b);
}

/// Renders Notification History with live Turkish `ImeTextInput` search and per-app mute toggle.
// Public Direct2D entrypoint wires painter, search input, notification slice, focus, and builder.
#[allow(clippy::too_many_arguments)]
pub fn render_notifications_panel(
    p: &Painter<'_>,
    r: RectF,
    search: &ImeTextInput,
    notifs: &[SystemToastNotification],
    muted: &[String],
    hov: Option<NodeId>,
    prs: Option<NodeId>,
    t: &ThemeSnapshot,
    f: &FocusManager,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let mut ctx = ControlCtx {
        painter: p,
        theme: t,
        dpi_scale: dpi,
        text_cache: tc,
        frame: b,
        focus: f,
        hovered: hov,
        pressed: prs,
        clip: Some(r),
        z_index: 7,
    };
    let pr = ShellRuntimePreferences::default();
    render_notifications_ctx(&mut ctx, r, search, false, notifs, muted, &pr);
}

pub(crate) fn render_notifications_ctx(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    search: &ImeTextInput,
    focused: bool,
    notifs: &[SystemToastNotification],
    muted_apps: &[String],
    prefs: &ShellRuntimePreferences,
) {
    let t = ctx.theme;
    let radii = SurfaceRadii::for_flyout();
    paint_popover_shell(ctx.painter, r, radii.outer, t, prefs, ctx.frame);
    let mut u = PanelUi(ctx);

    draw_icon_medallion(
        u.0.painter,
        r.x + 26.0,
        r.y + 23.0,
        24.0,
        7.0,
        IconKind::Bell,
        13.0,
        true,
        false,
        t.accent_primary,
        t,
    );
    let hr = rf(r.x + 44.0, r.y + 12.0, r.w - 134.0, 22.0);
    u.tl(hr, "Bildirim Geçmişi", R::SectionTitle, t.text_primary);
    let clr = rf(r.right() - 84.0, r.y + 10.0, 70.0, 26.0);
    let clr_hov = u.0.hovered == Some(NODE_NOTIF_CLEAR_ALL);
    let clr_prs = u.0.pressed == Some(NODE_NOTIF_CLEAR_ALL);
    let clr_fill = if clr_hov || clr_prs {
        popover_danger_fill(t, clr_prs)
    } else {
        popover_card_fill(t, false)
    };
    u.0.painter.fill_rounded_rect(clr, 13.0, clr_fill);
    u.0.painter
        .stroke_rounded_rect(clr, 13.0, popover_hairline(t), 0.75, false);
    let clr_ink = if clr_hov || clr_prs {
        popover_danger_ink(t)
    } else {
        t.text_secondary
    };
    u.tc(clr, "Temizle", R::Control, clr_ink);
    u.btn_node(NODE_NOTIF_CLEAR_ALL, clr, "Temizle".into(), false, None);
    let sr = rf(r.x + 14.0, r.y + 44.0, r.w - 28.0, 32.0);
    let c = radii.control;
    u.input(NODE_NOTIF_SEARCH, sr, c, search, focused, "Bildirim ara");

    draw_popover_divider(
        u.0.painter,
        r.x + 14.0,
        78.0 + r.y,
        r.right() - 14.0,
        t,
        u.0.dpi_scale,
    );
    let q = aurora_core::normalize_tr(&search.text);
    let hit_q = |n: &&SystemToastNotification| {
        q.is_empty()
            || [&n.app_name, &n.title, &n.body]
                .iter()
                .any(|s| aurora_core::normalize_tr(s).contains(&q))
    };
    let filtered: Vec<_> = notifs.iter().filter(hit_q).take(5).collect();
    if filtered.is_empty() {
        let msg = pick(
            q.is_empty(),
            "Bildirim geçmişi boş",
            "Aramayla eşleşen bildirim yok",
        );
        draw_icon_medallion(
            u.0.painter,
            r.center_x(),
            r.center_y() + 6.0,
            34.0,
            10.0,
            IconKind::Bell,
            16.0,
            false,
            false,
            t.text_muted,
            t,
        );
        u.tc(
            rf(r.x + 20.0, r.center_y() + 30.0, r.w - 40.0, 20.0),
            msg,
            R::Caption,
            t.text_secondary,
        );
        return;
    }
    for (idx, n) in filtered.into_iter().enumerate() {
        let y = r.y + 86.0 + idx as f32 * 58.0;
        if y + 54.0 > r.bottom() - 8.0 {
            break;
        }
        let row = rf(r.x + 12.0, y, r.w - 24.0, 52.0);
        let b0 = 7_120 + idx as u64 * 2;
        let (nid, mid) = (NodeId(b0), NodeId(b0 + 1));
        let muted = muted_apps
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&n.app_name));
        let is_hov = u.0.hovered == Some(nid);
        let is_prs = u.0.pressed == Some(nid);
        u.0.painter.fill_rounded_rect(
            row,
            11.0,
            if is_prs {
                popover_hover_fill(t, true)
            } else {
                popover_card_fill(t, is_hov)
            },
        );
        u.0.painter
            .stroke_rounded_rect(row, 11.0, popover_hairline(t), 0.75, false);
        draw_icon_medallion(
            u.0.painter,
            row.x + 20.0,
            row.center_y(),
            26.0,
            8.0,
            pick(muted, IconKind::Mute, IconKind::Bell),
            13.0,
            !muted,
            false,
            pick(muted, t.state_warning, t.accent_primary),
            t,
        );
        let head = format!("{} · {}", n.app_name, n.title);
        let (tr, br) = (
            rf(row.x + 40.0, row.y + 7.0, row.w - 80.0, 18.0),
            rf(row.x + 40.0, row.y + 27.0, row.w - 80.0, 18.0),
        );
        u.tl(tr, &head, R::RowTitle, t.text_primary);
        u.tl(br, &n.body, R::Caption, t.text_secondary);
        let mr = rf(row.right() - 34.0, row.center_y() - 13.0, 26.0, 26.0);
        let m_hov = u.0.hovered == Some(mid);
        if m_hov || muted {
            u.0.painter.fill_rounded_rect(
                mr,
                13.0,
                if muted {
                    t.state_warning.with_alpha(0.14)
                } else {
                    popover_hover_fill(t, false)
                },
            );
        }
        let (ico, col) = pick(
            muted,
            (IconKind::Mute, t.state_warning),
            (IconKind::Bell, t.text_secondary),
        );
        u.ico(ico, mr.center_x(), mr.center_y(), 12.5, col);
        let a0 = A11yNode::new(A11yRole::ListItem, n.title.clone(), 0);
        let id_u = HitAction::Invoke(n.notification_id as u64);
        u.push(nid, row, 6, id_u, a0, None);
        let st = A11yState {
            checked: muted,
            ..Default::default()
        };
        let lbl = format!("{} sustur", n.app_name);
        let a1 = A11yNode::new(A11yRole::ToggleButton, lbl, 0).with_state(st);
        let mh = mr.outset(2.0, 2.0);
        u.push(mid, mh, 8, HitAction::Toggle(mid.0), a1, Some("Sustur"));
    }
}

pub(crate) fn turkish_month_name(m: u32) -> &'static str {
    const N: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    N[(m.clamp(1, 12) - 1) as usize]
}
pub(crate) fn turkish_month_short(m: u32) -> &'static str {
    const S: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    S[(m.clamp(1, 12) - 1) as usize]
}
pub(crate) fn turkish_weekday_name(y: i32, m: u32, d: u32) -> &'static str {
    const W: [&str; 7] = [
        "Pazartesi",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
    ];
    let idx = NaiveDate::from_ymd_opt(y, m.clamp(1, 12), d.clamp(1, 31))
        .map_or(0, |x| x.weekday().num_days_from_monday() as usize);
    W[idx.min(6)]
}
pub(crate) fn days_for_month(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}
pub(crate) fn first_weekday_monday_zero(y: i32, m: u32) -> u32 {
    NaiveDate::from_ymd_opt(y, m.clamp(1, 12), 1)
        .map(|d| d.weekday().num_days_from_monday())
        .unwrap_or(0)
}
pub(crate) fn prev_year_month(y: i32, m: u32) -> (i32, u32) {
    pick(m <= 1, (y - 1, 12), (y, m.saturating_sub(1)))
}
pub(crate) fn next_year_month(y: i32, m: u32) -> (i32, u32) {
    pick(m >= 12, (y + 1, 1), (y, m + 1))
}
pub(crate) fn year_grid_base(y: i32) -> i32 {
    2020 + (y - 2020).div_euclid(12) * 12
}
pub(crate) fn default_new_year_days_left(y: i32, m: u32, d: u32) -> i32 {
    let a = NaiveDate::from_ymd_opt(y, m.clamp(1, 12), d.clamp(1, 31));
    let b = NaiveDate::from_ymd_opt(y + 1, 1, 1);
    a.zip(b)
        .map_or(0, |(a, b)| (b - a).num_days().max(0) as i32)
}
