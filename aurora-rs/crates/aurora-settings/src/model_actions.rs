//! Interactive state mutation & typed [`StudioCommand`] dispatch for [`StudioState`].
//! Optical material/theme actions live in `model_actions_optics.rs`; preference/mouse/reset
//! helpers live in `model_actions_prefs.rs` to stay cleanly `<= 500` LOC.

use aurora_design::{DockStyleSpec, IslandStyleSpec};
use aurora_render::{HitAction, RectF};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::StudioHitTarget;
use crate::hsv::{bar_x_from_hue, hue_from_bar_point, sv_from_pad_point, HsvColor};
use crate::model::{
    DockSubTab, StudioCommand, StudioSection, StudioState, StudioUpdatePhase, ThemesSubTab,
    DESKTOP_PRESETS,
};

impl StudioState {
    pub(crate) fn mark_live_applied(&mut self) {
        self.live_toast = Some("✓ Canlı Uygulandı".into());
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
        self.themes_sub_tab = tab;
        let target_y = self.design_section_anchors[tab.index()];
        self.scroll_y = if self.max_scroll_y > 1.0 {
            target_y.clamp(0.0, self.max_scroll_y)
        } else {
            target_y.max(0.0)
        };
        self.bump_revision();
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

    /// Navigates cleanly to one of the 4 independent Modular Configuration steps:
    /// `0` = Dock Şekli, `1` = Renk Teması, `2` = Cam & Kontrast, `3` = Widget & Ada.
    pub fn jump_config_step(&mut self, step: u8) {
        match step {
            0 => {
                self.active_section = StudioSection::DockAndShell;
                self.dock_sub_tab = DockSubTab::DesignStyle;
                self.scroll_y = 0.0;
            }
            1 => {
                self.active_section = StudioSection::ThemesAndOptics;
                self.themes_sub_tab = ThemesSubTab::PresetThemes;
                self.scroll_y = 0.0;
            }
            2 => {
                self.active_section = StudioSection::ThemesAndOptics;
                self.themes_sub_tab = ThemesSubTab::GlassAndMaterial;
                self.scroll_y = self.design_section_anchors[ThemesSubTab::GlassAndMaterial.index()];
            }
            _ => {
                self.active_section = StudioSection::WidgetsGallery;
                self.scroll_y = 0.0;
            }
        }
        self.highlighted_setting_id = None;
        self.bump_revision();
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
            StudioHitTarget::JumpConfigStep(step) => {
                self.jump_config_step(step);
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
            StudioHitTarget::ApplyThemeWallpaper => {
                self.wallpaper_status_msg = Some("Duvar kağıdı uygulanıyor…".into());
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::ApplyThemeWallpaper(
                        self.active_theme_id.clone(),
                    ));
            }
            StudioHitTarget::RestoreOriginalWallpaper => {
                self.wallpaper_status_msg = Some("Orijinal duvar kağıdı geri yüklendi".into());
                self.mark_live_applied();
                self.pending_commands
                    .push(StudioCommand::RestoreOriginalWallpaper);
            }
            StudioHitTarget::SelectColorSlot(slot) => {
                self.hsv_slot = slot;
                let snap = self.resolved_theme();
                self.sync_hsv_from_slot(&snap);
            }
            StudioHitTarget::PickQuickSwatch(idx) => {
                self.apply_quick_swatch(idx);
                return true;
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
                self.select_material(m);
                return true;
            }
            StudioHitTarget::BlurSlider => {
                let sigma = (slider_frac(node_bounds, pointer_x) * 32.0).round();
                self.set_blur_sigma(sigma);
                return true;
            }
            StudioHitTarget::OpacitySlider => {
                let op = (0.50 + slider_frac(node_bounds, pointer_x) * 0.50).clamp(0.50, 1.0);
                self.set_surface_opacity(op);
                return true;
            }
            StudioHitTarget::ContrastSlider => {
                let boost =
                    ((slider_frac(node_bounds, pointer_x) * 100.0).round() / 100.0).clamp(0.0, 1.0);
                self.set_contrast_boost(boost);
                return true;
            }
            StudioHitTarget::SetContrastPreset(preset) => {
                let boost = match preset {
                    1 => 0.5,
                    2 => 1.0,
                    _ => 0.0,
                };
                self.set_contrast_boost(boost);
                return true;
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
            StudioHitTarget::DockIconSizeSlider => {
                let pct = (44.0 + slider_frac(node_bounds, pointer_x) * 48.0).round() as i32;
                self.prefs.dock_icon_size_percent = pct.clamp(
                    aurora_core::DOCK_ICON_SIZE_MIN_PERCENT,
                    aurora_core::DOCK_ICON_SIZE_MAX_PERCENT,
                );
                self.mark_live_applied();
                self.pending_commands.push(StudioCommand::SetDockIconSize(
                    self.prefs.dock_icon_size_percent,
                ));
            }
            StudioHitTarget::SetDockIconSizePreset(v) => {
                let pct = match v {
                    1 => 50,
                    2 => 66,
                    3 => 78,
                    4 => 90,
                    _ => aurora_core::DOCK_ICON_SIZE_AUTO,
                };
                self.prefs.dock_icon_size_percent = pct;
                self.mark_live_applied();
                self.pending_commands.push(StudioCommand::SetDockIconSize(
                    self.prefs.dock_icon_size_percent,
                ));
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
            StudioHitTarget::SetControlCenterStyle(v) => self.set_control_center_style_idx(v),
            StudioHitTarget::SetDockStatusStyle(v) => self.set_dock_status_style_idx(v),
            StudioHitTarget::SetNotificationToastStyle(v) => {
                self.set_notification_toast_style_idx(v)
            }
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
                if matches!(
                    self.update_phase,
                    StudioUpdatePhase::Checking | StudioUpdatePhase::Downloading { .. }
                ) {
                    return false;
                }
                self.update_phase = StudioUpdatePhase::Checking;
                self.preview.update_status_label = "GitHub sürüm manifesti denetleniyor…".into();
                self.pending_commands.push(StudioCommand::CheckForUpdates);
            }
            StudioHitTarget::InstallUpdate => {
                if let StudioUpdatePhase::UpdateAvailable { manifest, .. } =
                    self.update_phase.clone()
                {
                    self.preview.update_status_label = format!(
                        "Aurora v{} indiriliyor… %0 (SHA-256 & WinVerifyTrust)",
                        manifest.version
                    );
                    self.update_phase = StudioUpdatePhase::Downloading {
                        manifest: manifest.clone(),
                        progress_pct: 0,
                    };
                    self.pending_commands
                        .push(StudioCommand::DownloadAndInstallUpdate(manifest));
                } else {
                    return false;
                }
            }
            StudioHitTarget::OpenReleasePage => {
                self.pending_commands.push(StudioCommand::OpenReleasePage);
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
