//! Optical material, blur, opacity, contrast-boost, theme-switch, and HSV color actions
//! for [`StudioState`] (extracted from `model_actions.rs` to keep every module `<= 500` LOC).

use aurora_core::ColorMode;
use aurora_design::{canonical_theme_id, MaterialKind, MaterialSpec, ThemeSnapshot, UserOverrides};

use crate::hsv::HsvColor;
use crate::model::{ColorSlot, StudioCommand, StudioState};

impl StudioState {
    fn resolve_material_signature(&self, kind: MaterialKind) -> MaterialSpec {
        let snap = self.resolved_theme();
        MaterialSpec::resolve(
            kind,
            snap.color_mode,
            snap.surface1,
            snap.border_strong,
            snap.is_high_contrast,
            self.windows_palette.transparency_enabled,
        )
    }

    fn clear_active_theme_stale_opacity(&mut self) {
        let canonical = canonical_theme_id(&self.active_theme_id).to_string();
        if let Some(map) = &mut self.prefs.theme_customizations {
            if let Some(entry) = map.get_mut(&canonical) {
                entry.surface_opacity = None;
            }
            if let Some(entry) = map.get_mut(&self.active_theme_id) {
                entry.surface_opacity = None;
            }
        }
    }

    pub fn select_theme(&mut self, theme_id: &str) {
        let canonical = canonical_theme_id(theme_id).to_string();
        self.active_theme_id = canonical.clone();
        self.prefs.active_theme_id = Some(canonical.clone());
        self.prefs.material_override = None;
        self.prefs.blur_sigma_override = None;
        self.prefs.surface_opacity_override = None;
        // Strict axis independence: never reset shell_architecture, dock_bar_layout,
        // dock_edge, or the user's chosen `theme_contrast_boost` when switching themes.
        self.user_overrides = UserOverrides {
            contrast_boost: self.prefs.theme_contrast_boost.clamp(0.0, 1.0),
            ..Default::default()
        };
        if let Some(custom) = self.prefs.theme_customization(&canonical) {
            self.user_overrides.colors = custom.clone();
        }
        let snap = self.resolved_theme();
        self.active_material = snap.material.kind;
        self.blur_sigma = snap.material.blur_sigma;
        self.surface_opacity = snap.material.tint_opacity;
        self.sync_hsv_from_slot(&snap);
        self.wallpaper_status_msg = if self.prefs.auto_sync_theme_wallpaper {
            Some("Duvar kağıdı tema ile eşlendi".into())
        } else {
            None
        };
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SelectTheme(canonical));
        self.bump_revision();
    }

    pub fn toggle_dark_light(&mut self) {
        let cur = self.resolved_theme();
        let next_mode = if cur.color_mode == ColorMode::Dark {
            self.select_theme("aurora-glass-light");
            ColorMode::Light
        } else {
            self.select_theme("aurora-glass-dark");
            ColorMode::Dark
        };
        self.pending_commands
            .push(StudioCommand::ToggleDarkLight(next_mode));
    }

    /// Switches optical material, clearing any stale manual blur/opacity overrides and
    /// immediately syncing both sliders to the newly selected material's signature defaults.
    pub fn select_material(&mut self, kind: MaterialKind) {
        self.active_material = kind;
        self.user_overrides.material = Some(kind);
        self.user_overrides.blur_sigma = None;
        self.user_overrides.colors.surface_opacity = None;
        self.prefs.material_override = Some(kind.as_str().to_string());
        self.prefs.blur_sigma_override = None;
        self.prefs.surface_opacity_override = None;
        self.clear_active_theme_stale_opacity();

        let sig = self.resolve_material_signature(kind);
        self.blur_sigma = sig.blur_sigma;
        self.surface_opacity = sig.tint_opacity;
        self.mark_live_applied();
        self.pending_commands.push(StudioCommand::SetMaterial(kind));
        self.bump_revision();
    }

    /// Updates independent theme contrast boost (`0.0..=1.0`) live across preview, Studio chrome,
    /// persisted preferences, and typed [`StudioCommand::SetContrastBoost`].
    pub fn set_contrast_boost(&mut self, boost: f32) {
        let clamped = if boost.is_finite() {
            boost.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.prefs.theme_contrast_boost = clamped;
        self.user_overrides.contrast_boost = clamped;
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetContrastBoost(clamped));
        self.bump_revision();
    }

    /// Updates blur sigma cleanly across live preview state, persisted `ShellRuntimePreferences`,
    /// live-applied toast feedback, and typed `StudioCommand::SetBlurSigma`.
    ///
    /// Dragging above `0.5 DIP` while on an opaque material (`PorcelainMatte` or `OledInk`)
    /// automatically promotes to `MaterialKind::ClearCrystal` so blur takes effect immediately.
    pub fn set_blur_sigma(&mut self, sigma: f32) {
        let clamped = if sigma.is_finite() {
            sigma.clamp(0.0, 32.0)
        } else {
            0.0
        };
        if clamped > 0.5
            && matches!(
                self.active_material,
                MaterialKind::PorcelainMatte | MaterialKind::OledInk
            )
        {
            self.active_material = MaterialKind::ClearCrystal;
            self.user_overrides.material = Some(MaterialKind::ClearCrystal);
            self.user_overrides.colors.surface_opacity = None;
            self.prefs.material_override = Some(MaterialKind::ClearCrystal.as_str().to_string());
            self.prefs.surface_opacity_override = None;
            self.clear_active_theme_stale_opacity();
            let crystal = self.resolve_material_signature(MaterialKind::ClearCrystal);
            self.surface_opacity = crystal.tint_opacity;
            self.pending_commands
                .push(StudioCommand::SetMaterial(MaterialKind::ClearCrystal));
        }
        self.blur_sigma = clamped;
        self.user_overrides.blur_sigma = Some(clamped);
        self.prefs.blur_sigma_override = Some(clamped);
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetBlurSigma(clamped));
        self.bump_revision();
    }

    /// Updates surface opacity cleanly (`0.35..=1.0`). Dragging below `0.93` while on an opaque
    /// material (`PorcelainMatte` or `OledInk`) automatically switches to `MaterialKind::ClearCrystal`
    /// so translucency takes effect immediately.
    pub fn set_surface_opacity(&mut self, opacity: f32) {
        let clamped = if opacity.is_finite() {
            opacity.clamp(0.35, 1.0)
        } else {
            0.85
        };
        if clamped < 0.93
            && matches!(
                self.active_material,
                MaterialKind::PorcelainMatte | MaterialKind::OledInk
            )
        {
            self.active_material = MaterialKind::ClearCrystal;
            self.user_overrides.material = Some(MaterialKind::ClearCrystal);
            self.user_overrides.blur_sigma = None;
            self.prefs.material_override = Some(MaterialKind::ClearCrystal.as_str().to_string());
            self.prefs.blur_sigma_override = None;
            let crystal = self.resolve_material_signature(MaterialKind::ClearCrystal);
            self.blur_sigma = crystal.blur_sigma;
            self.pending_commands
                .push(StudioCommand::SetMaterial(MaterialKind::ClearCrystal));
        }
        self.surface_opacity = clamped;
        self.user_overrides.colors.surface_opacity = Some(f64::from(clamped));
        self.prefs.surface_opacity_override = Some(clamped);
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetSurfaceOpacity(clamped));
        self.bump_revision();
    }

    pub fn set_hsv(&mut self, hsv: HsvColor) {
        self.hsv = hsv;
        let hex = hsv.to_hex();
        self.apply_custom_color_hex(hex);
    }

    pub fn sync_hsv_from_slot(&mut self, theme: &ThemeSnapshot) {
        let color = match self.hsv_slot {
            ColorSlot::AccentPrimary => theme.accent_primary,
            ColorSlot::AccentSecondary => theme.accent_secondary,
            ColorSlot::Surface1 => theme.surface1,
            ColorSlot::Surface2 => theme.surface2,
        };
        self.hsv = HsvColor::from_color(color);
    }
}
