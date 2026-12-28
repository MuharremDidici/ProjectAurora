//! Demand-gating bitflags (`WidgetDemand`), conditional visibility predicates
//! (`VisibilityCondition`), overflow compression (`ShrinkPriority`), and widget categories.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Sub, SubAssign};

use serde::{Deserialize, Serialize};

use crate::data::WidgetDataSnapshot;

/// Demand-gating bitflags matching `aurora-win32::DataDemand` on bits `0..=11`
/// and extending with widget-specific worker channels on bits `12..=22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct WidgetDemand(u32);

impl WidgetDemand {
    pub const NONE: Self = Self(0);
    // Bits 0..=11 match `aurora_win32::DataDemand` 1:1.
    pub const SYSTEM_METRICS: Self = Self(1 << 0);
    pub const TOP_PROCESSES: Self = Self(1 << 1);
    pub const NETWORK_SPEED: Self = Self(1 << 2);
    pub const MEDIA: Self = Self(1 << 3);
    pub const AUDIO: Self = Self(1 << 4);
    pub const BATTERY_BT: Self = Self(1 << 5);
    pub const NOTIFICATIONS: Self = Self(1 << 6);
    pub const WEATHER: Self = Self(1 << 7);
    pub const MARKET: Self = Self(1 << 8);
    pub const AI_QUOTA: Self = Self(1 << 9);
    pub const PRIVACY: Self = Self(1 << 10);
    pub const DISPLAY_AWAKE: Self = Self(1 << 11);

    // Extended widget demand channels (bits 12..=22).
    pub const CLOCK_SECONDS: Self = Self(1 << 12);
    pub const GPU_TELEMETRY: Self = Self(1 << 13);
    pub const DISK_STORAGE: Self = Self(1 << 14);
    pub const THERMAL: Self = Self(1 << 15);
    pub const POWER_STATE: Self = Self(1 << 16);
    pub const LOCAL_AI: Self = Self(1 << 17);
    pub const DEV_WORKSPACE: Self = Self(1 << 18);
    pub const CALENDAR: Self = Self(1 << 19);
    pub const CLIPBOARD: Self = Self(1 << 20);
    pub const KEYBOARD_LAYOUT: Self = Self(1 << 21);
    pub const SCREEN_TIME: Self = Self(1 << 22);

    pub const WIN32_COMPAT_MASK: u32 = (1 << 12) - 1;
    pub const ALL_MASK: u32 = (1 << 23) - 1;

    #[inline]
    pub const fn empty() -> Self {
        Self::NONE
    }

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL_MASK)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self((self.0 | other.0) & Self::ALL_MASK)
    }

    #[inline]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    #[inline]
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[inline]
    pub const fn is_display_awake(self) -> bool {
        self.contains(Self::DISPLAY_AWAKE)
    }

    /// Suppresses every slice when `DISPLAY_AWAKE` is unset (display off or locked).
    #[inline]
    pub const fn effective(self) -> Self {
        if self.is_display_awake() {
            self
        } else {
            Self::NONE
        }
    }

    /// Projects this demand bitmask onto the exact 12-bit `aurora_win32::DataDemand` layout.
    #[inline]
    pub const fn to_win32_demand_bits(self) -> u32 {
        let mut out = self.0 & Self::WIN32_COMPAT_MASK;
        if self.intersects(Self::GPU_TELEMETRY)
            || self.intersects(Self::DISK_STORAGE)
            || self.intersects(Self::THERMAL)
        {
            out |= Self::SYSTEM_METRICS.0;
        }
        if self.intersects(Self::LOCAL_AI) {
            out |= Self::AI_QUOTA.0;
        }
        out & Self::WIN32_COMPAT_MASK
    }
}

impl BitOr for WidgetDemand {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitOrAssign for WidgetDemand {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 = (self.0 | rhs.0) & Self::ALL_MASK;
    }
}

impl BitAnd for WidgetDemand {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        self.intersection(rhs)
    }
}

impl BitAndAssign for WidgetDemand {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Sub for WidgetDemand {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        self.difference(rhs)
    }
}

impl SubAssign for WidgetDemand {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.0 &= !rhs.0;
    }
}

/// Conditional visibility predicate so irrelevant Dock/Island chips hide automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum VisibilityCondition {
    #[default]
    Always,
    BatteryBelow(u8),
    MediaPlaying,
    MicActive,
    NetworkActive,
    VpnActive,
    TimeWindow {
        start_min: u16,
        end_min: u16,
    },
    AiQuotaBelow(u8),
}

impl VisibilityCondition {
    /// Evaluates whether the widget should be shown for the current live `data` snapshot.
    pub fn evaluate(self, data: &WidgetDataSnapshot) -> bool {
        match self {
            Self::Always => true,
            Self::BatteryBelow(threshold) => {
                data.metrics.battery_present && data.metrics.battery_percent < threshold
            }
            Self::MediaPlaying => data.media.has_session && data.media.is_playing,
            Self::MicActive => data.privacy.mic_active || data.privacy.camera_active,
            Self::NetworkActive => {
                data.metrics.net_down_mbps > 0.05 || data.metrics.net_up_mbps > 0.05
            }
            Self::VpnActive => data.vpn.connected,
            Self::TimeWindow { start_min, end_min } => {
                let now = data.minute_of_day % 1440;
                let s = start_min % 1440;
                let e = end_min % 1440;
                if s <= e {
                    now >= s && now <= e
                } else {
                    now >= s || now <= e
                }
            }
            Self::AiQuotaBelow(threshold) => data
                .ai_providers
                .iter()
                .any(|p| p.remaining_percent < threshold),
        }
    }
}

/// Deterministic overflow compression priority when Dock horizontal space tightens.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ShrinkPriority {
    First = 0,
    #[default]
    Medium = 1,
    High = 2,
    Never = 3,
}

/// Organizational category for the 65+ native Dock & Island widget gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetCategory {
    Core,
    SystemHardware,
    NetworkConnectivity,
    DeveloperAi,
    ProductivityTime,
    MediaAmbience,
    Custom,
}

impl WidgetCategory {
    pub const ALL_BUILT_IN: [Self; 6] = [
        Self::Core,
        Self::SystemHardware,
        Self::NetworkConnectivity,
        Self::DeveloperAi,
        Self::ProductivityTime,
        Self::MediaAmbience,
    ];

    pub const fn title_tr(self) -> &'static str {
        match self {
            Self::Core => "Temel Aurora",
            Self::SystemHardware => "Sistem ve Donanım",
            Self::NetworkConnectivity => "Ağ ve Bağlantı",
            Self::DeveloperAi => "Geliştirici ve 9 Yapay Zeka",
            Self::ProductivityTime => "Üretkenlik ve Zaman",
            Self::MediaAmbience => "Medya ve Ambiyans",
            Self::Custom => "Özel SDK",
        }
    }

    pub const fn title_en(self) -> &'static str {
        match self {
            Self::Core => "Core Aurora",
            Self::SystemHardware => "System & Hardware",
            Self::NetworkConnectivity => "Network & Connectivity",
            Self::DeveloperAi => "Developer & 9 AI Quotas",
            Self::ProductivityTime => "Productivity & Time",
            Self::MediaAmbience => "Media & Ambience",
            Self::Custom => "Custom SDK",
        }
    }
}
