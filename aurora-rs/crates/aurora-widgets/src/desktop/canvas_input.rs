//! Pointer interaction, Normal-Mode inline widget dispatch, and Edit Mode drag/resize
//! state machine for the Pure Native `HWND_BOTTOM` [`DesktopCanvas`].

use aurora_render::RectF;

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_gesture::ActiveGesture;
use crate::desktop::canvas_hit::{
    compute_edit_banner_layout, compute_widget_edit_chrome, hit_test_normal_widget,
    CardControlKind, EditBannerButton, NormalHitOutcome,
};
pub use crate::desktop::canvas_hit::{
    MAX_WIDGET_H_DIP, MAX_WIDGET_W_DIP, MIN_WIDGET_H_DIP, MIN_WIDGET_W_DIP, RESIZE_GRIP_DIP,
};
use crate::desktop::canvas_text::DesktopTextFocus;
use crate::desktop::widgets_calendar_state::DesktopCalendarState;

/// Event returned by [`DesktopCanvas`] pointer, wheel & keyboard handlers to `aurora-app`.
#[derive(Debug, Clone, PartialEq)]
pub enum DesktopCanvasEvent {
    None,
    Redraw,
    LayoutCommitted,
    ToggleEditMode,
    ToggleLocked,
    RequestAddWidget,
    Action(DesktopWidgetAction),
}

/// Live interactive widget control & skin/variant action emitted by [`DesktopCanvas`].
#[derive(Debug, Clone, PartialEq)]
pub enum DesktopWidgetAction {
    MediaTogglePlay,
    MediaNext,
    MediaPrev,
    MediaSeek(f32),
    PomodoroToggle,
    PomodoroReset,
    PomodoroSetMinutes(u32),
    TodoToggle(String),
    TodoAdd(String),
    TodoDelete(String),
    SaveScratchpad(String),
    SetCountdownTitle(String),
    AdjustCountdownDays(i32),
    SetWidgetSkin { widget_id: String, skin: String },
    SetAllWidgetsSkin(String),
    SetWidgetVariant { widget_id: String, variant: String },
    AudioSetAppVolume { pid: u32, vol: f32 },
    CalendarPrevMonth,
    CalendarNextMonth,
    AddAgendaNote { date_key: String, text: String },
    LaunchShortcut(String),
    CopyLanIp,
    HabitIncrement(String),
    OpenSettingsWidgets,
}

#[derive(Debug, Clone)]
pub(crate) struct CanvasInteractionState {
    pub gesture: Option<ActiveGesture>,
    pub hovered_banner_btn: Option<EditBannerButton>,
    pub hovered_card_ctrl: Option<(String, CardControlKind)>,
    pub todo_ids: Vec<String>,
    pub habit_ids: Vec<String>,
    pub audio_sessions: Vec<(u32, u8)>,
    pub launcher_apps: Vec<String>,
    pub media_progress: f32,
    pub calendar: DesktopCalendarState,
    pub text_focus: Option<DesktopTextFocus>,
    pub todo_draft: String,
    pub notes_draft: String,
    pub countdown_title_draft: String,
    pub scratchpad_fallback: String,
    pub countdown_title_fallback: String,
    pub countdown_date_fallback: String,
    pub countdown_days_delta: i32,
    pub last_countdown_days_left: i32,
}

impl Default for CanvasInteractionState {
    fn default() -> Self {
        Self {
            gesture: None,
            hovered_banner_btn: None,
            hovered_card_ctrl: None,
            todo_ids: Vec::new(),
            habit_ids: vec!["water".into(), "focus".into(), "move".into()],
            audio_sessions: Vec::new(),
            launcher_apps: Vec::new(),
            media_progress: 0.0,
            calendar: DesktopCalendarState::default(),
            text_focus: None,
            todo_draft: String::new(),
            notes_draft: String::new(),
            countdown_title_draft: String::new(),
            scratchpad_fallback: String::new(),
            countdown_title_fallback: String::new(),
            countdown_date_fallback: "2027-01-15".into(),
            countdown_days_delta: 0,
            last_countdown_days_left: 0,
        }
    }
}

impl DesktopCanvas {
    /// Syncs live todo IDs, habits, per-app audio PIDs, launcher shortcuts, media position,
    /// calendar day, scratchpad fallback, and countdown state for Normal-Mode clicks.
    pub fn sync_interactive_data(&mut self, data: &WidgetDataSnapshot) {
        self.interaction.todo_ids = data.todos.iter().take(4).map(|t| t.id.clone()).collect();
        if !data.habits.is_empty() {
            self.interaction.habit_ids = data.habits.iter().take(4).map(|h| h.id.clone()).collect();
        }
        self.interaction.audio_sessions = data
            .audio
            .app_sessions
            .iter()
            .take(3)
            .map(|a| (a.process_id, a.volume_percent))
            .collect();
        self.interaction.launcher_apps = data.launcher_apps.iter().take(6).cloned().collect();
        self.interaction.media_progress = if data.media.duration_secs > 0 {
            (data.media.position_secs as f32 / data.media.duration_secs as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.interaction.calendar.sync_snapshot(data);
        self.interaction.scratchpad_fallback = data.scratchpad_preview.clone();
        self.interaction.countdown_title_fallback = data.countdown.title.clone();
        if !data.countdown.target_date.trim().is_empty() {
            if self.interaction.countdown_date_fallback != data.countdown.target_date
                || self.interaction.last_countdown_days_left != data.countdown_days_left
            {
                self.interaction.countdown_days_delta = 0;
            }
            self.interaction.countdown_date_fallback = data.countdown.target_date.clone();
        }
        self.interaction.last_countdown_days_left = data.countdown_days_left;
    }

    /// Returns `true` while the user is actively dragging or resizing a desktop widget.
    pub fn is_dragging_or_resizing(&self) -> bool {
        self.interaction.gesture.is_some()
    }

    fn sync_viewport_from_rect(&mut self, viewport_dip: RectF) {
        if viewport_dip.w >= 320.0 && viewport_dip.h >= 240.0 {
            self.viewport_w_dip = viewport_dip.w;
            self.viewport_h_dip = viewport_dip.h;
        }
    }

    fn hit_test_topmost_widget(&self, x_dip: f32, y_dip: f32) -> Option<(usize, RectF)> {
        for (idx, inst) in self.widgets.iter().enumerate().rev() {
            let r = self.resolve_widget_rect(inst);
            if r.contains(x_dip, y_dip) {
                return Some((idx, r));
            }
        }
        None
    }

    /// Handles left or right mouse press at canvas-space `(x_dip, y_dip)`.
    pub fn handle_mouse_down(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        viewport_dip: RectF,
        right_button: bool,
    ) -> DesktopCanvasEvent {
        self.sync_viewport_from_rect(viewport_dip);

        if !self.edit_mode {
            return self.handle_normal_mouse_down(x_dip, y_dip, right_button);
        }

        let banner_layout = compute_edit_banner_layout(self.viewport_w_dip);
        if banner_layout.banner.contains(x_dip, y_dip) {
            if right_button {
                self.set_edit_mode(false);
                return DesktopCanvasEvent::ToggleEditMode;
            }
            for (btn, rect) in banner_layout.buttons {
                if rect.contains(x_dip, y_dip) {
                    return self.trigger_banner_button(btn);
                }
            }
            return DesktopCanvasEvent::None;
        }

        let Some((idx, card)) = self.hit_test_topmost_widget(x_dip, y_dip) else {
            return if self.selected_id.take().is_some() {
                DesktopCanvasEvent::Redraw
            } else {
                DesktopCanvasEvent::None
            };
        };

        let id = self.widgets[idx].id.clone();
        let chrome = compute_widget_edit_chrome(card);

        if right_button {
            if !self.locked
                && chrome.skin_btn.contains(x_dip, y_dip)
                && self.cycle_widget_variant(&id)
            {
                let variant = self.widgets[idx].variant.clone();
                return DesktopCanvasEvent::Action(DesktopWidgetAction::SetWidgetVariant {
                    widget_id: id,
                    variant,
                });
            }
            self.set_edit_mode(false);
            return DesktopCanvasEvent::ToggleEditMode;
        }

        self.selected_id = Some(id.clone());
        if self.locked {
            return DesktopCanvasEvent::Redraw;
        }
        if chrome.delete_btn.contains(x_dip, y_dip) {
            return if self.remove_widget(&id) {
                DesktopCanvasEvent::LayoutCommitted
            } else {
                DesktopCanvasEvent::None
            };
        }
        if chrome.skin_btn.contains(x_dip, y_dip) {
            if self.cycle_widget_skin(&id) {
                let skin = self.widgets[idx].skin.clone();
                return DesktopCanvasEvent::Action(DesktopWidgetAction::SetWidgetSkin {
                    widget_id: id,
                    skin,
                });
            }
            return DesktopCanvasEvent::None;
        }
        if chrome.variant_btn.contains(x_dip, y_dip) {
            if self.cycle_widget_variant(&id) {
                let variant = self.widgets[idx].variant.clone();
                return DesktopCanvasEvent::Action(DesktopWidgetAction::SetWidgetVariant {
                    widget_id: id,
                    variant,
                });
            }
            return DesktopCanvasEvent::None;
        }

        let pre_snapshot = self.capture_snapshot();
        if chrome.resize_grip.contains(x_dip, y_dip) {
            self.interaction.gesture = Some(ActiveGesture::ResizeWidget {
                id,
                origin_x: card.x,
                origin_y: card.y,
                start_x: x_dip,
                start_y: y_dip,
                start_w: card.w,
                start_h: card.h,
                pre_snapshot,
                moved: false,
            });
            return DesktopCanvasEvent::Redraw;
        }

        self.interaction.gesture = Some(ActiveGesture::DragWidget {
            id,
            grab_dx: x_dip - card.x,
            grab_dy: y_dip - card.y,
            card_w: card.w,
            card_h: card.h,
            pre_snapshot,
            moved: false,
        });
        DesktopCanvasEvent::Redraw
    }

    fn handle_normal_mouse_down(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        right_button: bool,
    ) -> DesktopCanvasEvent {
        let Some((idx, card)) = self.hit_test_topmost_widget(x_dip, y_dip) else {
            return self.clear_text_focus();
        };
        let id = self.widgets[idx].id.clone();
        if right_button {
            self.set_edit_mode(true);
            self.selected_id = Some(id);
            return DesktopCanvasEvent::ToggleEditMode;
        }
        let kind = self.widgets[idx].kind.clone();
        let variant = self.widgets[idx].variant.clone();
        let outcome = hit_test_normal_widget(
            &kind,
            &variant,
            card,
            x_dip,
            y_dip,
            &self.interaction.todo_ids,
            &self.interaction.habit_ids,
            &self.interaction.audio_sessions,
            &self.interaction.launcher_apps,
            &self.interaction.calendar,
        );
        match outcome {
            NormalHitOutcome::FocusField(field) => {
                self.focus_text_field(&id, field);
                DesktopCanvasEvent::Redraw
            }
            NormalHitOutcome::Calendar(hit) => {
                self.interaction.text_focus = None;
                self.interaction.calendar.handle_hit(hit)
            }
            NormalHitOutcome::AdjustCountdownDays(delta) => {
                self.interaction.text_focus = None;
                self.adjust_countdown_days(&id, delta);
                DesktopCanvasEvent::Action(DesktopWidgetAction::AdjustCountdownDays(delta))
            }
            NormalHitOutcome::Action(act) => {
                self.interaction.text_focus = None;
                DesktopCanvasEvent::Action(act)
            }
            NormalHitOutcome::None => self.clear_text_focus(),
        }
    }

    /// Handles pointer motion for live dragging, resizing, and hover feedback in canvas DIPs.
    pub fn handle_mouse_move(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        viewport_dip: RectF,
    ) -> DesktopCanvasEvent {
        self.sync_viewport_from_rect(viewport_dip);

        if let Some(gesture) = self.interaction.gesture.take() {
            let (updated, changed) = self.step_active_gesture(gesture, x_dip, y_dip);
            self.interaction.gesture = Some(updated);
            return if changed {
                DesktopCanvasEvent::Redraw
            } else {
                DesktopCanvasEvent::None
            };
        }

        let prev_hover = self.hovered_id.clone();
        let prev_banner = self.interaction.hovered_banner_btn;
        let prev_ctrl = self.interaction.hovered_card_ctrl.clone();

        self.interaction.hovered_banner_btn = None;
        self.interaction.hovered_card_ctrl = None;
        self.hovered_id = None;

        if self.edit_mode {
            let banner_layout = compute_edit_banner_layout(self.viewport_w_dip);
            if banner_layout.banner.contains(x_dip, y_dip) {
                for (btn, rect) in banner_layout.buttons {
                    if rect.contains(x_dip, y_dip) {
                        self.interaction.hovered_banner_btn = Some(btn);
                        break;
                    }
                }
            } else if let Some((idx, card)) = self.hit_test_topmost_widget(x_dip, y_dip) {
                let id = self.widgets[idx].id.clone();
                let chrome = compute_widget_edit_chrome(card);
                if chrome.delete_btn.contains(x_dip, y_dip) {
                    self.interaction.hovered_card_ctrl =
                        Some((id.clone(), CardControlKind::Delete));
                } else if chrome.skin_btn.contains(x_dip, y_dip) {
                    self.interaction.hovered_card_ctrl = Some((id.clone(), CardControlKind::Skin));
                } else if chrome.variant_btn.contains(x_dip, y_dip) {
                    self.interaction.hovered_card_ctrl =
                        Some((id.clone(), CardControlKind::Variant));
                } else if chrome.resize_grip.contains(x_dip, y_dip) {
                    self.interaction.hovered_card_ctrl =
                        Some((id.clone(), CardControlKind::Resize));
                }
                self.hovered_id = Some(id);
            }
        } else if let Some((idx, _)) = self.hit_test_topmost_widget(x_dip, y_dip) {
            self.hovered_id = Some(self.widgets[idx].id.clone());
        }

        if self.hovered_id != prev_hover
            || self.interaction.hovered_banner_btn != prev_banner
            || self.interaction.hovered_card_ctrl != prev_ctrl
        {
            DesktopCanvasEvent::Redraw
        } else {
            DesktopCanvasEvent::None
        }
    }

    /// Completes any active drag/resize gesture, emitting `LayoutCommitted` if mutated.
    pub fn handle_mouse_up(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        viewport_dip: RectF,
    ) -> DesktopCanvasEvent {
        self.sync_viewport_from_rect(viewport_dip);
        let Some(gesture) = self.interaction.gesture.take() else {
            return DesktopCanvasEvent::None;
        };
        let (finalized, _) = self.step_active_gesture(gesture, x_dip, y_dip);
        let moved = match finalized {
            ActiveGesture::DragWidget { moved, .. } | ActiveGesture::ResizeWidget { moved, .. } => {
                moved
            }
        };
        if moved {
            self.clamp_all();
            DesktopCanvasEvent::LayoutCommitted
        } else {
            DesktopCanvasEvent::Redraw
        }
    }

    /// Handles mouse-wheel scrolling over live desktop widgets (`audio-mixer`, `calendar`, `media`).
    pub fn handle_wheel(&mut self, x_dip: f32, y_dip: f32, delta: i32) -> DesktopCanvasEvent {
        if self.edit_mode || delta == 0 {
            return DesktopCanvasEvent::None;
        }
        let Some((idx, card)) = self.hit_test_topmost_widget(x_dip, y_dip) else {
            return DesktopCanvasEvent::None;
        };
        let kind = self.widgets[idx].kind.as_str();
        let dir = delta.signum();
        match kind {
            "calendar" => {
                self.interaction.text_focus = None;
                self.interaction
                    .calendar
                    .apply_nav(if dir > 0 { -1 } else { 1 })
            }
            "media" => {
                let next = (self.interaction.media_progress + (dir as f32) * 0.05).clamp(0.0, 1.0);
                self.interaction.media_progress = next;
                DesktopCanvasEvent::Action(DesktopWidgetAction::MediaSeek(next))
            }
            "audio-mixer" => {
                let inner = card.inset(14.0, 12.0);
                let row = ((y_dip - (inner.y + 22.0)) / 40.0).floor().clamp(0.0, 2.0) as usize;
                let (pid, cur_pct) = self
                    .interaction
                    .audio_sessions
                    .get(row)
                    .copied()
                    .unwrap_or(((row as u32) + 1, 75));
                let vol = ((f32::from(cur_pct) / 100.0) + (dir as f32) * 0.05).clamp(0.0, 1.0);
                if let Some(entry) = self.interaction.audio_sessions.get_mut(row) {
                    entry.1 = (vol * 100.0).round() as u8;
                }
                DesktopCanvasEvent::Action(DesktopWidgetAction::AudioSetAppVolume { pid, vol })
            }
            _ => DesktopCanvasEvent::None,
        }
    }

    fn trigger_banner_button(&mut self, btn: EditBannerButton) -> DesktopCanvasEvent {
        match btn {
            EditBannerButton::AddWidget => DesktopCanvasEvent::RequestAddWidget,
            EditBannerButton::CycleAllSkins => DesktopCanvasEvent::Action(
                DesktopWidgetAction::SetAllWidgetsSkin(self.cycle_all_skins().as_str().to_string()),
            ),
            EditBannerButton::GridSnap => {
                self.snap_enabled = !self.snap_enabled;
                DesktopCanvasEvent::Redraw
            }
            EditBannerButton::Undo if self.undo() => DesktopCanvasEvent::LayoutCommitted,
            EditBannerButton::Redo if self.redo() => DesktopCanvasEvent::LayoutCommitted,
            EditBannerButton::Undo | EditBannerButton::Redo => DesktopCanvasEvent::None,
            EditBannerButton::LockToggle => {
                self.locked = !self.locked;
                if self.locked {
                    self.interaction.gesture = None;
                }
                DesktopCanvasEvent::ToggleLocked
            }
            EditBannerButton::Done => {
                self.set_edit_mode(false);
                DesktopCanvasEvent::LayoutCommitted
            }
        }
    }
}
