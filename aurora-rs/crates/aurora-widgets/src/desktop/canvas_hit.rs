//! Single-source-of-truth geometry and hit-testing helpers for [`DesktopCanvas`] Edit Mode
//! banner (7 actionable buttons including Global Skin cycle), per-widget edit chrome
//! (`Stil`, `Tema`, `×`, `20x20` resize grip), and Normal Mode interactive desktop widgets.

use std::collections::HashMap;

use aurora_core::DesktopWidgetInstance;
use aurora_render::RectF;

use crate::desktop::canvas_input::DesktopWidgetAction;
use crate::desktop::canvas_text::DesktopTextField;
use crate::desktop::widgets_calendar_state::{
    calendar_agenda_input_rect, calendar_day_cell_rect, calendar_days_in_month,
    calendar_grid_start_day, calendar_header_rect, calendar_next_rect, calendar_picker_tile_rect,
    calendar_prev_rect, CalendarHit, DesktopCalendarState, DesktopCalendarViewMode,
};
use crate::desktop::widgets_tools_styles_b::hit_test_audio_mixer;
use crate::desktop::widgets_variants::{desktop_widget_variants, normalize_desktop_widget_variant};
use crate::traits::DesktopWidgetSkin;

/// Minimum allowed resized desktop widget width in DIP.
pub const MIN_WIDGET_W_DIP: f32 = 160.0;
/// Maximum allowed resized desktop widget width in DIP.
pub const MAX_WIDGET_W_DIP: f32 = 640.0;
/// Minimum allowed resized desktop widget height in DIP.
pub const MIN_WIDGET_H_DIP: f32 = 100.0;
/// Maximum allowed resized desktop widget height in DIP.
pub const MAX_WIDGET_H_DIP: f32 = 520.0;
/// Interactive hit-box size of the bottom-right diagonal resize grip in DIP.
pub const RESIZE_GRIP_DIP: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditBannerButton {
    AddWidget,
    CycleAllSkins,
    GridSnap,
    Undo,
    Redo,
    LockToggle,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EditBannerLayout {
    pub banner: RectF,
    pub title_rect: RectF,
    pub compact_title: bool,
    pub buttons: [(EditBannerButton, RectF); 7],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardControlKind {
    Variant,
    Skin,
    Delete,
    Resize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WidgetEditChromeRects {
    pub variant_btn: RectF,
    pub skin_btn: RectF,
    pub delete_btn: RectF,
    pub resize_grip: RectF,
}

#[derive(Debug, Clone)]
pub(crate) struct CanvasSnapshot {
    pub widgets: Vec<DesktopWidgetInstance>,
    pub custom_sizes: HashMap<String, (f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NormalHitOutcome {
    None,
    Action(DesktopWidgetAction),
    FocusField(DesktopTextField),
    Calendar(CalendarHit),
    AdjustCountdownDays(i32),
}

/// Computes single-source-of-truth geometry for the Floating Top Edit Banner and all 7 buttons.
pub(crate) fn compute_edit_banner_layout(viewport_w_dip: f32) -> EditBannerLayout {
    let bw = 900.0_f32.min((viewport_w_dip - 24.0).max(580.0));
    let bx = ((viewport_w_dip - bw) * 0.5).max(12.0);
    let banner = RectF::new(bx, 14.0, bw, 44.0);
    let btn_y = banner.y + 8.0;
    let btn_h = 28.0;
    let gap = 6.0;

    let specs: [(EditBannerButton, f32); 7] = [
        (EditBannerButton::Done, 68.0),
        (EditBannerButton::LockToggle, 64.0),
        (EditBannerButton::Redo, 56.0),
        (EditBannerButton::Undo, 60.0),
        (EditBannerButton::GridSnap, 58.0),
        (EditBannerButton::CycleAllSkins, 88.0),
        (EditBannerButton::AddWidget, 62.0),
    ];

    let mut right_edge = banner.right() - 10.0;
    let mut placed = [(EditBannerButton::Done, RectF::new(0.0, 0.0, 0.0, 0.0)); 7];
    for (idx, &(kind, w)) in specs.iter().enumerate() {
        let x = right_edge - w;
        placed[6 - idx] = (kind, RectF::new(x, btn_y, w, btn_h));
        right_edge = x - gap;
    }

    let title_w = (right_edge - (banner.x + 14.0)).max(60.0);
    EditBannerLayout {
        banner,
        title_rect: RectF::new(banner.x + 14.0, banner.y, title_w, banner.h),
        compact_title: title_w < 230.0,
        buttons: placed,
    }
}

/// Computes exact per-widget Edit Mode handle rects strictly inside `card` (100% click-through safe):
/// `[Stil] [Tema] [×]` in top-right + `20x20` diagonal resize grip in bottom-right.
pub(crate) fn compute_widget_edit_chrome(card: RectF) -> WidgetEditChromeRects {
    let btn_h = 22.0;
    let delete_btn = RectF::new(card.right() - 28.0, card.y + 6.0, 22.0, btn_h);
    let skin_btn = RectF::new(delete_btn.x - 48.0, card.y + 6.0, 44.0, btn_h);
    let variant_btn = RectF::new(skin_btn.x - 42.0, card.y + 6.0, 38.0, btn_h);
    let resize_grip = RectF::new(
        card.right() - RESIZE_GRIP_DIP - 2.0,
        card.bottom() - RESIZE_GRIP_DIP - 2.0,
        RESIZE_GRIP_DIP,
        RESIZE_GRIP_DIP,
    );
    WidgetEditChromeRects {
        variant_btn,
        skin_btn,
        delete_btn,
        resize_grip,
    }
}

pub(crate) fn size_tier_for_dims(w: f32, h: f32) -> &'static str {
    if w < 292.0 && h < 156.0 {
        "S"
    } else if w >= 384.0 || h >= 210.0 {
        "L"
    } else {
        "M"
    }
}

pub(crate) fn next_skin(current: &str) -> DesktopWidgetSkin {
    let cur = DesktopWidgetSkin::from_str_lossy(current);
    let idx = DesktopWidgetSkin::ALL
        .iter()
        .position(|&s| s == cur)
        .unwrap_or(0);
    DesktopWidgetSkin::ALL[(idx + 1) % DesktopWidgetSkin::ALL.len()]
}

pub(crate) fn next_variant_for_kind(kind: &str, current: &str) -> String {
    let variants = desktop_widget_variants(kind);
    let norm = normalize_desktop_widget_variant(kind, current);
    let idx = variants
        .iter()
        .position(|&(v, _)| v.eq_ignore_ascii_case(norm))
        .unwrap_or(0);
    variants[(idx + 1) % variants.len()].0.to_string()
}

// ---------------------------------------------------------------------------
// Single-source-of-truth interactive widget geometry (shared by paint & hit-test)
// ---------------------------------------------------------------------------

pub(crate) fn todo_input_rect(body: RectF) -> RectF {
    let h = 26.0_f32.min(body.h.max(20.0));
    RectF::new(body.x, body.bottom() - h, body.w, h)
}

pub(crate) fn todo_max_visible_rows(body: RectF) -> usize {
    let avail = (body.h - 30.0).max(0.0);
    (avail / 26.0).floor().clamp(0.0, 4.0) as usize
}

pub(crate) fn todo_row_rect(body: RectF, row: usize) -> RectF {
    RectF::new(body.x, body.y + row as f32 * 26.0, body.w, 24.0)
}

pub(crate) fn todo_delete_rect(row_r: RectF) -> RectF {
    RectF::new(row_r.right() - 22.0, row_r.y + 2.0, 20.0, 20.0)
}

pub(crate) fn countdown_title_rect(inner: RectF) -> RectF {
    RectF::new(inner.x, inner.y - 2.0, (inner.w * 0.62).max(86.0), 22.0)
}

pub(crate) fn countdown_minus_rect(inner: RectF) -> RectF {
    RectF::new(inner.right() - 78.0, inner.bottom() - 46.0, 36.0, 22.0)
}

pub(crate) fn countdown_plus_rect(inner: RectF) -> RectF {
    RectF::new(inner.right() - 38.0, inner.bottom() - 46.0, 36.0, 22.0)
}

pub(crate) fn pomodoro_reset_rect(inner: RectF) -> RectF {
    RectF::new(inner.right() - 34.0, inner.bottom() - 28.0, 32.0, 26.0)
}

pub(crate) fn pomodoro_preset_rects(inner: RectF) -> [(u32, RectF); 3] {
    let body = RectF::new(inner.x, inner.y + 22.0, inner.w, (inner.h - 22.0).max(8.0));
    let dial_r = 40.0_f32.min(body.h * 0.44);
    let tx = body.x + dial_r * 2.0 + 24.0;
    let avail = (inner.right() - tx).max(110.0);
    let gap = 5.0;
    let pw = ((avail - gap * 2.0) / 3.0).clamp(32.0, 48.0);
    let py = body.y + 48.0;
    [
        (15, RectF::new(tx, py, pw, 20.0)),
        (25, RectF::new(tx + pw + gap, py, pw, 20.0)),
        (45, RectF::new(tx + (pw + gap) * 2.0, py, pw, 20.0)),
    ]
}

pub(crate) fn pomodoro_toggle_rect(inner: RectF) -> RectF {
    let body = RectF::new(inner.x, inner.y + 22.0, inner.w, (inner.h - 22.0).max(8.0));
    let dial_r = 40.0_f32.min(body.h * 0.44);
    let tx = body.x + dial_r * 2.0 + 24.0;
    let reset_r = pomodoro_reset_rect(inner);
    let w = (reset_r.x - tx - 6.0).max(68.0);
    RectF::new(tx, reset_r.y, w, reset_r.h)
}

pub(crate) fn network_copy_ip_rect(inner: RectF) -> RectF {
    let w = 136.0_f32.min(inner.w * 0.56);
    RectF::new(inner.right() - w, inner.bottom() - 23.0, w, 22.0)
}

pub(crate) fn habit_plus_rect(body: RectF, row: usize) -> RectF {
    let row_h = ((body.h - 4.0) / 3.0).clamp(28.0, 40.0);
    let y = body.y + row as f32 * row_h + (row_h - 24.0) * 0.5;
    RectF::new(body.right() - 36.0, y, 34.0, 24.0)
}

pub(crate) fn habit_ring_plus_rect(body: RectF, col: usize, count: usize) -> RectF {
    let n = count.clamp(1, 3);
    let cw = body.w / n as f32;
    let cx = body.x + cw * (col as f32 + 0.5);
    RectF::new(cx - 22.0, body.bottom() - 22.0, 44.0, 20.0)
}

/// Resolves a Normal-Mode left click inside a desktop widget card to an action or inline focus.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_test_normal_widget(
    kind: &str,
    variant: &str,
    card: RectF,
    x_dip: f32,
    y_dip: f32,
    todo_ids: &[String],
    habit_ids: &[String],
    audio_sessions: &[(u32, u8)],
    launcher_apps: &[String],
    cal: &DesktopCalendarState,
) -> NormalHitOutcome {
    let inner = card.inset(14.0, 12.0);
    let body = RectF::new(inner.x, inner.y + 22.0, inner.w, (inner.h - 22.0).max(8.0));
    match kind {
        "notes" => NormalHitOutcome::FocusField(DesktopTextField::NotesBody),
        "todo" => {
            if todo_input_rect(body).contains(x_dip, y_dip) {
                return NormalHitOutcome::FocusField(DesktopTextField::NewTodoDraft);
            }
            if todo_ids.is_empty() && y_dip >= body.y {
                return NormalHitOutcome::FocusField(DesktopTextField::NewTodoDraft);
            }
            let visible = todo_max_visible_rows(body).min(todo_ids.len());
            for (row, id) in todo_ids.iter().take(visible).enumerate() {
                let row_r = todo_row_rect(body, row);
                if row_r.contains(x_dip, y_dip) {
                    return if todo_delete_rect(row_r).contains(x_dip, y_dip) {
                        NormalHitOutcome::Action(DesktopWidgetAction::TodoDelete(id.clone()))
                    } else {
                        NormalHitOutcome::Action(DesktopWidgetAction::TodoToggle(id.clone()))
                    };
                }
            }
            NormalHitOutcome::None
        }
        "calendar" => hit_test_calendar_widget(inner, body, x_dip, y_dip, cal),
        "countdown" => {
            if countdown_minus_rect(inner).contains(x_dip, y_dip) {
                NormalHitOutcome::AdjustCountdownDays(-1)
            } else if countdown_plus_rect(inner).contains(x_dip, y_dip) {
                NormalHitOutcome::AdjustCountdownDays(1)
            } else if countdown_title_rect(inner).contains(x_dip, y_dip) {
                NormalHitOutcome::FocusField(DesktopTextField::CountdownTitle)
            } else {
                NormalHitOutcome::None
            }
        }
        "media" => {
            let norm = normalize_desktop_widget_variant("media", variant);
            let act = match norm {
                "artwork-hero" => {
                    let seek_r =
                        RectF::new(card.x + 12.0, card.bottom() - 18.0, card.w - 24.0, 14.0);
                    let next_r =
                        RectF::new(inner.right() - 26.0, inner.bottom() - 42.0, 24.0, 24.0);
                    let play_r = RectF::new(next_r.x - 36.0, inner.bottom() - 46.0, 32.0, 32.0);
                    let prev_r = RectF::new(play_r.x - 28.0, inner.bottom() - 42.0, 24.0, 24.0);
                    if prev_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaPrev
                    } else if next_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaNext
                    } else if play_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaTogglePlay
                    } else if seek_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaSeek(
                            ((x_dip - seek_r.x) / seek_r.w.max(1.0)).clamp(0.0, 1.0),
                        )
                    } else {
                        DesktopWidgetAction::MediaTogglePlay
                    }
                }
                "cassette" => {
                    let ky = inner.bottom() - 26.0;
                    let prev_r = RectF::new(inner.x, ky, 34.0, 24.0);
                    let next_r = RectF::new(inner.x + 92.0, ky, 34.0, 24.0);
                    if prev_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaPrev
                    } else if next_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaNext
                    } else {
                        DesktopWidgetAction::MediaTogglePlay
                    }
                }
                _ => {
                    let btn_y = inner.y + 12.0;
                    let next_r = RectF::new(inner.right() - 26.0, btn_y, 26.0, 26.0);
                    let play_r = RectF::new(next_r.x - 32.0, btn_y, 28.0, 26.0);
                    let prev_r = RectF::new(play_r.x - 30.0, btn_y, 26.0, 26.0);
                    let seek_r = RectF::new(inner.x, inner.bottom() - 28.0, inner.w, 20.0);
                    if prev_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaPrev
                    } else if next_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaNext
                    } else if play_r.contains(x_dip, y_dip) {
                        DesktopWidgetAction::MediaTogglePlay
                    } else if seek_r.contains(x_dip, y_dip) {
                        let ratio = ((x_dip - seek_r.x) / seek_r.w.max(1.0)).clamp(0.0, 1.0);
                        DesktopWidgetAction::MediaSeek(ratio)
                    } else {
                        DesktopWidgetAction::MediaTogglePlay
                    }
                }
            };
            NormalHitOutcome::Action(act)
        }
        "pomodoro" => {
            if pomodoro_reset_rect(inner).contains(x_dip, y_dip) {
                return NormalHitOutcome::Action(DesktopWidgetAction::PomodoroReset);
            }
            for (mins, pr) in pomodoro_preset_rects(inner) {
                if pr.contains(x_dip, y_dip) {
                    return NormalHitOutcome::Action(DesktopWidgetAction::PomodoroSetMinutes(mins));
                }
            }
            NormalHitOutcome::Action(DesktopWidgetAction::PomodoroToggle)
        }
        "network-desk" => {
            if network_copy_ip_rect(inner).contains(x_dip, y_dip) {
                NormalHitOutcome::Action(DesktopWidgetAction::CopyLanIp)
            } else {
                NormalHitOutcome::None
            }
        }
        "habits-desk" => {
            let norm = normalize_desktop_widget_variant("habits-desk", variant);
            let n = habit_ids.len().clamp(1, 3);
            for (row, id) in habit_ids.iter().take(3).enumerate() {
                let target = if norm == "streak-rings" {
                    habit_ring_plus_rect(body, row, n)
                } else {
                    habit_plus_rect(body, row)
                };
                if target.contains(x_dip, y_dip) {
                    return NormalHitOutcome::Action(DesktopWidgetAction::HabitIncrement(
                        id.clone(),
                    ));
                }
            }
            NormalHitOutcome::None
        }
        "audio-mixer" => hit_test_audio_mixer(body, variant, x_dip, y_dip, audio_sessions)
            .map_or(NormalHitOutcome::None, NormalHitOutcome::Action),
        "launcher" => {
            let cols = 3usize;
            let gap = 8.0;
            let tw = (body.w - gap * 2.0) / cols as f32;
            let th = ((body.h - gap) / 2.0).max(34.0);
            for i in 0..6usize {
                let c = (i % cols) as f32;
                let r = (i / cols) as f32;
                let tile = RectF::new(body.x + c * (tw + gap), body.y + r * (th + gap), tw, th);
                if tile.contains(x_dip, y_dip) {
                    let shortcut = launcher_apps
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("shortcut-{i}"));
                    return NormalHitOutcome::Action(DesktopWidgetAction::LaunchShortcut(shortcut));
                }
            }
            NormalHitOutcome::None
        }
        "ai-quota" | "local-ai" | "quick-drop" => {
            if y_dip <= inner.y + 22.0 {
                NormalHitOutcome::Action(DesktopWidgetAction::OpenSettingsWidgets)
            } else {
                NormalHitOutcome::None
            }
        }
        _ => NormalHitOutcome::None,
    }
}

fn hit_test_calendar_widget(
    inner: RectF,
    body: RectF,
    x_dip: f32,
    y_dip: f32,
    cal: &DesktopCalendarState,
) -> NormalHitOutcome {
    if calendar_prev_rect(inner).contains(x_dip, y_dip) {
        return NormalHitOutcome::Calendar(CalendarHit::Nav(-1));
    }
    if calendar_next_rect(inner).contains(x_dip, y_dip) {
        return NormalHitOutcome::Calendar(CalendarHit::Nav(1));
    }
    if calendar_header_rect(inner).contains(x_dip, y_dip) {
        return NormalHitOutcome::Calendar(CalendarHit::CycleView);
    }
    match cal.view_mode {
        DesktopCalendarViewMode::Days => {
            if calendar_agenda_input_rect(body).contains(x_dip, y_dip) {
                return NormalHitOutcome::FocusField(DesktopTextField::CalendarAgendaNote);
            }
            let (disp_y, disp_m) = cal.active_ym();
            let max_day = calendar_days_in_month(disp_y, disp_m);
            let start_day = calendar_grid_start_day(cal.agenda_day, cal.is_default_month());
            for idx in 0..14u8 {
                let day_num = start_day.saturating_add(idx);
                if day_num > max_day {
                    break;
                }
                if calendar_day_cell_rect(body, idx).contains(x_dip, y_dip) {
                    return NormalHitOutcome::Calendar(CalendarHit::SelectDay(day_num));
                }
            }
            NormalHitOutcome::None
        }
        DesktopCalendarViewMode::Months => {
            for idx in 0..12u8 {
                if calendar_picker_tile_rect(body, idx).contains(x_dip, y_dip) {
                    return NormalHitOutcome::Calendar(CalendarHit::PickMonth(idx + 1));
                }
            }
            NormalHitOutcome::None
        }
        DesktopCalendarViewMode::Years => {
            for idx in 0..12u8 {
                if calendar_picker_tile_rect(body, idx).contains(x_dip, y_dip) {
                    return NormalHitOutcome::Calendar(CalendarHit::PickYear(
                        cal.year_grid_start.saturating_add(i32::from(idx)),
                    ));
                }
            }
            NormalHitOutcome::None
        }
    }
}
