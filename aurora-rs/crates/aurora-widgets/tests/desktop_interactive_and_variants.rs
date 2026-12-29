//! Unit & headless GPU verification for Wave 8 Bug #5 (Interactive Desktop Widgets:
//! Turkish UTF-8 Notes typing, Todo inline add/toggle/delete, Calendar day selection,
//! Countdown inline rename + `-1g`/`+1g`, and 6 distinct Desktop Widget Skins) and
//! Bug #6 (Selectable Dock Widget visual variants & distinct Direct2D rendering).

use anyhow::Result;
use aurora_core::DesktopWidgetInstance;
use aurora_design::{resolve_theme_by_id, UserOverrides, WindowsSystemPalette};
use aurora_render::{GpuContext, RectF, TextLayoutCache};
use aurora_widgets::{
    desktop_widget_skin_label_tr, desktop_widget_variants, dock_widget_variants,
    normalize_desktop_widget_variant, normalize_dock_widget_variant,
    preferred_dock_widget_width_dip_variant, render_dock_widget_in_slot_variant,
    DesktopCalendarViewMode, DesktopCanvas, DesktopCanvasEvent, DesktopTextField,
    DesktopWidgetAction, DesktopWidgetSkin, WidgetDataSnapshot, WidgetRegistry,
    DESKTOP_WIDGET_SKINS, TURKISH_MONTHS_SHORT,
};

const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_DELETE: u32 = 0x2E;

fn mk_widget(id: &str, kind: &str, skin: &str, x: i32, y: i32) -> DesktopWidgetInstance {
    DesktopWidgetInstance {
        id: id.into(),
        kind: kind.into(),
        variant: "default".into(),
        skin: skin.into(),
        size: "M".into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes").then(String::new),
        photo_path: None,
        countdown_title: (kind == "countdown").then(|| "v9.0 Lansman".into()),
        countdown_date: (kind == "countdown").then(|| "2027-01-31".into()),
    }
}

#[test]
fn notes_inline_turkish_utf8_typing_multiline_backspace_and_esc_commit() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.widgets = vec![mk_widget("w-notes", "notes", "porcelain-matte", 48, 64)];

    let r = canvas.resolve_widget_rect(&canvas.widgets[0]);
    assert!(!canvas.has_text_focus());

    // Clicking inside Notes focuses NotesBody
    assert_eq!(
        canvas.handle_mouse_down(r.center_x(), r.center_y(), vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert!(canvas.has_text_focus());
    assert_eq!(
        canvas.text_focus().map(|f| (f.widget_id.as_str(), f.field)),
        Some(("w-notes", DesktopTextField::NotesBody))
    );

    // Type full Turkish UTF-8 alphabet characters
    let sample = "ÇğİıÖşÜ 123";
    for ch in sample.chars() {
        let ev = canvas.handle_char(ch);
        assert!(matches!(
            ev,
            DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(_))
        ));
    }
    assert_eq!(canvas.widgets[0].note_text.as_deref(), Some(sample));

    // Enter adds multiline newline; Tab adds 2 spaces; Backspace pops cleanly
    assert_eq!(
        canvas.handle_key_down(VK_RETURN, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\n")))
    );
    assert_eq!(
        canvas.handle_char('Ş'),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\nŞ")))
    );
    assert_eq!(
        canvas.handle_key_down(VK_BACK, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\n")))
    );
    assert_eq!(
        canvas.handle_key_down(VK_TAB, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\n  ")))
    );
    assert_eq!(
        canvas.handle_key_down(VK_DELETE, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\n ")))
    );

    // Control characters passed via WM_CHAR are safely ignored (no double newline/backspace)
    assert_eq!(canvas.handle_char('\r'), DesktopCanvasEvent::None);
    assert_eq!(canvas.handle_char('\u{0008}'), DesktopCanvasEvent::None);

    // Escape commits SaveScratchpad and clears text focus
    assert_eq!(
        canvas.handle_key_down(VK_ESCAPE, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SaveScratchpad(format!("{sample}\n ")))
    );
    assert!(!canvas.has_text_focus());
}

#[test]
fn todo_inline_add_on_empty_list_plus_toggle_and_delete() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let mut data = WidgetDataSnapshot::sample_showcase();
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.widgets = vec![mk_widget("w-todo", "todo", "clear-crystal", 48, 64)];

    // 1. Even on a 0/0 empty Todo list, clicking the inline `+ Yeni görev ekle...` row focuses NewTodoDraft
    data.todos.clear();
    canvas.sync_interactive_data(&data);
    let r = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let inner = r.inset(14.0, 12.0);
    let input_y = inner.bottom() - 12.0;
    assert_eq!(
        canvas.handle_mouse_down(inner.x + 40.0, input_y, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert!(canvas.has_text_focus());
    assert_eq!(
        canvas.text_focus().map(|f| f.field),
        Some(DesktopTextField::NewTodoDraft)
    );

    for ch in "Şifreleri güncelle".chars() {
        assert_eq!(canvas.handle_char(ch), DesktopCanvasEvent::Redraw);
    }
    assert_eq!(canvas.active_todo_draft(), "Şifreleri güncelle");

    // Enter emits TodoAdd(text), clears draft, and clears text focus
    assert_eq!(
        canvas.handle_key_down(VK_RETURN, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::TodoAdd("Şifreleri güncelle".into()))
    );
    assert_eq!(canvas.active_todo_draft(), "");
    assert!(!canvas.has_text_focus());

    // 2. With populated todos: left click on row toggles, clicking right `×` deletes
    let populated = WidgetDataSnapshot::sample_showcase();
    canvas.sync_interactive_data(&populated);
    let first_id = populated.todos[0].id.clone();
    let row0_y = inner.y + 22.0 + 10.0;
    assert_eq!(
        canvas.handle_mouse_down(inner.x + 12.0, row0_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::TodoToggle(first_id.clone()))
    );
    assert_eq!(
        canvas.handle_mouse_down(inner.right() - 10.0, row0_y, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::TodoDelete(first_id))
    );
}

#[test]
fn calendar_day_selection_and_countdown_inline_rename_and_day_steppers() {
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.sync_interactive_data(&data);
    canvas.widgets = vec![
        mk_widget("w-cal", "calendar", "clear-crystal", 48, 64),
        mk_widget("w-cd", "countdown", "neon-hud", 460, 64),
    ];

    // Calendar: click a day number cell -> selects that day
    let rc = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let ic = rc.inset(14.0, 12.0);
    let body_y = ic.y + 22.0;
    let cw = ic.w / 7.0;
    // Click cell index 2 (row 0, col 2)
    assert_eq!(
        canvas.handle_mouse_down(ic.x + cw * 2.5, body_y + 26.0, vp, false),
        DesktopCanvasEvent::Redraw
    );
    let expected_day = data.agenda_day.saturating_sub(6).max(1).saturating_add(2);
    assert_eq!(canvas.selected_calendar_day(), Some(expected_day));

    // Clicking `>` navigates next month and clears selected day
    assert_eq!(
        canvas.handle_mouse_down(ic.right() - 10.0, ic.y + 8.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::CalendarNextMonth)
    );
    assert_eq!(canvas.selected_calendar_day(), None);

    // Countdown: click title -> inline rename with Turkish characters
    let rcd = canvas.resolve_widget_rect(&canvas.widgets[1]);
    let icd = rcd.inset(14.0, 12.0);
    assert_eq!(
        canvas.handle_mouse_down(icd.x + 24.0, icd.y + 8.0, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(
        canvas.text_focus().map(|f| f.field),
        Some(DesktopTextField::CountdownTitle)
    );
    // Ctrl+Delete clears existing title, then type new title + Enter
    let _ = canvas.handle_key_down(VK_DELETE, true);
    for ch in "Büyük Sürüm".chars() {
        assert_eq!(canvas.handle_char(ch), DesktopCanvasEvent::Redraw);
    }
    assert_eq!(
        canvas.handle_key_down(VK_RETURN, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::SetCountdownTitle("Büyük Sürüm".into()))
    );
    assert_eq!(
        canvas.widgets[1].countdown_title.as_deref(),
        Some("Büyük Sürüm")
    );

    // Countdown `+1g` rolls 2027-01-31 -> 2027-02-01, `-1g` rolls back to 2027-01-31
    assert_eq!(
        canvas.handle_mouse_down(icd.right() - 20.0, icd.bottom() - 35.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::AdjustCountdownDays(1))
    );
    assert_eq!(
        canvas.widgets[1].countdown_date.as_deref(),
        Some("2027-02-01")
    );
    assert_eq!(
        canvas.handle_mouse_down(icd.right() - 60.0, icd.bottom() - 35.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::AdjustCountdownDays(-1))
    );
    assert_eq!(
        canvas.widgets[1].countdown_date.as_deref(),
        Some("2027-01-31")
    );
}

#[test]
fn all_six_desktop_skins_cycle_and_render_unmistakably_distinct_pixels() -> Result<()> {
    assert_eq!(DesktopWidgetSkin::ALL.len(), 6);
    assert_eq!(DESKTOP_WIDGET_SKINS.len(), 6);
    for &(id, tr_label) in DESKTOP_WIDGET_SKINS {
        let parsed = DesktopWidgetSkin::from_str_lossy(id);
        assert_eq!(parsed.as_str(), id);
        assert_eq!(desktop_widget_skin_label_tr(id), tr_label);
    }

    // Legacy aliases map cleanly to all 6 distinct skins
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("glass"),
        DesktopWidgetSkin::ClearCrystal
    );
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("neoglass"),
        DesktopWidgetSkin::LiquidGlass
    );
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("editorial"),
        DesktopWidgetSkin::PorcelainMatte
    );
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("frameless"),
        DesktopWidgetSkin::FramelessTypography
    );
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("braun"),
        DesktopWidgetSkin::HardwareDial
    );
    assert_eq!(
        DesktopWidgetSkin::from_str_lossy("matrix"),
        DesktopWidgetSkin::NeonHud
    );

    // set_all_skins & cycle_widget_skin preserve all 6 skins across clamp_all and Undo
    let mut canvas = DesktopCanvas::new(1280.0, 720.0);
    canvas.widgets = vec![
        mk_widget("w-1", "notes", "clear-crystal", 40, 40),
        mk_widget("w-2", "todo", "clear-crystal", 420, 40),
    ];
    assert!(canvas.set_all_skins("neon-hud"));
    assert!(canvas.widgets.iter().all(|w| w.skin == "neon-hud"));
    canvas.clamp_all();
    assert!(canvas.widgets.iter().all(|w| w.skin == "neon-hud"));
    assert!(canvas.undo());
    assert!(canvas.widgets.iter().all(|w| w.skin == "clear-crystal"));

    // Cycling 6 times returns to exact starting skin after visiting all 6
    let mut visited = Vec::new();
    for _ in 0..6 {
        visited.push(canvas.widgets[0].skin.clone());
        assert!(canvas.cycle_widget_skin("w-1"));
    }
    assert_eq!(visited.len(), 6);
    assert_eq!(canvas.widgets[0].skin, "clear-crystal");

    // GPU pixel verification: every one of the 6 skins produces distinct RGBA pixels!
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();

    let mut renders: Vec<(&str, Vec<u8>)> = Vec::new();
    for &(skin_id, _) in DESKTOP_WIDGET_SKINS {
        let mut c = DesktopCanvas::new(420.0, 240.0);
        c.set_sync_theme_to_widgets(false);
        c.widgets = vec![mk_widget("w-skin-test", "notes", skin_id, 24, 24)];
        let rgba = aurora_render::render_offscreen_rgba(&gpu, 420, 240, 96.0, |p, _, _| {
            let _ = c.paint(p, &mut tc, &reg, &dark, 1.0, &data, 1, 1, true);
        })?;
        renders.push((skin_id, rgba.into_raw()));
    }

    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            let diff_px = renders[i]
                .1
                .as_chunks::<4>()
                .0
                .iter()
                .zip(renders[j].1.as_chunks::<4>().0.iter())
                .filter(|(a, b)| {
                    a[0].abs_diff(b[0]) > 4
                        || a[1].abs_diff(b[1]) > 4
                        || a[2].abs_diff(b[2]) > 4
                        || a[3].abs_diff(b[3]) > 4
                })
                .count();
            assert!(
                diff_px > 500,
                "skins `{}` and `{}` must be visually distinct (only {diff_px} differing px)",
                renders[i].0,
                renders[j].0
            );
        }
    }
    Ok(())
}

#[test]
fn dock_widget_variants_catalog_widths_and_distinct_gpu_renders() -> Result<()> {
    // Verify canonical variant lists & Turkish labels
    assert_eq!(
        dock_widget_variants("brightness-slider"),
        &[
            ("default", "Sürgülü Çubuk"),
            ("compact", "Kompakt %"),
            ("pill", "Dolgulu Hap"),
        ]
    );
    assert_eq!(
        dock_widget_variants("volume"),
        dock_widget_variants("volume-slider")
    );
    assert_eq!(dock_widget_variants("clock").len(), 4);
    assert_eq!(dock_widget_variants("media").len(), 10);
    assert_eq!(dock_widget_variants("system").len(), 3);
    assert_eq!(dock_widget_variants("battery").len(), 3);
    assert_eq!(dock_widget_variants("weather").len(), 2);
    assert_eq!(dock_widget_variants("mic-privacy").len(), 2);
    assert_eq!(dock_widget_variants("quick-tools").len(), 2);
    assert_eq!(dock_widget_variants("ai-quota").len(), 2);
    assert_eq!(dock_widget_variants("ai-claude").len(), 2);
    assert_eq!(
        dock_widget_variants("network"),
        &[("default", "Standart"), ("compact", "Kompakt")]
    );

    // Legacy normalized variants map cleanly to canonical IDs
    assert_eq!(
        normalize_dock_widget_variant("brightness-slider", "bar"),
        "default"
    );
    assert_eq!(
        normalize_dock_widget_variant("clock", "editorial-2line"),
        "default"
    );
    assert_eq!(
        normalize_dock_widget_variant("clock", "seconds-tnum"),
        "seconds"
    );
    assert_eq!(
        normalize_dock_widget_variant("mic-privacy", "pill"),
        "default"
    );
    assert_eq!(
        normalize_dock_widget_variant("mic-privacy", "led"),
        "compact"
    );

    let data = WidgetDataSnapshot::sample_showcase();
    let gpu = GpuContext::new()?;
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let mut tc = TextLayoutCache::new();

    for kind in [
        "brightness-slider",
        "volume-slider",
        "clock",
        "media",
        "system",
        "battery",
        "weather",
        "mic-privacy",
        "quick-tools",
        "ai-quota",
        "ai-claude",
    ] {
        let variants = dock_widget_variants(kind);
        let mut shots: Vec<(&str, Vec<u8>)> = Vec::new();
        for &(var_id, _) in variants {
            let w = preferred_dock_widget_width_dip_variant(kind, var_id, &data);
            assert!(
                (50.0..=220.0).contains(&w),
                "{kind}:{var_id} width {w} out of bounds"
            );
            let rgba = aurora_render::render_offscreen_rgba(&gpu, 240, 56, 96.0, |p, _, _| {
                render_dock_widget_in_slot_variant(
                    p,
                    RectF::new(8.0, 6.0, w, 44.0),
                    kind,
                    var_id,
                    &data,
                    &dark,
                    1.0,
                    &mut tc,
                );
            })?;
            let lit = rgba.pixels().filter(|px| px[3] > 60).count();
            assert!(
                lit > 80,
                "dock variant {kind}:{var_id} rendered too few pixels ({lit})"
            );
            shots.push((var_id, rgba.into_raw()));
        }

        for i in 0..shots.len() {
            for j in (i + 1)..shots.len() {
                let diff = shots[i]
                    .1
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(shots[j].1.as_chunks::<4>().0.iter())
                    .filter(|(a, b)| {
                        a[0].abs_diff(b[0]) > 4
                            || a[1].abs_diff(b[1]) > 4
                            || a[2].abs_diff(b[2]) > 4
                            || a[3].abs_diff(b[3]) > 4
                    })
                    .count();
                assert!(
                    diff > 40,
                    "dock widget `{kind}` variants `{}` vs `{}` must render distinctly (only {diff} diff px)",
                    shots[i].0,
                    shots[j].0
                );
            }
        }
    }
    Ok(())
}

#[test]
fn desktop_calendar_month_year_picker_decade_shift_and_turkish_agenda_notes() -> Result<()> {
    assert_eq!(
        TURKISH_MONTHS_SHORT,
        ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"]
    );

    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let mut data = WidgetDataSnapshot::sample_showcase();
    assert!(data.agenda_notes.is_empty());
    data.agenda_notes
        .insert("2026-12-24".into(), vec!["Tasarım incelemesi".into()]);

    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.sync_interactive_data(&data);
    canvas.widgets = vec![mk_widget("w-cal", "calendar", "clear-crystal", 48, 64)];

    let rc = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let ic = rc.inset(14.0, 12.0);
    let body = RectF::new(ic.x, ic.y + 22.0, ic.w, (ic.h - 22.0).max(8.0));

    // 1. Default view is Days (2026-12); header click cycles Days -> Months -> Years -> Days
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Days);
    assert_eq!(canvas.active_calendar_year_month(), (2026, 12));
    let hdr_pt = (ic.x + 40.0, ic.y + 8.0);
    assert_eq!(
        canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Months);
    assert_eq!(
        canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Years);
    assert_eq!(canvas.calendar_year_grid_start(), 2020);

    // 2. In Years view, `<` / `>` shifts decade by -10 / +10
    let prev_pt = (ic.right() - 37.0, ic.y + 8.0);
    let next_pt = (ic.right() - 11.0, ic.y + 8.0);
    assert_eq!(
        canvas.handle_mouse_down(next_pt.0, next_pt.1, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_year_grid_start(), 2030);
    assert_eq!(
        canvas.handle_mouse_down(prev_pt.0, prev_pt.1, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_year_grid_start(), 2020);

    // Header click from Years cycles back to Days
    assert_eq!(
        canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Days);

    // 3. Pick year 2028 (tile index 8 = row 2, col 0 in 2020..=2031) -> Months of 2028,
    //    then pick May (tile index 4 = row 1, col 0) -> Days of May 2028!
    let _ = canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false); // Months
    let _ = canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false); // Years
    let gap = 6.0_f32;
    let pad_top = 4.0_f32;
    let avail_h = (body.h - pad_top - 4.0).max(72.0);
    let tw = ((body.w - gap * 3.0) / 4.0).max(36.0);
    let th = ((avail_h - gap * 2.0) / 3.0).clamp(22.0, 44.0);
    let tile_center = |idx: u8| {
        let x = body.x + f32::from(idx % 4) * (tw + gap) + tw * 0.5;
        let y = body.y + pad_top + f32::from(idx / 4) * (th + gap) + th * 0.5;
        (x, y)
    };

    let (y2028_x, y2028_y) = tile_center(8);
    assert_eq!(
        canvas.handle_mouse_down(y2028_x, y2028_y, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Months);
    assert_eq!(canvas.active_calendar_year_month(), (2028, 12));

    let (may_x, may_y) = tile_center(4); // May = index 4 (5th month)
    assert_eq!(
        canvas.handle_mouse_down(may_x, may_y, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.calendar_view_mode(), DesktopCalendarViewMode::Days);
    assert_eq!(canvas.active_calendar_year_month(), (2028, 5));

    // 4. Click day cell index 4 (day 5 of May 2028) -> selected date key "2028-05-05"
    let cw = body.w / 7.0;
    assert_eq!(
        canvas.handle_mouse_down(body.x + cw * 4.5, body.y + 26.0, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(canvas.selected_calendar_day(), Some(5));
    assert_eq!(canvas.selected_calendar_date_key(), "2028-05-05");

    // 5. Click inline "Ajanda notu..." line -> type Turkish UTF-8 + Backspace -> Enter emits AddAgendaNote!
    let input_y = body.bottom() - 10.0;
    assert_eq!(
        canvas.handle_mouse_down(body.x + 40.0, input_y, vp, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(
        canvas.text_focus().map(|f| f.field),
        Some(DesktopTextField::CalendarAgendaNote)
    );
    for ch in "Öğle toplantısı — ŞubeX".chars() {
        assert_eq!(canvas.handle_char(ch), DesktopCanvasEvent::Redraw);
    }
    assert_eq!(
        canvas.handle_key_down(VK_BACK, false),
        DesktopCanvasEvent::Redraw
    );
    assert_eq!(
        canvas.active_calendar_agenda_draft(),
        "Öğle toplantısı — Şube"
    );
    assert_eq!(
        canvas.handle_key_down(VK_RETURN, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::AddAgendaNote {
            date_key: "2028-05-05".into(),
            text: "Öğle toplantısı — Şube".into(),
        })
    );
    assert_eq!(canvas.active_calendar_agenda_draft(), "");
    assert!(!canvas.has_text_focus());

    // 6. GPU render check across Days, Months, and Years proves all 3 views render distinctly
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let mut tc = TextLayoutCache::new();
    let mut frames: Vec<Vec<u8>> = Vec::new();
    for step in 0..3 {
        if step > 0 {
            let _ = canvas.handle_mouse_down(hdr_pt.0, hdr_pt.1, vp, false);
        }
        let rgba = aurora_render::render_offscreen_rgba(&gpu, 420, 280, 96.0, |p, _, _| {
            let _ = canvas.paint(p, &mut tc, &reg, &dark, 1.0, &data, step + 1, 1, true);
        })?;
        frames.push(rgba.into_raw());
    }
    for i in 0..3 {
        for j in (i + 1)..3 {
            let diff = frames[i]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(frames[j].as_chunks::<4>().0.iter())
                .filter(|(a, b)| {
                    a[0].abs_diff(b[0]) > 4 || a[1].abs_diff(b[1]) > 4 || a[2].abs_diff(b[2]) > 4
                })
                .count();
            assert!(
                diff > 200,
                "Calendar views {i} and {j} must render distinctly (only {diff} diff px)"
            );
        }
    }
    Ok(())
}

#[test]
fn five_media_styles_four_clock_styles_and_new_flagship_widget_actions() -> Result<()> {
    // 1. Canonical Desktop variant catalogs match Studio & Artistry spec
    let media_vars = desktop_widget_variants("media");
    assert_eq!(
        media_vars,
        &[
            ("default", "Stüdyo Cam"),
            ("vinyl", "Vinil Pikap"),
            ("artwork-hero", "Albüm Vitrin"),
            ("minimal-wave", "Minimal Dalga"),
            ("cassette", "Braun Kaset"),
        ]
    );
    assert_eq!(
        desktop_widget_variants("clock"),
        &[
            ("default", "Editoryal"),
            ("analog", "Braun AW10"),
            ("word-clock", "Kelime Saati"),
            ("flip", "Mekanik Flip"),
            ("orbital", "Yörünge Kronograf"),
            ("swiss-railway", "İsviçre Garı (SBB)"),
            ("chronograph", "Mekanik Kronograf"),
            ("nixie-tube", "Nixie Vakum Tüpü"),
            ("dot-matrix", "LED Matris"),
            ("solar-horizon", "Güneş Ufku"),
        ]
    );
    assert_eq!(
        normalize_desktop_widget_variant("media", "studio-strip"),
        "default"
    );
    assert_eq!(
        normalize_desktop_widget_variant("clock", "word-tr"),
        "word-clock"
    );

    // 2. Interactive hits on Pomodoro [15d|25d|45d], Network LAN IP copy, and Habits +1
    let vp = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    let data = WidgetDataSnapshot::sample_showcase();
    let mut canvas = DesktopCanvas::new(vp.w, vp.h);
    canvas.sync_interactive_data(&data);
    canvas.widgets = vec![
        mk_widget("w-pomo", "pomodoro", "clear-crystal", 40, 40),
        mk_widget("w-net", "network-desk", "clear-crystal", 440, 40),
        mk_widget("w-hab", "habits-desk", "clear-crystal", 840, 40),
    ];

    // Pomodoro duration pills emit PomodoroSetMinutes(15 | 25 | 45)
    let rp = canvas.resolve_widget_rect(&canvas.widgets[0]);
    let ip = rp.inset(14.0, 12.0);
    let body_p = RectF::new(ip.x, ip.y + 22.0, ip.w, ip.h - 22.0);
    let dial_r = 40.0_f32.min(body_p.h * 0.44);
    let tx = body_p.x + dial_r * 2.0 + 24.0;
    let py = body_p.y + 56.0;
    assert_eq!(
        canvas.handle_mouse_down(tx + 12.0, py, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::PomodoroSetMinutes(15))
    );

    // Network LAN IP copy pill emits CopyLanIp
    let rn = canvas.resolve_widget_rect(&canvas.widgets[1]);
    let inet = rn.inset(14.0, 12.0);
    assert_eq!(
        canvas.handle_mouse_down(inet.right() - 40.0, inet.bottom() - 12.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::CopyLanIp)
    );

    // Habits +1 button on row 0 emits HabitIncrement("water")
    let rh = canvas.resolve_widget_rect(&canvas.widgets[2]);
    let ih = rh.inset(14.0, 12.0);
    let hb = RectF::new(ih.x, ih.y + 22.0, ih.w, ih.h - 22.0);
    assert_eq!(
        canvas.handle_mouse_down(hb.right() - 16.0, hb.y + 18.0, vp, false),
        DesktopCanvasEvent::Action(DesktopWidgetAction::HabitIncrement("water".into()))
    );

    // 3. GPU render check: all 5 Media styles render unmistakably distinct pixels
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let mut tc = TextLayoutCache::new();
    let mut shots: Vec<(&str, Vec<u8>)> = Vec::new();
    for &(var_id, _) in media_vars {
        let mut w = mk_widget("w-m", "media", "liquid-glass", 20, 20);
        w.variant = var_id.into();
        let mut c = DesktopCanvas::new(420.0, 220.0);
        c.widgets = vec![w];
        let rgba = aurora_render::render_offscreen_rgba(&gpu, 420, 220, 96.0, |p, _, _| {
            let _ = c.paint(p, &mut tc, &reg, &dark, 1.0, &data, 1, 1, true);
        })?;
        shots.push((var_id, rgba.into_raw()));
    }
    for i in 0..shots.len() {
        for j in (i + 1)..shots.len() {
            let diff = shots[i]
                .1
                .as_chunks::<4>()
                .0
                .iter()
                .zip(shots[j].1.as_chunks::<4>().0.iter())
                .filter(|(a, b)| {
                    a[0].abs_diff(b[0]) > 4 || a[1].abs_diff(b[1]) > 4 || a[2].abs_diff(b[2]) > 4
                })
                .count();
            assert!(
                diff > 600,
                "Media styles `{}` vs `{}` must render distinctly (only {diff} diff px)",
                shots[i].0,
                shots[j].0
            );
        }
    }
    Ok(())
}

#[test]
fn sync_theme_to_widgets_inherits_active_theme_material_and_contrast_boost() -> Result<()> {
    let mut canvas = DesktopCanvas::new(420.0, 240.0);
    assert!(
        canvas.is_sync_theme_to_widgets(),
        "DesktopCanvas must default to sync_theme_to_widgets == true"
    );
    canvas.widgets = vec![mk_widget("w-sync", "notes", "hardware-dial", 24, 24)];

    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let win = WindowsSystemPalette::default();
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();

    let bosphorus = resolve_theme_by_id("bosphorus-dusk", &win, None);
    let ceramic = resolve_theme_by_id("solar-ceramic", &win, None);
    let boosted_ov = UserOverrides {
        contrast_boost: 1.0,
        ..Default::default()
    };
    let bosphorus_boosted = resolve_theme_by_id("bosphorus-dusk", &win, Some(&boosted_ov));

    let render_with =
        |c: &DesktopCanvas, theme: &aurora_design::ThemeSnapshot| -> Result<Vec<u8>> {
            let mut local_tc = TextLayoutCache::new();
            let img = aurora_render::render_offscreen_rgba(&gpu, 420, 240, 96.0, |p, _, _| {
                let _ = c.paint(p, &mut local_tc, &reg, theme, 1.0, &data, 1, 1, true);
            })?;
            Ok(img.into_raw())
        };
    let px_diff = |a: &[u8], b: &[u8]| -> usize {
        a.as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0.iter())
            .filter(|(p, q)| {
                p[0].abs_diff(q[0]) > 4
                    || p[1].abs_diff(q[1]) > 4
                    || p[2].abs_diff(q[2]) > 4
                    || p[3].abs_diff(q[3]) > 4
            })
            .count()
    };

    // 1. With sync_theme_to_widgets ON, switching dark Bosphorus -> light SolarCeramic dramatically
    //    transforms the card surface/ink even when inst.skin was originally "hardware-dial".
    let synced_dark = render_with(&canvas, &bosphorus)?;
    let synced_light = render_with(&canvas, &ceramic)?;
    assert!(
        px_diff(&synced_dark, &synced_light) > 15_000,
        "theme-synced widget must transform completely between dark & light themes"
    );

    // 2. Contrast boost 1.0 visibly sharpens theme-synced widget chrome vs 0.0.
    let synced_boosted = render_with(&canvas, &bosphorus_boosted)?;
    assert!(
        px_diff(&synced_dark, &synced_boosted) > 400,
        "contrast_boost == 1.0 must visibly sharpen synced desktop widget contrast"
    );

    // 3. Turning sync_theme_to_widgets OFF restores the explicit "hardware-dial" skin distinctly.
    canvas.set_sync_theme_to_widgets(false);
    assert!(!canvas.is_sync_theme_to_widgets());
    let explicit_hw = render_with(&canvas, &bosphorus)?;
    assert!(
        px_diff(&synced_dark, &explicit_hw) > 1_000,
        "explicit hardware-dial skin must differ from theme-synced ClearCrystal card"
    );

    // 4. Dock widgets also honor active Signature themes & contrast boost seamlessly.
    let dock_std = aurora_render::render_offscreen_rgba(&gpu, 200, 52, 96.0, |p, _, _| {
        render_dock_widget_in_slot_variant(
            p,
            RectF::new(8.0, 4.0, 140.0, 44.0),
            "clock",
            "default",
            &data,
            &bosphorus,
            1.0,
            &mut tc,
        );
    })?
    .into_raw();
    let dock_light = aurora_render::render_offscreen_rgba(&gpu, 200, 52, 96.0, |p, _, _| {
        render_dock_widget_in_slot_variant(
            p,
            RectF::new(8.0, 4.0, 140.0, 44.0),
            "clock",
            "default",
            &data,
            &ceramic,
            1.0,
            &mut tc,
        );
    })?
    .into_raw();
    assert!(
        px_diff(&dock_std, &dock_light) > 250,
        "Dock widgets must adapt crisply between dark & light Signature themes"
    );
    Ok(())
}
