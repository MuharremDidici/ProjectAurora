//! Pure state, Turkish/English month tables, civil-calendar helpers, and single-source-of-truth
//! layout geometry for the interactive Desktop Calendar Widget (`widgets_calendar.rs`).

use aurora_render::RectF;

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_input::{DesktopCanvasEvent, DesktopWidgetAction};

pub const TURKISH_MONTHS_SHORT: [&str; 12] = [
    "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
];

pub const TURKISH_MONTHS_FULL: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];

pub const ENGLISH_MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub const ENGLISH_MONTHS_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Interactive view mode for the Desktop Calendar widget header & body grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum DesktopCalendarViewMode {
    #[default]
    Days,
    Months,
    Years,
}

impl DesktopCalendarViewMode {
    /// Cycles `Days -> Months -> Years -> Days`.
    pub const fn cycle(self) -> Self {
        match self {
            Self::Days => Self::Months,
            Self::Months => Self::Years,
            Self::Years => Self::Days,
        }
    }
}

/// Interactive calendar picker & per-day note state stored on [`DesktopCanvas`].
#[derive(Debug, Clone)]
pub(crate) struct DesktopCalendarState {
    pub view_mode: DesktopCalendarViewMode,
    pub agenda_day: u8,
    pub synced_year: i32,
    pub synced_month: u8,
    pub synced: bool,
    pub override_ym: Option<(i32, u8)>,
    pub year_grid_start: i32,
    pub selected_day: Option<u8>,
    pub agenda_draft: String,
}

impl Default for DesktopCalendarState {
    fn default() -> Self {
        Self {
            view_mode: DesktopCalendarViewMode::Days,
            agenda_day: 28,
            synced_year: 2026,
            synced_month: 12,
            synced: false,
            override_ym: None,
            year_grid_start: 2020,
            selected_day: None,
            agenda_draft: String::new(),
        }
    }
}

impl DesktopCalendarState {
    pub fn active_ym(&self) -> (i32, u8) {
        self.override_ym
            .unwrap_or((self.synced_year, self.synced_month))
    }

    pub fn effective_display_ym(&self, data: &WidgetDataSnapshot) -> (i32, u8) {
        if let Some(ym) = self.override_ym {
            return ym;
        }
        if self.synced {
            return (self.synced_year, self.synced_month);
        }
        snapshot_ym(data)
    }

    pub fn is_default_month(&self) -> bool {
        self.override_ym.is_none()
    }

    pub fn selected_date_key(&self) -> String {
        let (y, m) = self.active_ym();
        let max_d = calendar_days_in_month(y, m);
        let d = self.selected_day.unwrap_or(self.agenda_day).clamp(1, max_d);
        format_date_key(y, m, d)
    }

    pub fn sync_snapshot(&mut self, data: &WidgetDataSnapshot) {
        let snap_ym = snapshot_ym(data);
        if data.agenda_day > 0 {
            self.agenda_day = data.agenda_day.clamp(1, 31);
        }
        if !self.synced {
            self.synced_year = snap_ym.0;
            self.synced_month = snap_ym.1;
            self.year_grid_start = decade_start_for_year(snap_ym.0);
            self.synced = true;
        } else if (self.synced_year, self.synced_month) != snap_ym {
            self.synced_year = snap_ym.0;
            self.synced_month = snap_ym.1;
            self.override_ym = None;
            self.year_grid_start = decade_start_for_year(snap_ym.0);
        }
    }

    pub fn cycle_view_mode(&mut self) {
        self.view_mode = self.view_mode.cycle();
        if self.view_mode == DesktopCalendarViewMode::Years {
            let (y, _) = self.active_ym();
            self.year_grid_start = decade_start_for_year(y);
        }
    }

    pub fn select_month(&mut self, month: u8) {
        let (y, _) = self.active_ym();
        let m = month.clamp(1, 12);
        self.override_ym = if (y, m) == (self.synced_year, self.synced_month) {
            None
        } else {
            Some((y, m))
        };
        self.selected_day = None;
        self.view_mode = DesktopCalendarViewMode::Days;
    }

    pub fn select_year(&mut self, year: i32) {
        let (_, m) = self.active_ym();
        self.override_ym = if (year, m) == (self.synced_year, self.synced_month) {
            None
        } else {
            Some((year, m))
        };
        self.selected_day = None;
        self.view_mode = DesktopCalendarViewMode::Months;
    }

    pub fn apply_nav(&mut self, dir: i32) -> DesktopCanvasEvent {
        let step = dir.signum();
        match self.view_mode {
            DesktopCalendarViewMode::Years => {
                self.year_grid_start = self.year_grid_start.saturating_add(step * 10);
                DesktopCanvasEvent::Redraw
            }
            DesktopCalendarViewMode::Months => {
                let (y, m) = self.active_ym();
                let ny = (y + step).clamp(1900, 2200);
                self.override_ym = if (ny, m) == (self.synced_year, self.synced_month) {
                    None
                } else {
                    Some((ny, m))
                };
                self.selected_day = None;
                DesktopCanvasEvent::Redraw
            }
            DesktopCalendarViewMode::Days => {
                self.selected_day = None;
                if let Some((y, m)) = self.override_ym {
                    let total = y * 12 + i32::from(m - 1) + step;
                    let ny = total.div_euclid(12).clamp(1900, 2200);
                    let nm = (total.rem_euclid(12) + 1) as u8;
                    self.override_ym = if (ny, nm) == (self.synced_year, self.synced_month) {
                        None
                    } else {
                        Some((ny, nm))
                    };
                    DesktopCanvasEvent::Redraw
                } else if step < 0 {
                    DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarPrevMonth)
                } else {
                    DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarNextMonth)
                }
            }
        }
    }

    pub fn handle_hit(&mut self, hit: CalendarHit) -> DesktopCanvasEvent {
        match hit {
            CalendarHit::SelectDay(day) => {
                self.selected_day = Some(day);
                DesktopCanvasEvent::Redraw
            }
            CalendarHit::CycleView => {
                self.cycle_view_mode();
                DesktopCanvasEvent::Redraw
            }
            CalendarHit::Nav(dir) => self.apply_nav(dir),
            CalendarHit::PickMonth(month) => {
                self.select_month(month);
                DesktopCanvasEvent::Redraw
            }
            CalendarHit::PickYear(year) => {
                self.select_year(year);
                DesktopCanvasEvent::Redraw
            }
        }
    }
}

/// Interactive calendar click outcome handled directly by [`DesktopCalendarState::handle_hit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalendarHit {
    SelectDay(u8),
    CycleView,
    Nav(i32),
    PickMonth(u8),
    PickYear(i32),
}

pub(crate) fn snapshot_ym(data: &WidgetDataSnapshot) -> (i32, u8) {
    let year = if data.agenda_year > 0 {
        data.agenda_year
    } else {
        2026
    };
    (year, parse_month_1_to_12(&data.agenda_month_tr))
}

pub(crate) fn decade_start_for_year(year: i32) -> i32 {
    year.div_euclid(10) * 10
}

pub(crate) fn format_date_key(year: i32, month: u8, day: u8) -> String {
    format!(
        "{year:04}-{:02}-{:02}",
        month.clamp(1, 12),
        day.clamp(1, 31)
    )
}

pub(crate) fn calendar_days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 30,
    }
}

pub(crate) fn month_full_name(month: u8, locale_tr: bool) -> &'static str {
    let idx = usize::from(month.clamp(1, 12) - 1);
    if locale_tr {
        TURKISH_MONTHS_FULL[idx]
    } else {
        ENGLISH_MONTHS_FULL[idx]
    }
}

/// Parses full or abbreviated Turkish / English month labels into `1..=12` (defaults to `12`).
pub(crate) fn parse_month_1_to_12(raw: &str) -> u8 {
    let trimmed = raw.trim();
    for (idx, (&tr_full, &tr_short)) in TURKISH_MONTHS_FULL
        .iter()
        .zip(TURKISH_MONTHS_SHORT.iter())
        .enumerate()
    {
        if trimmed == tr_full || trimmed == tr_short {
            return (idx + 1) as u8;
        }
    }
    let lower = trimmed.to_lowercase();
    for idx in 0..12 {
        if lower == TURKISH_MONTHS_FULL[idx].to_lowercase()
            || lower == TURKISH_MONTHS_SHORT[idx].to_lowercase()
            || lower == ENGLISH_MONTHS_FULL[idx].to_lowercase()
            || lower == ENGLISH_MONTHS_SHORT[idx].to_lowercase()
        {
            return (idx + 1) as u8;
        }
    }
    trimmed
        .parse::<u8>()
        .ok()
        .filter(|m| (1..=12).contains(m))
        .unwrap_or(12)
}

pub(crate) fn calendar_header_rect(inner: RectF) -> RectF {
    RectF::new(inner.x, inner.y - 2.0, (inner.w - 54.0).max(80.0), 22.0)
}

pub(crate) fn calendar_prev_rect(inner: RectF) -> RectF {
    RectF::new(inner.right() - 48.0, inner.y - 2.0, 22.0, 22.0)
}

pub(crate) fn calendar_next_rect(inner: RectF) -> RectF {
    RectF::new(inner.right() - 22.0, inner.y - 2.0, 22.0, 22.0)
}

pub(crate) fn calendar_grid_start_day(agenda_day: u8, is_default_month: bool) -> u8 {
    if is_default_month {
        agenda_day.saturating_sub(6).max(1)
    } else {
        1
    }
}

pub(crate) fn calendar_day_cell_rect(body: RectF, idx: u8) -> RectF {
    let cw = body.w / 7.0;
    RectF::new(
        body.x + f32::from(idx % 7) * cw,
        body.y + 18.0 + f32::from(idx / 7) * 24.0,
        cw,
        22.0,
    )
}

pub(crate) fn calendar_picker_tile_rect(body: RectF, idx: u8) -> RectF {
    let gap = 6.0_f32;
    let pad_top = 4.0_f32;
    let avail_h = (body.h - pad_top - 4.0).max(72.0);
    let tw = ((body.w - gap * 3.0) / 4.0).max(36.0);
    let th = ((avail_h - gap * 2.0) / 3.0).clamp(22.0, 44.0);
    RectF::new(
        body.x + f32::from(idx % 4) * (tw + gap),
        body.y + pad_top + f32::from(idx / 4) * (th + gap),
        tw,
        th,
    )
}

pub(crate) fn calendar_agenda_input_rect(body: RectF) -> RectF {
    let h = 24.0_f32.min(body.h.max(20.0));
    RectF::new(body.x, body.bottom() - h, body.w, h)
}
