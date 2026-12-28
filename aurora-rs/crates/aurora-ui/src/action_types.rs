//! Typed overlay window events and Dynamic Island drop-zone enums shared across `aurora-ui`.

use aurora_core::PhysicalRect;

/// Backward-compatible alias for [`OverlayEvent`].
pub type WindowEvent = OverlayEvent;

/// The 3 interactive drop action zones of the Dynamic Island / Aurora Crown (`Item #2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropActionZone {
    /// Stash dropped file(s)/folder(s) on the temporary Super Shelf (`Süper Rafa Ekle`).
    Shelf,
    /// Instant LAN Wi-Fi QR AirDrop transfer (`QR ile Telefona Gönder`).
    QrShare,
    /// Quick local image format conversion (`PNG`/`JPG`/`WebP`/`ICO`) or ZIP archiving (`Hızlı Dönüştür / ZIP`).
    Convert,
}

impl DropActionZone {
    pub const ALL: [Self; 3] = [Self::Shelf, Self::QrShare, Self::Convert];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Shelf => "Süper Rafa Ekle",
            Self::QrShare => "QR ile Gönder",
            Self::Convert => "Hızlı Dönüştür / ZIP",
        }
    }
}

/// Typed Win32 events delivered from [`crate::ShellOverlayWindow`] to the Pure Native UI loop.
#[derive(Debug, Clone)]
pub enum OverlayEvent {
    MouseMove {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        button_down: bool,
        shift_down: bool,
        ctrl_down: bool,
    },
    MouseLeave {
        win_id: usize,
    },
    LeftDown {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    LeftUp {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    DoubleClick {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    MiddleClick {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    RightClick {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    Wheel {
        win_id: usize,
        delta: i32,
        x_dip: f32,
        y_dip: f32,
        shift_down: bool,
        ctrl_down: bool,
    },
    KeyDown {
        win_id: usize,
        vk: u16,
        ctrl: bool,
        shift: bool,
    },
    CharInput {
        win_id: usize,
        ch: char,
    },
    ImeComposition {
        win_id: usize,
        composition: Option<String>,
        committed: Option<String>,
    },
    ImeEnd {
        win_id: usize,
    },
    Hotkey {
        id: i32,
    },
    /// Legacy `WM_DROPFILES` fallback event carrying dropped local paths.
    FilesDropped {
        win_id: usize,
        paths: Vec<String>,
    },
    /// Live COM `IDropTarget` `DragEnter`/`DragOver` coordinate in window-local DIPs.
    DragHover {
        win_id: usize,
        x_dip: f32,
        y_dip: f32,
    },
    /// Live COM `IDropTarget` `DragLeave` notification when a dragged payload exits the overlay.
    DragLeave {
        win_id: usize,
    },
    /// Live COM `IDropTarget` `Drop` delivering Explorer paths plus exact local drop DIPs.
    FilesDroppedAt {
        win_id: usize,
        paths: Vec<String>,
        x_dip: f32,
        y_dip: f32,
    },
    Deactivated {
        win_id: usize,
    },
    DpiChanged {
        win_id: usize,
        dpi_scale: f32,
        suggested_bounds_px: PhysicalRect,
    },
    DisplayChanged,
    PowerChanged,
    DisplayPowerChanged {
        source: &'static str,
        is_display_off: bool,
        is_wake: bool,
    },
    PowerResumed,
    SessionUnlocked,
    TaskbarRecreated,
}
