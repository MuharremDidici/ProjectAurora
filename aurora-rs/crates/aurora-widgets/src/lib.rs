#![forbid(unsafe_code)]
//! **Project Aurora v9.0 Pure Native Widget Engine (`aurora-widgets`)**.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero per-widget OS threads or timers,
//! demand-gated via [`WidgetDemand`] bitflags:
//! - **66 curated native Dock & Island widgets** across 6 categories with selectable
//!   visual variants ([`dock_variants`]).
//! - **23 native `HWND_BOTTOM` Desktop Widgets** & [`DesktopCanvas`] (6 unmistakable skins,
//!   5 flagship Media Player styles, 4 Clock styles, 4 new Studio widgets, inline Turkish UTF-8
//!   editing for Notes/Todo/Countdown, interactive Calendar, 6 zero-overlap presets, snap-to-grid,
//!   DIP clamp, Undo/Redo, Edit Mode banner, occlusion pause, and 100% transparent empty-desktop
//!   `LayoutFrame` click-through export).
//! - **Declarative Sandboxed Custom Widget SDK** ([`CustomWidgetManifest`]) with bounded
//!   template interpolation and strict data-source allowlisting.

pub mod custom_sdk;
pub mod custom_sdk_sanitize;
pub mod data;
mod data_fixtures;
pub mod demand;
pub mod desktop;
pub mod dock_catalog;
pub mod dock_media_paint;
mod dock_media_paint_b;
mod dock_media_paint_c;
mod dock_media_paint_d;
pub mod dock_slot_render;
pub mod dock_variants;
mod dock_variants_paint;
mod dock_variants_paint_b;
pub mod registry;
pub mod showcase;
pub mod showcase_atelier;
pub mod showcase_clocks;
pub mod showcase_desktop_styles;
pub mod showcase_dock_media;
pub mod showcase_media;
pub mod traits;

pub use custom_sdk::*;
pub use data::*;
pub use demand::*;
pub use desktop::*;
pub use dock_media_paint::dock_media_controls_sub_hit;
pub use dock_slot_render::*;
pub use dock_variants::*;
pub use registry::*;
pub use showcase::*;
pub use traits::*;
