//! Inline Turkish UTF-8 text editing state & keyboard controller for Normal-Mode
//! Desktop Widgets (`notes`, `todo`, `countdown`, `calendar` agenda notes), plus pure-safe
//! civil date shifting.

use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_input::{DesktopCanvasEvent, DesktopWidgetAction};
use crate::desktop::widgets_calendar_state::DesktopCalendarViewMode;

const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_DELETE: u32 = 0x2E;

const MAX_NOTES_CHARS: usize = 1200;
const MAX_TODO_CHARS: usize = 120;
const MAX_COUNTDOWN_TITLE_CHARS: usize = 64;
const MAX_AGENDA_NOTE_CHARS: usize = 160;

/// Editable inline text field inside a Desktop Widget card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopTextField {
    NotesBody,
    NewTodoDraft,
    CountdownTitle,
    CalendarAgendaNote,
}

/// Active inline text-editing focus target on [`DesktopCanvas`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopTextFocus {
    pub widget_id: String,
    pub field: DesktopTextField,
}

fn pop_last_word(buf: &mut String) {
    while buf.ends_with(' ') || buf.ends_with('\t') {
        buf.pop();
    }
    while let Some(c) = buf.chars().last() {
        if c.is_whitespace() {
            break;
        }
        buf.pop();
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Pure safe civil-calendar `YYYY-MM-DD` date shifter (no panics, handles month/year/leap rollovers).
pub(crate) fn shift_iso_date(date: &str, delta_days: i32) -> Option<String> {
    let mut parts = date.trim().split('-');
    let mut year: i32 = parts.next()?.parse().ok()?;
    let mut month: u32 = parts.next()?.parse().ok()?;
    let mut day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let steps = delta_days.clamp(-3650, 3650);
    if steps > 0 {
        for _ in 0..steps {
            day += 1;
            let dim = days_in_month(year, month);
            if day > dim {
                day = 1;
                month += 1;
                if month > 12 {
                    month = 1;
                    year += 1;
                }
            }
        }
    } else if steps < 0 {
        for _ in 0..steps.unsigned_abs() {
            if day > 1 {
                day -= 1;
            } else {
                if month > 1 {
                    month -= 1;
                } else {
                    month = 12;
                    year -= 1;
                }
                day = days_in_month(year, month);
            }
        }
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

impl DesktopCanvas {
    /// Returns `true` when an inline Desktop Widget text field (`NotesBody`, `NewTodoDraft`,
    /// or `CountdownTitle`) currently holds keyboard focus.
    pub fn has_text_focus(&self) -> bool {
        self.interaction.text_focus.is_some()
    }

    /// Returns the active [`DesktopTextFocus`], if any.
    pub fn text_focus(&self) -> Option<&DesktopTextFocus> {
        self.interaction.text_focus.as_ref()
    }

    /// Returns the live inline Todo input draft string.
    pub fn active_todo_draft(&self) -> &str {
        &self.interaction.todo_draft
    }

    /// Returns the currently highlighted Calendar day number, if selected by the user.
    pub fn selected_calendar_day(&self) -> Option<u8> {
        self.interaction.calendar.selected_day
    }

    /// Returns the active Desktop Calendar picker mode (`Days`, `Months`, or `Years`).
    pub fn calendar_view_mode(&self) -> DesktopCalendarViewMode {
        self.interaction.calendar.view_mode
    }

    /// Returns the currently displayed `(year, month_1_to_12)` on the Desktop Calendar widget.
    pub fn active_calendar_year_month(&self) -> (i32, u8) {
        self.interaction.calendar.active_ym()
    }

    /// Returns the starting year of the 12-year Desktop Calendar picker grid.
    pub fn calendar_year_grid_start(&self) -> i32 {
        self.interaction.calendar.year_grid_start
    }

    /// Returns the active `"YYYY-MM-DD"` date key for Desktop Calendar agenda notes.
    pub fn selected_calendar_date_key(&self) -> String {
        self.interaction.calendar.selected_date_key()
    }

    /// Returns the live inline Desktop Calendar `"Ajanda notu..."` draft string.
    pub fn active_calendar_agenda_draft(&self) -> &str {
        &self.interaction.calendar.agenda_draft
    }

    /// Clears active inline text focus, committing Notes or Countdown title changes cleanly.
    pub fn clear_text_focus(&mut self) -> DesktopCanvasEvent {
        let Some(focus) = self.interaction.text_focus.take() else {
            return DesktopCanvasEvent::None;
        };
        match focus.field {
            DesktopTextField::NotesBody => {
                let text = self
                    .widgets
                    .iter()
                    .find(|w| w.id == focus.widget_id)
                    .and_then(|w| w.note_text.clone())
                    .unwrap_or_else(|| self.interaction.notes_draft.clone());
                self.interaction.notes_draft = text.clone();
                DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(text))
            }
            DesktopTextField::NewTodoDraft | DesktopTextField::CalendarAgendaNote => {
                DesktopCanvasEvent::Redraw
            }
            DesktopTextField::CountdownTitle => {
                let trimmed = self.interaction.countdown_title_draft.trim().to_string();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.countdown_title = (!trimmed.is_empty()).then(|| trimmed.clone());
                }
                if trimmed.is_empty() {
                    DesktopCanvasEvent::Redraw
                } else {
                    DesktopCanvasEvent::Action(DesktopWidgetAction::SetCountdownTitle(trimmed))
                }
            }
        }
    }

    /// Focuses an inline editable text field on a Desktop Widget card in Normal Mode.
    pub(crate) fn focus_text_field(&mut self, widget_id: &str, field: DesktopTextField) {
        if let Some(inst) = self.widgets.iter_mut().find(|w| w.id == widget_id) {
            match field {
                DesktopTextField::NotesBody => {
                    let seed = inst
                        .note_text
                        .clone()
                        .unwrap_or_else(|| self.interaction.scratchpad_fallback.clone());
                    inst.note_text = Some(seed.clone());
                    self.interaction.notes_draft = seed;
                }
                DesktopTextField::NewTodoDraft | DesktopTextField::CalendarAgendaNote => {}
                DesktopTextField::CountdownTitle => {
                    let seed = inst
                        .countdown_title
                        .clone()
                        .unwrap_or_else(|| self.interaction.countdown_title_fallback.clone());
                    inst.countdown_title = Some(seed.clone());
                    self.interaction.countdown_title_draft = seed;
                }
            }
        }
        self.interaction.text_focus = Some(DesktopTextFocus {
            widget_id: widget_id.to_string(),
            field,
        });
    }

    /// Handles a Win32 `WM_CHAR` Unicode scalar (preserving full Turkish UTF-8 `ç,ğ,ı,İ,ö,ş,ü`).
    pub fn handle_char(&mut self, ch: char) -> DesktopCanvasEvent {
        if self.edit_mode || ch.is_control() {
            return DesktopCanvasEvent::None;
        }
        let Some(focus) = self.interaction.text_focus.clone() else {
            return DesktopCanvasEvent::None;
        };

        match focus.field {
            DesktopTextField::NotesBody => {
                if self.interaction.notes_draft.chars().count() >= MAX_NOTES_CHARS {
                    return DesktopCanvasEvent::None;
                }
                self.interaction.notes_draft.push(ch);
                let text = self.interaction.notes_draft.clone();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.note_text = Some(text.clone());
                }
                DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(text))
            }
            DesktopTextField::NewTodoDraft => {
                if self.interaction.todo_draft.chars().count() >= MAX_TODO_CHARS {
                    return DesktopCanvasEvent::None;
                }
                self.interaction.todo_draft.push(ch);
                DesktopCanvasEvent::Redraw
            }
            DesktopTextField::CalendarAgendaNote => {
                if self.interaction.calendar.agenda_draft.chars().count() >= MAX_AGENDA_NOTE_CHARS {
                    return DesktopCanvasEvent::None;
                }
                self.interaction.calendar.agenda_draft.push(ch);
                DesktopCanvasEvent::Redraw
            }
            DesktopTextField::CountdownTitle => {
                if self.interaction.countdown_title_draft.chars().count()
                    >= MAX_COUNTDOWN_TITLE_CHARS
                {
                    return DesktopCanvasEvent::None;
                }
                self.interaction.countdown_title_draft.push(ch);
                let title = self.interaction.countdown_title_draft.clone();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.countdown_title = Some(title);
                }
                DesktopCanvasEvent::Redraw
            }
        }
    }

    /// Handles Win32 `WM_KEYDOWN` (`Backspace`, `Enter`, `Escape`, `Tab`, `Delete`).
    pub fn handle_key_down(&mut self, vk: u32, ctrl: bool) -> DesktopCanvasEvent {
        if vk == VK_ESCAPE {
            if self.has_text_focus() {
                return self.clear_text_focus();
            }
            if self.edit_mode {
                self.set_edit_mode(false);
                return DesktopCanvasEvent::ToggleEditMode;
            }
            return DesktopCanvasEvent::None;
        }

        if self.edit_mode {
            return DesktopCanvasEvent::None;
        }
        let Some(focus) = self.interaction.text_focus.clone() else {
            return DesktopCanvasEvent::None;
        };

        match vk {
            VK_BACK | VK_DELETE => self.handle_text_delete(&focus, vk == VK_DELETE, ctrl),
            VK_RETURN => self.handle_text_enter(&focus, ctrl),
            VK_TAB => match focus.field {
                DesktopTextField::NotesBody => {
                    if self.interaction.notes_draft.chars().count() + 2 <= MAX_NOTES_CHARS {
                        self.interaction.notes_draft.push_str("  ");
                        let text = self.interaction.notes_draft.clone();
                        if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                            w.note_text = Some(text.clone());
                        }
                        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(text))
                    } else {
                        DesktopCanvasEvent::None
                    }
                }
                DesktopTextField::NewTodoDraft
                | DesktopTextField::CountdownTitle
                | DesktopTextField::CalendarAgendaNote => self.clear_text_focus(),
            },
            _ => DesktopCanvasEvent::None,
        }
    }

    fn handle_text_delete(
        &mut self,
        focus: &DesktopTextFocus,
        is_delete_key: bool,
        ctrl: bool,
    ) -> DesktopCanvasEvent {
        match focus.field {
            DesktopTextField::NotesBody => {
                if self.interaction.notes_draft.is_empty() {
                    return DesktopCanvasEvent::None;
                }
                if ctrl && is_delete_key {
                    self.interaction.notes_draft.clear();
                } else if ctrl {
                    pop_last_word(&mut self.interaction.notes_draft);
                } else {
                    self.interaction.notes_draft.pop();
                }
                let text = self.interaction.notes_draft.clone();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.note_text = Some(text.clone());
                }
                DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(text))
            }
            DesktopTextField::NewTodoDraft => {
                if self.interaction.todo_draft.is_empty() {
                    return DesktopCanvasEvent::None;
                }
                if ctrl && is_delete_key {
                    self.interaction.todo_draft.clear();
                } else if ctrl {
                    pop_last_word(&mut self.interaction.todo_draft);
                } else {
                    self.interaction.todo_draft.pop();
                }
                DesktopCanvasEvent::Redraw
            }
            DesktopTextField::CalendarAgendaNote => {
                if self.interaction.calendar.agenda_draft.is_empty() {
                    return DesktopCanvasEvent::None;
                }
                if ctrl && is_delete_key {
                    self.interaction.calendar.agenda_draft.clear();
                } else if ctrl {
                    pop_last_word(&mut self.interaction.calendar.agenda_draft);
                } else {
                    self.interaction.calendar.agenda_draft.pop();
                }
                DesktopCanvasEvent::Redraw
            }
            DesktopTextField::CountdownTitle => {
                if self.interaction.countdown_title_draft.is_empty() {
                    return DesktopCanvasEvent::None;
                }
                if ctrl && is_delete_key {
                    self.interaction.countdown_title_draft.clear();
                } else if ctrl {
                    pop_last_word(&mut self.interaction.countdown_title_draft);
                } else {
                    self.interaction.countdown_title_draft.pop();
                }
                let title = self.interaction.countdown_title_draft.clone();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.countdown_title = Some(title);
                }
                DesktopCanvasEvent::Redraw
            }
        }
    }

    fn handle_text_enter(&mut self, focus: &DesktopTextFocus, ctrl: bool) -> DesktopCanvasEvent {
        match focus.field {
            DesktopTextField::NotesBody => {
                if ctrl {
                    return self.clear_text_focus();
                }
                if self.interaction.notes_draft.chars().count() >= MAX_NOTES_CHARS {
                    return DesktopCanvasEvent::None;
                }
                self.interaction.notes_draft.push('\n');
                let text = self.interaction.notes_draft.clone();
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.note_text = Some(text.clone());
                }
                DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(text))
            }
            DesktopTextField::NewTodoDraft => {
                let text = self.interaction.todo_draft.trim().to_string();
                self.interaction.todo_draft.clear();
                self.interaction.text_focus = None;
                if text.is_empty() {
                    DesktopCanvasEvent::Redraw
                } else {
                    DesktopCanvasEvent::Action(DesktopWidgetAction::TodoAdd(text))
                }
            }
            DesktopTextField::CalendarAgendaNote => {
                let text = self.interaction.calendar.agenda_draft.trim().to_string();
                self.interaction.calendar.agenda_draft.clear();
                self.interaction.text_focus = None;
                if text.is_empty() {
                    DesktopCanvasEvent::Redraw
                } else {
                    let date_key = self.interaction.calendar.selected_date_key();
                    DesktopCanvasEvent::Action(DesktopWidgetAction::AddAgendaNote {
                        date_key,
                        text,
                    })
                }
            }
            DesktopTextField::CountdownTitle => {
                let text = self.interaction.countdown_title_draft.trim().to_string();
                self.interaction.text_focus = None;
                if let Some(w) = self.widgets.iter_mut().find(|w| w.id == focus.widget_id) {
                    w.countdown_title = (!text.is_empty()).then(|| text.clone());
                }
                if text.is_empty() {
                    DesktopCanvasEvent::Redraw
                } else {
                    DesktopCanvasEvent::Action(DesktopWidgetAction::SetCountdownTitle(text))
                }
            }
        }
    }

    /// Shifts a countdown widget's target date & local day offset by `delta_days` (`-1` / `+1`).
    pub(crate) fn adjust_countdown_days(&mut self, widget_id: &str, delta_days: i32) {
        if delta_days == 0 {
            return;
        }
        let base_days = self
            .interaction
            .last_countdown_days_left
            .saturating_add(self.interaction.countdown_days_delta);
        let next_days = base_days.saturating_add(delta_days).max(0);
        let actual_delta = next_days - base_days;
        if actual_delta == 0 {
            return;
        }
        self.interaction.countdown_days_delta = self
            .interaction
            .countdown_days_delta
            .saturating_add(actual_delta);
        if let Some(w) = self.widgets.iter_mut().find(|w| w.id == widget_id) {
            let cur_date = w
                .countdown_date
                .as_deref()
                .unwrap_or(&self.interaction.countdown_date_fallback);
            if let Some(shifted) = shift_iso_date(cur_date, actual_delta) {
                w.countdown_date = Some(shifted);
            }
        }
    }
}
