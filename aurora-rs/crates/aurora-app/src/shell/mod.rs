//! Pure Native GPU Shell host, display topology hardening, AppBar sync, surface orchestration,
//! event-driven zero-polling loop, hit-test dispatch, worker replies, transient overlays, and bench/smoke modes.

pub mod appbar_sync;
pub mod bench_mode;
pub mod dwm_hub;
pub mod event_loop;
pub mod fullscreen_sync;
pub mod hit_dispatch;
pub mod hook_handlers;
pub mod host;
pub mod icon_loader;
pub mod node_map;
pub mod replies;
pub mod surfaces;
pub mod surfaces_overlays;
pub mod surfaces_render;
pub mod sync_timers;
pub mod theme_sync;
pub mod topology;
pub mod transient_overlay;
pub mod widgets_actions;
pub mod widgets_input;
