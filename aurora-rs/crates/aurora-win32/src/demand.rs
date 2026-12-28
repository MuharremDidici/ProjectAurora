use std::ops::{
    BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not, Sub, SubAssign,
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// Typed bitflags describing which OS data slices are currently demanded by visible
/// Project Aurora surfaces/widgets, gated by display wake state (`DISPLAY_AWAKE`).
///
/// Background workers inspect `DataDemand` (or [`DemandTracker`]) and skip Win32/WinRT/COM
/// sampling completely whenever no active surface demands their slice OR the display is
/// off/locked (`DISPLAY_AWAKE` cleared).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DataDemand(u32);

impl DataDemand {
    /// No data slices demanded and display asleep/unknown.
    pub const NONE: Self = Self(0);
    /// Core system telemetry: CPU (`GetSystemTimes`) and RAM (`GlobalMemoryStatusEx`).
    pub const SYSTEM_METRICS: Self = Self(1 << 0);
    /// Expensive Toolhelp32 process enumeration (`CreateToolhelp32Snapshot` + top-memory processes).
    pub const TOP_PROCESSES: Self = Self(1 << 1);
    /// Active network interface throughput counters (`GetIfTable2`).
    pub const NETWORK_SPEED: Self = Self(1 << 2);
    /// WinRT GSMTC media session state, playback status, timeline, and album art.
    pub const MEDIA: Self = Self(1 << 3);
    /// CoreAudio endpoint, microphone, and per-app session state.
    pub const AUDIO: Self = Self(1 << 4);
    /// Battery (`GetSystemPowerStatus`) and Bluetooth peripheral battery telemetry.
    pub const BATTERY_BT: Self = Self(1 << 5);
    /// Windows Push Notifications (`wpndatabase.db`) and presence snapshots.
    pub const NOTIFICATIONS: Self = Self(1 << 6);
    /// Weather forecast polling.
    pub const WEATHER: Self = Self(1 << 7);
    /// Opt-in FX/BTC market ticker polling.
    pub const MARKET: Self = Self(1 << 8);
    /// Opt-in AI quota usage polling.
    pub const AI_QUOTA: Self = Self(1 << 9);
    /// Camera & microphone privacy indicator monitoring.
    pub const PRIVACY: Self = Self(1 << 10);
    /// Master display-power / interactive-session gate.
    /// When unset (monitor off or workstation locked), every data slice is effectively suppressed.
    pub const DISPLAY_AWAKE: Self = Self(1 << 11);

    /// All data-slice bits excluding [`Self::DISPLAY_AWAKE`].
    pub const ALL_DATA: Self = Self((1 << 11) - 1);
    /// All defined bits including [`Self::DISPLAY_AWAKE`].
    pub const ALL: Self = Self((1 << 12) - 1);

    #[inline]
    pub const fn empty() -> Self {
        Self::NONE
    }

    #[inline]
    pub const fn all() -> Self {
        Self::ALL
    }

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Constructs a [`DataDemand`] from raw bits, discarding any unknown/reserved bits.
    #[inline]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self((self.0 | other.0) & Self::ALL.0)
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
    pub fn insert(&mut self, other: Self) {
        self.0 = (self.0 | other.0) & Self::ALL.0;
    }

    #[inline]
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    #[inline]
    pub fn set(&mut self, other: Self, enabled: bool) {
        if enabled {
            self.insert(other);
        } else {
            self.remove(other);
        }
    }

    /// Returns `true` when the display/session is awake (`DISPLAY_AWAKE` set).
    #[inline]
    pub const fn is_display_awake(self) -> bool {
        self.contains(Self::DISPLAY_AWAKE)
    }

    /// Applies the display-sleep override: returns `self` when [`Self::DISPLAY_AWAKE`] is set,
    /// or [`Self::NONE`] when the display is off/locked.
    #[inline]
    pub const fn effective(self) -> Self {
        if self.is_display_awake() {
            self
        } else {
            Self::NONE
        }
    }

    /// Returns only active data slices (excluding [`Self::DISPLAY_AWAKE`]), or [`Self::NONE`] if asleep.
    #[inline]
    pub const fn active_slices(self) -> Self {
        self.effective().difference(Self::DISPLAY_AWAKE)
    }

    /// Returns `true` only when the display is awake AND every bit in `required` is set.
    #[inline]
    pub const fn is_demanded(self, required: Self) -> bool {
        !required.is_empty() && self.is_display_awake() && self.contains(required)
    }

    /// Returns `true` only when the display is awake AND any data slice in `watched` is set.
    #[inline]
    pub const fn is_any_demanded(self, watched: Self) -> bool {
        let data_mask = watched.difference(Self::DISPLAY_AWAKE);
        self.is_display_awake() && self.intersects(data_mask)
    }

    /// Returns `true` when a worker owning `watched` slices should park/sleep.
    #[inline]
    pub const fn should_park(self, watched: Self) -> bool {
        !self.is_any_demanded(watched)
    }
}

impl BitOr for DataDemand {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitOrAssign for DataDemand {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.insert(rhs);
    }
}

impl BitAnd for DataDemand {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        self.intersection(rhs)
    }
}

impl BitAndAssign for DataDemand {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for DataDemand {
    type Output = Self;
    #[inline]
    fn bitxor(self, rhs: Self) -> Self::Output {
        Self((self.0 ^ rhs.0) & Self::ALL.0)
    }
}

impl BitXorAssign for DataDemand {
    #[inline]
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 = (self.0 ^ rhs.0) & Self::ALL.0;
    }
}

impl Sub for DataDemand {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        self.difference(rhs)
    }
}

impl SubAssign for DataDemand {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.remove(rhs);
    }
}

impl Not for DataDemand {
    type Output = Self;
    #[inline]
    fn not(self) -> Self::Output {
        Self((!self.0) & Self::ALL.0)
    }
}

/// Lock-free, cloneable atomic tracker for active [`DataDemand`] bitflags (`Arc<AtomicU32>`).
///
/// Underlying widget subscriptions are preserved while [`DataDemand::DISPLAY_AWAKE`] toggles off
/// and back on during display sleep / workstation lock so workers automatically pause and resume.
#[derive(Debug, Clone)]
pub struct DemandTracker {
    bits: Arc<AtomicU32>,
}

impl Default for DemandTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl DemandTracker {
    /// Creates a new tracker with the display awake and no data slices demanded yet.
    pub fn new() -> Self {
        Self::with_initial(DataDemand::DISPLAY_AWAKE)
    }

    /// Creates a new tracker with all bits cleared (display asleep, zero demand).
    pub fn empty() -> Self {
        Self::with_initial(DataDemand::NONE)
    }

    /// Creates a new tracker initialized to `initial` (unknown bits truncated).
    pub fn with_initial(initial: DataDemand) -> Self {
        Self {
            bits: Arc::new(AtomicU32::new(
                DataDemand::from_bits_truncate(initial.bits()).bits(),
            )),
        }
    }

    /// Wraps an existing `Arc<AtomicU32>` handle.
    pub fn from_atomic(bits: Arc<AtomicU32>) -> Self {
        Self { bits }
    }

    /// Exposes the underlying `Arc<AtomicU32>` for lock-free inter-thread sharing.
    pub fn as_atomic(&self) -> &Arc<AtomicU32> {
        &self.bits
    }

    /// Returns the raw stored [`DataDemand`] bits (preserving subscriptions while asleep).
    #[inline]
    pub fn snapshot(&self) -> DataDemand {
        DataDemand::from_bits_truncate(self.bits.load(Ordering::Acquire))
    }

    /// Returns the effective [`DataDemand`] after applying the `DISPLAY_AWAKE` sleep override.
    #[inline]
    pub fn effective(&self) -> DataDemand {
        self.snapshot().effective()
    }

    /// Replaces the entire bitmask atomically.
    #[inline]
    pub fn set_all(&self, demand: DataDemand) {
        self.bits.store(
            DataDemand::from_bits_truncate(demand.bits()).bits(),
            Ordering::Release,
        );
    }

    /// Atomically replaces all data-slice bits (`ALL_DATA`) while preserving `DISPLAY_AWAKE`.
    pub fn set_data_slices(&self, slices: DataDemand) -> DataDemand {
        let masked_slices = slices.intersection(DataDemand::ALL_DATA).bits();
        let mut cur = self.bits.load(Ordering::Acquire);
        loop {
            let awake_bit = cur & DataDemand::DISPLAY_AWAKE.bits();
            let next = awake_bit | masked_slices;
            match self
                .bits
                .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(prev) => return DataDemand::from_bits_truncate(prev),
                Err(observed) => cur = observed,
            }
        }
    }

    /// Atomically sets every bit in `flags` and returns the previous [`DataDemand`].
    #[inline]
    pub fn enable(&self, flags: DataDemand) -> DataDemand {
        let mask = DataDemand::from_bits_truncate(flags.bits()).bits();
        DataDemand::from_bits_truncate(self.bits.fetch_or(mask, Ordering::AcqRel))
    }

    /// Atomically clears every bit in `flags` and returns the previous [`DataDemand`].
    #[inline]
    pub fn disable(&self, flags: DataDemand) -> DataDemand {
        let mask = DataDemand::from_bits_truncate(flags.bits()).bits();
        DataDemand::from_bits_truncate(self.bits.fetch_and(!mask, Ordering::AcqRel))
    }

    /// Atomically flips every bit in `flags` and returns the previous [`DataDemand`].
    #[inline]
    pub fn toggle(&self, flags: DataDemand) -> DataDemand {
        let mask = DataDemand::from_bits_truncate(flags.bits()).bits();
        DataDemand::from_bits_truncate(self.bits.fetch_xor(mask, Ordering::AcqRel))
    }

    /// Atomically sets or clears `flags` according to `enabled`, returning the previous value.
    #[inline]
    pub fn set_flag(&self, flags: DataDemand, enabled: bool) -> DataDemand {
        if enabled {
            self.enable(flags)
        } else {
            self.disable(flags)
        }
    }

    /// Updates [`DataDemand::DISPLAY_AWAKE`] atomically and returns the previous awake state.
    #[inline]
    pub fn set_display_awake(&self, awake: bool) -> bool {
        self.set_flag(DataDemand::DISPLAY_AWAKE, awake)
            .is_display_awake()
    }

    #[inline]
    pub fn is_display_awake(&self) -> bool {
        self.snapshot().is_display_awake()
    }

    #[inline]
    pub fn is_demanded(&self, required: DataDemand) -> bool {
        self.snapshot().is_demanded(required)
    }

    #[inline]
    pub fn is_any_demanded(&self, watched: DataDemand) -> bool {
        self.snapshot().is_any_demanded(watched)
    }

    #[inline]
    pub fn should_park(&self, watched: DataDemand) -> bool {
        self.snapshot().should_park(watched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demand_bits_are_distinct_and_truncate_unknown_bits() {
        let all_individual = [
            DataDemand::SYSTEM_METRICS,
            DataDemand::TOP_PROCESSES,
            DataDemand::NETWORK_SPEED,
            DataDemand::MEDIA,
            DataDemand::AUDIO,
            DataDemand::BATTERY_BT,
            DataDemand::NOTIFICATIONS,
            DataDemand::WEATHER,
            DataDemand::MARKET,
            DataDemand::AI_QUOTA,
            DataDemand::PRIVACY,
            DataDemand::DISPLAY_AWAKE,
        ];
        let mut combined = DataDemand::NONE;
        for flag in all_individual {
            assert_eq!(flag.bits().count_ones(), 1);
            assert!(
                !combined.intersects(flag),
                "duplicate bit detected: {flag:?}"
            );
            combined |= flag;
        }
        assert_eq!(combined, DataDemand::ALL);
        assert_eq!(DataDemand::from_bits_truncate(u32::MAX), DataDemand::ALL);
        assert_eq!(
            DataDemand::ALL_DATA | DataDemand::DISPLAY_AWAKE,
            DataDemand::ALL
        );
    }

    #[test]
    fn demand_gating_and_display_sleep_override() {
        let mut d = DataDemand::SYSTEM_METRICS | DataDemand::NETWORK_SPEED;

        // Without DISPLAY_AWAKE, every slice is suppressed and workers must park.
        assert!(!d.is_display_awake());
        assert_eq!(d.effective(), DataDemand::NONE);
        assert_eq!(d.active_slices(), DataDemand::NONE);
        assert!(!d.is_demanded(DataDemand::SYSTEM_METRICS));
        assert!(!d.is_any_demanded(DataDemand::SYSTEM_METRICS | DataDemand::TOP_PROCESSES));
        assert!(d.should_park(DataDemand::SYSTEM_METRICS | DataDemand::NETWORK_SPEED));

        // Wake display: subscribed slices immediately activate while unsubscribed ones stay parked.
        d |= DataDemand::DISPLAY_AWAKE;
        assert!(d.is_display_awake());
        assert_eq!(d.effective(), d);
        assert_eq!(
            d.active_slices(),
            DataDemand::SYSTEM_METRICS | DataDemand::NETWORK_SPEED
        );
        assert!(d.is_demanded(DataDemand::SYSTEM_METRICS));
        assert!(d.is_demanded(DataDemand::SYSTEM_METRICS | DataDemand::NETWORK_SPEED));
        assert!(!d.is_demanded(DataDemand::TOP_PROCESSES));
        assert!(!d.is_demanded(DataDemand::NONE));
        assert!(d.is_any_demanded(DataDemand::TOP_PROCESSES | DataDemand::NETWORK_SPEED));
        assert!(d.should_park(DataDemand::WEATHER | DataDemand::MARKET));
        assert!(!d.should_park(DataDemand::SYSTEM_METRICS | DataDemand::TOP_PROCESSES));
    }

    #[test]
    fn demand_tracker_atomic_toggle_and_sleep_resume_preserve_subscriptions() {
        let tracker = DemandTracker::new();
        assert!(tracker.is_display_awake());
        assert!(tracker.should_park(DataDemand::ALL_DATA));

        let prev = tracker.enable(DataDemand::MEDIA | DataDemand::SYSTEM_METRICS);
        assert_eq!(prev, DataDemand::DISPLAY_AWAKE);
        assert!(tracker.is_demanded(DataDemand::MEDIA));
        assert!(tracker.is_demanded(DataDemand::SYSTEM_METRICS));
        assert!(!tracker.is_demanded(DataDemand::TOP_PROCESSES));

        // Display turns off -> effective demand becomes NONE, but raw subscriptions are preserved.
        assert!(tracker.set_display_awake(false));
        assert!(!tracker.is_display_awake());
        assert_eq!(tracker.effective(), DataDemand::NONE);
        assert!(!tracker.is_demanded(DataDemand::MEDIA));
        assert!(tracker.should_park(DataDemand::ALL_DATA));
        assert!(tracker
            .snapshot()
            .contains(DataDemand::MEDIA | DataDemand::SYSTEM_METRICS));

        // Updating UI data slices while asleep must NOT accidentally wake the display bit.
        let _ = tracker.set_data_slices(DataDemand::WEATHER | DataDemand::DISPLAY_AWAKE);
        assert!(!tracker.is_display_awake());
        assert!(tracker.snapshot().contains(DataDemand::WEATHER));
        assert!(!tracker.snapshot().contains(DataDemand::MEDIA));
        assert_eq!(tracker.effective(), DataDemand::NONE);

        // Display wakes back up -> new subscriptions immediately become active.
        assert!(!tracker.set_display_awake(true));
        assert!(tracker.is_demanded(DataDemand::WEATHER));
        assert!(!tracker.is_demanded(DataDemand::MEDIA));

        // Atomic toggle and disable operate cleanly.
        let _ = tracker.toggle(DataDemand::WEATHER | DataDemand::TOP_PROCESSES);
        assert!(!tracker.is_demanded(DataDemand::WEATHER));
        assert!(tracker.is_demanded(DataDemand::TOP_PROCESSES));
        let _ = tracker.disable(DataDemand::TOP_PROCESSES);
        assert!(!tracker.is_demanded(DataDemand::TOP_PROCESSES));
        assert!(tracker.is_display_awake());
    }

    #[test]
    fn demand_tracker_shares_atomic_state_across_threads() {
        let tracker = DemandTracker::new();
        let worker_view = tracker.clone();
        let handle = std::thread::spawn(move || {
            worker_view.enable(DataDemand::AI_QUOTA | DataDemand::PRIVACY);
            worker_view.set_flag(DataDemand::MARKET, true);
        });
        assert!(handle.join().is_ok());

        assert!(tracker.is_demanded(DataDemand::AI_QUOTA));
        assert!(tracker.is_demanded(DataDemand::PRIVACY));
        assert!(tracker.is_demanded(DataDemand::MARKET));
        assert!(!tracker.is_demanded(DataDemand::AUDIO));
    }
}
