//! Interactive state mutation & typed [`StudioCommand`] dispatch for [`StudioState`].
//! Preference/mouse/reset helpers live in `model_actions_prefs.rs` to stay cleanly `<= 500` LOC.

use aurora_core::ColorMode;
use aurora_design::{
    canonical_theme_id, DockStyleSpec, IslandStyleSpec, ThemeSnapshot, UserOverrides,
};
use aurora_render::{HitAction, RectF};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::StudioHitTarget;
use crate::hsv::{bar_x_from_hue, hue_from_bar_point, sv_from_pad_point, HsvColor};
use crate::model::{
    ColorSlot, DockSubTab, StudioCommand, StudioSection, StudioState, ThemesSubTab, DESKTOP_PRESETS,
};

impl StudioState {
    pub(crate) fn mark_live_applied(&mut self) {
        self.live_toast = Some("✓ Canlı Uygulandı".into());
    }

    pub fn select_theme(&mut self, theme_id: &str) {
        let canonical = canonical_theme_id(theme_id).to_string();
        self.active_theme_id = canonical.clone();
        self.prefs.active_theme_id = Some(canonical.clone());
        self.prefs.material_override = None;
        self.prefs.blur_sigma_override = None;
        self.prefs.surface_opacity_override = None;
        self.user_overrides = UserOverrides::default();
        if let Some(custom) = self.prefs.theme_customization(&canonical) {
            self.user_overrides.colors = custom.clone();
        }
        let snap = self.resolved_theme();
        self.active_material = snap.material.kind;
        self.blur_sigma = snap.material.blur_sigma;
        self.surface_opacity = snap.surface_opacity;
        self.sync_hsv_from_slot(&snap);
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

    pub fn set_section(&mut self, section: StudioSection) {
        if self.active_section != section {
            self.active_section = section;
            self.scroll_y = 0.0;
            self.highlighted_setting_id = None;
            self.bump_revision();
        }
    }

    pub fn set_themes_sub_tab(&mut self, tab: ThemesSubTab) {
        if self.themes_sub_tab != tab {
            self.themes_sub_tab = tab;
            self.scroll_y = 0.0;
            self.bump_revision();
        }
    }

    pub fn set_dock_sub_tab(&mut self, tab: DockSubTab) {
        if self.dock_sub_tab != tab {
            self.dock_sub_tab = tab;
            self.scroll_y = 0.0;
            self.bump_revision();
        }
    }

    pub fn set_search_query(&mut self, query: String) {
        if self.search_query != query {
            self.search_query = query;
            self.bump_revision();
        }
    }

    /// Updates blur sigma cleanly across live preview state, persisted `ShellRuntimePreferences`,
    /// live-applied toast feedback, and typed `StudioCommand::SetBlurSigma`.
    pub fn set_blur_sigma(&mut self, sigma: f32) {
        let clamped = sigma.clamp(0.0, 32.0);
        self.blur_sigma = clamped;
        self.user_overrides.blur_sigma = Some(clamped);
        self.prefs.blur_sigma_override = Some(clamped);
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetBlurSigma(clamped));
        self.bump_revision();
    }

    pub fn set_hsv(&mut self, hsv: HsvColor) {
        self.hsv = hsv;
        let hex = hsv.to_hex();
        let entry = self
            .prefs
            .theme_customizations
            .get_or_insert_with(Default::default)
            .entry(self.active_theme_id.clone())
            .or_default();
        match self.hsv_slot {
            ColorSlot::AccentPrimary => {
                self.user_overrides.colors.accent_primary = Some(hex.clone());
                entry.accent_primary = Some(hex.clone());
            }
            ColorSlot::AccentSecondary => {
                self.user_overrides.colors.accent_secondary = Some(hex.clone());
                entry.accent_secondary = Some(hex.clone());
            }
            ColorSlot::Surface1 => {
                self.user_overrides.colors.surface1 = Some(hex.clone());
                entry.surface1 = Some(hex.clone());
            }
            ColorSlot::Surface2 => {
                self.user_overrides.colors.surface2 = Some(hex.clone());
                entry.surface2 = Some(hex.clone());
            }
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::UpdateCustomColor {
                slot: self.hsv_slot,
                hex,
            });
        self.bump_revision();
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

    /// Applies an interactive click or drag on a resolved `HitAction` within `node_bounds`.
    pub fn apply_hit_action(
        &mut self,
        action: HitAction,
        pointer_x: f32,
        pointer_y: f32,
        node_bounds: RectF,
    ) -> bool {
        let Some(target) = StudioHitTarget::from_hit_action(action) else {
            return false;
        };
        match target {
            StudioHitTarget::WindowMinimize => {
                self.pending_commands.push(StudioCommand::WindowMinimize);
            }
            StudioHitTarget::WindowMaximize => {
                self.pending_commands
                    .push(StudioCommand::WindowToggleMaximize);
            }
            StudioHitTarget::WindowClose => self.pending_commands.push(StudioCommand::WindowClose),
            StudioHitTarget::TitlebarDrag => return false,
            StudioHitTarget::SearchBox => self.search_focused = true,
            StudioHitTarget::SearchClear => {
                self.search_query.clear();
                self.search_focused = false;
            }
            StudioHitTarget::SearchResult(idx) => self.jump_to_search_result(idx),
            StudioHitTarget::ToggleDarkLight => {
                self.toggle_dark_light();
                return true;
            }
            StudioHitTarget::SelectSection(s) => {
                self.set_section(s);
                return true;
            }
            StudioHitTarget::ResetSectionDefaults => self.reset_active_section(),
            StudioHitTarget::SetThemesSubTab(tab) => {
                self.set_themes_sub_tab(tab);
                return true;
            }
            StudioHitTarget::SelectTheme(idx) => {
                let packs = self.visible_theme_packs();
                if let Some(pack) = packs.get(usize::from(idx)) {
                    self.select_theme(&pack.id);
                    return true;
                }
            }
            StudioHitTarget::SetThemeFilter(f) => {
                self.theme_filter = f;
                self.scroll_y = 0.0;
            }
            StudioHitTarget::SelectColorSlot(slot) => {
                self.hsv_slot = slot;
                let snap = self.resolved_theme();
                self.sync_hsv_from_slot(&snap);
            }
            StudioHitTarget::HsvSvPad => {
                let (s, v) = sv_from_pad_point(node_bounds, pointer_x, pointer_y);
                self.set_hsv(HsvColor::new(self.hsv.h_deg, s, v));
                return true;
            }
            StudioHitTarget::HsvHueBar => {
                let h = hue_from_bar_point(node_bounds, pointer_x);
                let _ = bar_x_from_hue(node_bounds, h);
                self.set_hsv(HsvColor::new(h, self.hsv.s, self.hsv.v));
                return true;
            }
            StudioHitTarget::ExtractWallpaperAccent => self.apply_wallpaper_accent(),
            StudioHitTarget::ResetCustomColors => self.reset_custom_colors(),
            StudioHitTarget::SelectMaterial(m) => {
                self.active_material = m;
                self.user_overrides.material = Some(m);
                self.prefs.material_override = Some(m.as_str().to_string());
                self.mark_live_applied();
                self.pending_commands.push(StudioCommand::SetMaterial(m));
            }
            StudioHitTarget::BlurSlider => {
                let sigma = (slider_frac(node_bounds, pointer_x) * 32.0).round();
                self.set_blur_sigma(sigma);
                return true;
            }
            StudioHitTarget::OpacitySlider => {
                let op = (0.55 + slider_frac(node_bounds, pointer_x) * 0.45).clamp(0.55, 1.0);
                self.surface_opacity = op;
                self.user_overrides.colors.surface_opacity = Some(f64::from(op));
                self.prefs.surface_opacity_override = Some(op);
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::SetSurfaceOpacity(op));
            }
            StudioHitTarget::SelectIconLook(look) => {
                self.icon_look = look;
                self.prefs.icon_look = look.as_str().to_string();
                self.mark_live_applied();
                self.pending_commands.push(StudioCommand::SetIconLook(look));
            }
            StudioHitTarget::SetDockSubTab(tab) => {
                self.set_dock_sub_tab(tab);
                return true;
            }
            StudioHitTarget::SelectDockArch(idx) => {
                if let Some(spec) = DockStyleSpec::all().get(usize::from(idx)) {
                    self.prefs.shell_architecture = spec.id.to_string();
                    self.mark_live_applied();
                    self.pending_commands
                        .push(StudioCommand::SetShellArchitecture(spec.id.to_string()));
                }
            }
            StudioHitTarget::SetDockBarLayout(v) => self.set_dock_bar_layout_idx(v),
            StudioHitTarget::SetArchFilter(f) => {
                self.arch_filter = f;
                self.scroll_y = 0.0;
            }
            StudioHitTarget::SelectIslandStyle(idx) => {
                if let Some(spec) = IslandStyleSpec::all().get(usize::from(idx)) {
                    self.prefs.island_style = spec.id.to_string();
                    self.mark_live_applied();
                    self.pending_commands
                        .push(StudioCommand::SetIslandStyle(spec.id.to_string()));
                }
            }
            StudioHitTarget::SetDockEdge(v) => self.set_dock_edge_idx(v),
            StudioHitTarget::SetDockDensity(v) => self.set_dock_density_idx(v),
            StudioHitTarget::SetDockVisibility(v) => self.set_dock_visibility_idx(v),
            StudioHitTarget::DockScaleSlider => {
                let pct = (75.0 + slider_frac(node_bounds, pointer_x) * 60.0).round() as i32;
                self.prefs.dock_scale_percent = pct.clamp(75, 135);
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::SetDockScale(self.prefs.dock_scale_percent));
            }
            StudioHitTarget::DockMagSlider => {
                let mag = (slider_frac(node_bounds, pointer_x) * 80.0).round() as i32;
                self.prefs.dock_magnification_percent = mag.clamp(0, 80);
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::SetDockMagnification(
                        self.prefs.dock_magnification_percent,
                    ));
            }
            StudioHitTarget::SetHubStyle(v) => self.set_hub_style_idx(v),
            StudioHitTarget::SetDockIndicatorStyle(v) => self.set_dock_indicator_idx(v),
            StudioHitTarget::SetDockHoverStyle(v) => self.set_dock_hover_idx(v),
            StudioHitTarget::SetIslandVisibility(v) => self.set_island_visibility_idx(v),
            StudioHitTarget::SetIslandIdleMode(v) => self.set_island_idle_idx(v),
            StudioHitTarget::SetEmptyDockDoubleClick(v) => self.set_empty_dblclick_idx(v),
            StudioHitTarget::SetEmptyDockMiddleClick(v) => self.set_empty_midclick_idx(v),
            StudioHitTarget::SetEmptyDockWheel(v) => self.set_empty_wheel_idx(v),
            StudioHitTarget::SetAppMiddleClick(v) => self.set_app_midclick_idx(v),
            StudioHitTarget::AddDockFolder => self.request_add_dock_folder(),
            StudioHitTarget::RemoveDockFolder(idx) => self.remove_dock_folder_idx(idx),
            StudioHitTarget::TogglePref(p) => self.toggle_pref(p),
            StudioHitTarget::SetWidgetFilter(f) => {
                self.widget_filter = f;
                self.scroll_y = 0.0;
            }
            StudioHitTarget::ToggleDockWidget(idx) => self.toggle_dock_widget_idx(idx),
            StudioHitTarget::ToggleDesktopWidget(idx) => self.toggle_desktop_widget_idx(idx),
            StudioHitTarget::SetDockWidgetZone {
                widget_idx,
                zone_idx,
            } => self.set_dock_widget_zone_idx(widget_idx, zone_idx),
            StudioHitTarget::SetDockWidgetVariant {
                widget_idx,
                variant_idx,
            } => {
                self.set_dock_widget_variant_idx(widget_idx, variant_idx);
                return true;
            }
            StudioHitTarget::SetDesktopWidgetVariant {
                widget_idx,
                variant_idx,
            } => {
                self.set_desktop_widget_variant_idx(widget_idx, variant_idx);
                return true;
            }
            StudioHitTarget::MoveDockWidgetOrder { widget_idx, delta } => {
                self.move_dock_widget_order_idx(widget_idx, delta);
                return true;
            }
            StudioHitTarget::SetDesktopWidgetSkin(idx) => {
                self.set_desktop_widget_skin_idx(idx);
                return true;
            }
            StudioHitTarget::ToggleDesktopWidgetsEdit => self.toggle_desktop_widgets_edit(),
            StudioHitTarget::ToggleCyclingGroups => {
                self.cycling_groups_enabled = !self.cycling_groups_enabled;
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::SetCyclingGroupsEnabled(
                        self.cycling_groups_enabled,
                    ));
            }
            StudioHitTarget::ToggleConditionalVisibility => {
                self.conditional_visibility_enabled = !self.conditional_visibility_enabled;
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::SetConditionalVisibilityEnabled(
                        self.conditional_visibility_enabled,
                    ));
            }
            StudioHitTarget::SelectDesktopPreset(idx) => {
                if let Some(preset) = DESKTOP_PRESETS.get(usize::from(idx)) {
                    self.apply_desktop_preset(preset.id);
                    return true;
                }
            }
            StudioHitTarget::ImportCustomWidget => {
                self.pending_commands
                    .push(StudioCommand::ImportCustomWidgetManifest);
            }
            StudioHitTarget::SelectProfile(idx) => {
                if let Some(prof) = self.profiles.get(usize::from(idx)).cloned() {
                    self.active_profile_id = prof.id.clone();
                    self.select_theme(&prof.theme_id);
                    self.pending_commands
                        .push(StudioCommand::SelectWorkspaceProfile(prof.id));
                    return true;
                }
            }
            StudioHitTarget::RunSelfHeal => self.pending_commands.push(StudioCommand::RunSelfHeal),
            StudioHitTarget::ExportBackup => {
                self.pending_commands.push(StudioCommand::ExportBackup);
            }
            StudioHitTarget::ImportBackup => {
                self.pending_commands.push(StudioCommand::ImportBackup);
            }
            StudioHitTarget::RestoreTaskbar => {
                self.pending_commands
                    .push(StudioCommand::RestoreWindowsTaskbar);
            }
            StudioHitTarget::LaunchSafeMode => {
                self.pending_commands.push(StudioCommand::LaunchSafeMode);
            }
            StudioHitTarget::ResetGlassGuard => {
                self.glass_guard_status = GlassGuardStatus::Untested;
                self.glass_fallback_reason = None;
                self.pending_commands.push(StudioCommand::ResetGlassGuard);
            }
            StudioHitTarget::CheckUpdates => {
                self.pending_commands.push(StudioCommand::CheckForUpdates);
            }
            StudioHitTarget::OnboardingPrev => {
                self.onboarding_step = self.onboarding_step.saturating_sub(1);
            }
            StudioHitTarget::OnboardingNext => {
                self.onboarding_step = (self.onboarding_step + 1).min(5);
            }
            StudioHitTarget::OnboardingFinish => {
                self.prefs.onboarding_completed = true;
                self.active_section = StudioSection::Overview;
                self.pending_commands
                    .push(StudioCommand::CompleteOnboarding);
            }
        }
        self.bump_revision();
        true
    }
}

fn slider_frac(bounds: RectF, pointer_x: f32) -> f32 {
    if bounds.w <= 2.0 {
        return 0.0;
    }
    ((pointer_x - bounds.x) / bounds.w).clamp(0.0, 1.0)
}
