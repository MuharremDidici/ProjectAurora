//! 4-DIP optical spacing scale, concentric radius solver, `SurfaceRadii`, and `InteractionState`.
//!
//! Enforces `DESIGN_SYSTEM.md` §5 (Concentric Radius Law: `r_inner = max(0, r_outer - inset)`)
//! and §9.1 (the seven explicit control interaction states with zero layout shift on hover/loading).

use aurora_core::tokens::Color;
use serde::{Deserialize, Serialize};

use crate::theme::ThemeSnapshot;

/// Micro-badge offset, hairline inset (`2 DIP`).
pub const SPACE_2XS: f32 = 2.0;
/// Tight icon-to-label gap inside micro-chips, segmented thumb inset (`4 DIP`).
pub const SPACE_XS: f32 = 4.0;
/// Inner shell padding on compact Dock & flyouts (`6 DIP`).
pub const SPACE_SM: f32 = 6.0;
/// Standard gap between sibling Dock icons/chips, desktop widget inset (`8 DIP`).
pub const SPACE_MD: f32 = 8.0;
/// Flyout padding, menu row horizontal inset, grid gutters (`12 DIP`).
pub const SPACE_LG: f32 = 12.0;
/// Section rhythm between Settings groups, modal content padding (`16 DIP`).
pub const SPACE_XL: f32 = 16.0;
/// Settings page outer margins, major panel column gap (`24 DIP`).
pub const SPACE_2XL: f32 = 24.0;
/// Page title top/bottom breathing room (`32 DIP`).
pub const SPACE_3XL: f32 = 32.0;

/// Minimum accessible hit-target size in DIP (`DESIGN_SYSTEM.md` §9.2).
pub const MIN_HIT_TARGET_DIP: f32 = 28.0;
/// Full-pill corner radius token.
pub const FULL_PILL_RADIUS_DIP: f32 = 999.0;

/// Structured 4-DIP optical spacing scale token bundle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpacingScale {
    pub xxs: f32,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
    pub xxxl: f32,
}

impl SpacingScale {
    pub const CANONICAL: Self = Self {
        xxs: SPACE_2XS,
        xs: SPACE_XS,
        sm: SPACE_SM,
        md: SPACE_MD,
        lg: SPACE_LG,
        xl: SPACE_XL,
        xxl: SPACE_2XL,
        xxxl: SPACE_3XL,
    };
}

/// Concentric Radius Law (`DESIGN_SYSTEM.md` §5.2): `r_inner = max(0, r_outer - inset)`.
#[inline]
pub const fn concentric_radius(r_outer: f32, inset: f32) -> f32 {
    let r = r_outer - inset;
    if r > 0.0 {
        r
    } else {
        0.0
    }
}

/// Derives a proportional concentric inner radius relative to a reference outer/inner pair.
#[inline]
pub fn derive_concentric_radius(outer: f32, ref_outer: f32, ref_inner: f32) -> f32 {
    concentric_radius(outer, (ref_outer - ref_inner).max(0.0))
}

/// Corner geometry profile controlling Dock and theme radius aesthetics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RadiusProfile {
    /// Full capsule (`height * 0.50`, preset `"capsule"`).
    Capsule,
    /// Balanced modern squircle (`clamp(height * 0.36, 12, 22)`, preset `"modern"`).
    #[default]
    Squircle,
    /// Precision linear/sharp geometry (`8 DIP` outer, preset `"sharp"`).
    Sharp,
}

impl RadiusProfile {
    pub fn from_preset_str(preset: &str) -> Self {
        match preset.trim().to_ascii_lowercase().as_str() {
            "capsule" | "pill" => Self::Capsule,
            "sharp" | "linear" => Self::Sharp,
            _ => Self::Squircle,
        }
    }

    pub const fn as_preset_str(self) -> &'static str {
        match self {
            Self::Capsule => "capsule",
            Self::Squircle => "modern",
            Self::Sharp => "sharp",
        }
    }
}

/// Canonical Aurora v9 surface families for concentric radius resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SurfaceKind {
    Dock,
    DynamicIslandCollapsed,
    DynamicIslandExpanded,
    DesktopWidgetSmall,
    DesktopWidgetMediumLarge,
    Flyout,
    OmniSearch,
    ContextMenu,
    SettingsWindow,
    SettingsModal,
}

/// Concentric corner radius hierarchy for one surface (`DESIGN_SYSTEM.md` §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceRadii {
    pub outer: f32,
    pub inset: f32,
    pub card: f32,
    pub control: f32,
    pub micro: f32,
}

impl SurfaceRadii {
    /// Resolves concentric Dock radii for `height_dip` and [`RadiusProfile`].
    pub fn for_dock(height_dip: f32, profile: RadiusProfile) -> Self {
        let h = if height_dip.is_finite() {
            height_dip.clamp(32.0, 96.0)
        } else {
            52.0
        };
        match profile {
            RadiusProfile::Capsule => {
                let outer = h * 0.50;
                let card = concentric_radius(outer, 6.0);
                Self {
                    outer,
                    inset: 6.0,
                    card,
                    control: concentric_radius(card, 6.0).max(10.0),
                    micro: FULL_PILL_RADIUS_DIP,
                }
            }
            RadiusProfile::Squircle => {
                let outer = (h * 0.36).clamp(12.0, 22.0);
                let card = concentric_radius(outer, 5.0);
                Self {
                    outer,
                    inset: 5.0,
                    card,
                    control: concentric_radius(card, 3.0).max(8.0),
                    micro: 6.0,
                }
            }
            RadiusProfile::Sharp => Self {
                outer: 8.0,
                inset: 4.0,
                card: 5.0,
                control: 4.0,
                micro: 3.0,
            },
        }
    }

    pub const fn for_dynamic_island(expanded: bool) -> Self {
        let outer = if expanded { 24.0 } else { 22.0 };
        Self {
            outer,
            inset: 8.0,
            card: concentric_radius(outer, 8.0),
            control: 10.0,
            micro: 6.0,
        }
    }

    pub const fn for_desktop_widget(small: bool) -> Self {
        let outer = if small { 16.0 } else { 20.0 };
        Self {
            outer,
            inset: 8.0,
            card: concentric_radius(outer, 8.0),
            control: 8.0,
            micro: 5.0,
        }
    }

    pub const fn for_flyout() -> Self {
        Self {
            outer: 16.0,
            inset: 6.0,
            card: concentric_radius(16.0, 6.0),
            control: 8.0,
            micro: 5.0,
        }
    }

    pub const fn for_omnisearch() -> Self {
        Self::for_flyout()
    }

    pub const fn for_context_menu() -> Self {
        Self {
            outer: 12.0,
            inset: 4.0,
            card: concentric_radius(12.0, 4.0),
            control: 6.0,
            micro: 4.0,
        }
    }

    pub const fn for_settings_window() -> Self {
        Self {
            outer: 8.0,
            inset: 6.0,
            card: 12.0,
            control: 8.0,
            micro: 5.0,
        }
    }

    pub const fn for_settings_modal() -> Self {
        Self {
            outer: 14.0,
            inset: 6.0,
            card: 12.0,
            control: 8.0,
            micro: 5.0,
        }
    }

    pub fn for_surface(kind: SurfaceKind, height_dip: f32, profile: RadiusProfile) -> Self {
        match kind {
            SurfaceKind::Dock => Self::for_dock(height_dip, profile),
            SurfaceKind::DynamicIslandCollapsed => Self::for_dynamic_island(false),
            SurfaceKind::DynamicIslandExpanded => Self::for_dynamic_island(true),
            SurfaceKind::DesktopWidgetSmall => Self::for_desktop_widget(true),
            SurfaceKind::DesktopWidgetMediumLarge => Self::for_desktop_widget(false),
            SurfaceKind::Flyout => Self::for_flyout(),
            SurfaceKind::OmniSearch => Self::for_omnisearch(),
            SurfaceKind::ContextMenu => Self::for_context_menu(),
            SurfaceKind::SettingsWindow => Self::for_settings_window(),
            SurfaceKind::SettingsModal => Self::for_settings_modal(),
        }
    }

    #[inline]
    pub const fn nested(self, total_inset: f32) -> f32 {
        concentric_radius(self.outer, total_inset)
    }
}

/// The seven explicit interactive control states mandated by `DESIGN_SYSTEM.md` §9.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum InteractionState {
    #[default]
    Default,
    Hover,
    Pressed,
    Selected,
    FocusVisible,
    Disabled,
    Loading,
}

impl InteractionState {
    pub const ALL: [Self; 7] = [
        Self::Default,
        Self::Hover,
        Self::Pressed,
        Self::Selected,
        Self::FocusVisible,
        Self::Disabled,
        Self::Loading,
    ];

    pub const fn accepts_input(self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub const fn shows_focus_ring(self) -> bool {
        matches!(self, Self::FocusVisible)
    }
}

/// Concrete GPU paint tokens for a control in a given [`InteractionState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionStyle {
    pub fill: Color,
    pub border: Color,
    pub border_width_dip: f32,
    pub ink: Color,
    pub opacity: f32,
    pub scale: f32,
    pub focus_ring_color: Option<Color>,
    pub focus_ring_width_dip: f32,
    pub focus_ring_offset_dip: f32,
    pub show_loading_hairline: bool,
}

impl InteractionStyle {
    const fn solid(fill: Color, border: Color, border_width_dip: f32, ink: Color) -> Self {
        Self {
            fill,
            border,
            border_width_dip,
            ink,
            opacity: 1.0,
            scale: 1.0,
            focus_ring_color: None,
            focus_ring_width_dip: 0.0,
            focus_ring_offset_dip: 0.0,
            show_loading_hairline: false,
        }
    }

    /// Resolves visual tokens for `state` against `theme`, obeying Law 3 (solid tokens)
    /// and Law 4 (single focal accent via `is_primary_accent`).
    pub fn resolve(
        state: InteractionState,
        is_primary_accent: bool,
        theme: &ThemeSnapshot,
    ) -> Self {
        let bw = theme.material.border_width_dip;
        let base_ink = if is_primary_accent {
            theme.accent_ink
        } else {
            theme.text_primary
        };
        let base_border = if is_primary_accent {
            if theme.is_high_contrast {
                theme.border_strong
            } else {
                Color::TRANSPARENT
            }
        } else if theme.is_high_contrast {
            theme.border_strong
        } else {
            theme.border_subtle.with_alpha(theme.border_subtle.a * 0.55)
        };
        let hc_bw = if theme.is_high_contrast {
            bw.max(1.5)
        } else {
            bw
        };

        match state {
            InteractionState::Default => Self::solid(
                if is_primary_accent {
                    theme.accent_primary
                } else {
                    theme.control_rest
                },
                base_border,
                hc_bw,
                base_ink,
            ),
            InteractionState::Hover => Self::solid(
                if is_primary_accent {
                    theme.accent_primary.lerp(theme.accent_ink, 0.08)
                } else {
                    theme.control_hover
                },
                if is_primary_accent {
                    if theme.is_high_contrast {
                        theme.border_strong
                    } else {
                        Color::TRANSPARENT
                    }
                } else {
                    theme.border_strong
                },
                hc_bw,
                base_ink,
            ),
            InteractionState::Pressed => {
                let mut s = Self::solid(
                    if is_primary_accent {
                        theme.accent_primary.lerp(Color::BLACK, 0.12)
                    } else {
                        theme.control_pressed
                    },
                    if is_primary_accent {
                        if theme.is_high_contrast {
                            theme.border_strong
                        } else {
                            Color::TRANSPARENT
                        }
                    } else {
                        theme.border_strong
                    },
                    hc_bw,
                    base_ink.with_alpha(0.86),
                );
                s.scale = 0.97;
                s
            }
            InteractionState::Selected => {
                let (sel_border, sel_w) = if theme.is_high_contrast {
                    (theme.border_strong, 1.5_f32.max(bw))
                } else if is_primary_accent {
                    (theme.accent_primary, bw)
                } else {
                    (theme.accent_primary.with_alpha(0.42), 1.0_f32)
                };
                Self::solid(
                    if is_primary_accent {
                        theme.accent_primary
                    } else {
                        theme.selection_fill
                    },
                    sel_border,
                    sel_w,
                    base_ink,
                )
            }
            InteractionState::FocusVisible => {
                let mut s = Self::resolve(InteractionState::Default, is_primary_accent, theme);
                s.focus_ring_color = Some(theme.focus_indicator);
                s.focus_ring_width_dip = 2.0;
                s.focus_ring_offset_dip = 2.0;
                s
            }
            InteractionState::Disabled => {
                let mut s = Self::solid(
                    theme.control_rest,
                    if theme.is_high_contrast {
                        theme.border_strong
                    } else {
                        theme.border_subtle.with_alpha(theme.border_subtle.a * 0.55)
                    },
                    hc_bw,
                    theme.text_disabled,
                );
                s.opacity = 0.42;
                s
            }
            InteractionState::Loading => {
                let mut s = Self::resolve(InteractionState::Default, is_primary_accent, theme);
                s.show_loading_hairline = true;
                s
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::resolve_default_theme;

    #[test]
    fn concentric_radius_matches_design_table() {
        assert_eq!(concentric_radius(26.0, 6.0), 20.0);
        assert_eq!(concentric_radius(4.0, 10.0), 0.0);
        assert_eq!(derive_concentric_radius(24.0, 20.0, 14.0), 18.0);

        let cap = SurfaceRadii::for_dock(52.0, RadiusProfile::Capsule);
        assert_eq!(
            (cap.outer, cap.inset, cap.card, cap.control),
            (26.0, 6.0, 20.0, 14.0)
        );
        assert_eq!(cap.micro, FULL_PILL_RADIUS_DIP);

        let sq = SurfaceRadii::for_dock(52.0, RadiusProfile::Squircle);
        assert!((sq.card - (sq.outer - 5.0)).abs() < 1e-5);

        let sharp = SurfaceRadii::for_dock(52.0, RadiusProfile::Sharp);
        assert_eq!(
            (sharp.outer, sharp.card, sharp.control, sharp.micro),
            (8.0, 5.0, 4.0, 3.0)
        );
        assert_eq!(SurfaceRadii::for_dynamic_island(true).card, 16.0);
        assert_eq!(SurfaceRadii::for_desktop_widget(false).card, 12.0);
        assert_eq!(SurfaceRadii::for_flyout().card, 10.0);
        assert_eq!(SurfaceRadii::for_context_menu().card, 8.0);
    }

    #[test]
    fn all_seven_interaction_states_satisfy_contract() {
        let theme = resolve_default_theme();
        assert_eq!(InteractionState::ALL.len(), 7);
        for state in InteractionState::ALL {
            let style = InteractionStyle::resolve(state, false, &theme);
            if matches!(
                state,
                InteractionState::Hover | InteractionState::Loading | InteractionState::Default
            ) {
                assert_eq!(style.scale, 1.0);
            }
        }
        assert!(InteractionStyle::resolve(InteractionState::Pressed, false, &theme).scale < 1.0);
        assert!(
            InteractionStyle::resolve(InteractionState::FocusVisible, false, &theme)
                .focus_ring_color
                .is_some()
        );
        assert!(!InteractionState::Disabled.accepts_input());
        assert!(
            InteractionStyle::resolve(InteractionState::Loading, false, &theme)
                .show_loading_hairline
        );
        let def = InteractionStyle::resolve(InteractionState::Default, false, &theme);
        assert!((def.border.a - theme.border_subtle.a * 0.55).abs() < 1e-4);
        let sel = InteractionStyle::resolve(InteractionState::Selected, false, &theme);
        assert!((sel.border.a - 0.42).abs() < 1e-4 && (sel.border_width_dip - 1.0).abs() < 1e-4);
        let hc_theme = crate::theme::resolve_theme_by_id(
            "aurora-glass-dark",
            &crate::theme::WindowsSystemPalette {
                forced_high_contrast: true,
                ..Default::default()
            },
            None,
        );
        let hc_def = InteractionStyle::resolve(InteractionState::Default, false, &hc_theme);
        assert_eq!(hc_def.border, hc_theme.border_strong);
        assert!(hc_def.border_width_dip >= 1.5);
        let hc_sel = InteractionStyle::resolve(InteractionState::Selected, false, &hc_theme);
        assert_eq!(hc_sel.border, hc_theme.border_strong);
        assert!(hc_sel.border_width_dip >= 1.5);
    }
}
