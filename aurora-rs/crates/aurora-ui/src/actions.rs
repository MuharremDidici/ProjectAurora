//! Typed in-memory UI actions emitted by Pure Native `aurora-ui` surfaces.
//!
//! Zero JSON IPC strings: every interaction across the Dock, Dynamic Island, Flyouts,
//! Context Menus, Jump Lists, OmniSearch, and Hardware OSD produces a strongly-typed
//! [`UiAction`] variant routed directly to the host command bus.

use aurora_core::SnipMode;
use aurora_design::IconLook;
use aurora_render::NodeId;

pub use crate::action_types::{DropActionZone, OverlayEvent, WindowEvent};
use crate::anchor::AnchorRectPx;
use crate::crown::CrownTab;

/// Exhaustive typed UI action emitted by native `aurora-ui` controls, menus, and UIA providers.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    // ── Dock & Application Lifecycle ───────────────────────────────────────────────────────
    ActivateAppGroup {
        group_key: String,
    },
    FocusWindow {
        hwnd: isize,
    },
    MinimizeWindow {
        hwnd: isize,
    },
    ToggleMaximizeWindow {
        hwnd: isize,
    },
    CloseWindow {
        hwnd: isize,
    },
    CloseAllAppWindows {
        group_key: String,
    },
    RunAppAsAdmin {
        group_key: String,
    },
    OpenAppFileLocation {
        group_key: String,
    },
    OpenAppProperties {
        group_key: String,
    },
    /// Strictly separated from [`UiAction::RunOmniCommand`].
    LaunchApp {
        path: String,
        arguments: String,
        aumid: Option<String>,
    },
    TogglePinApp {
        group_key: String,
        pin: bool,
    },
    TogglePinInstalledApp {
        display_name: String,
        launch_path: String,
        aumid: Option<String>,
        pin: bool,
    },
    ReorderDockApp {
        from_index: usize,
        to_index: usize,
    },
    DropPinPaths {
        insert_index: usize,
        paths: Vec<String>,
    },
    SetAppIconLook {
        app_key: String,
        look: Option<IconLook>,
    },
    ToggleTidyCategory {
        category_id: String,
    },
    SetAppAudioVolume {
        pid: u32,
        volume_percent: u8,
    },
    ToggleAppAudioMute {
        pid: u32,
    },
    OpenWindowHub {
        group_key: String,
        anchor: Option<AnchorRectPx>,
    },
    OpenAppContextMenu {
        group_key: String,
        anchor: AnchorRectPx,
    },
    InvokeJumpListItem {
        app_key: String,
        item_id: String,
    },
    ToggleStartLauncher,
    EmptyDockDoubleClick,
    EmptyDockMiddleClick,
    EmptyDockWheel {
        delta: i32,
    },
    OpenDockQuickMenu {
        anchor: AnchorRectPx,
    },
    /// Opens the categorized Dock Widget Picker flyout (`FlyoutTarget::DockWidgetPicker`).
    OpenDockWidgetPicker {
        anchor: AnchorRectPx,
    },
    /// Toggles a Dock widget on/off live from `DockWidgetPicker` with atomic persistence.
    ToggleDockWidgetLive {
        widget_id: String,
    },
    /// Opens the native folder picker to pin a new Folder Stack onto the Dock.
    AddDockFolder,
    /// Removes a pinned Folder Stack from the Dock.
    RemoveDockFolder {
        folder_path: String,
    },
    AppMiddleClick {
        group_key: String,
    },
    LaunchNewInstance {
        group_key: String,
    },
    InvokeDockWidget {
        widget_id: String,
        kind: String,
        anchor: AnchorRectPx,
    },
    InvokeDockWidgetAt {
        widget_id: String,
        kind: String,
        rel_x: f32,
        anchor: AnchorRectPx,
    },
    /// Direct media transport sub-control click (`"prev"` | `"play_pause"` | `"next"`) on Dock Media.
    DockWidgetTransport {
        widget_id: String,
        command: String,
    },
    ReorderDockWidget {
        widget_id: String,
        target_zone: String,
        target_order: i32,
    },
    OpenDockWidgetMenu {
        widget_id: String,
        kind: String,
        current_variant: String,
        current_zone: String,
        anchor: AnchorRectPx,
    },
    SetDockWidgetVariantLive {
        widget_id: String,
        variant: String,
    },
    SetDockWidgetZoneLive {
        widget_id: String,
        zone: String,
    },
    RemoveDockWidgetLive {
        widget_id: String,
    },
    OpenFolderStack {
        folder_path: String,
        anchor: AnchorRectPx,
    },
    WidgetWheel {
        widget_id: String,
        delta: i32,
    },
    InvokeEmptyDockGesture {
        gesture: EmptyDockGesture,
    },
    ToggleDesktopWidgetsEdit,
    ToggleDockAutoHide,
    SetDockIconSize(i32),
    SelfHealShell,
    RestoreNativeTaskbar,
    ExitAurora,

    // ── Dynamic Island / Aurora Crown ──────────────────────────────────────────────────────
    ToggleIslandExpanded,
    SetIslandExpanded(bool),
    /// Switches the active tab inside the expanded 4-tab Dynamic Island Control Deck.
    SwitchCrownTab(CrownTab),
    MediaPrevious,
    MediaPlayPause,
    MediaNext,
    MediaSeekRatio(f32),
    SetMasterVolume(u8),
    ToggleMasterMute,
    SetMicVolume(u8),
    ToggleMicMute,
    SelectAudioOutput {
        device_id: String,
    },
    SelectAudioInput {
        device_id: String,
    },
    SetMonitorBrightness {
        monitor_id: String,
        percent: u8,
    },
    ToggleQuickControl {
        kind: QuickControlKind,
    },
    SetControlCenterStyle(String),
    OpenWindowsSettingsUri(String),
    DismissIslandAlert,
    /// Dynamic Island 3-Option Drop Chooser selection (`Shelf`, `QrShare`, or `Convert` + format).
    DropChooserSelect {
        zone: DropActionZone,
        format: Option<String>,
    },
    DropChooserDismiss,
    /// Dynamic Island `SuperShelf` stashed file row quick actions.
    ShelfItemOpen {
        index: usize,
    },
    ShelfItemQr {
        index: usize,
    },
    ShelfItemConvert {
        index: usize,
        format: Option<String>,
    },
    ShelfItemCopyPath {
        index: usize,
    },
    ShelfItemReveal {
        index: usize,
    },
    ShelfItemRemove {
        index: usize,
    },
    ShelfClearAll,

    // ── System Tray, Flyouts, Clipboard Vault, LAN QR, Calendar & Productivity ─────────────
    OpenFlyout {
        target: FlyoutTarget,
        anchor: Option<AnchorRectPx>,
    },
    CloseActiveOverlay,
    ActivateTrayApp {
        app_id: String,
    },
    OpenTrayContextMenu {
        app_key: String,
        anchor: AnchorRectPx,
    },
    InvokeTrayMenuItem {
        app_key: String,
        item_id: String,
    },
    TrayAppAction {
        app_id: String,
        op: TrayAppOperation,
    },
    ActivateNotification {
        notification_id: i64,
    },
    DismissNotification {
        notification_id: i64,
    },
    ClearAllNotifications,
    ToggleNotificationAppMute {
        app_name: String,
    },
    OpenLocalPath {
        path: String,
        reveal_parent: bool,
    },
    RemoveDropShelfItem {
        id: String,
    },
    StartLanQrShare {
        path: String,
    },
    StopLanQrShare,
    /// Clipboard Vault CRUD actions (`FlyoutKind::ClipboardVault` & Crown `SuperShelf`).
    ClipboardCopyEntry {
        id: i64,
    },
    ClipboardTogglePin {
        id: i64,
    },
    ClipboardDeleteEntry {
        id: i64,
    },
    ClipboardClearUnpinned,
    /// Live LAN QR AirDrop file picker, stop, and URL copy actions.
    StartQrSharePickFile,
    StopQrShare,
    CopyQrShareUrl,
    /// Interactive Calendar per-day Turkish agenda notes (`"YYYY-MM-DD"`).
    SelectCalendarDay {
        year: i32,
        month: u32,
        day: u32,
    },
    AddAgendaNote {
        date_key: String,
        text: String,
    },
    DeleteAgendaNote {
        date_key: String,
        index: usize,
    },
    /// Interactive Quick Todos synced between Calendar Flyout and Desktop Todo widget.
    AddQuickTodo {
        text: String,
    },
    ToggleQuickTodo {
        id: String,
    },
    DeleteQuickTodo {
        id: String,
    },
    /// Live Focus Pomodoro controls inside Calendar Flyout and Crown Tools tab.
    PomodoroToggle,
    PomodoroReset,
    PomodoroCycleDuration,
    /// Dedicated Dock `WidgetDetail` flyout controls (Item #3).
    SetPowerMode(String),
    SwitchKeyboardLayout(String),
    /// 1-based virtual desktop index (`1..=virtual_desktop_count`).
    SwitchVirtualDesktop(usize),
    AddVirtualDesktop,
    CopyLocalIp,
    InvokeQuickWheel {
        op: QuickWheelOperation,
    },

    // ── OmniSearch (Strict Command vs App Launch Isolation) ────────────────────────────────
    CloseOmniSearch,
    CopyTextToClipboard {
        text: String,
    },
    OpenSafeWebUrl {
        url: String,
    },
    /// Strictly isolated from [`UiAction::LaunchApp`].
    RunOmniCommand {
        command: String,
    },

    // ── Shell & Focus Utilities ────────────────────────────────────────────────────────────
    OpenSettingsStudio {
        initial_section: Option<String>,
    },
    StartSnipTool(SnipMode),
    ActivateNode {
        node_id: NodeId,
        generation_token: u64,
    },
    DismissOsd,
}

/// Empty-dock pointer/wheel gestures configured in `ShellRuntimePreferences`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmptyDockGesture {
    VolumeUp,
    VolumeDown,
    BrightnessUp,
    BrightnessDown,
    NextDesktop,
    PrevDesktop,
    MediaNext,
    MediaPrev,
    MediaPlayPause,
    ShowDesktop,
    TaskView,
    QuickWheel,
    LockWorkstation,
    ToggleOmniSearch,
    ToggleAwake,
    ToggleMasterMute,
    ToggleMicMute,
    StartOcrSnip,
    TaskManager,
    OpenSettingsStudio,
}

/// Quick Control Center toggle identifiers inside the Expanded Dynamic Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickControlKind {
    Wifi,
    Bluetooth,
    FocusMode,
    KeepAwake,
    NightLight,
    EcoMode,
    NotificationsBridge,
    SettingsStudio,
}

/// Target panels hosted inside the single pooled on-demand [`crate::FlyoutSurface`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FlyoutTarget {
    SystemTray,
    ControlCenter,
    CalendarAgenda,
    Notifications,
    ClipboardVault,
    DockWidgetPicker,
    FolderStack { folder_path: String },
    DropShelf,
    QuickWheel,
    WindowHub { group_key: String },
    WidgetDetail { kind: String },
}

/// Auxiliary operations exposed on the System Tray Popover & Tray Context Menu footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayAppOperation {
    TogglePromote,
    ToggleMute,
    RevealInExplorer,
    RunAsAdmin,
    QuitApp,
}

/// Radial Quick Wheel operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickWheelOperation {
    OmniSearch,
    OcrSnip,
    Eyedropper,
    GifRegion,
    ClipboardVault,
    DropShelf,
    LockScreen,
    ToggleDesktopWidgetsEdit,
    ToggleFocusMode,
    SettingsStudio,
}
