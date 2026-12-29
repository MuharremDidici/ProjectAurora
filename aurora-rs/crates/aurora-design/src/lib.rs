#![forbid(unsafe_code)]
//! **Aurora Crystal v9** — Single-authority pure safe Rust design system crate.
//!
//! Provides WCAG 2.1 contrast math, hardware material specs (including Rec. 709 Adaptive
//! Luminance Limiter and Snell `n = 1.5` prism rims), the 4-layer `ThemeSnapshot` cascade
//! with lazy `220 ms` crossfade, 14 semantic `TypeRole`s, concentric `SurfaceRadii`,
//! `InteractionState` tokens, declarative `DockStyleSpec` (21) & `IslandStyleSpec` (8),
//! and off-thread premultiplied BGRA `IconLook` pixel baking.

pub mod atmosphere;
pub mod contrast;
pub mod dock_styles;
pub mod geometry;
pub mod icon_looks;
pub mod island_styles;
pub mod material;
pub mod optics;
pub mod styles;
pub mod theme;
pub mod theme_catalog;
pub mod theme_transition;
pub mod typography;

pub use atmosphere::{
    scene_for_theme, scene_subtitle_en, scene_subtitle_tr, AuroraSceneId, SIGNATURE_THEME_IDS,
};
pub use aurora_core::tokens::{
    Color, ColorMode, ThemeColorCustomization, ThemePalette, VisualStyle,
};
pub use contrast::{
    classify_contrast, composite_over, contrast_ratio_colors, contrast_ratio_hex,
    ensure_min_contrast, meets_non_text_contrast, meets_wcag_aa, meets_wcag_aaa,
    pick_readable_ink_color, pick_readable_ink_hex, relative_luminance_color,
    relative_luminance_hex, worst_case_scrim_contrast, ContrastReport, ContrastTier,
    DARK_INK_COLOR, DARK_INK_HEX, LIGHT_INK_COLOR, LIGHT_INK_HEX, WCAG_AAA_LARGE, WCAG_AAA_NORMAL,
    WCAG_AA_LARGE, WCAG_AA_NON_TEXT, WCAG_AA_NORMAL,
};
pub use geometry::{
    concentric_radius, derive_concentric_radius, InteractionState, InteractionStyle, RadiusProfile,
    SpacingScale, SurfaceKind, SurfaceRadii, FULL_PILL_RADIUS_DIP, MIN_HIT_TARGET_DIP, SPACE_2XL,
    SPACE_2XS, SPACE_3XL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS,
};
pub use icon_looks::{
    bake_icon_look, normalize_app_override_key, BgraSurface, IconBakeContext, IconLook,
    MAX_ICON_DIMENSION, MAX_ICON_LOOK_OVERRIDES,
};
pub use material::{MaterialKind, MaterialSpec};
pub use optics::{
    LuminanceLimiterSpec, ShadowLayerSpec, SheenSpec, SnellRimSpec, EFFECT_GRAPH_DEBOUNCE_MS,
    MAX_SHEEN_ALPHA, SNELL_GLASS_IOR,
};
pub use styles::{
    DockSilhouetteKind, DockStyleSpec, IndicatorGeometry, IslandSilhouetteShape, IslandStyleSpec,
};
pub use theme::{resolve_default_theme, resolve_theme_by_id, ThemeSnapshot};
pub use theme_catalog::{
    built_in_theme_packs, canonical_theme_id, theme_pack_by_id, ThemeCategory, ThemePack,
};
pub use theme_transition::{
    BasePalette, ThemeTransition, UserOverrides, WindowsSystemPalette, THEME_CROSSFADE_DURATION_MS,
};
pub use typography::{
    crisp_hairline_dip, FontFamilyRole, ScaledTypeMetrics, TypeRole, TypeSpec,
    CAPTION_MAX_MEASURE_DIP, DISPLAY_FONT_STACK, MAX_DPI_SCALE, MAX_USER_FONT_SCALE, MIN_DPI_SCALE,
    MIN_LINE_HEIGHT_RATIO, MIN_USER_FONT_SCALE, MONO_FONT_STACK, TEXT_FONT_STACK,
};
