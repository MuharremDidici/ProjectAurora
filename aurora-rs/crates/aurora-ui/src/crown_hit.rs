//! Dynamic Island Drop Chooser & SuperShelf hit-zone geometry, image detection,
//! `CrownState` drop-state transitions, and canonical `NodeId -> UiAction` mapping.

use aurora_render::{NodeId, RectF};

use crate::actions::{DropActionZone, UiAction};
use crate::crown::CrownState;
use crate::crown_shelf::crown_shelf_node_action;
use crate::snapshot::ShellViewModel;

/// The 4 top-level tabs inside the expanded Dynamic Island Control Deck (`Item #8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CrownTab {
    #[default]
    LiveStage,
    SuperShelf,
    Tools,
    Telemetry,
}

impl CrownTab {
    pub const ALL: [Self; 4] = [
        Self::LiveStage,
        Self::SuperShelf,
        Self::Tools,
        Self::Telemetry,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::LiveStage => "Canlı Sahne",
            Self::SuperShelf => "Süper Raf",
            Self::Tools => "Araçlar",
            Self::Telemetry => "Telemetri",
        }
    }
    pub const fn index(self) -> usize {
        match self {
            Self::LiveStage => 0,
            Self::SuperShelf => 1,
            Self::Tools => 2,
            Self::Telemetry => 3,
        }
    }
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::LiveStage),
            1 => Some(Self::SuperShelf),
            2 => Some(Self::Tools),
            3 => Some(Self::Telemetry),
            _ => None,
        }
    }
}

/// Canonical format codes for the 5 inline image-conversion/archive pills inside Card 3.
pub const DROP_IMAGE_FORMATS: [&str; 5] = ["png", "jpg", "webp", "ico", "zip"];
/// Human-readable labels matching [`DROP_IMAGE_FORMATS`].
pub const DROP_IMAGE_FORMAT_LABELS: [&str; 5] = ["PNG", "JPG", "WebP", "ICO", "ZIP"];

/// Drop Chooser `×` dismiss button [`NodeId`].
pub const NODE_CROWN_DROP_DISMISS: NodeId = NodeId(5_700);
/// Drop Chooser Card 1 (`Süper Rafa Ekle`) [`NodeId`].
pub const NODE_CROWN_DROP_ZONE_SHELF: NodeId = NodeId(5_701);
/// Drop Chooser Card 2 (`QR ile Telefona Gönder`) [`NodeId`].
pub const NODE_CROWN_DROP_ZONE_QR: NodeId = NodeId(5_702);
/// Drop Chooser Card 3 (`Hızlı Dönüştür / ZIP`) [`NodeId`].
pub const NODE_CROWN_DROP_ZONE_CONVERT: NodeId = NodeId(5_703);
/// Base [`NodeId`] for the 5 inline format pills (`5_710..5_715`: PNG, JPG, WebP, ICO, ZIP).
pub const NODE_CROWN_DROP_FMT_BASE: u64 = 5_710;

/// Maps an X coordinate in local DIPs across `bounds` into one of 3 equal drop-zone thirds:
/// left third -> [`DropActionZone::Shelf`], middle third -> [`DropActionZone::QrShare`],
/// right third -> [`DropActionZone::Convert`].
pub fn drop_zone_at_x(x_dip: f32, bounds: RectF) -> DropActionZone {
    let w = bounds.w.max(1.0);
    let rel = ((x_dip - bounds.x) / w).clamp(0.0, 1.0);
    if rel < (1.0 / 3.0) {
        DropActionZone::Shelf
    } else if rel < (2.0 / 3.0) {
        DropActionZone::QrShare
    } else {
        DropActionZone::Convert
    }
}

/// Returns `true` when `path` ends with a convertible raster image extension.
pub fn is_convertible_image_path(path: &str) -> bool {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    let Some(dot) = trimmed.rfind('.') else {
        return false;
    };
    if trimmed[dot..].contains(['\\', '/']) {
        return false;
    }
    matches!(
        trimmed[dot + 1..].to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico" | "gif" | "tif" | "tiff"
    )
}

pub(crate) fn file_name_from_path(path: &str) -> &str {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Dosya")
}

/// Maps any Drop Chooser (`5_700..5_715`) or SuperShelf (`5_800..5_890`) [`NodeId`] to [`UiAction`].
pub fn crown_drop_node_action(nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
    match nid.0 {
        id if id == NODE_CROWN_DROP_DISMISS.0 => Some(UiAction::DropChooserDismiss),
        id if id == NODE_CROWN_DROP_ZONE_SHELF.0 => Some(UiAction::DropChooserSelect {
            zone: DropActionZone::Shelf,
            format: None,
        }),
        id if id == NODE_CROWN_DROP_ZONE_QR.0 => Some(UiAction::DropChooserSelect {
            zone: DropActionZone::QrShare,
            format: None,
        }),
        id if id == NODE_CROWN_DROP_ZONE_CONVERT.0 => Some(UiAction::DropChooserSelect {
            zone: DropActionZone::Convert,
            format: None,
        }),
        id if (NODE_CROWN_DROP_FMT_BASE
            ..NODE_CROWN_DROP_FMT_BASE + DROP_IMAGE_FORMATS.len() as u64)
            .contains(&id) =>
        {
            let fmt = *DROP_IMAGE_FORMATS.get((id - NODE_CROWN_DROP_FMT_BASE) as usize)?;
            Some(UiAction::DropChooserSelect {
                zone: DropActionZone::Convert,
                format: Some(fmt.to_string()),
            })
        }
        _ => crown_shelf_node_action(nid, vm),
    }
}

impl CrownState {
    pub fn set_drag_hover(&mut self, active: bool) {
        self.drag_hover_active = active;
        if !active {
            self.drag_hover_zone = None;
        }
    }

    pub fn set_drag_hover_at(&mut self, x_dip: f32, bounds: RectF) -> DropActionZone {
        let zone = drop_zone_at_x(x_dip, bounds);
        self.drag_hover_active = true;
        self.drag_hover_zone = Some(zone);
        zone
    }

    pub fn clear_drag_hover(&mut self) {
        self.drag_hover_active = false;
        self.drag_hover_zone = None;
    }

    pub fn open_drop_chooser(&mut self, paths: Vec<String>) {
        self.clear_drag_hover();
        self.pending_drop_paths = paths;
        self.drop_chooser_open = !self.pending_drop_paths.is_empty();
        if self.drop_chooser_open {
            self.set_expanded(true);
        }
    }

    pub fn dismiss_drop_chooser(&mut self) {
        self.drop_chooser_open = false;
        self.pending_drop_paths.clear();
    }
}
