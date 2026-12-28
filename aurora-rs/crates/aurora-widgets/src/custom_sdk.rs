//! Declarative Sandboxed Custom Widget SDK (`custom_sdk.rs`).
//!
//! Enables user-authored declarative JSON widget manifests referencing Aurora semantic
//! `TypeRole`, `IconKind`, and `ThemeSnapshot` tokens with bounded template interpolation
//! and a strict data-source allowlist (`Static`, `LocalJsonFile`, `LoopbackHttp`).
//! Zero script execution is permitted inside the shell process.

use std::fmt;

use aurora_core::validate_widget_id;
use aurora_core::Color;
use aurora_design::{ThemeSnapshot, TypeRole};
use aurora_render::{IconKind, Painter, TextLayoutCache};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::custom_sdk_sanitize::{
    is_safe_local_json_path, is_safe_loopback_http_url, render_safe_template, MAX_MANIFEST_BYTES,
    MAX_PAYLOAD_BYTES, MAX_POLL_INTERVAL_SECS, MAX_RENDERED_LEN, MAX_TEMPLATE_LEN, MAX_TIMEOUT_MS,
    MIN_POLL_INTERVAL_SECS, MIN_TIMEOUT_MS,
};
use crate::custom_sdk_sanitize::{reject_unsafe_patterns, strip_controls};
use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::paint_two_line_chip;
use crate::traits::{
    ChipRenderContext, DockWidget, DockWidgetMeta, FlyoutRow, FlyoutSpec, ShrinkPriority,
    VisibilityCondition, WidgetCategory, WidgetDemand,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomWidgetError {
    ManifestTooLarge(usize),
    InvalidJson(String),
    InvalidId,
    EmptyTitle,
    TemplateTooLong,
    UnsafeContent(&'static str),
    PayloadTooLarge(usize),
    UnsafeFilePath(String),
    UnsafeUrl(String),
}

impl fmt::Display for CustomWidgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManifestTooLarge(n) => {
                write!(f, "manifest exceeds {MAX_MANIFEST_BYTES} bytes ({n})")
            }
            Self::InvalidJson(e) => write!(f, "invalid custom widget JSON: {e}"),
            Self::InvalidId => write!(f, "widget id must be 1..=64 ASCII [A-Za-z0-9_-]"),
            Self::EmptyTitle => write!(f, "widget title must not be empty"),
            Self::TemplateTooLong => write!(f, "template exceeds {MAX_TEMPLATE_LEN} characters"),
            Self::UnsafeContent(pat) => write!(f, "forbidden script/shell pattern detected: {pat}"),
            Self::PayloadTooLarge(n) => {
                write!(f, "static payload exceeds {MAX_PAYLOAD_BYTES} bytes ({n})")
            }
            Self::UnsafeFilePath(p) => write!(f, "disallowed local JSON path: {p}"),
            Self::UnsafeUrl(u) => write!(f, "disallowed data URL (loopback HTTP only): {u}"),
        }
    }
}

impl std::error::Error for CustomWidgetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CustomIconToken {
    #[default]
    Sparkles,
    Activity,
    Clock,
    Cloud,
    Globe,
    Bolt,
    Battery,
    Calendar,
    Folder,
    Note,
    Check,
}

impl CustomIconToken {
    pub const fn to_icon_kind(self) -> IconKind {
        match self {
            Self::Sparkles => IconKind::Sparkles,
            Self::Activity => IconKind::Activity,
            Self::Clock => IconKind::Clock,
            Self::Cloud => IconKind::Cloud,
            Self::Globe => IconKind::Globe,
            Self::Bolt => IconKind::Bolt,
            Self::Battery => IconKind::Battery,
            Self::Calendar => IconKind::Calendar,
            Self::Folder => IconKind::Folder,
            Self::Note => IconKind::Note,
            Self::Check => IconKind::Check,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CustomTypeRoleToken {
    #[default]
    ChipPrimary,
    ChipNumeric,
    ControlNumeric,
}

impl CustomTypeRoleToken {
    pub const fn to_type_role(self) -> TypeRole {
        match self {
            Self::ChipPrimary => TypeRole::ChipPrimary,
            Self::ChipNumeric => TypeRole::ChipNumeric,
            Self::ControlNumeric => TypeRole::ControlNumeric,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CustomAccentToken {
    #[default]
    AccentPrimary,
    AccentSecondary,
    StateSuccess,
    StateWarning,
    StateDanger,
    StateInfo,
}

impl CustomAccentToken {
    pub fn resolve_color(self, theme: &ThemeSnapshot) -> Color {
        match self {
            Self::AccentPrimary => theme.accent_primary,
            Self::AccentSecondary => theme.accent_secondary,
            Self::StateSuccess => theme.state_success,
            Self::StateWarning => theme.state_warning,
            Self::StateDanger => theme.state_danger,
            Self::StateInfo => theme.state_info,
        }
    }
}

/// Strictly sandboxed data-source allowlist for Custom SDK widgets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum CustomDataSource {
    Static {
        payload: Value,
    },
    LocalJsonFile {
        path: String,
        #[serde(default = "default_poll_secs")]
        poll_interval_secs: u32,
    },
    LoopbackHttp {
        url: String,
        #[serde(default = "default_poll_secs")]
        poll_interval_secs: u32,
        #[serde(default = "default_timeout_ms")]
        timeout_ms: u32,
    },
}

fn default_poll_secs() -> u32 {
    30
}

fn default_timeout_ms() -> u32 {
    1_000
}

/// Declarative, script-free Custom Widget Manifest validated before registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomWidgetManifest {
    pub id: String,
    pub title_tr: String,
    pub title_en: String,
    #[serde(default)]
    pub icon: CustomIconToken,
    #[serde(default)]
    pub primary_role: CustomTypeRoleToken,
    #[serde(default)]
    pub accent_token: CustomAccentToken,
    pub primary_template: String,
    #[serde(default)]
    pub secondary_template: Option<String>,
    #[serde(default)]
    pub shrink_priority: ShrinkPriority,
    #[serde(default)]
    pub visibility: VisibilityCondition,
    pub data_source: CustomDataSource,
}

impl CustomWidgetManifest {
    /// Parses and sanitizes an untrusted custom widget JSON manifest strictly.
    pub fn parse_and_sanitize(raw_json: &str) -> Result<Self, CustomWidgetError> {
        if raw_json.len() > MAX_MANIFEST_BYTES {
            return Err(CustomWidgetError::ManifestTooLarge(raw_json.len()));
        }
        let mut manifest: Self = serde_json::from_str(raw_json)
            .map_err(|e| CustomWidgetError::InvalidJson(e.to_string()))?;
        manifest.sanitize()?;
        Ok(manifest)
    }

    /// Validates and normalizes all manifest fields, rejecting unsafe URLs, paths, or scripts.
    pub fn sanitize(&mut self) -> Result<(), CustomWidgetError> {
        self.id = self.id.trim().to_string();
        if !validate_widget_id(&self.id) {
            return Err(CustomWidgetError::InvalidId);
        }
        self.title_tr = strip_controls(&self.title_tr, 48);
        self.title_en = strip_controls(&self.title_en, 48);
        if self.title_tr.is_empty() && self.title_en.is_empty() {
            return Err(CustomWidgetError::EmptyTitle);
        }
        if self.title_tr.is_empty() {
            self.title_tr = self.title_en.clone();
        }
        if self.title_en.is_empty() {
            self.title_en = self.title_tr.clone();
        }
        reject_unsafe_patterns(&self.title_tr)?;
        reject_unsafe_patterns(&self.title_en)?;

        self.primary_template = strip_controls(&self.primary_template, MAX_TEMPLATE_LEN + 1);
        if self.primary_template.chars().count() > MAX_TEMPLATE_LEN
            || self.primary_template.is_empty()
        {
            return Err(CustomWidgetError::TemplateTooLong);
        }
        reject_unsafe_patterns(&self.primary_template)?;

        if let Some(sec) = &mut self.secondary_template {
            *sec = strip_controls(sec, MAX_TEMPLATE_LEN + 1);
            if sec.chars().count() > MAX_TEMPLATE_LEN {
                return Err(CustomWidgetError::TemplateTooLong);
            }
            reject_unsafe_patterns(sec)?;
            if sec.is_empty() {
                self.secondary_template = None;
            }
        }

        match &mut self.data_source {
            CustomDataSource::Static { payload } => {
                let serialized = serde_json::to_vec(payload)
                    .map_err(|e| CustomWidgetError::InvalidJson(e.to_string()))?;
                if serialized.len() > MAX_PAYLOAD_BYTES {
                    return Err(CustomWidgetError::PayloadTooLarge(serialized.len()));
                }
                if let Ok(s) = std::str::from_utf8(&serialized) {
                    reject_unsafe_patterns(s)?;
                }
            }
            CustomDataSource::LocalJsonFile {
                path,
                poll_interval_secs,
            } => {
                *path = path.trim().to_string();
                if !is_safe_local_json_path(path) {
                    return Err(CustomWidgetError::UnsafeFilePath(path.clone()));
                }
                *poll_interval_secs =
                    (*poll_interval_secs).clamp(MIN_POLL_INTERVAL_SECS, MAX_POLL_INTERVAL_SECS);
            }
            CustomDataSource::LoopbackHttp {
                url,
                poll_interval_secs,
                timeout_ms,
            } => {
                *url = url.trim().to_string();
                if !is_safe_loopback_http_url(url) {
                    return Err(CustomWidgetError::UnsafeUrl(url.clone()));
                }
                *poll_interval_secs =
                    (*poll_interval_secs).clamp(MIN_POLL_INTERVAL_SECS, MAX_POLL_INTERVAL_SECS);
                *timeout_ms = (*timeout_ms).clamp(MIN_TIMEOUT_MS, MAX_TIMEOUT_MS);
            }
        }
        Ok(())
    }
}

/// Runtime `DockWidget` adapter wrapping a validated [`CustomWidgetManifest`].
pub struct CustomWidgetRuntime {
    pub manifest: CustomWidgetManifest,
}

impl CustomWidgetRuntime {
    pub fn new(manifest: CustomWidgetManifest) -> Self {
        Self { manifest }
    }

    pub fn resolve_payload<'a>(&'a self, data: &'a WidgetDataSnapshot) -> Option<&'a Value> {
        if let Some(live) = data.custom_payloads.get(&self.manifest.id) {
            return Some(live);
        }
        match &self.manifest.data_source {
            CustomDataSource::Static { payload } => Some(payload),
            _ => None,
        }
    }
}

impl DockWidget for CustomWidgetRuntime {
    fn meta(&self) -> DockWidgetMeta {
        DockWidgetMeta {
            id: "custom-sdk",
            title_tr: "Özel SDK Widget",
            title_en: "Custom SDK Widget",
            category: WidgetCategory::Custom,
            variants: &["declarative"],
            default_variant: "declarative",
            icon: self.manifest.icon.to_icon_kind(),
            demand: WidgetDemand::NONE,
            default_visibility: self.manifest.visibility,
            shrink_priority: self.manifest.shrink_priority,
            min_width_dip: 78.0,
            preferred_width_dip: 132.0,
            supports_scroll_scrub: false,
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    ) {
        let empty = Value::Null;
        let payload = self.resolve_payload(data).unwrap_or(&empty);
        let primary = render_safe_template(&self.manifest.primary_template, payload);
        let secondary = self
            .manifest
            .secondary_template
            .as_deref()
            .map(|tpl| render_safe_template(tpl, payload));
        let col = self.manifest.accent_token.resolve_color(ctx.theme);
        let numeric = self
            .manifest
            .primary_role
            .to_type_role()
            .uses_tabular_numerals();
        paint_two_line_chip(
            p,
            tc,
            ctx,
            Some(self.manifest.icon.to_icon_kind()),
            col,
            &primary,
            secondary.as_deref(),
            numeric,
        );
    }

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec {
        let empty = Value::Null;
        let payload = self.resolve_payload(data).unwrap_or(&empty);
        let primary = render_safe_template(&self.manifest.primary_template, payload);
        FlyoutSpec {
            widget_id: self.manifest.id.clone(),
            title: if locale_tr {
                self.manifest.title_tr.clone()
            } else {
                self.manifest.title_en.clone()
            },
            subtitle: "Sandboxed Declarative SDK".into(),
            rows: vec![FlyoutRow::accented("Değer", primary)],
            quick_actions: vec![],
            preferred_width_dip: 240.0,
        }
    }
}
