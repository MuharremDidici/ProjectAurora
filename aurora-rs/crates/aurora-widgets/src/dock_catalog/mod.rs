//! Curated Pure Native Dock & Dynamic Island Widget Catalog (66 distinct registered widgets).

pub mod ai_providers;
pub mod chip_style;
pub mod core_primary;
pub mod core_primary_b;
pub mod core_secondary;
pub mod core_secondary_b;
pub mod dev_ai;
pub mod media_ambience;
pub mod network;
pub mod productivity;
pub mod productivity_b;
pub mod system_hw;
pub mod system_hw_b;

use crate::traits::DockWidget;

/// Constructs all 66 built-in Pure Native Dock & Dynamic Island widgets.
pub fn all_dock_widgets() -> Vec<Box<dyn DockWidget>> {
    let mut list: Vec<Box<dyn DockWidget>> = Vec::with_capacity(68);
    list.extend(core_primary::widgets());
    list.extend(core_primary_b::widgets());
    list.extend(core_secondary::widgets());
    list.extend(core_secondary_b::widgets());
    list.extend(system_hw::widgets());
    list.extend(system_hw_b::widgets());
    list.extend(network::widgets());
    list.extend(dev_ai::widgets());
    list.extend(ai_providers::widgets());
    list.extend(productivity::widgets());
    list.extend(productivity_b::widgets());
    list.extend(media_ambience::widgets());
    list
}
