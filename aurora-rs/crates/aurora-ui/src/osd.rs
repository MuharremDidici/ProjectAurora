//! Pure Native spring-animated **Hardware OSD HUD** supporting all 8 canonical kinds:
//! `volume`, `mute`, `brightness`, `mic`, `capslock`, `numlock`, `bluetooth`, `bluetoothLow`.

use aurora_core::{HardwareOsdEvent, Spring, SpringConfig, SpringPreset};
use aurora_design::{MaterialKind, MaterialSpec, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, HitAction, IconKind, LayoutFrame, LayoutNode, NodeId, Painter, RectF,
    TextAlign, TextLayoutCache,
};

/// All 10 canonical Hardware OSD HUD kinds (including AC charger plug-in / battery mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OsdKind {
    Volume,
    Mute,
    Brightness,
    Mic,
    CapsLock,
    NumLock,
    Bluetooth,
    BluetoothLow,
    PowerCharging,
    PowerBattery,
}

impl OsdKind {
    pub const ALL: [Self; 10] = [
        Self::Volume,
        Self::Mute,
        Self::Brightness,
        Self::Mic,
        Self::CapsLock,
        Self::NumLock,
        Self::Bluetooth,
        Self::BluetoothLow,
        Self::PowerCharging,
        Self::PowerBattery,
    ];

    pub fn from_event_kind(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "mute" => Self::Mute,
            "brightness" => Self::Brightness,
            "mic" | "microphone" => Self::Mic,
            "capslock" | "caps" => Self::CapsLock,
            "numlock" | "num" => Self::NumLock,
            "bluetooth" | "bt" => Self::Bluetooth,
            "bluetoothlow" | "btlow" | "bluetooth-low" => Self::BluetoothLow,
            "powercharging" | "charging" | "power-charging" => Self::PowerCharging,
            "powerbattery" | "battery" | "power-battery" => Self::PowerBattery,
            _ => Self::Volume,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::Mute => "mute",
            Self::Brightness => "brightness",
            Self::Mic => "mic",
            Self::CapsLock => "capslock",
            Self::NumLock => "numlock",
            Self::Bluetooth => "bluetooth",
            Self::BluetoothLow => "bluetoothLow",
            Self::PowerCharging => "powerCharging",
            Self::PowerBattery => "powerBattery",
        }
    }

    pub const fn icon(self, active: bool) -> IconKind {
        match self {
            Self::Volume => IconKind::Volume,
            Self::Mute => IconKind::Mute,
            Self::Brightness => IconKind::Sun,
            Self::Mic => {
                if active {
                    IconKind::Mic
                } else {
                    IconKind::MicOff
                }
            }
            Self::CapsLock | Self::NumLock => IconKind::Keyboard,
            Self::Bluetooth | Self::BluetoothLow => IconKind::Bluetooth,
            Self::PowerCharging => IconKind::Bolt,
            Self::PowerBattery => IconKind::Battery,
        }
    }

    pub const fn uses_progress_bar(self) -> bool {
        matches!(
            self,
            Self::Volume
                | Self::Mute
                | Self::Brightness
                | Self::Bluetooth
                | Self::BluetoothLow
                | Self::PowerCharging
                | Self::PowerBattery
        )
    }
}

/// Spring-animated Hardware OSD HUD state with automatic hide timer.
pub struct OsdHudState {
    pub visible: bool,
    pub kind: OsdKind,
    pub label: String,
    pub value_text: String,
    pub active: bool,
    pub remaining_ms: u32,
    pub bar_spring: Spring,
    pub opacity_spring: Spring,
}

impl Default for OsdHudState {
    fn default() -> Self {
        Self::new()
    }
}

impl OsdHudState {
    pub fn new() -> Self {
        Self {
            visible: false,
            kind: OsdKind::Volume,
            label: String::new(),
            value_text: String::new(),
            active: true,
            remaining_ms: 0,
            bar_spring: Spring::new(0.0, SpringConfig::OSD_BAR),
            opacity_spring: Spring::from_preset(0.0, SpringPreset::GentleSettle),
        }
    }

    /// Shows or smoothly updates the OSD pill from a typed [`HardwareOsdEvent`].
    pub fn trigger(&mut self, event: &HardwareOsdEvent) {
        self.kind = OsdKind::from_event_kind(&event.kind);
        self.label = event.label.clone();
        self.value_text = event.value_text.clone();
        self.active = event.active;
        self.remaining_ms = event.duration_ms.clamp(600, 6_000);
        self.visible = true;
        self.opacity_spring.set_target(1.0);
        if let Some(pct) = event.percent {
            self.bar_spring.set_target(f32::from(pct.min(100)) / 100.0);
        } else {
            self.bar_spring
                .set_target(if event.active { 1.0 } else { 0.0 });
        }
    }

    pub fn dismiss(&mut self) {
        self.remaining_ms = 0;
        self.opacity_spring.set_target(0.0);
    }

    /// Steps OSD springs & auto-dismiss countdown. Returns `true` while still animating/visible.
    pub fn step(&mut self, dt_sec: f32, reduced_motion: bool) -> bool {
        if !self.visible && self.opacity_spring.value <= 0.005 {
            return false;
        }
        let dt_ms = (dt_sec.max(0.0) * 1000.0).round() as u32;
        if self.remaining_ms > 0 {
            self.remaining_ms = self.remaining_ms.saturating_sub(dt_ms);
            if self.remaining_ms == 0 {
                self.opacity_spring.set_target(0.0);
            }
        }
        let a1 = self.bar_spring.step_with_motion(dt_sec, reduced_motion);
        let a2 = self.opacity_spring.step_with_motion(dt_sec, reduced_motion);
        if self.remaining_ms == 0 && self.opacity_spring.value <= 0.01 {
            self.visible = false;
            return false;
        }
        a1 || a2 || self.remaining_ms > 0
    }
}

/// Paints a single Hardware OSD HUD pill inside `rect` (usable live or inside golden showcases).
#[allow(clippy::too_many_arguments)]
pub fn draw_osd_pill(
    painter: &Painter<'_>,
    rect: RectF,
    kind: OsdKind,
    label: &str,
    value_text: &str,
    ratio_0_1: f32,
    active: bool,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    let rad = rect.h * 0.5;
    let mat = MaterialSpec::resolve(
        MaterialKind::ClearCrystal,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    painter.draw_crystal_surface(rect, rad, theme, &mat, true);

    let accent = match kind {
        OsdKind::PowerCharging => theme.state_success,
        OsdKind::PowerBattery if !active => theme.state_warning,
        OsdKind::Mute | OsdKind::BluetoothLow => theme.state_danger,
        OsdKind::Mic if !active => theme.state_danger,
        OsdKind::CapsLock | OsdKind::NumLock if active => theme.state_warning,
        OsdKind::Bluetooth => theme.state_info,
        _ => theme.accent_primary,
    };

    painter.draw_icon(
        kind.icon(active),
        rect.x + 24.0,
        rect.center_y(),
        17.0,
        accent,
    );

    if kind.uses_progress_bar() {
        painter.draw_text_role(
            label,
            RectF::new(rect.x + 42.0, rect.y + 6.0, rect.w - 102.0, 16.0),
            TypeRole::ChipPrimary,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            value_text,
            RectF::new(rect.right() - 58.0, rect.y + 6.0, 44.0, 16.0),
            TypeRole::ControlNumeric,
            theme.text_primary,
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );

        let track = RectF::new(rect.x + 42.0, rect.bottom() - 14.0, rect.w - 58.0, 5.0);
        painter.fill_rounded_rect(track, 2.5, theme.surface3);
        let fill_w = (track.w * ratio_0_1.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 0.5 {
            painter.fill_rounded_rect(RectF::new(track.x, track.y, fill_w, track.h), 2.5, accent);
        }
    } else {
        painter.draw_text_role(
            label,
            RectF::new(rect.x + 42.0, rect.y, rect.w - 122.0, rect.h),
            TypeRole::RowTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        let pill_r = RectF::new(rect.right() - 74.0, rect.center_y() - 11.0, 60.0, 22.0);
        let pill_bg = if active { accent } else { theme.surface3 };
        let pill_ink = if active {
            aurora_design::pick_readable_ink_color(accent)
        } else {
            theme.text_secondary
        };
        painter.fill_rounded_rect(pill_r, 11.0, pill_bg);
        painter.draw_text_role(
            value_text,
            pill_r,
            TypeRole::MicroBadge,
            pill_ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
}

/// Renders the live centered Hardware OSD HUD into `painter` and emits its [`LayoutFrame`].
#[allow(clippy::too_many_arguments)]
pub fn render_osd_hud(
    painter: &Painter<'_>,
    viewport_dip: RectF,
    dpi_scale: f32,
    revision: u64,
    generation_token: u64,
    state: &OsdHudState,
    theme: &ThemeSnapshot,
    text_cache: &mut TextLayoutCache,
) -> LayoutFrame {
    let mut builder = LayoutFrame::builder(revision, generation_token, viewport_dip, dpi_scale);
    if !state.visible || state.opacity_spring.value <= 0.02 {
        return builder.build();
    }
    let w = 256.0_f32.min(viewport_dip.w - 24.0);
    let h = 48.0_f32;
    let r = RectF::new(
        viewport_dip.center_x() - w * 0.5,
        viewport_dip.bottom() - h - 84.0,
        w,
        h,
    );
    builder.push_opaque_shell(r);
    draw_osd_pill(
        painter,
        r,
        state.kind,
        &state.label,
        &state.value_text,
        state.bar_spring.value,
        state.active,
        theme,
        dpi_scale,
        text_cache,
    );
    builder.push_node(LayoutNode {
        id: NodeId(9_001),
        bounds: r,
        clip: None,
        z_index: 20,
        interactive: false,
        focusable: false,
        focus_order: None,
        action: HitAction::None,
        a11y: A11yNode::new(
            A11yRole::Status,
            format!("{} {}", state.label, state.value_text),
            generation_token,
        ),
        tooltip: None,
    });
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_osd_kinds_trigger_animate_and_auto_dismiss() {
        assert_eq!(OsdKind::ALL.len(), 10);
        for kind in OsdKind::ALL {
            assert_eq!(OsdKind::from_event_kind(kind.as_str()), kind);
        }

        let mut osd = OsdHudState::new();
        osd.trigger(&HardwareOsdEvent {
            kind: "bluetoothLow".into(),
            label: "WH-1000XM5".into(),
            value_text: "12%".into(),
            percent: Some(12),
            active: true,
            duration_ms: 800,
        });
        assert!(osd.visible);
        assert_eq!(osd.kind, OsdKind::BluetoothLow);

        // Advance with reduced_motion past 800 ms -> cleanly auto-dismisses
        assert!(osd.step(0.4, true));
        assert!(osd.visible);
        assert!(!osd.step(0.5, true));
        assert!(!osd.visible);
    }
}
