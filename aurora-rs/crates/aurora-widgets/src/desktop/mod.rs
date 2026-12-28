//! Pure Native `HWND_BOTTOM` Desktop Widget Canvas & all 23 Aurora Desktop Widgets.

pub mod art_album;
pub mod art_primitives;
pub mod canvas;
pub mod canvas_edit_paint;
pub mod canvas_gesture;
pub mod canvas_hit;
pub mod canvas_input;
pub mod canvas_text;
pub mod presets;
pub mod skin_frame;
pub mod skins;
pub mod widgets_ambient;
pub mod widgets_calendar;
pub mod widgets_calendar_state;
pub mod widgets_calendar_styles;
pub mod widgets_clock;
pub mod widgets_clock_chrono;
pub mod widgets_clock_digital;
pub mod widgets_clock_horology;
pub mod widgets_clock_solar;
pub mod widgets_clock_styles;
pub mod widgets_extras;
pub mod widgets_extras_styles;
pub mod widgets_flagship_net_habits;
pub mod widgets_flagship_new;
pub mod widgets_flagship_styles;
pub mod widgets_flagship_styles_b;
pub mod widgets_focus;
pub mod widgets_focus_rings;
pub mod widgets_focus_styles;
pub mod widgets_media;
pub mod widgets_media_styles;
pub mod widgets_media_styles_b;
pub mod widgets_productivity;
pub mod widgets_productivity_styles;
pub mod widgets_telemetry;
pub mod widgets_telemetry_styles;
pub mod widgets_tools;
pub mod widgets_tools_styles;
pub mod widgets_tools_styles_b;
pub mod widgets_variants;
pub mod widgets_weather;
pub mod widgets_weather_styles;

pub use canvas::*;
pub use canvas_input::*;
pub use canvas_text::*;
pub use presets::*;
pub use skin_frame::*;
pub use skins::*;
pub use widgets_calendar_state::{
    DesktopCalendarViewMode, ENGLISH_MONTHS_FULL, ENGLISH_MONTHS_SHORT, TURKISH_MONTHS_FULL,
    TURKISH_MONTHS_SHORT,
};
pub use widgets_clock::format_turkish_word_clock;
pub use widgets_variants::{
    desktop_widget_variant_label_tr, desktop_widget_variants, normalize_desktop_widget_variant,
};

use crate::traits::DesktopWidget;

/// Constructs all 23 canonical Aurora Pure Native Desktop Widgets.
pub fn all_desktop_widgets() -> Vec<Box<dyn DesktopWidget>> {
    let mut out: Vec<Box<dyn DesktopWidget>> = Vec::with_capacity(23);
    out.extend(widgets_ambient::widgets());
    out.extend(widgets_clock::widgets());
    out.extend(widgets_media::widgets());
    out.extend(widgets_weather::widgets());
    out.extend(widgets_telemetry::widgets());
    out.extend(widgets_productivity::widgets());
    out.extend(widgets_focus::widgets());
    out.extend(widgets_tools::widgets());
    out.extend(widgets_extras::widgets());
    out.extend(widgets_flagship_new::widgets());
    out
}
