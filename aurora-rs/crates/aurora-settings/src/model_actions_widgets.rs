//! Widget Gallery state mutations & typed [`StudioCommand`] dispatch for [`StudioState`]:
//! Dock widget toggles, 4-zone placement, visual variant selection, left/right reordering,
//! Desktop Widget Edit Mode, and the 6 Desktop Widget surface skins.

use crate::model::{StudioCommand, StudioState, DESKTOP_PRESETS};
use crate::widgets_catalog::{
    canonical_desktop_widget_skin, canonical_desktop_widget_variant, canonical_dock_widget_variant,
    desktop_widget_variant_options, dock_widget_variant_options, DESKTOP_WIDGET_CATALOG,
    DESKTOP_WIDGET_SKINS, DOCK_WIDGET_CATALOG,
};

const DOCK_WIDGET_ZONE_IDS: [&str; 4] = ["far-left", "apps-left", "apps-right", "far-right"];

impl StudioState {
    pub(crate) fn toggle_dock_widget_idx(&mut self, idx: u16) {
        if let Some(entry) = DOCK_WIDGET_CATALOG.get(usize::from(idx)) {
            let enabled = if self.enabled_dock_widgets.contains(entry.id) {
                self.enabled_dock_widgets.remove(entry.id);
                false
            } else {
                self.enabled_dock_widgets.insert(entry.id.to_string());
                true
            };
            self.prefs.enabled_dock_widget_ids =
                Some(self.enabled_dock_widgets.iter().cloned().collect());
            self.mark_live_applied();
            self.pending_commands.push(StudioCommand::ToggleDockWidget {
                widget_id: entry.id.to_string(),
                enabled,
            });
        }
    }

    pub(crate) fn toggle_desktop_widget_idx(&mut self, idx: u16) {
        if let Some(entry) = DESKTOP_WIDGET_CATALOG.get(usize::from(idx)) {
            let enabled = if self.enabled_desktop_widgets.contains(entry.id) {
                self.enabled_desktop_widgets.remove(entry.id);
                false
            } else {
                self.enabled_desktop_widgets.insert(entry.id.to_string());
                self.prefs.widgets_enabled = true;
                true
            };
            self.status_banner = Some(if enabled {
                format!("Masaüstü widget'ı eklendi: {}", entry.title_tr)
            } else {
                format!("Masaüstü widget'ı kaldırıldı: {}", entry.title_tr)
            });
            self.mark_live_applied();
            self.pending_commands
                .push(StudioCommand::ToggleDesktopWidget {
                    widget_id: entry.id.to_string(),
                    enabled,
                });
        }
    }

    pub(crate) fn set_dock_widget_zone_idx(&mut self, widget_idx: u16, zone_idx: u8) {
        if let Some(entry) = DOCK_WIDGET_CATALOG.get(usize::from(widget_idx)) {
            let zone = DOCK_WIDGET_ZONE_IDS
                .get(usize::from(zone_idx))
                .copied()
                .unwrap_or("far-right");
            self.dock_widget_zones
                .insert(entry.id.to_string(), zone.to_string());
            self.mark_live_applied();
            self.pending_commands
                .push(StudioCommand::SetDockWidgetZone {
                    widget_id: entry.id.to_string(),
                    zone: zone.to_string(),
                });
        }
    }

    /// Selects one of the 6 canonical Desktop Widget skins and emits
    /// [`StudioCommand::SetDesktopWidgetSkin`]. When `sync_theme_to_widgets` was active, turns it
    /// off cleanly so the user's explicit independent surface choice is honored immediately.
    pub fn set_desktop_widget_skin(&mut self, skin: &str) {
        let canonical = canonical_desktop_widget_skin(skin).to_string();
        self.desktop_widget_skin = canonical.clone();
        if self.prefs.sync_theme_to_widgets {
            self.prefs.sync_theme_to_widgets = false;
            self.pending_commands.push(StudioCommand::TogglePreference {
                key: "sync_theme_to_widgets".into(),
                enabled: false,
            });
        }
        if let Some(spec) = DESKTOP_WIDGET_SKINS.iter().find(|s| s.id == canonical) {
            self.status_banner = Some(format!(
                "Masaüstü widget teması uygulandı: {}",
                spec.label_tr
            ));
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDesktopWidgetSkin(canonical));
        self.bump_revision();
    }

    pub(crate) fn set_desktop_widget_skin_idx(&mut self, skin_idx: u8) {
        let spec = DESKTOP_WIDGET_SKINS
            .get(usize::from(skin_idx))
            .copied()
            .unwrap_or(DESKTOP_WIDGET_SKINS[0]);
        self.set_desktop_widget_skin(spec.id);
    }

    /// Updates a Dock widget's visual style/variant and emits
    /// [`StudioCommand::SetDockWidgetVariant`].
    pub fn set_dock_widget_variant(&mut self, widget_id: &str, variant: &str) {
        let key = widget_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let canonical = canonical_dock_widget_variant(&key, variant).to_string();
        self.dock_widget_variants
            .insert(key.clone(), canonical.clone());
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockWidgetVariant {
                widget_id: key,
                variant: canonical,
            });
        self.bump_revision();
    }

    pub(crate) fn set_dock_widget_variant_idx(&mut self, widget_idx: u16, variant_idx: u8) {
        if let Some(entry) = DOCK_WIDGET_CATALOG.get(usize::from(widget_idx)) {
            let options = dock_widget_variant_options(entry.id);
            let chosen = options
                .get(usize::from(variant_idx) % options.len().max(1))
                .map(|&(id, _)| id)
                .unwrap_or("default");
            self.set_dock_widget_variant(entry.id, chosen);
        }
    }

    /// Updates a Desktop widget's visual style/variant (e.g. Media Player's 5 pro styles)
    /// and emits [`StudioCommand::SetDesktopWidgetVariant`].
    pub fn set_desktop_widget_variant(&mut self, widget_id: &str, variant: &str) {
        let key = widget_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let canonical = canonical_desktop_widget_variant(&key, variant).to_string();
        self.enabled_desktop_widgets.insert(key.clone());
        self.prefs.widgets_enabled = true;
        self.desktop_widget_variants
            .insert(key.clone(), canonical.clone());
        if let Some((_, label)) = desktop_widget_variant_options(&key)
            .iter()
            .find(|&&(id, _)| id == canonical)
        {
            self.status_banner = Some(format!("Masaüstü widget stili uygulandı: {label}"));
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDesktopWidgetVariant {
                widget_id: key,
                variant: canonical,
            });
        self.bump_revision();
    }

    pub(crate) fn set_desktop_widget_variant_idx(&mut self, widget_idx: u16, variant_idx: u8) {
        if let Some(entry) = DESKTOP_WIDGET_CATALOG.get(usize::from(widget_idx)) {
            let options = desktop_widget_variant_options(entry.id);
            let chosen = options
                .get(usize::from(variant_idx) % options.len().max(1))
                .map(|&(id, _)| id)
                .unwrap_or("default");
            self.set_desktop_widget_variant(entry.id, chosen);
        }
    }

    /// Requests shifting a Dock widget left (`delta = -1`) or right (`delta = +1`)
    /// within its Dock zone and emits [`StudioCommand::MoveDockWidgetOrder`].
    pub fn move_dock_widget_order(&mut self, widget_id: &str, delta: i32) {
        let key = widget_id.trim().to_ascii_lowercase();
        if key.is_empty() || delta == 0 {
            return;
        }
        let step = if delta < 0 { -1 } else { 1 };
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::MoveDockWidgetOrder {
                widget_id: key,
                delta: step,
            });
        self.bump_revision();
    }

    pub(crate) fn move_dock_widget_order_idx(&mut self, widget_idx: u16, delta: i8) {
        if let Some(entry) = DOCK_WIDGET_CATALOG.get(usize::from(widget_idx)) {
            self.move_dock_widget_order(entry.id, i32::from(delta));
        }
    }

    pub(crate) fn toggle_desktop_widgets_edit(&mut self) {
        self.desktop_widgets_edit_active = !self.desktop_widgets_edit_active;
        if self.desktop_widgets_edit_active {
            self.widgets_locked = false;
            self.prefs.widgets_locked = false;
            self.status_banner = Some(
                "Masaüstü widget düzenleme modu açıldı — sürükleyip boyutlandırabilirsiniz".into(),
            );
        } else {
            self.status_banner = Some("Masaüstü widget düzenleme modu kapatıldı".into());
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::ToggleDesktopWidgetsEdit);
    }

    /// Applies one of the 6 canonical zero-overlap Desktop Widget presets, immediately
    /// synchronizing `enabled_desktop_widgets`, `desktop_widget_variants`, and
    /// `prefs.widgets_enabled` with [`aurora_widgets::build_desktop_preset`] so Studio
    /// switches never desync from the actual desktop canvas.
    pub fn apply_desktop_preset(&mut self, preset_id: &str) {
        let key = preset_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.active_desktop_preset = key.clone();
        self.prefs.widgets_enabled = true;
        let preset_widgets = aurora_widgets::build_desktop_preset(&key, 1440, 900);
        self.enabled_desktop_widgets.clear();
        for w in &preset_widgets {
            let kind = w.kind.trim().to_ascii_lowercase();
            if !kind.is_empty() {
                self.enabled_desktop_widgets.insert(kind.clone());
                let canonical = canonical_desktop_widget_variant(&kind, &w.variant);
                self.desktop_widget_variants
                    .insert(kind, canonical.to_string());
            }
        }
        if let Some(spec) = DESKTOP_PRESETS.iter().find(|p| p.id == key) {
            self.status_banner = Some(format!(
                "Masaüstü düzen ön ayarı uygulandı: {} ({} widget)",
                spec.label_tr,
                self.enabled_desktop_widgets.len()
            ));
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::ApplyDesktopPreset(key));
        self.bump_revision();
    }
}
